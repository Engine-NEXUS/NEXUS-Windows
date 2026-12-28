//! The same order in another word order: "i want chrome closed", "chrome should be closed", "chrome band karo" and
//! "chrome, close it" all say "close chrome". Pure, and only ever a proposal: the rules decide whether it is a request.

/// Verbs a computer can be given as an order.
const VERBS: &[&str] = &[
    "open", "close", "shut", "launch", "start", "stop", "quit", "exit", "run", "play", "pause", "resume", "skip", "mute", "unmute", "increase", "decrease", "reduce",
    "raise", "lower", "turn", "switch", "put", "set", "keep", "make", "take", "bring", "give", "get", "show", "tell", "send", "message", "text", "write", "type",
    "dictate", "read", "check", "analyse", "explain", "summarize", "describe", "look", "see", "find", "search", "remind", "cancel", "delete", "remove", "move", "copy",
    "rename", "create", "add", "schedule", "book", "minimize", "maximize", "restore", "snap", "merge", "approve", "review", "list", "navigate", "go", "ask", "fix",
    "end", "kill", "activate", "enable", "disable", "mark", "ping", "drop", "shift", "dim", "brighten", "soften", "darken", "boost", "block", "note", "use", "let",
    "have", "track", "watch", "tile", "expand", "hide", "transcribe", "snooze", "leave", "finish", "arrange", "plan", "accept", "enter", "change", "suggest", "dismiss", "continue", "unpause", "lock", "restart", "scroll", "stick", "press", "turn", "display", "load", "call", "inform", "notify", "alert", "focus", "transfer", "locate", "describe",
];

pub(super) fn is_verb(w: &str) -> bool {
    VERBS.contains(&w)
}

fn stem(w: &str, ending: &str) -> Option<&'static str> {
    let s = w.strip_suffix(ending)?;
    let find = |x: &str| VERBS.iter().copied().find(|v| *v == x);
    let doubled = || {
        let mut c = s.chars().rev();
        (c.next()? == c.next()?).then(|| find(&s[..s.len() - 1])).flatten()
    };
    find(s).or_else(|| VERBS.iter().copied().find(|v| v.strip_suffix('e') == Some(s))).or_else(doubled)
}

/// "opening" -> "open", "muting" -> "mute", "shutting" -> "shut".
pub(super) fn from_ing(w: &str) -> Option<&'static str> {
    stem(w, "ing")
}

/// "opened" -> "open", "shut" -> "shut", "sent" -> "send".
pub(super) fn from_done(w: &str) -> Option<&'static str> {
    match w {
        "shut" => Some("shut"),
        "sent" => Some("send"),
        "put" => Some("put"),
        "set" => Some("set"),
        "open" => Some("open"),
        "off" => None,
        _ => stem(w, "ed"),
    }
}

/// A Hindi verb at the end of a sentence, as an English order. `w` ends with it; the words used.
fn hindi_end(w: &[&str]) -> Option<(&'static str, usize)> {
    Some(match w {
        [.., "band" | "bandh", "karo" | "kardo" | "kar"] => ("close", 2),
        [.., "band" | "bandh", "kar", "do" | "dena"] => ("close", 3),
        [.., "chalu" | "shuru" | "on", "karo" | "kardo"] => ("start", 2),
        [.., "chalu" | "shuru" | "on", "kar", "do" | "dena"] => ("start", 3),
        [.., v, "karo" | "kardo" | "karna" | "kijiye"] => (VERBS.iter().copied().find(|x| x == v)?, 2),
        [.., v, "kar", "do" | "dena"] => (VERBS.iter().copied().find(|x| x == v)?, 3),
        [.., "khol", "do" | "dena"] => ("open", 2),
        [.., "kholo" | "kholna" | "khol"] => ("open", 1),
        [.., "bajao" | "chalao" | "sunao"] => ("play", 1),
        [.., "dikhao"] => ("show", 1),
        [.., "banao"] => ("create", 1),
        [.., "dhundo" | "dhoondo"] => ("find", 1),
        [.., "lagao" | "laga"] => ("put", 1),
        [.., "padho" | "padhna"] => ("read", 1),
        _ => return None,
    })
}

const PARTICLES: &[&str] = &["on", "off", "up", "down", "back"];

