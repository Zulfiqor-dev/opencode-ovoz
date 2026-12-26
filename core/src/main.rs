//! ovoz: offline voice typing for OpenCode.

mod catalog;
mod config;
mod doctor;
mod endpoint;
mod engine;
mod gzip;
mod json;
mod mic;
mod models;
mod paths;
mod server;
mod setup;
mod sha256;
mod signal;
mod text;
mod ui;
mod wav;
mod wavein;

use config::Config;
use engine::{Engine, Heard, Job, Partial, Recognizer, lock};
use json::Json;
use std::io::{IsTerminal, Read, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

fn help() -> String {
    if ui::uzbek() {
        "ovoz - OpenCode uchun oflayn ovozli yozish

  ovoz setup                    tillarni tanlash va modellarni yuklash
  ovoz setup --langs uz,ru,en --auto     savolsiz (--auto: tilni o'zi aniqlaydi)
  ovoz lang [KOD|auto]          hozirgi tilni ko'rish yoki almashtirish
  ovoz add KOD / remove KOD     til qo'shish / olib tashlash
  ovoz langs                    hamma tillar
  ovoz listen                   gapiring, matn chiqadi (to'xtatish: Enter)
  ovoz transcribe FAYL          audio yoki videoni matnga aylantirish
  ovoz terms [add|remove SO'Z]  texnik atamalar lug'ati
  ovoz fix 'open kod' OpenCode   noto'g'ri yozilgan so'zni doim to'g'rilash
  ovoz serve                    OpenCode uchun server
  ovoz doctor [--mic]           hammasi joyidaligini tekshirish

  listen va transcribe uchun: --lang KOD, --json"
    } else {
        "ovoz - offline voice typing for OpenCode

  ovoz setup                    choose languages and download their models
  ovoz setup --langs uz,ru,en --auto     without questions (--auto: detects the language)
  ovoz lang [CODE|auto]         show or switch the language in use
  ovoz add CODE / remove CODE   add or remove a language
  ovoz langs                    every language
  ovoz listen                   speak, get text (Enter stops)
  ovoz transcribe FILE          sound or video to text
  ovoz terms [add|remove WORD]  the list of technical words
  ovoz fix 'open kod' OpenCode   always correct a word that comes out wrong
  ovoz serve                    the server OpenCode uses
  ovoz doctor [--mic]           check that everything works

  for listen and transcribe: --lang CODE, --json"
    }
    .to_owned()
}

/// Options taken out of the arguments.
struct Args(Vec<String>);

impl Args {
    fn flag(&mut self, name: &str) -> bool {
        let n = self.0.len();
        self.0.retain(|a| a != name);
        self.0.len() != n
    }

    fn value(&mut self, name: &str) -> Result<Option<String>, String> {
        let Some(i) = self.0.iter().position(|a| a == name) else { return Ok(None) };
        self.0.remove(i);
        if i < self.0.len() { Ok(Some(self.0.remove(i))) } else { Err(tr!("{name} qiymati yo'q", "{name} needs a value")) }
    }

    /// What is left, when no unknown option is.
    fn rest(self) -> Result<Vec<String>, String> {
        match self.0.iter().find(|a| a.starts_with('-') && a.len() > 1) {
            Some(a) => Err(tr!("noma'lum parametr: {a}", "unknown option: {a}")),
            None => Ok(self.0),
        }
    }
}

fn need() -> Result<Config, String> {
    Config::load()?.ok_or_else(|| tr!("avval sozlang: ovoz setup", "set it up first: ovoz setup"))
}

/// --lang: any language whose model is installed.
fn given(l: Option<String>) -> Result<Option<&'static str>, String> {
    let Some(l) = l.filter(|l| l != "auto") else { return Ok(None) };
    catalog::resolve(&l).map(Some).ok_or_else(|| tr!("noma'lum til: {l}", "unknown language: {l}"))
}

fn print(h: &Heard, json: bool) {
    if json {
        println!("{}", Json::obj([("text", Json::str(&h.text)), ("language", Json::str(&h.lang)), ("confidence", h.confidence())]));
    } else if !h.text.is_empty() {
        println!("{}", h.text);
    }
}

fn transcribe(cfg: Config, mut a: Args) -> Result<(), String> {
    let (json, lang) = (a.flag("--json"), given(a.value("--lang")?)?);
    let files = a.rest()?;
    if files.is_empty() {
        return Err(tr!("fayl ko'rsating: ovoz transcribe audio.mp3", "name a file: ovoz transcribe audio.mp3"));
    }
    let mut r = Recognizer::new(cfg);
    for f in files {
        let audio = if f == "-" {
            let mut b = Vec::new();
            std::io::stdin().read_to_end(&mut b).map_err(|e| e.to_string())?;
            wav::read(&b)?
        } else {
            mic::decode_file(Path::new(&f))?
        };
        print(&r.recognize(&audio, lang)?, json);
    }
    Ok(())
}

fn listen(mut cfg: Config, mut a: Args) -> Result<(), String> {
    let (json, lang) = (a.flag("--json"), given(a.value("--lang")?)?);
    if let Some(s) = a.value("--seconds")? {
        cfg.max_seconds = s.parse().map_err(|_| tr!("noto'g'ri son: {s}", "not a number: {s}"))?;
    }
    a.rest()?;
    if let Some(l) = lang {
        cfg.set_languages(&[l.to_owned()], false)?;
    }
    if let Some(p) = models::missing(&cfg.languages, cfg.auto).first() {
        let f = p.file;
        return Err(tr!("model o'rnatilmagan: {f} (ovoz setup)", "model not installed: {f} (ovoz setup)"));
    }
    let rec = mic::Recorder::choose(&cfg.recorder)?;
    signal::watch();
    let (m, audio) = mic::start(rec, cfg.max_seconds)?;
    let (stopping, cancelled): (Arc<AtomicBool>, Arc<AtomicBool>) = Default::default();
    let partial: Arc<Mutex<Partial>> = Arc::default();
    let (reply, heard) = mpsc::channel();
    Engine::start(cfg).dictate(Job { audio, partial: partial.clone(), stopping: stopping.clone(), cancelled: cancelled.clone(), reply })?;
    eprintln!("{}", tr!("Gapiring... (tugatish: Enter yoki Ctrl+C, bekor qilish: Ctrl+C ikki marta)", "Speak... (Enter or Ctrl+C: done, Ctrl+C twice: cancel)"));
    let enter: Arc<AtomicBool> = Arc::default();
    let pressed = enter.clone();
    std::thread::spawn(move || {
        // the end of stdin is not a key: a script records until --seconds
        if std::io::stdin().read_line(&mut String::new()).is_ok_and(|n| n > 0) {
            pressed.store(true, Ordering::Relaxed);
        }
    });
    let show = std::io::stderr().is_terminal();
    let mut last = Partial::default();
    let done = loop {
        if signal::times() > 1 {
            if show {
                eprint!("\r\x1b[K");
            }
            cancelled.store(true, Ordering::Relaxed);
            m.close();
            return Err(tr!("bekor qilindi", "cancelled"));
        }
        if (enter.load(Ordering::Relaxed) || signal::stopped()) && !stopping.swap(true, Ordering::Relaxed) {
            m.stop();
        }
        match heard.recv_timeout(Duration::from_millis(50)) {
            Ok(h) => break h,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(e) => return Err(e.to_string()),
        }
        let now = lock(&partial).clone();
        if show && now != last {
            let t = format!("{} {}", now.stable, now.tentative);
            let t: Vec<char> = t.trim().chars().collect();
            // one line of the terminal: the newest words, with a mark that there is more before them
            let more = if t.len() > 70 { "… " } else { "" };
            let t: String = more.chars().chain(t[t.len().saturating_sub(70)..].iter().copied()).collect();
            eprint!("\r\x1b[K{}", t.replace('\n', " "));
            let _ = std::io::stderr().flush();
            last = now;
        }
    };
    if show {
        eprint!("\r\x1b[K");
    }
    let h = done?;
    match m.error() {
        Some(e) if h.text.is_empty() => Err(e),
        _ if h.text.is_empty() => Err(tr!("nutq eshitilmadi", "no speech heard")),
        _ => {
            print(&h, json);
            Ok(())
        }
    }
}

fn terms(mut c: Config, a: &[String]) -> Result<(), String> {
    match a.split_first() {
        None => {
            println!("{}", c.terms.join("\n"));
            return Ok(());
        }
        Some((op, words)) if op == "add" && !words.is_empty() => {
            for w in words {
                if !c.terms.iter().any(|t| t == w) {
                    // the recognizer takes the first 64
                    c.terms.insert(0, w.clone());
                }
            }
        }
        Some((op, words)) if op == "remove" && !words.is_empty() => c.terms.retain(|t| !words.contains(t)),
        _ => return Err("ovoz terms [add|remove ...]".into()),
    }
    c.save()?;
    endpoint::reload();
    Ok(())
}

fn run() -> Result<bool, String> {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let cfg = Config::load();
    let said = std::env::var("LC_ALL").or_else(|_| std::env::var("LANG")).unwrap_or_default();
    ui::set(&cfg.as_ref().ok().and_then(|c| c.as_ref()).map_or(said.chars().take(2).collect(), |c| c.ui.clone()));
    let cmd = if a.is_empty() { "help".to_owned() } else { a.remove(0) };
    let mut a = Args(a);
    match cmd.as_str() {
        "help" | "-h" | "--help" => println!("{}", help()),
        "version" | "-V" | "--version" => println!("ovoz {} (tinyasr {})", env!("CARGO_PKG_VERSION"), &catalog::COMMIT[..10]),
        "setup" => {
            let langs = a.value("--langs")?.map(|l| l.split(',').map(str::to_owned).collect());
            let choice = setup::Choice { langs, auto: a.flag("--auto"), yes: a.flag("--yes") };
            if let Some(u) = a.value("--ui")? {
                ui::set(&u);
            }
            a.rest()?;
            let c = Config { ui: if ui::uzbek() { "uz" } else { "en" }.into(), ..cfg?.unwrap_or_default() };
            setup::run(c, choice)?;
        }
        "langs" => {
            for c in catalog::codes() {
                let p = catalog::pack_of(c).ok_or("catalog")?;
                println!("{} {c:<18} {:<28} {}", if models::installed(p) { "*" } else { " " }, catalog::name(c), models::mb(p.gz));
            }
        }
        "lang" => {
            let mut c = need()?;
            if let Some(l) = a.rest()?.first() {
                server::switch(&mut c, l)?;
                c.save()?;
                endpoint::reload();
            }
            println!("{}", setup::describe(&c));
        }
        "add" | "remove" => {
            let mut c = need()?;
            let l = a.rest()?;
            if l.is_empty() {
                return Err(tr!("til kodini yozing: ovoz {cmd} ru", "name a language: ovoz {cmd} ru"));
            }
            let mut now = c.languages.clone();
            if cmd == "add" {
                now.extend(l);
            } else {
                let gone: Vec<_> = l.iter().filter_map(|l| catalog::resolve(l)).collect();
                now.retain(|n| !gone.contains(&n.as_str()));
            }
            let auto = c.auto;
            c.set_languages(&now, auto)?;
            setup::finish(&c, true)?;
            for f in if cmd == "remove" { models::clean(&c.languages, c.auto) } else { Vec::new() } {
                println!("- {f}");
            }
        }
        "terms" => terms(need()?, &a.rest()?)?,
        "fix" => {
            let mut c = need()?;
            match a.rest()?.as_slice() {
                [] => {}
                [heard, right] => {
                    c.fixes.retain(|(h, _)| h.to_lowercase() != heard.trim().to_lowercase());
                    if !right.is_empty() {
                        c.fixes.push((heard.trim().to_owned(), right.clone()));
                    }
                    c.save()?;
                    endpoint::reload();
                }
                _ => return Err("ovoz fix \"open kod\" OpenCode".into()),
            }
            for (heard, right) in &c.fixes {
                println!("{heard} -> {right}");
            }
        }
        "transcribe" => transcribe(need()?, a)?,
        "listen" => listen(need()?, a)?,
        "serve" => {
            // for the plugin: ends with the program that holds our stdin
            if a.flag("--stdin") {
                signal::watch_stdin();
            }
            a.rest()?;
            server::serve(need()?)?;
        }
        "doctor" => {
            let mic = a.flag("--mic");
            a.rest()?;
            return Ok(doctor::run(mic));
        }
        c => return Err(tr!("noma'lum buyruq: {c} (ovoz help)", "unknown command: {c} (ovoz help)")),
    }
    Ok(true)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("ovoz: {e}");
            ExitCode::FAILURE
        }
    }
}
