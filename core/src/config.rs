//! The user's settings.

use crate::json::Json;
use crate::{catalog, paths, tr};

/// Words developers say that speech models tend to miss. The user's list replaces it.
pub const TERMS: &[&str] = &[
    "API", "backend", "branch", "bug", "commit", "CSS", "deploy", "Docker", "endpoint", "frontend", "Git", "GitHub", "HTML", "JavaScript", "JSON", "Linux", "OpenCode", "pull request", "Python", "React", "refactor", "Rust",
    "SQL", "Termux", "token", "TypeScript",
];

/// How the Uzbek model writes some names, heard from real speech, and how they are written. The user's list adds to it,
/// and wins; only what the user changed is saved, so that later versions can bring more. Not here: what is also a word
/// of its own ("basket" for "backend").
const FIXES: &[(&str, &str)] = &[
    ("open kod", "OpenCode"), ("open code", "OpenCode"), ("open kode", "OpenCode"), ("git hab", "GitHub"), ("git hub", "GitHub"), ("githab", "GitHub"),
    ("komit", "commit"), ("kommit", "commit"), ("doskar", "Docker"), ("dosker", "Docker"), ("doker", "Docker"), ("pul request", "pull request"),
    ("deply", "deploy"), ("front end", "frontend"), ("refaktor", "refactor"), ("bekend", "backend"), ("pash", "push"), ("jism formatida", "JSON formatida"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// "uz" or "en": the program's own messages.
    pub ui: String,
    /// The languages the user speaks; the first is the main one.
    pub languages: Vec<String>,
    /// Pick the language of each recording among `languages`.
    pub auto: bool,
    /// The language used when `auto` is off.
    pub language: String,
    pub terms: Vec<String>,
    /// (what comes out, what it should be); an empty second one switches a correction of ours off
    pub fixes: Vec<(String, String)>,
    /// 0: decided by the machine.
    pub threads: usize,
    pub beam: usize,
    pub max_seconds: u32,
    /// "auto", or one of the recorder's names (`ovoz doctor` lists them).
    pub recorder: String,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            ui: "en".into(),
            languages: vec!["uz-Latn".into()],
            auto: false,
            language: "uz-Latn".into(),
            terms: TERMS.iter().map(|t| t.to_string()).collect(),
            fixes: FIXES.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            threads: 0,
            beam: 4,
            max_seconds: 300,
            recorder: "auto".into(),
        }
    }
}

fn ours(heard: &str, right: &str) -> bool {
    FIXES.contains(&(heard, right))
}

impl Config {
    /// Adds or changes a correction; with an empty `right` removes it.
    pub fn correct(&mut self, heard: &str, right: &str) {
        let heard = heard.trim().to_lowercase();
        self.fixes.retain(|(h, _)| h.to_lowercase() != heard);
        if !right.is_empty() || FIXES.iter().any(|(h, _)| *h == heard) {
            self.fixes.push((heard, right.to_owned()));
        }
    }

