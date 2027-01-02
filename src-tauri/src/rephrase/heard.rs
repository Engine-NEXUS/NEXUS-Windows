//! Command words as speech-to-text sometimes writes them: "volumn", "bright ness", "whether in pune", "remainder". The
//! word alone never does anything: only when the sentence matched nothing as it was written is it read again with the
//! usual word, and then the WHOLE sentence has to be a request. Pure.

mod sayings;

/// Real words that are written for a command word. Left as they are they mean something else, so they are read the other
/// way only here.
const SOUNDS: &[(&str, &str)] = &[
    ("whether", "weather"), ("wether", "weather"), ("males", "mails"), ("male", "mail"), ("massage", "message"), ("massages", "messages"), ("remainder", "reminder"), ("remainders", "reminders"), ("remained", "remind"), ("remand", "remind"),
    ("scream", "screen"), ("screens", "screen"), ("clothes", "close"), ("cloths", "close"), ("cloth", "close"), ("pool", "pull"), ("poll", "pull"), ("gost", "ghost"), ("goes", "ghost"), ("ghosts", "ghost"), ("mewt", "mute"), ("mut", "mute"), ("moot", "mute"), ("opan", "open"), ("oben", "open"),
    ("pley", "play"), ("plea", "play"), ("folders", "folder"), ("songs", "song"), ("dictations", "dictation"), ("diction", "dictation"), ("analysis", "analyse"), ("analyses", "analyse"), ("mod", "mode"), ("mood", "mode"), ("alarum", "alarm"), ("crumb", "chrome"), ("chrom", "chrome"), ("crome", "chrome"),
    ("exel", "excel"), ("excell", "excel"), ("massenger", "messenger"), ("poor", "pull"), ("tamer", "timer"), ("murge", "merge"), ("merch", "merge"), ("marge", "merge"), ("merj", "merge"),
    ("goast", "ghost"), ("coast", "ghost"), ("typin", "typing"), ("tiping", "typing"), ("tipe", "type"), ("sey", "say"), ("wat", "what"), ("minits", "minutes"), ("minuets", "minutes"), ("minuet", "minute"), ("minites", "minutes"), ("exist", "exit"), ("eggsit", "exit"), ("quite", "quit"), ("reign", "rain"), ("rane", "rain"),
    ("sung", "song"), ("son", "song"), ("necks", "next"), ("nex", "next"), ("nekst", "next"), ("paws", "pause"), ("pows", "pause"), ("pose", "pause"), ("pauze", "pause"), ("skeep", "skip"), ("musik", "music"), ("musick", "music"), ("valium", "volume"), ("bolume", "volume"), ("prove", "approve"),
    ("brunches", "branches"), ("bild", "build"), ("billed", "build"), ("rippo", "repo"), ("ripo", "repo"), ("root", "route"), ("rout", "route"), ("reech", "reach"), ("neer", "near"), ("nearist", "nearest"), ("bump", "pump"), ("patrol", "petrol"), ("farmacy", "pharmacy"), ("hospitle", "hospital"), ("colander", "calendar"),
    ("meatings", "meetings"), ("metting", "meeting"), ("remainded", "remind"), ("remined", "remind"), ("messege", "message"), ("masseges", "messages"), ("chart", "chat"), ("revue", "review"), ("explane", "explain"), ("vindow", "window"), ("windo", "window"), ("reed", "read"), ("tex", "text"), ("massages", "messages"),
];
/// Two words for one, and one for two.
const PAIRS: &[(&str, &str)] = &[
    ("ghostmode", "ghost mode"), ("gostmode", "ghost mode"), ("what sap", "whatsapp"), ("whats up", "whatsapp"), ("what is up", "whatsapp"), ("what's up", "whatsapp"), ("win dough", "window"), ("get hub", "github"), ("mini mice", "minimize"), ("maxi mice", "maximize"), ("fullscream", "full screen"), ("time table", "timetable"),
    ("e mails", "emails"), ("e mail", "email"), ("in box", "inbox"), ("in books", "inbox"), ("re mind", "remind"), ("remind her me", "remind me"), ("four cast", "forecast"), ("for cast", "forecast"), ("count down", "countdown"), ("turn of", "turn off"), ("switch of", "switch off"), ("work flow", "workflow"), ("near by", "nearby"),
    ("full request", "pull request"), ("full requests", "pull requests"), ("poll request", "pull request"), ("pee ars", "prs"), ("pee are", "pr"), ("p r s", "prs"), ("mini mise", "minimize"), ("maxi mise", "maximize"), ("many mize", "minimize"), ("navi gate", "navigate"), ("the rections", "directions"), ("a prove", "approve"), ("a t m", "atm"),
    ("reminder too", "reminder to"), ("reminder two", "reminder to"), ("remind me too", "remind me to"), ("navigate two", "navigate to"), ("get two", "get to"), ("take me too", "take me to"), ("what eye", "what i"), ("out side", "outside"), ("sum music", "some music"), ("ghost more", "ghost mode"), ("per cent", "percent"), ("to morrow", "tomorrow"), ("weather reports", "weather report"), ("to day", "today"), ("what's at message", "whatsapp message"), ("whats at message", "whatsapp message"), ("wats at message", "whatsapp message"),
    ("whatsu message", "whatsapp message"), ("what's up message", "whatsapp message"), ("get up desktop", "github desktop"), ("tax manager", "task manager"), ("open sittings", "open settings"), ("open shittings", "open settings"), ("brite ness", "brightness"),

];
/// Command words a slip of one or two letters is put right to.
const LEXICON: &[&str] = &[
    "volume", "brightness", "timer", "countdown", "reminder", "reminders", "remind", "alarm", "calendar", "schedule", "appointment", "meeting", "window", "minimize", "maximize", "minimise", "maximise", "weather", "temperature", "forecast", "directions", "navigate", "message", "messages",
    "github", "merge", "approve", "request", "requests", "dictation", "whatsapp", "spotify", "chrome", "excel", "notepad", "powerpoint", "notifications", "screen", "song", "dictation", "restaurants", "calendar", "meetings", "directions", "branches", "releases", "nearest", "unmute", "analyse", "folder", "documents", "downloads", "pictures", "inbox", "emails", "review", "copilot", "gemini",
    "antigravity", "cursor", "restaurant", "hospital", "pharmacy", "previous", "increase", "decrease", "reduce", "explain", "summarize", "summarise", "youtube", "calculator", "telegram", "discord", "photoshop", "outlook", "firefox", "repository", "laptop",
];
/// Words one letter away from a command word that are words of their own.
const OWN_WORDS: &[&str] = &["times", "tiger", "merger", "folded", "folder", "preview", "reviews", "meetings", "greeting", "window", "windows", "winds", "remains", "messaged", "scheduled", "reminded", "requested", "increased", "decreased", "reduced", "explained", "volumes", "reminds", "timers", "alarms", "seeing", "meting"];

