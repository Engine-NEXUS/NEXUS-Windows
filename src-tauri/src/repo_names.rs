//! Which of the owner's projects a few spoken words mean (docs/changes/298).
//!
//! GitHub allows only the letters a-z, digits, "-", "_" and "." in a project name, so names from every language arrive in
//! that form ("namma-yatri", "nihongo_app"). Speech-to-text writes them as words, glued together, with a letter wrong, with
//! "dash" and "dot" spoken out, or with numbers as words. Everything here compares against the owner's OWN list; no name is
//! built in. Pure, except `known()`.

/// Lower case, without separators and accents: "Café_App.v2" -> "cafeappv2".
pub(crate) fn clean(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfkd().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The names of the owner's projects, as far as they are loaded. No network.
pub(crate) fn known() -> Vec<String> {
    #[cfg_attr(not(test), expect(unused_mut, reason = "only the tests add to it"))]
    let mut names = crate::github_repo_index::cached_names();
    // whatever list another test left behind, these are there; a measurement brings its own (300 names)
    #[cfg(test)]
    if names.len() < 20 {
        names.extend(["nexus", "ultron", "servx", "zync", "ledger-ai", "nexus-agent", "congi", "meet", "shopkart"].map(String::from));
        names.sort();
        names.dedup();
    }
    names
}

const DIGITS: &[(&str, &str)] = &[
    ("zero", "0"), ("one", "1"), ("two", "2"), ("three", "3"), ("four", "4"), ("five", "5"), ("six", "6"), ("seven", "7"), ("eight", "8"),
    ("nine", "9"), ("ten", "10"), ("eleven", "11"), ("twelve", "12"),
];
const SEPARATORS: &[&str] = &["dash", "hyphen", "underscore", "minus", "dot"];

/// The ways to read the words, the plainest first: as said, without "dash" and "dot", with numbers as digits.
fn readings(words: &[&str]) -> Vec<String> {
    let mut out = vec![clean(&words.concat())];
    let bare: Vec<&str> = words.iter().copied().filter(|w| !SEPARATORS.contains(w)).collect();
    let numbers = |ws: &[&str]| clean(&ws.iter().map(|w| DIGITS.iter().find(|(said, _)| said == w).map_or(*w, |(_, d)| *d)).collect::<String>());
    for reading in [clean(&bare.concat()), numbers(words), numbers(&bare)] {
        if !reading.is_empty() && !out.contains(&reading) {
            out.push(reading);
        }
    }
    out.retain(|r| !r.is_empty());
    out
}

/// How many wrong letters a name of this length may have.
fn slips_allowed(len: usize) -> usize {
    match len {
        0..=3 => 0,
        4..=5 => 1,
        6..=12 => 2,
        13..=20 => 3,
        _ => 4,
    }
}

fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// Wrong letters between two cleaned names; `None` = too many, or the numbers differ ("sample4" is never "sample5").
fn slips(said: &str, name: &str) -> Option<usize> {
    let (a, b) = (said.chars().count(), name.chars().count());
    let allowed = slips_allowed(a.min(b));
    if allowed == 0 || a.abs_diff(b) > allowed || digits(said) != digits(name) {
        return None;
    }
    Some(crate::intent_parser::levenshtein(said, name)).filter(|d| *d <= allowed)
}

/// How a few words fit the list. A smaller value fits better.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Exact,
    /// The words are the beginning of a name ("nexus win" for NEXUS-Windows).
    Beginning,
    Slips(usize),
}

/// How the words fit the list best, and the cleaned names that fit that way.
fn fit(cleaned: &[String], words: &[&str]) -> Option<(Fit, Vec<usize>)> {
    let said = readings(words);
    let hits = |test: &dyn Fn(&String) -> bool| (0..cleaned.len()).filter(|&i| test(&cleaned[i])).collect::<Vec<_>>();
    for r in &said {
        let same = hits(&|n| n == r);
        if !same.is_empty() {
            return Some((Fit::Exact, same));
        }
    }
    for r in &said {
        let begin = hits(&|n| n.starts_with(r.as_str()));
        // two letters are enough only when they leave no choice
        if (r.len() >= 3 && !begin.is_empty()) || (r.len() == 2 && begin.len() == 1) {
            // "focus" begins "focusbeats" and is one letter from "fokus": both, so NEXUS asks
            let near = hits(&|n| !n.starts_with(r.as_str()) && slips(r, n) == Some(1));
            return Some((Fit::Beginning, [begin, near].concat()));
        }
    }
    let mut best: Option<(usize, Vec<usize>)> = None;
    for r in &said {
        for (i, name) in cleaned.iter().enumerate() {
            let Some(d) = slips(r, name) else { continue };
            match &mut best {
                Some((b, list)) if *b == d => {
                    if !list.contains(&i) {
                        list.push(i);
                    }
                }
                Some((b, _)) if *b < d => {}
                _ => best = Some((d, vec![i])),
            }
        }
    }
    best.map(|(d, list)| (Fit::Slips(d), list))
}