/// Other orders of the words of `t` that say the same. The sentence itself is not in the list.
pub(super) fn turned(t: &str) -> Vec<String> {
    let mut w: Vec<&str> = t.split(' ').collect();
    let mut out: Vec<String> = Vec::new();
    if w.len() < 2 || w.len() > 24 {
        return out;
    }
    if let Some((verb, k)) = hindi_end(&w) {
        let mut thing = &w[..w.len() - k];
        while let [rest @ .., "ko" | "ka" | "ki" | "ke" | "pe" | "par" | "mein" | "wala" | "zara" | "please"] = thing {
            thing = rest;
        }
        if !thing.is_empty() {
            out.push(format!("{verb} {}", thing.join(" ")));
        }
    }
    while matches!(w.last(), Some(&("now" | "please" | "only" | "then" | "fast"))) && w.len() > 2 {
        w.pop();
    }
    // "chrome should be closed", "i want chrome (to be) closed", "get the pr merged", "keep chrome open"
    let particle = w.last().copied().filter(|p| PARTICLES.contains(p) && w.len() > 3);
    let at = w.len() - 1 - usize::from(particle.is_some());
    if let Some(verb) = from_done(w[at]) {
        let mut thing = &w[..at];
        let mut asked = false;
        if let [rest @ .., "should" | "must" | "to", "be"] = thing {
            thing = rest;
            asked = true;
            if let [rest @ .., "needs" | "need" | "has" | "have" | "want" | "is" | "ought"] = thing {
                thing = rest;
            }
        }
        for lead in [&["i", "want"][..], &["i", "need"], &["i", "would", "like"], &["we", "need"], &["get"], &["have"], &["let", "me", "have"], &["may", "i", "have"], &["can", "i", "have"], &["can", "i", "get"]] {
            if let Some(rest) = thing.strip_prefix(lead) {
                thing = rest;
                asked = true;
                break;
            }
        }
        if let [rest @ .., "to", "have"] = thing {
            thing = rest;
        }
        if asked && !thing.is_empty() {
            let p = particle.map(|p| format!(" {p}")).unwrap_or_default();
            out.push(format!("{verb}{p} {}", thing.join(" ")));
        }
    }
    // "chrome, close it", "chrome you open", "chrome only open", "chrome i want to open", "chrome open"
    let it = usize::from(matches!(w.last(), Some(&("it" | "that" | "this")))) + 2 * usize::from(w.ends_with(&["that", "one"]) || w.ends_with(&["this", "one"]));
    let end = w.len() - it;
    if let Some(at) = end.checked_sub(1).filter(|i| *i > 0) {
        let verb = w[at];
        if matches!(verb, "open" | "close" | "minimize" | "play" | "delete" | "start" | "launch" | "shut" | "quit" | "merge" | "summarize") {
            let mut thing = &w[..at];
            while let [rest @ .., "you" | "only" | "just" | "so" | "to" | "need" | "want" | "i" | "please" | "itself"] = thing {
                thing = rest;
            }
            if !thing.is_empty() && !matches!(thing[0], "do" | "i" | "never") {
                out.push(format!("{verb} {}", thing.join(" ")));
            }
        }
    }
    if let [thing @ .., "i", "want" | "need"] = w.as_slice() {
        if !thing.is_empty() {
            out.push(format!("open {}", thing.join(" ")));
        }
    }
    out
}

/// "open steam it is urgent", "close this window i am done": the order without the reason behind it. A reason that
/// quotes someone may be the real sentence, so it is not cut off.
pub(super) fn without_reason(t: &str) -> Option<&str> {
    const REASONS: &[&str] = &[
        " i am ", " i have to ", " i need to ", " i want to ", " i will ", " i cannot ", " i can not ", " it is ", " because ", " as i ", " since ", " so that ", " someone ", " somebody ", " my ",
        " for me to ", " for some ", " before ", " there is ", " we are ", " we have ", " the baby ", " people ",
    ];
    let at = REASONS.iter().filter_map(|r| t.find(r)).filter(|i| t[..*i].contains(' ')).min()?;
    let quoted = t[at..].split(' ').any(|w| QUOTING.contains(&w));
    (!quoted).then(|| &t[..at])
}

/// "my ears are paining, lower the volume": the order behind the reason. `text` is the sentence as it was said.
pub(super) fn after_reason(text: &str) -> Option<&str> {
    let (reason, order) = text.rsplit_once([',', ';']).or_else(|| text.rsplit_once(" - "))?;
    let quoted = reason.to_lowercase().split(' ').any(|w| QUOTING.contains(&w) || matches!(w, "if" | "when" | "whenever"));
    (!quoted && reason.split_whitespace().count() >= 2 && order.split_whitespace().count() >= 2).then(|| order.trim())
}

/// "I have some work in excel, please open it": "open excel".
pub(super) fn work_in(text: &str) -> Option<String> {
    use once_cell::sync::Lazy;
    use regex::Regex;
    static WORK_IN: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:i|we) (?:have|need|want|am going|are going|will)(?: to)?(?: (?:do |get )?(?:some |a little |a bit of )?work)?(?: to)?(?: (?:do|use|be using|work))?(?: (?:in|on|with))? (.+?) (?:so |please |can you |kindly |just )*(open|start|launch) (?:it|that)(?: please| for me| now)*$").expect("work in"));
    let t = text.to_lowercase().replace([',', '.'], "");
    WORK_IN.captures(t.trim()).map(|c| format!("open {}", &c[1]))
}

const QUOTING: &[&str] = &["said", "says", "told", "tells", "asked", "asks", "saying", "wrote", "heard", "called", "always", "never", "yesterday"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_order_in_another_word_order() {
        for (said, want) in [
            ("i want chrome closed", "close chrome"),
            ("chrome should be closed", "close chrome"),
            ("steam needs to be opened", "open steam"),
            ("chrome ko band karo", "close chrome"),
            ("chrome kholo", "open chrome"),
            ("chrome close it", "close chrome"),
            ("chrome you open", "open chrome"),
            ("get pr 12 merged", "merge pr 12"),
            ("the sound should be turned down", "turn down the sound"),
        ] {
            assert!(turned(said).iter().any(|t| t == want), "{said}: {:?}", turned(said));
        }
        for none in ["i closed chrome", "chrome was closed yesterday by mistake", "the shop has closed"] {
            assert!(turned(none).is_empty(), "{none}: {:?}", turned(none));
        }
    }

    #[test]
    fn a_reason_is_cut_off_but_not_a_quote() {
        assert_eq!(without_reason("open steam it is urgent"), Some("open steam"));
        assert_eq!(without_reason("open the door my mother said"), None);
        assert_eq!(after_reason("My ears are paining, lower the volume"), Some("lower the volume"));
        assert_eq!(after_reason("she said it is loud, lower the volume"), None);
    }
}
