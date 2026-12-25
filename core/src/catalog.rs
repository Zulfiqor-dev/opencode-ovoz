//! The TinyASR models, pinned to one commit of the upstream repository, and the languages in them.

#[path = "catalog_data.rs"]
mod data;
pub use data::{COMMIT, PACKS};

pub struct Pack {
    pub file: &'static str,
    /// Of the .gz file.
    pub sha256: &'static str,
    pub gz: u64,
    pub raw: u64,
    pub langs: &'static [&'static str],
}

pub const VAD: &str = "silero_vad.onnx";
pub const LID: &str = "tinylid.bin";
pub const PARA: &str = "tinypar.tpar";

/// Languages in more than one pack: the pack upstream's benchmark gives their numbers for.
const HOME: &[(&str, &str)] = &[("en", "en-ru-uk.tzf"), ("fa", "fa.tzf")];

/// Shown first in the setup.
pub const POPULAR: &[&str] = &["uz-Latn", "uz-Latin-Russian", "uz-Cyrl", "ru", "en", "tr", "kk", "ky", "tg", "tk", "az", "uk"];

const NAMES: &[(&str, &str)] = &[
    ("uz-Latn", "O'zbekcha (lotin)"),
    ("uz-Latin-Russian", "O'zbekcha (lotin, ruscha so'zlar aralash)"),
    ("uz-Cyrl", "Ўзбекча (кирилл)"),
    ("ru", "Русский"), ("en", "English"), ("uk", "Українська"), ("tr", "Türkçe"), ("az", "Azərbaycanca"),
    ("kk", "Қазақша"), ("ky", "Кыргызча"), ("tg", "Тоҷикӣ"), ("tk", "Türkmençe"), ("tt", "Татарча"), ("ba", "Башҡортса"),
    ("be", "Беларуская"), ("bg", "Български"), ("sr", "Српски"), ("sr_latn", "Srpski"), ("hr", "Hrvatski"), ("bs", "Bosanski"),
    ("sl", "Slovenščina"), ("mk", "Македонски"), ("pl", "Polski"), ("cs", "Čeština"), ("sk", "Slovenčina"),
    ("es", "Español"), ("it", "Italiano"), ("pt", "Português"), ("fr", "Français"), ("de", "Deutsch"), ("nl", "Nederlands"),
    ("sv", "Svenska"), ("no-Bokmål", "Norsk (bokmål)"), ("no-Nynorsk", "Norsk (nynorsk)"), ("da", "Dansk"), ("is", "Íslenska"), ("af", "Afrikaans"),
    ("hu", "Magyar"), ("fi", "Suomi"), ("et", "Eesti"), ("lt", "Lietuvių"), ("lv", "Latviešu"), ("ro", "Română"), ("sq", "Shqip"), ("el", "Ελληνικά"),
    ("ka", "ქართული"), ("hy", "Հայերեն"), ("he", "עברית"), ("ar", "العربية"), ("fa", "فارسی"), ("ur", "اردو"), ("hi", "हिन्दी"), ("mr", "मराठी"),
    ("bn", "বাংলা"), ("gu", "ગુજરાતી"), ("pa", "ਪੰਜਾਬੀ"), ("si", "සිංහල"), ("or", "ଓଡ଼ିଆ"), ("as", "অসমীয়া"), ("ta", "தமிழ்"), ("te", "తెలుగు"), ("kn", "ಕನ್ನಡ"), ("ml", "മലയാളം"),
    ("zh-Hans", "简体中文"), ("zh-Hant", "繁體中文"), ("yue", "粵語"), ("ja", "日本語"), ("ko", "한국어"), ("vi", "Tiếng Việt"), ("th", "ไทย"), ("lo", "ລາວ"),
    ("km", "ខ្មែរ"), ("my", "မြန်မာ"), ("id", "Bahasa Indonesia"), ("ms", "Bahasa Melayu"), ("mn", "Монгол"), ("am", "አማርኛ"), ("ku-Kurmanji", "Kurdî (Kurmancî)"), ("ku-Sorani", "کوردی (سۆرانی)"),
];

pub fn pack(file: &str) -> Option<&'static Pack> {
    PACKS.iter().find(|p| p.file == file)
}

/// The pack a language code is recognized with.
pub fn pack_of(code: &str) -> Option<&'static Pack> {
    match HOME.iter().find(|(c, _)| *c == code) {
        Some((_, f)) => pack(f),
        None => PACKS.iter().find(|p| p.langs.contains(&code)),
    }
}

/// Every language code, each once.
pub fn codes() -> Vec<&'static str> {
    let mut all: Vec<&str> = Vec::new();
    for c in PACKS.iter().flat_map(|p| p.langs) {
        if !all.contains(c) {
            all.push(c);
        }
    }
    all
}

pub fn name(code: &str) -> &str {
    NAMES.iter().find(|(c, _)| *c == code).map_or(code, |(_, n)| n)
}

pub fn base(code: &str) -> &str {
    code.split(['-', '_']).next().unwrap_or(code)
}

/// What the user typed ("uz", "UZ-cyrl", "uz-mixed", "russian") as a code of the catalog.
pub fn resolve(input: &str) -> Option<&'static str> {
    let t = input.trim().to_lowercase().replace('_', "-");
    let t = match t.as_str() {
        "uz-mixed" | "uz-aralash" | "uz-ru" => "uz-latin-russian",
        "uzbek" | "o'zbek" | "ozbek" | "uz-latin" => "uz",
        "russian" | "rus" => "ru",
        "english" | "ingliz" => "en",
        "zh" => "zh-hans",
        "no" => "no-bokmål",
        o => o,
    };
    let all = codes();
    let same = |c: &&&str| c.to_lowercase().replace('_', "-") == t;
    all.iter().find(same).or_else(|| all.iter().find(|c| base(c).to_lowercase() == t)).copied()
}

/// The files a set of languages needs. `detect`: with the language identifier.
pub fn files(langs: &[String], detect: bool) -> Vec<&'static Pack> {
    let mut out: Vec<&Pack> = [VAD, PARA].iter().filter_map(|f| pack(f)).collect();
    out.extend(detect.then(|| pack(LID)).flatten());
    for p in langs.iter().filter_map(|l| pack_of(l)) {
        if !out.iter().any(|o| o.file == p.file) {
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_languages() {
        for (typed, code) in [("uz", "uz-Latn"), ("UZ_cyrl", "uz-Cyrl"), ("uz-mixed", "uz-Latin-Russian"), ("RU", "ru"), ("sr-latn", "sr_latn"), ("ku", "ku-Kurmanji")] {
            assert_eq!(resolve(typed), Some(code));
        }
        assert_eq!(resolve("klingon"), None);
        assert_eq!(resolve(""), None);
    }

    #[test]
    fn catalog_is_whole() {
        assert_eq!(PACKS.len(), 41);
        for c in codes() {
            assert!(pack_of(c).unwrap().langs.contains(&c), "{c}");
        }
        for c in POPULAR.iter().chain(NAMES.iter().map(|(c, _)| c)) {
            assert!(pack_of(c).is_some(), "{c}");
        }
        assert_eq!(pack_of("en").unwrap().file, "en-ru-uk.tzf");
    }

    #[test]
    fn shared_packs_are_downloaded_once() {
        let l = ["uz-Latn", "ru", "en"].map(String::from);
        let f: Vec<_> = files(&l, true).iter().map(|p| p.file).collect();
        assert_eq!(f, [VAD, PARA, LID, "uz.tzf", "en-ru-uk.tzf"]);
        assert!(!files(&l[..1], false).iter().any(|p| p.file == LID));
    }
}