/// The places in `names` the words fit best: the same name, else names that begin so, else the ones with the fewest wrong
/// letters. Empty = none.
pub(crate) fn matches(names: &[&str], said: &str) -> Vec<usize> {
    let cleaned: Vec<String> = names.iter().map(|n| clean(n)).collect();
    let words: Vec<&str> = said.split(|c: char| c.is_whitespace() || c == '-' || c == '_').filter(|w| !w.is_empty()).collect();
    fit(&cleaned, &words).map(|(_, list)| list).unwrap_or_default()
}

/// `matches` for words that were spoken: when the letters fit nothing, the sound decides.
pub(crate) fn matches_heard(names: &[&str], said: &str) -> Vec<usize> {
    let written = matches(names, said);
    if !written.is_empty() {
        return written;
    }
    let cleaned: Vec<String> = names.iter().map(|n| clean(n)).collect();
    let words: Vec<&str> = said.split(|c: char| c.is_whitespace() || c == '-' || c == '_').filter(|w| !w.is_empty()).collect();
    match by_sound(names, &words.join(" ")) {
        Some((_, i)) => (0..names.len()).filter(|&j| cleaned[j] == cleaned[i]).collect(),
        None => Vec::new(),
    }
}

/// "ResQCart" -> "Res Q Cart", "rohan_dixit" -> "rohan dixit": the words of a name, for its sound.
fn spoken(name: &str) -> String {
    let mut out = String::new();
    let mut small = false;
    for c in name.chars() {
        if !c.is_alphanumeric() || (small && c.is_uppercase()) {
            out.push(' ');
        }
        if c.is_alphanumeric() {
            out.push(c);
        }
        small = c.is_lowercase();
    }
    out
}

/// The last try, when the letters fit nothing: the one name that sounds like the words ("rohan dikshit" for rohan-dixit), and
/// how far off it is. Numbers must be the same. `None` when two names are about equally close.
fn by_sound(names: &[&str], said: &str) -> Option<(f32, usize)> {
    use crate::sound_match::{phrase_phones, PhoneticIndex};
    type Sounds = (Vec<String>, PhoneticIndex);
    static LAST: std::sync::Mutex<Option<Sounds>> = std::sync::Mutex::new(None);
    // a short name sounds like too many others
    if phrase_phones(said).len() < 6 {
        return None;
    }
    let mut sorted = names.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref().is_none_or(|(of, _)| of.iter().ne(sorted.iter())) {
        let index = PhoneticIndex::new(sorted.iter().map(|n| (spoken(n), clean(n))));
        *last = Some((sorted.iter().map(|n| n.to_string()).collect(), index));
    }
    let hit = last.as_ref()?.1.nearest_with(said, SOUND_MAX, SOUND_MARGIN)?;
    if digits(said) != digits(&hit.group) {
        return None;
    }
    names.iter().position(|n| clean(n) == hit.group).map(|i| (hit.dist, i))
}
/// Measured on 77,780 public names (docs/changes/298): 0.26 took "fuel station management system" for "student management
/// system"; "rohan dikshit" and "ray skew cart" need less than this.
const SOUND_MAX: f32 = 0.18;
const SOUND_MARGIN: f32 = 0.1;

/// Work out how the owner's projects sound before the first command needs it.
pub(crate) fn get_ready() {
    let _ = is_named("nothing sounds like this sentence");
}

/// Do these words mean one or more of the owner's projects?
pub(crate) fn is_named(said: &str) -> bool {
    let names = known();
    !matches_heard(&names.iter().map(String::as_str).collect::<Vec<_>>(), said).is_empty()
}

