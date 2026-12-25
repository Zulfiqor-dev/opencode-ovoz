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
    fn uzbek_letters() {
        let f = |t: &str, l: &str| for_language(t.into(), l);
        assert_eq!(f("Öğil, şahar, çoy. Şahar ŞAHAR ÖZBEKISTON Çoy", "uz-Latn"), "O'g'il, shahar, choy. Shahar SHAHAR O'ZBEKISTON Choy");
        assert_eq!(f("ça şi", "tr"), "ça şi");
        assert_eq!(f("файл очиш", "uz-Cyrl"), "файл очиш");
    }
}
