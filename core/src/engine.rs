//! Turns speech into text: loads the models, decides the language, recognizes.

use crate::config::Config;
use crate::json::Json;
use crate::{catalog, models, text, tr};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tinyasr::{Event, Models, Options, Session, Transcription, Word, lid};

pub const RATE: usize = 16_000;
/// Packs kept in memory (~45 MB each).
const KEEP: usize = 3;
/// Speech the language is first guessed from, and speech after which the guess is taken however sure it is.
const GUESS: usize = RATE * 3 / 2;
const ENOUGH: usize = RATE * 4;
/// A guess this sure starts the live text at once.
const SURE: f32 = 0.85;
/// Below this the main language is used instead of the guess.
const DOUBT: f32 = 0.6;
/// Below this the speech is in none of the user's languages, as far as the identifier can tell.
const NONE: f32 = 0.02;

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The words so far: `stable` won't change, `tentative` may.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Partial {
    pub stable: String,
    pub tentative: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub text: String,
    /// Empty when no language was needed (silence).
    pub lang: String,
    /// How sure the detection was; None: the language was given.
    pub sure: Option<f32>,
}

impl Heard {
    pub fn confidence(&self) -> Json {
        self.sure.map_or(Json::Null, |p| Json::Num((p as f64 * 1000.0).round() / 1000.0))
    }
}

pub struct Job {
    pub audio: Receiver<Vec<f32>>,
    pub partial: Arc<Mutex<Partial>>,
    pub stopping: Arc<AtomicBool>,
    pub cancelled: Arc<AtomicBool>,
    pub reply: Sender<Result<Heard, String>>,
}

enum Order {
    Dictate(Job),
    Transcribe(Vec<f32>, Sender<Result<Heard, String>>),
    Configure(Box<Config>),
}

/// The recognizer on its own thread; one job at a time.
#[derive(Clone)]
pub struct Engine(Sender<Order>);

impl Engine {
    pub fn start(cfg: Config) -> Engine {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut r = Recognizer::new(cfg);
            let _ = r.warm();
            for order in rx {
                match order {
                    Order::Dictate(j) => {
                        let done = r.dictate(&j);
                        let _ = j.reply.send(done);
                    }
                    Order::Transcribe(a, reply) => {
                        let _ = reply.send(r.recognize(&a, None));
                    }
                    Order::Configure(c) => {
                        r.configure(*c);
                        let _ = r.warm();
                    }
                }
            }
        });
        Engine(tx)
    }

    fn send(&self, o: Order) -> Result<(), String> {
        self.0.send(o).map_err(|_| tr!("tanish moduli to'xtagan", "the recognizer has stopped"))
    }

    pub fn dictate(&self, j: Job) -> Result<(), String> {
        self.send(Order::Dictate(j))
    }

    pub fn transcribe(&self, audio: Vec<f32>) -> Result<Heard, String> {
        let (tx, rx) = mpsc::channel();
        self.send(Order::Transcribe(audio, tx))?;
        rx.recv().map_err(|e| e.to_string())?
    }

    pub fn configure(&self, c: Config) -> Result<(), String> {
        self.send(Order::Configure(Box::new(c)))
    }
}

pub struct Recognizer {
    cfg: Config,
    /// Newest last.
    packs: Vec<(&'static str, Rc<Models>)>,
    lid: Option<Rc<lid::Model>>,
}

/// The guess, or the main language when the guess is weak or there is none.
fn settle(guess: Option<(String, f32)>, main: &str) -> (String, Option<f32>) {
    match guess {
        Some((l, p)) if p >= DOUBT => (l, Some(p)),
        g => (main.to_owned(), Some(g.map_or(0.0, |(_, p)| p))),
    }
}

/// The likeliest of `from`, and its share among them alone. An accent can make the identifier hear a language that
/// isn't listed at all; that says nothing against the best of those that are.
fn likeliest(known: &[String], p: &[f32], from: &[&str]) -> Option<(String, f32)> {
    let of = |code: &str| -> f32 {
        let exact = known.iter().any(|k| k.eq_ignore_ascii_case(code));
        let hit = |k: &str| if exact { k.eq_ignore_ascii_case(code) } else { catalog::base(k).eq_ignore_ascii_case(catalog::base(code)) };
        known.iter().zip(p).filter(|(k, _)| hit(k)).map(|(_, p)| p).sum()
    };
    let each: Vec<f32> = from.iter().map(|c| of(c)).collect();
    let all: f32 = each.iter().sum();
    let best = (0..each.len()).max_by(|&a, &b| each[a].total_cmp(&each[b]))?;
    Some((from[best].to_owned(), if all < NONE { 0.0 } else { each[best] / all }))
}

fn absent(file: &str) -> String {
    tr!("model o'rnatilmagan: {file} (ovoz setup)", "model not installed: {file} (run: ovoz setup)")
}

impl Recognizer {
    pub fn new(cfg: Config) -> Recognizer {
        Recognizer { cfg, packs: Vec::new(), lid: None }
    }