/// The answer to "Which one?": a number in the order the names were read out, a project, or its owner. `choices` are full names.
pub(crate) fn pick(answer: &str, choices: &[String]) -> Option<usize> {
    const FILLER: &[&str] = &[
        "the", "number", "option", "pick", "choose", "take", "use", "please", "sir", "it", "that", "go", "with", "i", "mean", "meant", "said", "want", "project",
        "repo", "repository", "under", "from", "of", "by", "in",
    ];
    let lower = answer.to_lowercase();
    let mut words: Vec<&str> = lower.split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|w| !w.is_empty()).collect();
    if words.len() > 9 {
        return None;
    }
    // the name NEXUS is called by comes first; a project may be called nexus too
    if words.len() > 1 && words[0] == "nexus" && !matches!(words[1], "win" | "windows") {
        let whole = pick_words(&words, choices);
        if whole.is_some() {
            return whole;
        }
        words.remove(0);
    }
    let mut core: Vec<&str> = words.iter().copied().filter(|w| !FILLER.contains(w)).collect();
    if core.len() > 1 {
        core.retain(|w| *w != "one");
    }
    if let [only] = core[..] {
        let place = match only {
            "one" | "1" | "first" | "1st" | "won" => Some(0),
            "two" | "2" | "second" | "2nd" | "to" | "too" => Some(1),
            "three" | "3" | "third" | "3rd" => Some(2),
            "four" | "4" | "fourth" | "4th" => Some(3),
            "five" | "5" | "fifth" | "5th" => Some(4),
            "last" => choices.len().checked_sub(1),
            _ => None,
        };
        if place.is_some() {
            return place.filter(|i| *i < choices.len());
        }
    }
    pick_words(&core, choices).or_else(|| pick_words(&words, choices)).or_else(|| {
        // "papers": a word only one of them has
        let has = |c: &String| {
            let own = spoken(c).to_lowercase();
            !core.is_empty() && core.iter().all(|w| w.len() >= 3 && own.split_whitespace().any(|o| o == *w))
        };
        let mut fits = (0..choices.len()).filter(|&i| has(&choices[i]));
        fits.next().filter(|_| fits.next().is_none())
    })
}

fn pick_words(words: &[&str], choices: &[String]) -> Option<usize> {
    if words.is_empty() {
        return None;
    }
    let part = |f: fn((&str, &str)) -> String| choices.iter().map(|c| f(c.split_once('/').unwrap_or(("", c.as_str())))).collect::<Vec<String>>();
    let lists = [part(|(_, name)| clean(name)), part(|(owner, name)| clean(&[owner, name].concat())), part(|(owner, name)| clean(&[name, owner].concat())), part(|(owner, _)| clean(owner))];
    lists.iter().find_map(|list| match fit(list, words)?.1[..] {
        [one] => Some(one),
        _ => None,
    })
}

/// Is this, letter for letter, one of the owner's projects?
pub(crate) fn is_known(said: &str) -> bool {
    let said = clean(said);
    known().iter().any(|n| clean(n) == said)
}

/// The one project that was meant, when the words are not a name but only a few letters away from exactly one.
pub(crate) fn corrected(said: &str) -> Option<String> {
    let names = known();
    let cleaned: Vec<String> = names.iter().map(|n| clean(n)).collect();
    match fit(&cleaned, &said.split_whitespace().collect::<Vec<_>>()) {
        Some((Fit::Slips(_), list)) if list.iter().all(|&i| cleaned[i] == cleaned[list[0]]) => Some(names[list[0]].clone()),
        _ => None,
    }
}

const TRAILING: &[&str] = &["repo", "repository", "project", "codebase"];

/// Words of a sentence that name a project: from where to where, and the project's name.
#[derive(Debug, PartialEq)]
pub(crate) struct Named {
    pub from: usize,
    pub to: usize,
    pub name: String,
}