/// A word by how it sounds: "volumn" and "volum", "britness" and "brightness", "skreen" and "screen" come out alike.
fn folded(w: &str) -> String {
    let mut s = w.to_string();
    for (from, to) in [("ph", "f"), ("ght", "t"), ("wh", "w"), ("mn", "m"), ("tion", "shn"), ("sion", "shn"), ("shun", "shn"), ("sch", "sk"), ("ck", "k"), ("q", "k"), ("x", "ks"), ("ce", "se"), ("ci", "si"), ("cy", "si"), ("c", "k"), ("kh", "k"), ("w", "v"), ("z", "s"), ("ea", "e"), ("ee", "e"), ("ie", "i"), ("ai", "e"), ("ay", "e"), ("ou", "u"), ("oo", "u"), ("y", "i"), ("dg", "j")] {
        if s.contains(from) {
            s = s.replace(from, to);
        }
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    if out.len() > 3 && out.ends_with('e') {
        out.pop();
    }
    out
}

/// Is `a` one slip (two in a long word) away from `b`? A slip: a letter missing, added, changed or swapped.
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let most = if b.len() >= 8 { 2 } else { 1 };
    if a.first() != b.first() || a.len().abs_diff(b.len()) > most {
        return false;
    }
    let mut two: Vec<usize> = Vec::new();
    let mut one: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let same = usize::from(a[i - 1] != b[j - 1]);
            row[j] = (one[j] + 1).min(row[j - 1] + 1).min(one[j - 1] + same);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                row[j] = row[j].min(two[j - 2] + 1);
            }
        }
        two = one;
        one = row;
    }
    one[b.len()] <= most
}