    fn configure(&mut self, c: Config) {
        if c.threads() != self.cfg.threads() {
            self.packs.clear();
            self.lid = None;
        }
        self.cfg = c;
    }

    /// Loads what the next recording will need, so that it doesn't wait.
    fn warm(&mut self) -> Result<(), String> {
        if self.cfg.auto {
            self.identifier()?;
        }
        let main = if self.cfg.auto { self.cfg.languages[0].clone() } else { self.cfg.language.clone() };
        self.models(&main).map(drop)
    }

    fn models(&mut self, lang: &str) -> Result<Rc<Models>, String> {
        let p = catalog::pack_of(lang).ok_or_else(|| tr!("noma'lum til: {lang}", "unknown language: {lang}"))?;
        if let Some(k) = self.packs.iter().position(|(f, _)| *f == p.file) {
            let hit = self.packs.remove(k);
            self.packs.push(hit);
        } else {
            for f in [p.file, catalog::VAD] {
                if !catalog::pack(f).is_some_and(models::installed) {
                    return Err(absent(f));
                }
            }
            let mut m = Models::load_file(models::path(p.file), models::path(catalog::VAD)).map_err(|e| format!("{}: {e}", p.file))?;
            m.set_threads(self.cfg.threads());
            // paragraphs are a nicety: without the file the text is one paragraph
            let _ = m.set_para_file(Some(&models::path(catalog::PARA)));
            if self.packs.len() >= KEEP {
                self.packs.remove(0);
            }
            self.packs.push((p.file, Rc::new(m)));
        }
        Ok(self.packs[self.packs.len() - 1].1.clone())
    }

    fn identifier(&mut self) -> Result<Rc<lid::Model>, String> {
        if let Some(l) = &self.lid {
            return Ok(l.clone());
        }
        let mut m = lid::Model::from_file(models::path(catalog::LID)).map_err(|_| absent(catalog::LID))?;
        let vad = std::fs::read(models::path(catalog::VAD)).map_err(|_| absent(catalog::VAD))?;
        m.set_vad(&vad)?;
        m.set_threads(self.cfg.threads());
        Ok(self.lid.insert(Rc::new(m)).clone())
    }

    fn guess(&mut self, audio: &[f32]) -> Result<Option<(String, f32)>, String> {
        let l = self.identifier()?;
        let speech = l.speech(audio).unwrap_or_default();
        if speech.is_empty() {
            return Ok(None);
        }
        let from: Vec<&str> = self.cfg.languages.iter().map(String::as_str).collect();
        let p = l.restrict(&l.predict_parallel(&speech, lid::Mode::Fast), &from);
        Ok(likeliest(l.languages(), &p, &from))
    }

    /// The language of a whole recording. `given`: the caller's choice, before the settings.
    fn language(&mut self, audio: &[f32], given: Option<&str>) -> Result<(String, Option<f32>), String> {
        match given {
            Some(l) => Ok((l.to_owned(), None)),
            None if !self.cfg.auto => Ok((self.cfg.language.clone(), None)),
            None => Ok(settle(self.guess(audio)?, &self.cfg.languages[0])),
        }
    }

    fn write(&self, words: &[Word], lang: &str) -> String {
        text::fix(text::fix(text::for_language(text::join(words), lang), &self.cfg.fixes, lang), &text::cased(&self.cfg.terms), lang)
    }

    fn phrases(&self) -> Vec<&str> {
        self.cfg.terms.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect()
    }

    /// The full-context pass over a finished recording.
    pub fn recognize(&mut self, audio: &[f32], given: Option<&str>) -> Result<Heard, String> {
        let (lang, sure) = self.language(audio, given)?;
        let m = self.models(&lang)?;
        let mut t = Transcription::new(&m, &lang, self.cfg.beam)?;
        t.set_context_phrases(&self.phrases(), 0.0);
        t.push(audio);
        t.finish();
        let words: Vec<Word> = t.flatten().collect();
        Ok(Heard { text: self.write(&words, &lang), lang, sure })
    }