/// Find one of the owner's projects after an "in", "to", "from" or "for". `to_the_end`: the name closes the sentence;
/// otherwise something follows it ("comment on pr 5 in zync looks good"). The best fit wins, then the earlier place: in
/// "list prs in table in html" the project is "table in html", not "html".
pub(crate) fn in_sentence(names: &[String], words: &[&str], to_the_end: bool) -> Option<Named> {
    let cleaned: Vec<String> = names.iter().map(|n| clean(n)).collect();
    let mut best: Option<(Fit, usize, Named)> = None;
    for at in 0..words.len() {
        if !matches!(words[at], "in" | "to" | "from" | "for") {
            continue;
        }
        let mut starts = vec![at + 1];
        if words.get(at + 1) == Some(&"the") {
            starts.push(at + 2);
        }
        for from in starts {
            let rest = words.len().saturating_sub(from);
            let lengths: Vec<usize> = if to_the_end {
                let tail = usize::from(rest > 1 && TRAILING.contains(&words[words.len() - 1]));
                (0..=tail).filter(|cut| rest > *cut).map(|cut| rest - cut).collect()
            } else {
                (1..=rest.min(12)).rev().collect()
            };
            for n in lengths {
                let said = &words[from..from + n];
                // "in it", "in the", "for me" are not names
                if said.iter().all(|w| matches!(*w, "it" | "the" | "me" | "my" | "all" | "this" | "that" | "them" | "a" | "pr" | "prs")) {
                    continue;
                }
                let Some((how, list)) = fit(&cleaned, said) else { continue };
                // before other text, one word that merely begins a name says nothing about where the name ends
                if !to_the_end && n == 1 && how == Fit::Beginning {
                    continue;
                }
                // the last word must belong to the name: "shopkart a nice change" is not "shopkarta" for shopkart
                if let (false, Fit::Slips(d), true) = (to_the_end, how, n > 1) {
                    let shorter = readings(&said[..n - 1]);
                    if list.iter().any(|&i| shorter.iter().any(|r| crate::intent_parser::levenshtein(r, &cleaned[i]) < d + 2)) {
                        continue;
                    }
                }
                // Before other text the longest whole name wins, also with a wrong letter: "react rooter looks good" is
                // react-router, not react. The beginning of a name comes last.
                let better = match &best {
                    None => true,
                    Some((b, _, _)) if to_the_end => how < *b,
                    Some((b, len, _)) => (how == Fit::Beginning, std::cmp::Reverse(n)) < (*b == Fit::Beginning, std::cmp::Reverse(*len)),
                };
                if better {
                    let mut to = from + n;
                    if !to_the_end && words.get(to).is_some_and(|w| TRAILING.contains(w)) {
                        to += 1;
                    }
                    let name = if how == Fit::Beginning { readings(said).into_iter().find(|r| cleaned[list[0]].starts_with(r)).unwrap_or_default() } else { names[list[0]].to_lowercase() };
                    best = Some((how, n, Named { from: at + 1, to: if to_the_end { words.len() } else { to }, name }));
                }
            }
        }
    }
    if best.is_none() && to_the_end {
        let raw: Vec<&str> = names.iter().map(String::as_str).collect();
        let end = words.len() - usize::from(words.last().is_some_and(|w| TRAILING.contains(w)));
        return (0..end)
            .filter(|&at| matches!(words[at], "in" | "to" | "from" | "for"))
            .filter_map(|at| by_sound(&raw, words[at + 1..end].join(" ").trim_start_matches("the ")).map(|(off, i)| (off, at, i)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, at, i)| Named { from: at + 1, to: words.len(), name: names[i].to_lowercase() });
    }
    best.map(|(_, _, named)| named)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    fn found(names: &[&str], sentence: &str, to_the_end: bool) -> Option<String> {
        in_sentence(&list(names), &sentence.split_whitespace().collect::<Vec<_>>(), to_the_end).map(|n| n.name)
    }

    #[test]
    fn a_name_is_found_however_it_was_written_down() {
        let names = ["namma-yatri", "NEXUS-Windows", "stm32f4_Driver", "node.js-Tutorial", "Café-Bengaluru", "table-in-html", "to-do-app", "Sample4", "sample5"];
        for (said, want) in [
            ("namma yatri", 0), ("nammayatri", 0), ("nama yatri", 0), ("namma dash yatri", 0), ("nexus win", 1), ("stm 32 f 4 driver", 2),
            ("node dot js tutorial", 3), ("cafe bengaluru", 4), ("café bengaluru", 4), ("table in html", 5), ("to do app", 6), ("sample 4", 7), ("sample four", 7), ("sample five", 8),
        ] {
            assert_eq!(matches(&names, said), vec![want], "{said}");
        }
        for unknown in ["purple banana", "sample 6", "xy", "calculator"] {
            assert!(matches(&names, unknown).is_empty(), "{unknown}");
        }
    }

    /// Wrong picks of the cloud test with 300 projects (docs/changes/298): the comment went to the shorter name.
    #[test]
    fn a_misheard_long_name_is_not_taken_for_a_shorter_one() {
        let names = [
            "react", "react-router", "react-native", "react-redux", "react-select", "grpc", "grpc-go", "grpc-java", "django", "django-allauth", "django-rest-framework", "eslint", "eslint-config-prettier",
            "terraform", "terraform-provider-aws", "llama", "llama-recipes", "redux", "redux-toolkit", "three.js", "free-for-dev", "vscode", "vscode-python", "whisper", "whisper.cpp", "keras", "keras-tuner",
        ];
        for (said, want) in [
            ("react rooter", "react-router"), ("react natives", "react-native"), ("grpc lava", "grpc-java"), ("jango rest framework", "django-rest-framework"),
            ("eslint confic prettier", "eslint-config-prettier"), ("terraforms provider aws", "terraform-provider-aws"), ("lama recipes", "llama-recipes"), ("redox toolkit", "redux-toolkit"),
            ("three for dev", "free-for-dev"), ("vscode pithon", "vscode-python"), ("whispers cpp", "whisper.cpp"), ("keras tuna", "keras-tuner"), ("react", "react"), ("whisper", "whisper"),
        ] {
            assert_eq!(found(&names, &format!("comment on pr 5 in {said} looks good to me"), false).as_deref(), Some(want), "{said}");
            assert_eq!(found(&names, &format!("merge pr 5 in {said}"), true).as_deref(), Some(want), "{said}");
        }
    }

    #[test]
    fn which_one_is_answered_with_a_number_a_name_or_an_owner() {
        let of = |t: &[&str]| list(t);
        let names = of(&["acme/nexus-win", "acme/nexus-papers", "acme/nexus-agent"]);
        for (said, want) in [
            ("the second one", Some(1)), ("two", Some(1)), ("number three", Some(2)), ("the last one", Some(2)), ("papers", Some(1)), ("nexus papers", Some(1)),
            ("Nexus, the first one.", Some(0)), ("nexus agent please", Some(2)), ("nexus win", Some(0)), ("number four", None), ("yes", None), ("no", None),
            ("open notepad", None), ("what time is it", None), ("list prs in nexus papers", None),
        ] {
            assert_eq!(pick(said, &names), want, "{said}");
        }
        let owners = of(&["asha/zync", "acme/zync"]);
        for (said, want) in [("acme", Some(1)), ("the acme one", Some(1)), ("zync", None), ("zync under asha", Some(0)), ("the one from acme", Some(1))] {
            assert_eq!(pick(said, &owners), want, "{said}");
        }
        assert_eq!(crate::github_repo_index::which_one("zinc", &owners), "I found zync under asha and acme, sir. Which one?");
        assert_eq!(crate::github_repo_index::which_one("nexus", &names), "3 projects fit nexus, sir: nexus-win, nexus-papers and nexus-agent. Which one?");
    }

    #[test]
    fn a_name_is_found_by_its_sound_when_the_letters_differ() {
        let names = ["Rohan_Dixit_CV", "ResQCart", "KavyaIyer", "shopkart", "portfolio", "chat-app"];
        for (said, want) in [("rohan dikshit cv", Some(0)), ("purple banana", None), ("weather station", None)] {
            assert_eq!(matches_heard(&names, said).first().copied(), want, "{said}");
        }
    }

    #[test]
    fn a_name_that_contains_small_words_is_not_cut() {
        let names = ["table-in-html", "html", "to-do-app", "calculator", "Calculator-App", "THE_BRIDEL_STUDIO", "app"];
        for (sentence, want) in [
            ("list branches in table in html", "table-in-html"), ("update branch for pr 5 in the table in html repo", "table-in-html"),
            ("list branches in to do app", "to-do-app"), ("merge pr 5 in the bridel studio", "the_bridel_studio"), ("merge pr 5 in html", "html"),
        ] {
            assert_eq!(found(&names, sentence, true).as_deref(), Some(want), "{sentence}");
        }
        for (sentence, want) in [
            ("comment on pr 5 in calculator app looks good to me", "calculator-app"), ("comment on pr 5 in calculetor app looks good to me", "calculator-app"),
            ("comment on pr 5 in calculator looks good to me", "calculator"), ("comment on pr 5 in the to do app repo looks good", "to-do-app"),
        ] {
            assert_eq!(found(&names, sentence, false).as_deref(), Some(want), "{sentence}");
        }
    }
}