    pub fn load() -> Result<Option<Config>, String> {
        let f = paths::config_file();
        match std::fs::read_to_string(&f) {
            Ok(t) => {
                let c = Config::parse(&t).map_err(|e| format!("{}: {e}", f.display()))?;
                Ok(Some(c))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", f.display())),
        }
    }

    pub fn parse(text: &str) -> Result<Config, String> {
        let v = Json::parse(text)?;
        let mut c = Config::default();
        let num = |k: &str, d: u64, lo: u64, hi: u64| v.get(k).and_then(Json::as_u64).unwrap_or(d).clamp(lo, hi);
        if let Some(s) = v.get("ui").and_then(Json::as_str) {
            c.ui = if s == "uz" { "uz" } else { "en" }.into();
        }
        if let Some(l) = v.get("languages") {
            c.languages = l.as_strings().ok_or("\"languages\" must be a list of codes")?;
        }
        c.auto = v.get("auto").and_then(Json::as_bool).unwrap_or(false);
        c.language = v.get("language").and_then(Json::as_str).unwrap_or("").to_owned();
        if let Some(t) = v.get("terms") {
            c.terms = t.as_strings().ok_or("\"terms\" must be a list of words")?;
        }
        if let Some(f) = v.get("fixes") {
            let Json::Obj(o) = f else { return Err("\"fixes\" must be {\"heard\": \"right\"}".into()) };
            for (heard, right) in o {
                c.correct(heard, right.as_str().ok_or("\"fixes\" must be {\"heard\": \"right\"}")?);
            }
        }
        c.threads = num("threads", 0, 0, 32) as usize;
        c.beam = num("beam", 4, 1, 16) as usize;
        c.max_seconds = num("max_seconds", 300, 5, 3600) as u32;
        if let Some(r) = v.get("recorder").and_then(Json::as_str) {
            c.recorder = r.to_owned();
        }
        c.set_languages(&c.languages.clone(), c.auto)?;
        Ok(c)
    }

    fn json(&self) -> Json {
        Json::obj([
            ("ui", Json::str(&self.ui)),
            ("languages", Json::strings(&self.languages)),
            ("auto", Json::Bool(self.auto)),
            ("language", Json::str(&self.language)),
            ("terms", Json::strings(&self.terms)),
            ("fixes", Json::Obj(self.fixes.iter().filter(|(a, b)| !ours(a, b)).map(|(a, b)| (a.clone(), Json::str(b))).collect())),
            ("threads", Json::Num(self.threads as f64)),
            ("beam", Json::Num(self.beam as f64)),
            ("max_seconds", Json::Num(self.max_seconds as f64)),
            ("recorder", Json::str(&self.recorder)),
        ])
    }

    pub fn save(&self) -> Result<(), String> {
        let f = paths::config_file();
        paths::write_private(&f, self.json().pretty().as_bytes()).map_err(|e| format!("{}: {e}", f.display()))
    }

    /// Sets the languages from what the user typed. Two spellings of one language sound the same, so detection
    /// between them can't work: with `auto` only the first stays.
    pub fn set_languages(&mut self, typed: &[String], auto: bool) -> Result<(), String> {
        let mut out: Vec<String> = Vec::new();
        for t in typed.iter().filter(|t| !t.trim().is_empty()) {
            let c = catalog::resolve(t).ok_or_else(|| tr!("noma'lum til: {t} (ro'yxat: ovoz langs)", "unknown language: {t} (see: ovoz langs)"))?;
            if !out.iter().any(|o| o == c || (auto && catalog::base(o) == catalog::base(c))) {
                out.push(c.to_owned());
            }
        }
        let Some(first) = out.first() else {
            return Err(tr!("kamida bitta til kerak", "at least one language is needed"));
        };
        if !out.contains(&self.language) {
            self.language = first.clone();
        }
        self.auto = auto && out.len() > 1;
        self.languages = out;
        Ok(())
    }

    pub fn threads(&self) -> usize {
        match self.threads {
            0 => std::thread::available_parallelism().map_or(2, |n| n.get()).min(4),
            n => n,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages() {
        let mut c = Config::default();
        let l = |s: &str| s.split(',').map(String::from).collect::<Vec<_>>();
        c.set_languages(&l("uz,uz-cyrl,ru,ru"), true).unwrap();
        assert_eq!((c.languages.clone(), c.auto), (l("uz-Latn,ru"), true));
        c.set_languages(&l("uz,uz-cyrl"), false).unwrap();
        assert_eq!(c.languages, l("uz-Latn,uz-Cyrl"));
        c.set_languages(&l("ru"), true).unwrap();
        assert_eq!((c.auto, c.language.as_str()), (false, "ru"));
        assert!(c.set_languages(&l("xx"), true).is_err());
        assert!(c.set_languages(&[], true).is_err());
    }

    #[test]
    fn reads_partial_and_odd_files() {
        let c = Config::parse(r#"{"languages":["ru"],"beam":999,"max_seconds":1,"new":1}"#).unwrap();
        assert_eq!((c.language.as_str(), c.beam, c.max_seconds), ("ru", 16, 5));
        assert!(Config::parse(r#"{"languages":"ru"}"#).is_err());
        assert!(Config::parse("oops").is_err());
        let c = Config::parse(r#"{"languages":["uz"],"fixes":{"a b":"C"}}"#).unwrap();
        assert_eq!(c.fixes.last(), Some(&("a b".to_owned(), "C".to_owned())));
        assert_eq!(c.fixes.len(), FIXES.len() + 1);
        assert!(Config::parse(r#"{"languages":["uz"],"fixes":["x"]}"#).is_err());
    }

    #[test]
    fn corrections_of_the_user_come_on_top() {
        let mut c = Config::default();
        c.correct("Githab", "Github");
        c.correct("komit", "");
        c.correct("x y", "Z");
        c.correct("x y", "");
        let get = |c: &Config, h: &str| c.fixes.iter().find(|(a, _)| a == h).map(|(_, b)| b.clone());
        let again = Config::parse(&c.json().to_string()).unwrap();
        for c in [&c, &again] {
            assert_eq!((get(c, "githab").as_deref(), get(c, "komit").as_deref(), get(c, "x y")), (Some("Github"), Some(""), None));
            assert_eq!(get(c, "deply").as_deref(), Some("deploy"));
        }
        // only the changes are saved
        assert!(!c.json().to_string().contains("deply"));
    }
}
