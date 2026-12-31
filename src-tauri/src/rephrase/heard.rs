//! Command words as speech-to-text sometimes writes them: "volumn", "bright ness", "whether in pune", "remainder". The
//! word alone never does anything: only when the sentence matched nothing as it was written is it read again with the
//! usual word, and then the WHOLE sentence has to be a request. Pure.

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
    ("reminder too", "reminder to"), ("reminder two", "reminder to"), ("remind me too", "remind me to"), ("navigate two", "navigate to"), ("get two", "get to"), ("take me too", "take me to"), ("what eye", "what i"), ("out side", "outside"), ("sum music", "some music"), ("ghost more", "ghost mode"), ("brite ness", "brightness"),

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

/// The sentence with its command words in the usual spelling, or None when there is nothing to put right.
pub(super) fn usual(t: &str) -> Option<String> {
    let mut s = format!(" {t} ");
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

/// A corrected sentence that no rule here had, but one of the grammars may: it has to begin like an order.
pub(super) fn whole_order(t: &str) -> bool {
    let first = t.split(' ').next().unwrap_or("");
    super::shape::is_verb(first) && !matches!(first, "open" | "close" | "go" | "have" | "let" | "search")
}

#[cfg(test)]
mod tests {
    use super::*;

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
