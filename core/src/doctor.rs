//! `ovoz doctor`: what works here, and what to do about what doesn't.

use crate::config::Config;
use crate::mic::{self, Recorder};
use crate::{catalog, endpoint, models, paths, setup, tr};
use std::process::{Command, Stdio};
use std::time::Duration;

struct Report {
    bad: usize,
}

impl Report {
    fn ok(&self, s: String) {
        println!("  OK    {s}");
    }
    fn note(&self, s: String) {
        println!("  !     {s}");
    }
    fn bad(&mut self, s: String) {
        self.bad += 1;
        println!("  {}  {s}", tr!("XATO", "FAIL"));
    }
}

/// "2.6.7", from what `opencode --version` prints.
fn major(said: &str) -> Option<u32> {
    let v = said.split_whitespace().map(|w| w.trim_start_matches('v')).find(|w| w.contains('.') && w.starts_with(|c: char| c.is_ascii_digit()))?;
    v.split('.').next()?.parse().ok()
}

fn opencode(r: &Report) {
    let Some(p) = paths::which("opencode") else {
        return r.note(tr!("opencode buyrug'i PATH'da yo'q (faqat Desktop bo'lsa, bu normal)", "no opencode command on PATH (fine with Desktop only)"));
    };
    let out = Command::new(p).arg("--version").stdin(Stdio::null()).stderr(Stdio::null()).output();
    let said = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
    match major(&said) {
        Some(m) if m >= 2 => r.ok(format!("OpenCode {said}")),
        Some(_) => r.note(tr!("OpenCode {said}: plagin uchun v2 kerak (https://opencode.ai/download)", "OpenCode {said}: the plugin needs v2 (https://opencode.ai/download)")),
        None => r.note(tr!("OpenCode versiyasi aniqlanmadi", "OpenCode's version is unknown")),
    }
}

/// `listen`: also records two seconds. Returns whether everything needed works.
pub fn run(listen: bool) -> bool {
    let mut r = Report { bad: 0 };
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    println!("ovoz {} ({} {}, {cores} CPU)\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);

    let cfg = match Config::load() {
        Ok(Some(c)) => {
            for l in setup::describe(&c).lines() {
                r.ok(l.to_owned());
            }
            c
        }
        Ok(None) => {
            r.bad(tr!("sozlanmagan: ovoz setup", "not set up yet: ovoz setup"));
            Config::default()
        }
        Err(e) => {
            r.bad(e);
            Config::default()
        }
    };
    let missing = models::missing(&cfg.languages, cfg.auto);
    if missing.is_empty() {
        r.ok(tr!("modellar joyida", "models installed"));
    } else {
        let names = missing.iter().map(|p| p.file).collect::<Vec<_>>().join(", ");
        r.bad(tr!("model yetishmaydi: {names} (ovoz setup)", "models missing: {names} (ovoz setup)"));
        if paths::which("curl").is_none() && paths::which("wget").is_none() {
            r.bad(tr!("curl yoki wget kerak", "curl or wget is needed"));
        }
    }

    let all: Vec<_> = Recorder::all().map(Recorder::name).collect();
    match Recorder::choose(&cfg.recorder) {
        Ok(rec) => {
            let (name, all) = (rec.name(), all.join(", "));
            r.ok(tr!("ovoz yozuvchi: {name} (mavjud: {all})", "recorder: {name} (available: {all})"));
            if rec == Recorder::Termux && paths::which("ffmpeg").is_none() {
                r.bad(tr!("ffmpeg kerak", "ffmpeg is needed"));
            }
            if listen {
                println!("{}", tr!("        2 soniya gapiring...", "        speak for 2 seconds..."));
                match mic::start(rec, 10) {
                    Ok((m, rx)) => {
                        std::thread::sleep(Duration::from_secs(2));
                        m.stop();
                        let a: Vec<f32> = rx.iter().flatten().collect();
                        let level = (mic::rms(&a) * 100.0).min(100.0);
                        match m.error() {
                            Some(e) => r.bad(e),
                            None if a.len() < 8000 => r.bad(tr!("mikrofondan ovoz kelmadi", "no sound came from the microphone")),
                            None if level < 0.05 => r.note(tr!("mikrofon jim: u o'chirilgan bo'lishi mumkin", "the microphone is silent: it may be muted")),
                            None => r.ok(tr!("mikrofon ishlaydi (balandlik {level:.1}%)", "the microphone works (level {level:.1}%)")),
                        }
                    }
                    Err(e) => r.bad(e),
                }
            }
        }
        Err(e) => r.bad(e),
    }

    opencode(&r);
    match endpoint::read() {
        Some(e) if !e.alive() => r.note(tr!("eski server fayli qolgan, keyingi 'ovoz serve' yangilaydi", "a stale server file is left; the next 'ovoz serve' replaces it")),
        Some(e) if e.ours => r.ok(tr!("server ishlab turibdi", "the server is running")),
        Some(_) => r.note(tr!("Hex ishlab turibdi: opencode-ovoz uchun uni yoping", "Hex is running: quit it to use opencode-ovoz")),
        None => r.note(tr!("server ishlamayapti (ovoz serve)", "the server isn't running (ovoz serve)")),
    }
    let n = catalog::codes().len();
    println!("\n{}", if r.bad == 0 { tr!("Hammasi joyida. Jami {n} til varianti bor: ovoz langs", "All good. {n} language variants are available: ovoz langs") } else { tr!("Yuqoridagi XATO qatorlarini tuzating.", "Fix the lines marked FAIL above.") });
    r.bad == 0
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions() {
        assert_eq!(super::major("1.14.39"), Some(1));
        assert_eq!(super::major("opencode v2.6.7"), Some(2));
        assert_eq!(super::major(""), None);
    }
}