/// Numbers the grammars do not read in words: "one hundred and seventeen" is 117, and "pull request one one seven" too.
fn big_numbers(t: &str) -> String {
    let w: Vec<&str> = t.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(w.len());
    let mut i = 0;
    while i < w.len() {
        let hundreds = if w[i] == "a" { Some((1, 1)) } else { super::when::number(&w[i..]).filter(|(n, _)| *n < 10 || *n == 100) };
        // `when::number` reads "one hundred" as one number of two words
        let hundreds = hundreds.and_then(|(n, used)| match (n, used, w.get(i + used)) {
            (100, 2, _) => Some((100, 2)),
            (1..=9, 1, Some(&"hundred")) => Some((n * 100, 2)),
            _ => None,
        });
        if let Some((n, used)) = hundreds {
            let and = usize::from(w.get(i + used) == Some(&"and"));
            let rest = w.get(i + used + and..).and_then(super::when::number).filter(|(r, _)| (1..100).contains(r));
            let (n, used) = rest.map_or((n, used), |(r, more)| (n + r, used + and + more));
            out.push(n.to_string());
            i += used;
            continue;
        }
        let digits: String = w[i..].iter().map_while(|x| super::when::number(&[*x, ""]).filter(|(n, _)| *n < 10).map(|(n, _)| n.to_string())).collect();
        if digits.len() > 1 && i > 0 && matches!(w[i - 1], "request" | "pr" | "number" | "pull") {
            i += digits.len();
            out.push(digits);
            continue;
        }
        out.push(w[i].to_string());
        i += 1;
    }
    out.join(" ")
}

/// What an engine writes twice or glues together: "remind remind me", "at elevenam". Only the first word and the little words:
/// "please please me" is a song.
pub(super) fn stutters(t: &str) -> String {
    // "turn of the music", "open file explore": before a song or a file of that name is looked for
    const OFF: &[&str] = &["music", "song", "sound", "screen", "wifi", "bluetooth", "volume", "lights"];
    let low = t.to_lowercase();
    let t = &match t.trim_end_matches(['.', '?', '!']) {
        x if low.split_once("turn of the ").or_else(|| low.split_once("turn of this ")).is_some_and(|(_, y)| OFF.contains(&y.split([' ', '.', '?', ',']).next().unwrap_or(""))) => {
            let at = low.find("turn of ").unwrap_or(0) + 7;
            if t.is_ascii() { format!("{}f{}", &x[..at], &x[at..]) } else { t.to_string() }
        }
        x if x.to_lowercase().ends_with(" file explore") => format!("{x}r"),
        _ => t.to_string(),
    };
    // "Stop. Stop."
    let bare: Vec<String> = t.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).collect();
    if (2..=4).contains(&bare.len()) && bare.iter().all(|w| *w == bare[0]) && matches!(bare[0].as_str(), "stop" | "pause" | "cancel" | "next" | "mute" | "play" | "unmute" | "resume" | "quiet") {
        return bare[0].clone();
    }
    let t = &clock(t);
    const FIRST: &[&str] = &["remind", "set", "open", "close", "play", "turn", "show", "start", "send", "tell", "take", "what", "what's", "volume", "switch"];
    const TWICE: &[&str] = &["the", "to", "a"];
    let words: Vec<&str> = t.split_whitespace().collect();
    let half = |w: &str| {
        let low = w.to_lowercase();
        let n = low.strip_suffix("am").or_else(|| low.strip_suffix("pm"))?;
        super::when::number(&[n, ""]).filter(|(h, _)| (1..=12).contains(h) && n.chars().all(|c| c.is_ascii_alphabetic())).map(|_| n.len())
    };
    let twice = |i: usize| i > 0 && words[i].eq_ignore_ascii_case(words[i - 1]) && (i == 1 && FIRST.contains(&words[1].to_lowercase().as_str()) || TWICE.contains(&words[i]));
    if !(0..words.len()).any(|i| twice(i) || half(words[i]).is_some()) {
        return t.to_string();
    }
    let mut out: Vec<String> = Vec::new();
    for (i, w) in words.iter().enumerate().filter(|(i, _)| !twice(*i)) {
        match half(words[i]) {
            Some(n) => out.extend([w[..n].to_string(), w[n..].to_string()]),
            None => out.push(w.to_string()),
        }
    }
    out.join(" ")
}

