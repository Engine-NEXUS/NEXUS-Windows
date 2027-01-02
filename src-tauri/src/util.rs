//! Small things that many modules need, once.

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since 1970, by the computer's clock.
pub(crate) fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

/// Seconds since 1970, by the computer's clock.
pub(crate) fn unix_secs() -> u64 {
    unix_ms() / 1000
}

/// "render" to "Render": the first letter large, the rest as it is.
pub(crate) fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

/// Small letters, straight apostrophes, no punctuation, one space between the words.
pub(crate) fn plain_words(text: &str) -> String {
    let keep = |c: char| if c.is_alphanumeric() || c == '\'' { c } else { ' ' };
    let text: String = text.to_lowercase().replace('\u{2019}', "'").chars().map(keep).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// For a part of a web address: everything but plain letters, digits and "-_.~" as "%XX".
pub(crate) fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// For a search query in a web address: like `url_encode`, with "+" for a space.
pub(crate) fn query_encode(text: &str) -> String {
    url_encode(text).replace("%20", "+")
}

/// Text from outside, shown as plain text in Markdown.
pub(crate) fn md_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The words in small letters. A word is letters and digits, and the characters in `also`.
pub(crate) fn words(text: &str, also: &[char]) -> Vec<String> {
    let inside = |c: char| c.is_alphanumeric() || also.contains(&c);
    text.to_lowercase().split(|c| !inside(c)).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// How many characters must be added, removed or changed to get from `a` to `b`.
pub(crate) fn levenshtein(a: &str, b: &str) -> usize {
    edit_distance(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>())
}

pub(crate) fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut before = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let changed = before + usize::from(ca != cb);
            before = row[j + 1];
            row[j + 1] = changed.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_letter_is_made_large() {
        assert_eq!(capitalize("render"), "Render");
        assert_eq!(capitalize("élan vital"), "Élan vital");
        assert_eq!(capitalize("ß"), "SS");
        assert_eq!(capitalize("gitHub"), "GitHub");
        assert_eq!(capitalize(""), "");
    }

    #[test]
    fn encoding_and_escaping() {
        assert_eq!(url_encode("a b&c é~"), "a%20b%26c%20%C3%A9~");
        assert_eq!(query_encode("a b+c"), "a+b%2Bc");
        assert_eq!(md_escape("a*b [x](y) | 1"), "a\\*b \\[x\\](y) \\| 1");
    }

    #[test]
    fn words_and_their_distance() {
        assert_eq!(words("Don't stop, NOW-ish", &['\'']), ["don't", "stop", "now", "ish"]);
        assert_eq!(words("Don't", &[]), ["don", "t"]);
        assert_eq!(plain_words("  It\u{2019}s  DONE. "), "it's done");
        for (a, b, far) in [("", "abc", 3), ("abc", "", 3), ("kitten", "sitting", 3), ("®x", "x", 1), ("same", "same", 0)] {
            assert_eq!(levenshtein(a, b), far, "{a} {b}");
        }
    }

    #[test]
    fn the_clock_gives_this_century() {
        assert!(unix_secs() > 1_700_000_000 && unix_ms() / 1000 - unix_secs() <= 1);
    }
}