    /// A live recording: words so far while it lasts, then the full-context pass over all of it.
    fn dictate(&mut self, job: &Job) -> Result<Heard, String> {
        // a missing model is an error now, not after the user has spoken
        self.warm()?;
        let most = self.cfg.max_seconds as usize * RATE;
        let mut audio: Vec<f32> = Vec::new();
        let mut lang = (!self.cfg.auto).then(|| self.cfg.language.clone());
        let mut tried = 0;
        let quit = || job.cancelled.load(Ordering::Relaxed);
        let ending = || quit() || job.stopping.load(Ordering::Relaxed);
        // None: over
        let next = |audio: &mut Vec<f32>| loop {
            match job.audio.recv_timeout(Duration::from_millis(100)) {
                Ok(c) => {
                    let from = audio.len();
                    audio.extend(c.into_iter().take(most.saturating_sub(from)));
                    return Some(from);
                }
                Err(RecvTimeoutError::Timeout) if !quit() => {}
                Err(_) => return None,
            }
        };

        while lang.is_none() && !ending() && next(&mut audio).is_some() {
            if audio.len() < tried + RATE / 2 {
                continue;
            }
            tried = audio.len();
            let spoken: usize = self.identifier()?.speech_ranges(&audio).unwrap_or_default().iter().map(|(a, b)| b - a).sum();
            if spoken >= GUESS && let Some((l, p)) = self.guess(&audio)? && (p >= SURE || spoken >= ENOUGH) {
                lang = Some(settle(Some((l, p)), &self.cfg.languages[0]).0);
            }
        }
        if let Some(l) = &lang && !ending() {
            let m = self.models(l)?;
            let opt = Options { beam: self.cfg.beam, low_cpu: self.cfg.threads() < 4, ..Default::default() };
            let mut s = Session::new(&m, l, opt)?;
            s.set_context_phrases(&self.phrases(), 0.0);
            let mut done: Vec<Word> = Vec::new();
            let mut from = 0;
            loop {
                for c in audio[from..].chunks(RATE / 10) {
                    if ending() {
                        break;
                    }
                    let mut open = None;
                    for e in s.push(c) {
                        match e {
                            Event::Commit(w) => done.extend(w),
                            Event::Replace(w) => done = w,
                            Event::Partial { open: mut o, tail } => {
                                o.extend(tail);
                                open = Some(o);
                            }
                            Event::Eou { .. } => {}
                        }
                    }
                    if let Some(o) = open {
                        *lock(&job.partial) = Partial { stable: self.write(&done, l), tentative: self.write(&o, l) };
                    }
                }
                if ending() {
                    break;
                }
                match next(&mut audio) {
                    Some(f) => from = f,
                    None => break,
                }
            }
        }
        // the rest of the recording, up to the microphone's end
        while !quit() && next(&mut audio).is_some() {}
        if quit() {
            return Err("cancelled".into());
        }
        if audio.is_empty() {
            return Ok(Heard { text: String::new(), lang: String::new(), sure: None });
        }
        self.recognize(&audio, None)
    }
}

#[cfg(test)]
mod tests {
    use super::{likeliest, settle};

    #[test]
    fn weak_guesses_fall_back_to_the_main_language() {
        assert_eq!(settle(Some(("ru".into(), 0.9)), "uz-Latn").0, "ru");
        assert_eq!(settle(Some(("ru".into(), 0.4)), "uz-Latn").0, "uz-Latn");
        assert_eq!(settle(None, "uz-Latn"), ("uz-Latn".into(), Some(0.0)));
    }

    #[test]
    fn an_accent_does_not_hide_the_best_language() {
        let known = ["en", "ru", "uz", "ku-Sorani", "ku-Kurmanji", "other"].map(String::from);
        let from = ["uz-Latn", "ru", "en"];
        // accented English, mostly "other"
        let (l, p) = likeliest(&known, &[0.155, 0.02, 0.01, 0.0, 0.0, 0.815], &from).unwrap();
        assert!(l == "en" && p > 0.8, "{l} {p}");
        // nothing like the user's languages
        assert_eq!(likeliest(&known, &[0.004, 0.0, 0.001, 0.0, 0.0, 0.995], &from).unwrap().1, 0.0);
        assert_eq!(likeliest(&known, &[0.0, 0.0, 0.1, 0.3, 0.6, 0.0], &["uz-Cyrl", "ku-Kurmanji"]).unwrap().0, "ku-Kurmanji");
    }
}