/// A time as some engines write it: "an alarm for 530" is 5:30, "8 a m" is 8 am. Only where a time is meant.
fn clock(t: &str) -> String {
    const ABOUT: &[&str] = &["alarm", "wake", "remind", "reminder", "meeting", "schedule", "lunch", "dinner", "appointment", "event"];
    let words: Vec<&str> = t.split_whitespace().collect();
    let plain = |i: usize| words.get(i).map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).unwrap_or_default();
    let up = (0..words.len()).any(|i| plain(i) == "get" && plain(i + 1) == "me" && plain(i + 2) == "up");
    if !up && !(0..words.len()).any(|i| ABOUT.contains(&plain(i).as_str())) {
        return t.to_string();
    }
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let (w, next) = (plain(i), plain(i + 1));
        let hour = |x: &str| super::when::number(&[x, ""]).is_some_and(|(h, _)| (1..=12).contains(&h));
        if i > 0 && matches!(w.as_str(), "a" | "p") && next == "m" && (hour(&plain(i - 1)) || out.last().is_some_and(|x| x.contains(':'))) {
            out.push(format!("{w}m"));
            i += 2;
            continue;
        }
        let (h, m) = if matches!(w.len(), 3 | 4) && w.bytes().all(|b| b.is_ascii_digit()) { w.split_at(w.len() - 2) } else { ("0", "0") };
        let ends = i + 1 == words.len() || matches!(next.as_str(), "am" | "pm" | "a" | "p" | "a.m" | "p.m" | "tomorrow" | "today" | "tonight" | "in" | "on");
        let (hh, mm) = (h.parse().unwrap_or(0), m.parse().unwrap_or(99));
        if i > 0 && matches!(plain(i - 1).as_str(), "at" | "for" | "by") && ends && (1..=23).contains(&hh) && mm < 60 {
            out.push(format!("{hh}:{m}"));
        } else {
            out.push(words[i].to_string());
        }
        i += 1;
    }
    out.join(" ")
}

