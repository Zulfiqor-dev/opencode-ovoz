//! First run: which languages, one or detection, then the download.

use crate::config::Config;
use crate::{catalog, endpoint, models, tr, ui};
use std::io::{IsTerminal, Write};

fn ask(q: &str) -> Result<String, String> {
    print!("{q} ");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    match std::io::stdin().read_line(&mut s) {
        Ok(0) | Err(_) => Err(tr!("to'xtatildi", "stopped")),
        Ok(_) => Ok(s.trim().to_owned()),
    }
}

/// "1, 4 en" as codes: numbers from the list shown, or codes.
fn picks(typed: &str, shown: &[&str]) -> Result<Vec<String>, String> {
    typed
        .split([',', ' ', ';'])
        .filter(|t| !t.is_empty())
        .map(|t| match t.parse::<usize>() {
            Ok(n) => n.checked_sub(1).and_then(|n| shown.get(n)).map(|c| c.to_string()).ok_or_else(|| tr!("bunday raqam yo'q: {t}", "no such number: {t}")),
            Err(_) => catalog::resolve(t).map(str::to_owned).ok_or_else(|| tr!("noma'lum til: {t}", "unknown language: {t}")),
        })
        .collect()
}

fn list(codes: &[&str]) {
    for (i, c) in codes.iter().enumerate() {
        println!("  {:>2}. {}  [{c}]", i + 1, catalog::name(c));
    }
}

fn wizard(c: &mut Config) -> Result<(), String> {
    println!("Til / Language:  1. O'zbekcha   2. English");
    c.ui = if ask("[1]:")?.trim() == "2" { "en" } else { "uz" }.into();
    ui::set(&c.ui);

    println!("\n{}", tr!("Qaysi tillarda gapirasiz?", "Which languages do you speak?"));
    let mut shown = catalog::POPULAR.to_vec();
    list(&shown);
    println!("{}", tr!("Raqam yoki kodlarni vergul bilan yozing (masalan: 1,4,5). Hamma tillar: ?", "Type numbers or codes with commas (for example: 1,4,5). All languages: ?"));
    let langs = loop {
        let t = ask("[1]:")?;
        if t == "?" {
            shown = catalog::codes();
            list(&shown);
            continue;
        }
        match picks(if t.is_empty() { "1" } else { &t }, &shown) {
            Ok(l) if !l.is_empty() => break l,
            Ok(_) => {}
            Err(e) => println!("{e}"),
        }
    };
    let mut auto = false;
    if langs.len() > 1 {
        println!("\n{}", tr!("Til qanday tanlansin?", "How should the language be chosen?"));
        println!("  1. {}", tr!("Avtomatik: har yozuvda o'zi aniqlaydi", "Automatically, for each recording"));
        println!("  2. {}", tr!("Qo'lda: 'ovoz lang' bilan almashtirasiz (aniqroq)", "By hand, with 'ovoz lang' (more reliable)"));
        auto = ask("[1]:")? != "2";
    }
    c.language = String::new();
    c.set_languages(&langs, auto)?;
    if auto && !c.auto {
        println!("{}", tr!("Bu variantlar bir xil talaffuz qilinadi, avtomatik ajratib bo'lmaydi.", "These are spellings of one language, which sound the same: detection is off."));
    }
    Ok(())
}

pub struct Choice {
    pub langs: Option<Vec<String>>,
    pub auto: bool,
    pub yes: bool,
}

pub fn run(mut c: Config, choice: Choice) -> Result<(), String> {
    match &choice.langs {
        Some(l) => {
            c.language = String::new();
            c.set_languages(l, choice.auto)?;
        }
        None if std::io::stdin().is_terminal() || std::env::var_os("OVOZ_WIZARD").is_some() => wizard(&mut c)?,
        None => return Err(tr!("tilni ko'rsating: ovoz setup --langs uz,ru,en --auto", "say which languages: ovoz setup --langs uz,ru,en --auto")),
    }
    finish(&c, choice.yes || choice.langs.is_some())
}

/// Downloads what the settings need, then saves them.
pub fn finish(c: &Config, yes: bool) -> Result<(), String> {
    let todo = models::missing(&c.languages, c.auto);
    if !todo.is_empty() {
        let size = models::mb(todo.iter().map(|p| p.gz).sum());
        println!("\n{}", tr!("Yuklanadi: {size}", "To download: {size}"));
        if !yes && refused(&ask(&tr!("Davom etamizmi? [ha/yo'q]:", "Go on? [yes/no]:"))?) {
            return Err(tr!("to'xtatildi", "stopped"));
        }
        models::install_all(&c.languages, c.auto)?;
    }
    c.save()?;
    endpoint::reload();
    println!("\n{}", describe(c));
    println!("{}", tr!("Tayyor. Sinab ko'ring: ovoz listen", "Ready. Try it: ovoz listen"));
    Ok(())
}

/// "yo'q" and "no" stop; "y" is yes in English and yo'q in Uzbek.
fn refused(answer: &str) -> bool {
    let a = answer.to_lowercase();
    a.starts_with('n') || a.starts_with("yo") || (a == "y" && ui::uzbek())
}

pub fn describe(c: &Config) -> String {
    let names = c.languages.iter().map(|l| catalog::name(l)).collect::<Vec<_>>().join(", ");
    let mode = if c.auto { tr!("avtomatik", "automatic") } else { catalog::name(&c.language).to_owned() };
    tr!("Tillar: {names}\nHozirgi rejim: {mode}", "Languages: {names}\nIn use: {mode}")
}

#[cfg(test)]
mod tests {
    use super::{picks, refused};

    #[test]
    fn numbers_and_codes() {
        let shown = ["uz-Latn", "ru"];
        assert_eq!(picks("1, 2 en", &shown).unwrap(), ["uz-Latn", "ru", "en"]);
        assert!(picks("0", &shown).is_err());
        assert!(picks("3", &shown).is_err());
        assert!(picks("xx", &shown).is_err());
        assert!(picks(" , ", &shown).unwrap().is_empty());
    }

    #[test]
    fn answers() {
        assert!(refused("no") && refused("Yo'q") && refused("n"));
        assert!(!refused("") && !refused("yes") && !refused("ha") && !refused("y"));
    }
}
