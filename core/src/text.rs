//! Words to text.

use tinyasr::Word;

/// Words as one text; a "\n" word is a paragraph break.
pub fn join<'a>(words: impl IntoIterator<Item = &'a Word>) -> String {
    let mut out = String::new();
    for w in words {
        if w.text.trim().is_empty() {
            if w.text.contains('\n') {
                out.truncate(out.trim_end().len());
                out.push_str(&w.text);
            }
            continue;
        }
        if !w.join && !out.is_empty() && !out.ends_with('\n') {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
    out.trim().to_owned()
}

/// The Uzbek models write ö ğ ş ç; everyday Uzbek Latin is o' g' sh ch.
pub fn for_language(text: String, lang: &str) -> String {
    if !lang.starts_with("uz") || lang == "uz-Cyrl" {
        return text;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 8);
    for (i, &c) in chars.iter().enumerate() {
        let pair = match c {
            'ö' => "o'",
            'Ö' => "O'",
            'ğ' => "g'",
            'Ğ' => "G'",
            'ş' => "sh",
            'ç' => "ch",
            'Ş' | 'Ç' => {
                // SHAHAR, but Shahar
                let near = |k: Option<usize>| k.and_then(|k| chars.get(k)).filter(|c| c.is_alphabetic());
                let caps = near(Some(i + 1)).or(near(i.checked_sub(1))).is_some_and(|c| c.is_uppercase());
                match (c, caps) {
                    ('Ş', true) => "SH",
                    ('Ş', false) => "Sh",
                    (_, true) => "CH",
                    _ => "Ch",
                }
            }
            _ => {
                out.push(c);
                continue;
            }
        };
        out.push_str(pair);
    }
    out
}

/// Uzbek endings a corrected name may carry: "open kodda" is "OpenCode'da".
const ENDINGS: &[&str] = &[
    "ni", "ning", "ga", "ka", "da", "dan", "dagi", "lar", "larni", "larning", "larga", "larda", "lardan", "im", "imni", "ingiz", "imiz", "i", "ini", "ining", "iga", "ida", "idan", "cha", "mi", "dir", "ham",
];

/// Corrections of case for the terms whose capitals aren't just at the start: "Json" is "JSON", "Githubda" "GitHub'da".
pub fn cased(terms: &[String]) -> Vec<(String, String)> {
    terms.iter().filter(|t| t.chars().skip(1).any(char::is_uppercase)).map(|t| (t.to_lowercase(), t.clone())).collect()
}

/// Puts the user's corrections in, whole words only, whatever their case.
pub fn fix(text: String, fixes: &[(String, String)], lang: &str) -> String {
    let mut text = text;
    for (heard, right) in fixes.iter().filter(|(_, right)| !right.is_empty()) {
        let heard: Vec<String> = heard.to_lowercase().split_whitespace().map(str::to_owned).collect();
        let Some(end) = heard.last() else { continue };
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        // words with where they start; a word is letters, digits and apostrophes inside
        while let Some(at) = rest.find(char::is_alphanumeric) {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            match matched(rest, &heard, end, lang) {
                Some((n, ending)) => {
                    let starts = out.trim_end().is_empty() || out.trim_end().ends_with(['.', '!', '?', '\n']);
                    let mut letters = right.chars();
                    match letters.next() {
                        // a word that was capital only as the first of its sentence stays so
                        Some(c) if starts && rest.starts_with(char::is_uppercase) => {
                            out.extend(c.to_uppercase());
                            out.push_str(letters.as_str());
                        }
                        _ => out.push_str(right),
                    }
                    if !ending.is_empty() {
                        out.push('\'');
                        out.push_str(ending);
                    }
                    rest = &rest[n..];
                }
                None => {
                    let n = word(rest).len();
                    out.push_str(&rest[..n]);
                    rest = &rest[n..];
                }
            }
        }
        out.push_str(rest);
        text = out;
    }
    text
}

fn word(s: &str) -> &str {
    let inside = |(i, c): (usize, char)| !(c.is_alphanumeric() || (matches!(c, '\'' | '‘' | '’') && s[i + c.len_utf8()..].starts_with(char::is_alphanumeric)));
    &s[..s.char_indices().find(|&p| inside(p)).map_or(s.len(), |(i, _)| i)]
}

/// The bytes `heard` takes at the start of `s`, and the Uzbek ending after it.
fn matched<'a>(s: &'a str, heard: &[String], end: &str, lang: &str) -> Option<(usize, &'a str)> {
    let mut at = 0;
    for (k, h) in heard.iter().enumerate() {
        if k > 0 {
            at += s[at..].starts_with(' ') as usize;
            if !s[..at].ends_with(' ') {
                return None;
            }
        }
        let w = word(&s[at..]);
        at += w.len();
        if w.to_lowercase() == *h {
            continue;
        }
        if k + 1 < heard.len() || !lang.starts_with("uz") {
            return None;
        }
        let ending = w.get(end.len()..).filter(|_| w.to_lowercase().starts_with(end))?;
        let bare = ending.trim_start_matches(['\'', '‘', '’']);
        return ENDINGS.contains(&bare).then_some((at, bare));
    }
    Some((at, ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(t: &str, join: bool) -> Word {
        Word { text: t.into(), start: 0.0, end: 0.0, join }
    }

    #[test]
    fn joins() {
        let ws = [w("Salom,", false), w("dunyo.", false), w("\n\n", false), w("Yangi", false), w("lik", true)];
        assert_eq!(join(&ws), "Salom, dunyo.\n\nYangilik");
        assert_eq!(join(&[]), "");
    }

    #[test]
    fn corrections() {
        let fixes = [("open kod".to_owned(), "OpenCode".to_owned()), ("git hab".to_owned(), "GitHub".to_owned())];
        let f = |t: &str, l: &str| fix(t.into(), &fixes, l);
        let uz = "uz-Latn";
        assert_eq!(f("menga open kod uchun mo'ljallangan dastur, Open kod.", uz), "menga OpenCode uchun mo'ljallangan dastur, OpenCode.");
        assert_eq!(f("Open kodda va git habga, open kod'ni", uz), "OpenCode'da va GitHub'ga, OpenCode'ni");
        for same in ["open kodeks", "reopen kod", "open", "open, kod", "", "kod open", "open  kod"] {
            assert_eq!(f(same, uz), same);
        }
        assert_eq!(f("open kodda", "en"), "open kodda");
        assert_eq!(f("İ open kod ö", uz), "İ OpenCode ö");
    }

    #[test]
    fn what_real_speech_gave() {
        let c = crate::config::Config::default();
        let f = |t: &str, l: &str| fix(fix(t.into(), &c.fixes, l), &cased(&c.terms), l);
        for (heard, right) in [
            ("O'zgartirishlarni komit qilib, keyin", "O'zgartirishlarni commit qilib, keyin"),
            ("Doskar konteynerni ishga tushir", "Docker konteynerni ishga tushir"),
            ("Yangi branch ochib pul request yubor.", "Yangi branch ochib pull request yubor."),
            ("Front endda React komponentini refaktor qil.", "Frontend'da React komponentini refactor qil."),
            ("Githubdagi loyihani yukla", "GitHub'dagi loyihani yukla"),
            ("Serverga deply qilishdan oldin", "Serverga deploy qilishdan oldin"),
            ("Bekenddagi API endpoint xato qaytaryapti", "Backend'dagi API endpoint xato qaytaryapti"),
            ("main branch pash qil", "main branch push qil"),
            ("natijani jism formatida saqla", "natijani JSON formatida saqla"),
            ("natijani Json formatida saqla", "natijani JSON formatida saqla"),
        ] {
            assert_eq!(f(heard, "uz-Latn"), right);
            assert_eq!(f(right, "uz-Latn"), right);
        }
        for same in ["Bug bor", "Git", "komitet majlisi", "pul bor", "pashsha uchdi", "jism harakati", "GitHub'da, JSON'ni va OpenCode'ida"] {
            assert_eq!(f(same, "uz-Latn"), same);
        }
    }

    #[test]
    fn uzbek_letters() {
        let f = |t: &str, l: &str| for_language(t.into(), l);
        assert_eq!(f("Öğil, şahar, çoy. Şahar ŞAHAR ÖZBEKISTON Çoy", "uz-Latn"), "O'g'il, shahar, choy. Shahar SHAHAR O'ZBEKISTON Choy");
        assert_eq!(f("ça şi", "tr"), "ça şi");
        assert_eq!(f("файл очиш", "uz-Cyrl"), "файл очиш");
    }
}