/// The sentence with its command words in the usual spelling, or None when there is nothing to put right.
pub(super) fn usual(t: &str) -> Option<String> {
    let mut s = format!(" {} ", big_numbers(t));
    for (from, to) in PAIRS {
        if s.contains(from) {
            s = s.replace(&format!(" {from} "), &format!(" {to} "));
        }
    }
    let joined = crate::spoken_names::join_names(&s);
    let w: Vec<&str> = joined.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(w.len());
    let mut i = 0;
    while i < w.len() {
        // "bright ness", "note pad", "in box"
        if let Some(next) = w.get(i + 1).filter(|n| n.len() >= 2 && w[i].len() >= 2) {
            let both = format!("{}{next}", w[i]);
            if both.len() >= 5 && LEXICON.contains(&both.as_str()) {
                out.push(both);
                i += 2;
                continue;
            }
        }
        let x = w[i];
        // "check whether i have a meeting"
        let asks_if = x == "whether" && i > 0 && matches!(w[i - 1], "check" | "see" | "tell" | "me" | "know") && matches!(w.get(i + 1), Some(&("i" | "there" | "the" | "it" | "my" | "any" | "claude" | "codex" | "we")));
        let sound = SOUNDS.iter().filter(|_| !asks_if).find(|(from, _)| *from == x).map(|(_, to)| *to);
        let agent = || {
            // "tell cloud to ...", never "the cloud"
            let asked = i == 0 || matches!(w[i - 1], "tell" | "ask" | "get" | "have" | "let" | "use" | "watch" | "track" | "make" | "give" | "is" | "when" | "with" | "to" | "how");
            let word = matches!(x, "loud" | "low" | "is" | "it" | "called" | "close" | "closed");
            crate::spoken_names::heard_as_agent(x).filter(|(_, sure)| (*sure || asked) && !word).map(|(name, _)| name)
        };
        let alike = || {
            static FOLDED: once_cell::sync::Lazy<Vec<(String, &'static str)>> = once_cell::sync::Lazy::new(|| LEXICON.iter().map(|l| (folded(l), *l)).collect());
            (x.len() >= 4 && !LEXICON.contains(&x) && !OWN_WORDS.contains(&x)).then(|| folded(x)).and_then(|f| FOLDED.iter().find(|(l, _)| *l == f || f.len() >= 5 && near(&f, l)).map(|(_, l)| *l))
        };
        let slip = || {
            (x.len() >= 5 && !LEXICON.contains(&x) && !OWN_WORDS.contains(&x) && x.chars().all(|c| c.is_ascii_alphabetic())).then(|| LEXICON.iter().copied().find(|l| near(x, l))).flatten()
        };
        out.push(sound.or_else(agent).or_else(slip).or_else(alike).unwrap_or(x).to_string());
        i += 1;
    }
    let usual = out.join(" ").replace("minimise", "minimize").replace("maximise", "maximize").replace("summarise", "summarize");
    (usual != t).then_some(usual)
}

/// The commands this sentence sounds like, the surest first. `open_name`: a grammar took a part of it for the name of an app
/// that is not here; then only a whole command counts.
pub(super) fn by_sound(t: &str, open_name: bool) -> Vec<String> {
    let mut out: Vec<String> = sayings::small_words(t).into_iter().chain(sayings::percent(t)).chain(sayings::chat(t)).chain(sayings::frame(t)).chain(sayings::whole(t)).collect();
    if !open_name {
        out.extend(sayings::app(t));
        out.extend(sayings::opening(t));
    }
    out
}

/// A corrected sentence that no rule here had, but one of the grammars may: it has to begin like an order.
pub(super) fn whole_order(t: &str) -> bool {
    let first = t.split(' ').next().unwrap_or("");
    super::shape::is_verb(first) && !matches!(first, "open" | "close" | "go" | "have" | "let" | "search")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_written_twice_counts_once() {
        for (said, want) in [
            ("Remind remind me to take my medicine.", "Remind me to take my medicine."), ("schedule a meeting at elevenam on thursday", "schedule a meeting at eleven am on thursday"),
            ("i am very very tired", "i am very very tired"), ("Stop. Stop.", "stop"), ("no no", "no no"), ("get me up at eight a m.", "get me up at eight am"), ("Open File Explore.", "Open File Explorer"), ("Turn of the music", "Turn off the music"),
            ("at the turn of the century", "at the turn of the century"), ("play please please me", "play please please me"), ("the exam is at ten", "the exam is at ten"), ("wake me at 7am", "wake me at 7am"),
        ] {
            assert_eq!(stutters(said), want, "{said}");
        }
    }

    #[test]
    fn a_time_without_its_colon_is_a_time() {
        for (said, want) in [
            ("Set an alarm for 530.", "Set an alarm for 5:30"), ("wake me up at 615 am", "wake me up at 6:15 am"), ("lunch at 1230 tomorrow", "lunch at 12:30 tomorrow"),
            ("wake me up at 8 a m", "wake me up at 8 am"), ("set an alarm for eight p m tomorrow", "set an alarm for eight pm tomorrow"), ("tune in to 897 fm", "tune in to 897 fm"),
            ("remind me to pay for 530 bricks", "remind me to pay for 530 bricks"), ("remind me to buy it for 999", "remind me to buy it for 999"), ("he was born at 530", "he was born at 530"),
        ] {
            assert_eq!(stutters(said), want, "{said}");
        }
    }

    #[test]
    fn large_numbers_and_single_digits_become_one_number() {
        for (said, want) in [
            ("merge pull request one hundred and seventeen in nexus", "merge pull request 117 in nexus"), ("pull request two hundred thirty", "pull request 230"), ("review pr one one seven", "review pr 117"),
            ("volume a hundred", "volume 100"), ("one hundred", "100"), ("remind me at five", "remind me at five"), ("play one two three", "play one two three"), ("two minutes", "two minutes"), ("a cup", "a cup"),
        ] {
            assert_eq!(big_numbers(said), want, "{said}");
        }
    }

    #[test]
    fn command_words_are_put_right() {
        for (said, want) in [
            ("increase the volumn", "increase the volume"), ("make the bright ness 65 percent", "make the brightness 65 percent"), ("whether in pune", "weather in pune"), ("open crome", "open chrome"), ("set a remainder", "set a reminder"),
            ("tell cloud to fix it", "tell claude to fix it"), ("open note pad", "open notepad"), ("maxi mise the window", "maximize the window"),
        ] {
            assert_eq!(usual(said).as_deref(), Some(want), "{said}");
        }
        for same in ["increase the volume", "many times", "the merger is done"] {
            assert_eq!(usual(same), None, "{same}");
        }
    }
}
