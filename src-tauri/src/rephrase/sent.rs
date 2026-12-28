//! Requests that carry a sentence of the user's own: a WhatsApp message, a reminder, an entry for the calendar. Pure.

use super::{shape, when, Only};

/// Words that are never somebody's name.
const NO_PERSON: &[&str] = &[
    "me", "us", "them", "him", "her", "it", "you", "i", "we", "he", "she", "they", "the", "a", "an", "this", "that", "these", "those", "everyone", "everybody", "someone", "somebody", "anyone", "nobody", "nexus", "chat", "message",
    "messages", "msg", "text", "texts", "whatsapp", "on", "in", "to", "for", "from", "of", "about", "saying", "say", "is", "are", "was", "has", "have", "had", "will", "would", "can", "could", "should", "and", "or", "but", "if", "when", "what", "where",
    "how", "why", "who", "which", "my", "your", "his", "their", "our", "please", "not", "no", "yes", "all", "any", "some", "one", "new", "group", "groups", "email", "mail", "status", "photo", "back", "again", "now", "know", "regarding", "with", "as",
    "up", "down", "out", "over", "here", "there", "then", "than", "story", "lies", "truth", "time", "today", "tomorrow", "book", "by", "at", "so", "open", "send", "sent", "ko", "ka", "ki", "last", "next", "web", "app", "call", "calls", "video",
];
const RELATIVES: &[&str] = &[
    "brother", "sister", "mother", "father", "mom", "mum", "mummy", "dad", "papa", "daddy", "uncle", "aunt", "aunty", "friend", "cousin", "wife", "husband", "boss", "neighbour", "neighbor", "grandfather", "grandmother", "son", "daughter", "manager",
    "teacher", "roommate", "colleague", "nephew", "niece", "girlfriend", "boyfriend", "partner", "landlord", "driver", "maid", "doctor", "bhai", "didi", "nani", "dadi", "team",
];
/// A message said without "that" or "saying" in front of it begins with one of these.
const STARTERS: &[&str] = &[
    "i", "i'm", "i'll", "i've", "i'd", "we", "we're", "we'll", "he", "she", "the", "my", "please", "can", "could", "are", "is", "what", "where", "when", "how", "happy", "good", "call", "come", "thanks", "thank", "bring", "dinner", "lunch", "congratulations",
    "sorry", "wait", "do", "don't", "let's", "it", "it's", "hi", "hello", "hey", "pick", "send", "your", "our", "there", "leave", "meet", "see", "ok", "okay", "yes", "no", "all", "reached", "reaching", "running", "stuck", "coming", "on", "will", "get", "merry", "best",
];

/// The person at the start of `w`: every way to read it, the longest first ("neha gupta", "neha"), with the words used.
fn people(w: &[&str]) -> Vec<(String, usize)> {
    let plain = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '-') && !NO_PERSON.contains(&x);
    if let ["my", rel, ..] = w {
        return if RELATIVES.contains(rel) { vec![(format!("my {rel}"), 2)] } else { Vec::new() };
    }
    let mut out = Vec::new();
    // "claude code" is no contact, and neither is "dinner is ready"
    if w.first().is_some_and(|a| !Only::Person.holds(a) || matches!(*a, "copilot" | "kiro") || STARTERS.contains(a) && *a != "will") {
        return out;
    }
    if let [a, b, ..] = w {
        if plain(a) && plain(b) && !BETWEEN.contains(b) && !LATER.contains(b) && !STARTERS.contains(b) {
            out.push((format!("{a} {b}"), 2));
        }
    }
    if let [a, ..] = w {
        if plain(a) && Only::Person.holds(a) {
            out.push((a.to_string(), 1));
        }
    }
    out
}

/// Words behind a request that are no message: "message farhan right now".
const LATER: &[&str] = &["now", "right", "please", "once", "sir", "fast", "quickly", "quick", "yaar", "na", "for", "me", "bro", "bhai", "ji", "immediately", "nexus", "itself", "only", "man", "mate", "da", "first", "boss", "no", "okay", "ok"];
/// What may stand between a person and the message, longest first.
const SAYING: &[&[&str]] = &[
    &["and", "tell", "him", "that"], &["and", "tell", "her", "that"], &["and", "tell", "him"], &["and", "tell", "her"], &["and", "say", "that"], &["and", "say"], &["and", "tell", "them", "that"], &["telling", "him", "that"], &["telling", "her", "that"],
    &["telling", "him"], &["telling", "her"], &["telling", "that"], &["saying", "that"], &["to", "say", "that"], &["to", "say"], &["and", "tell", "that"], &["and", "tell"], &["and", "let", "him", "know", "that"], &["and", "let", "her", "know", "that"], &["and", "let", "them", "know", "that"], &["saying"], &["telling"], &["that"], &["ki"], &["as"],
];
/// Words between a name and a message that are no second name: "to dev telling i am late".
const BETWEEN: &[&str] = &["telling", "know", "and", "saying"];
const ON_WHATSAPP: &[&[&str]] = &[&["on", "whatsapp"], &["in", "whatsapp"], &["over", "whatsapp"], &["through", "whatsapp"], &["via", "whatsapp"], &["by", "whatsapp"]];

fn past<'a, 'b>(w: &'b [&'a str], options: &[&[&'a str]]) -> Option<&'b [&'a str]> {
    options.iter().find_map(|o| w.strip_prefix(*o))
}

/// `known` for "PERSON (on whatsapp) saying MESSAGE", or for a person alone when `alone` is allowed.
fn to_person(w: &[&str], alone: bool, needs_that: bool) -> Option<String> {
    for (name, k) in people(w) {
        let mut rest = &w[k..];
        for skip in [&[&["a", "message"][..], &["a", "text"], &["one", "message"], &["a", "whatsapp", "message"], &["a", "whatsapp"], &["a", "quick", "message"], &["the", "message"], &["message"], &["on", "chat"]][..], ON_WHATSAPP] {
            rest = past(rest, skip).unwrap_or(rest);
        }
        if rest.iter().all(|x| LATER.contains(x)) {
            if alone {
                return Some(format!("send {name} a whatsapp message"));
            }
            continue;
        }
        let said = past(rest, SAYING);
        let mut message = said.unwrap_or(rest);
        if said.is_none() && (needs_that || !STARTERS.contains(&message[0]) || message.len() < 2) {
            continue;
        }
        for tail in ON_WHATSAPP {
            message = message.strip_suffix(*tail).unwrap_or(message);
        }
        if message.is_empty() || message == ["it"] || message == ["this"] {
            continue;
        }
        return Some(format!("send {name} a whatsapp message saying {}", message.join(" ")));
    }
    None
}

/// "i will be late", "we are coming": what is said of someone, not a thing ("the notes").
fn is_clause(w: &[&str]) -> bool {
    // "the meeting is cancelled", "dinner is ready", "happy birthday": a sentence of its own, or a wish
    let states = w.len() >= 3 && w[1..w.len() - 1].iter().any(|x| matches!(*x, "is" | "are" | "was" | "will" | "has")) && !matches!(w[0], "who" | "which" | "why" | "how" | "if" | "whether" | "about" | "to");
    let wish = matches!(w, ["happy", "birthday" | "anniversary" | "diwali" | "holi", ..] | ["good", "morning" | "night", ..] | ["call", "me", ..] | ["congratulations", ..] | ["thank", "you", ..] | ["send", "me", _, ..]);
    states || wish || w.len() >= 3 && matches!(w[0], "i" | "i'm" | "i'll" | "i've" | "i'd" | "we" | "we're" | "we'll" | "we've" | "he" | "she" | "it's" | "can" | "could" | "please" | "what" | "where" | "when" | "are" | "sorry" | "do" | "don't")
}

/// "send i will be late to rahul", "message karo rahul ko i will be late".
fn message_first(w: &[&str]) -> Option<String> {
    let last = w.iter().rposition(|x| *x == "to");
    let start = past(w, &[&["send", "the", "message"], &["send", "message"], &["send", "a", "message"], &["send"], &["message"], &["text"], &["whatsapp"], &["say"], &["tell"]]);
    if let (Some(rest), Some(at)) = (start, last) {
        let gone = w.len() - rest.len();
        let to = &w[at + 1..];
        let to = ON_WHATSAPP.iter().find_map(|o| to.strip_suffix(*o)).unwrap_or(to);
        // "send an email to harpreet saying the meeting is moved to four" names someone else in front
        let other = w[gone..at].iter().any(|x| matches!(*x, "to" | "saying" | "that" | "a" | "an" | "email" | "mail" | "message" | "reminder" | "remind"));
        // "tell me if it is going to rain"
        let other = other || matches!(w[gone], "me" | "us" | "him" | "her" | "them" | "if" | "whether" | "how") || w[0] == "tell" && matches!(w[gone], "when" | "what" | "where" | "who") || matches!(w[at - 1], "going" | "have" | "has" | "need" | "needs" | "want" | "used" | "able" | "about" | "supposed" | "ready");
        if at > gone && !other && is_clause(&w[gone..at]) {
            let (name, _) = people(to).into_iter().find(|(_, k)| *k == to.len())?;
            return Some(format!("send {name} a whatsapp message saying {}", w[gone..at].join(" ")));
        }
    }
    let rest = past(w, &[&["message", "karo"], &["message", "bhejo"], &["message", "kar", "do"], &["message", "bhej", "do"], &["whatsapp", "karo"], &["text", "karo"], &["bolo"], &["batao"]])?;
    let (name, k) = people(rest).into_iter().find(|(_, k)| rest.get(*k) == Some(&"ko"))?;
    let m = past(&rest[k + 1..], SAYING).unwrap_or(&rest[k + 1..]);
    Some(if m.is_empty() { format!("send {name} a whatsapp message") } else { format!("send {name} a whatsapp message saying {}", m.join(" ")) })
}

/// "ko message bhej do ki ...", "ko bolo ...": what stands behind it, and whether it named a message.
fn hindi_message<'a, 'b>(w: &'b [&'a str]) -> Option<(&'b [&'a str], bool)> {
    let mut rest = w.strip_prefix(&["ko"])?;
    let before = rest.len();
    while let Some((_, r)) = rest.split_first().filter(|(x, _)| matches!(**x, "ek" | "message" | "msg" | "whatsapp" | "text" | "pe" | "par")) {
        rest = r;
    }
    let noted = rest.len() < before;
    let verbs: &[&[&str]] = &[&["kar", "do"], &["bhej", "do"], &["karna", "hai"], &["bhejna", "hai"], &["karo"], &["kardo"], &["bhejo"], &["bhej"], &["karna"]];
    let says: &[&[&str]] = &[&["bol", "do"], &["bata", "do"], &["bolo"], &["batao"], &["bolna"], &["bata"], &["keh", "do"], &["kaho"], &["bhejo"], &["likho"], &["likh", "do"], &["bol"]];
    let r = if noted { past(rest, verbs).or_else(|| past(rest, says)) } else { past(rest, says) }?;
    Some((r, noted))
}

/// `t` keeps the spelling of the message ("i'll"): only what stands in front of the request was taken off.
pub(super) fn message(t: &str) -> Option<String> {
    let all: Vec<&str> = t.split(' ').collect();
    let mut w = past(&all, &[&["can", "we"], &["could", "we"], &["shall", "we"], &["i", "want", "to"], &["i", "need", "to"], &["i", "would", "like", "to"], &["i'd", "like", "to"], &["can", "i"], &["let's"], &["let", "us"], &["i", "have", "to"], &["we", "should"], &["i", "wanna"]]).unwrap_or(&all);
    let on_whatsapp = past(w, &[&["on", "whatsapp"], &["in", "whatsapp"], &["use", "whatsapp", "to"], &["use", "whatsapp", "and"], &["through", "whatsapp"], &["via", "whatsapp"], &["using", "whatsapp"], &["open", "whatsapp", "to"], &["open", "whatsapp", "and"], &["go", "to", "whatsapp", "and"], &["from", "whatsapp"]]);
    if let Some(rest) = on_whatsapp {
        w = rest;
    }
    let first = *w.first()?;
    const NOTE: &[&str] = &["message", "msg", "text", "whatsapp", "messages"];
    let small = |x: &&str| matches!(*x, "a" | "an" | "one" | "the" | "quick" | "short" | "small" | "new" | "some");
    if let Some(m) = message_first(w) {
        return Some(m);
    }
    // "fire off a message to ...", "send across a message to ..."
    let lean: Vec<&str>;
    if matches!(first, "fire" | "send" | "shoot") && matches!(w.get(1), Some(&("off" | "across" | "out" | "over"))) {
        lean = [&w[..1], &w[2..]].concat();
        w = &lean;
    }
    // "send this to dev, happy birthday"
    if let Some(rest) = past(w, &[&["send", "this", "message", "to"], &["send", "the", "message", "to"], &["send", "this", "text", "to"], &["send", "this", "to"], &["message", "this", "to"], &["whatsapp", "this", "to"]]) {
        for (name, k) in people(rest) {
            let after = past(&rest[k..], ON_WHATSAPP).unwrap_or(&rest[k..]);
            if is_clause(after) {
                return Some(format!("send {name} a whatsapp message saying {}", after.join(" ")));
            }
        }
    }
    // "reply to amma's message saying ..."
    if let Some(rest) = past(w, &[&["reply", "to"], &["respond", "to"], &["answer"]]) {
        if let Some(at) = rest.iter().take(3).position(|x| x.ends_with("'s")).filter(|at| matches!(rest.get(at + 1), Some(&("message" | "text" | "whatsapp" | "msg")))) {
            let mut joined: Vec<&str> = rest[..=at].iter().map(|x| x.trim_end_matches("'s")).collect();
            joined.extend(&rest[at + 2..]);
            return to_person(&joined, false, true);
        }
    }
    match first {
        "send" | "drop" | "shoot" | "put" | "give" | "flick" | "write" | "fire" | "pass" | "leave" | "forward" | "do" | "compose" | "type" | "make" => {
            // "send (a whatsapp) message to PERSON ..."
            let mut i = 1;
            while w.get(i).is_some_and(small) {
                i += 1;
            }
            let words = i;
            while w.get(i).is_some_and(|x| NOTE.contains(x)) {
                i += 1;
            }
            let mut noted = i > words;
            if let Some(rest) = past(&w[i..], ON_WHATSAPP) {
                i = w.len() - rest.len();
                noted = true;
            }
            if noted || on_whatsapp.is_some() || w[i..].iter().any(|x| *x == "whatsapp") {
                if let Some(rest) = w[i..].strip_prefix(&["to"]).or_else(|| w[i..].strip_prefix(&["for"])).or(noted.then_some(&w[i..])) {
                    return to_person(rest, true, false);
                }
                if on_whatsapp.is_some() {
                    return to_person(&w[1..], true, false);
                }
            }
            if words == 1 {
                // "send PERSON a message ..."
                for (name, k) in people(&w[1..]) {
                    let mut j = 1 + k;
                    let start = j;
                    while w.get(j).is_some_and(small) {
                        j += 1;
                    }
                    let noted = w.get(j).is_some_and(|x| NOTE.contains(x));
                    while w.get(j).is_some_and(|x| NOTE.contains(x)) {
                        j += 1;
                    }
                    if noted && j > start {
                        let joined: Vec<&str> = name.split(' ').chain(w[j..].iter().copied()).collect();
                        return to_person(&joined, true, false);
                    }
                }
                // "send rahul i will be late", "write rahul that i will be late", "send to rahul that ..."
                let rest = past(&w[1..], &[&["this", "to"], &["it", "to"], &["to"]]).unwrap_or(&w[1..]);
                for (name, k) in people(rest) {
                    let after = &rest[k..];
                    let that = matches!(first, "send" | "write" | "pass" | "leave" | "give") && matches!(after.first(), Some(&("that" | "saying"))) && after.len() >= 3;
                    if that || first == "send" && is_clause(after) {
                        let joined: Vec<&str> = name.split(' ').chain(after.iter().copied()).collect();
                        return to_person(&joined, false, false);
                    }
                }
            }
            None
        }
        "message" | "msg" | "text" | "whatsapp" | "ping" | "dm" => {
            let rest = past(&w[1..], &[&["message", "to"], &["message"]]).filter(|_| first == "whatsapp").unwrap_or(&w[1..]);
            let rest = rest.strip_prefix(&["to"]).unwrap_or(rest);
            let whatsapps = w[1..].contains(&"whatsapp") || on_whatsapp.is_some();
            // "whatsapp mom", "message mom"
            if first != "ping" {
                let chat = |after: &[&str]| after.iter().all(|x| LATER.contains(x)) || after == ["chat"] || ON_WHATSAPP.contains(&after);
                if let Some((name, _)) = people(rest).into_iter().find(|(_, k)| chat(&rest[*k..])) {
                    return Some(format!("open chat with {name}"));
                }
            }
            to_person(rest, true, first == "ping" && !whatsapps)
        }
        "reply" | "respond" | "convey" | "answer" | "say" => {
            let rest = w[1..].strip_prefix(&["back"]).unwrap_or(&w[1..]);
            let rest = past(rest, &[&["a", "message"], &["the", "message"], &["message"], &["this", "message"]]).unwrap_or(rest);
            let to = rest.strip_prefix(&["to"]);
            // "reply rahul i am coming", but not "answer rahul"
            to_person(to.unwrap_or(rest), false, to.is_none() && !matches!(first, "reply" | "respond"))
        }
        "tell" | "inform" | "let" | "notify" | "intimate" | "update" | "make" => {
            let rest = w[1..].strip_prefix(&["to"]).unwrap_or(&w[1..]);
            for (name, k) in people(rest) {
                let mut after = &rest[k..];
                if first == "let" || first == "make" {
                    after = after.strip_prefix(&["know"])?;
                }
                let on = past(after, ON_WHATSAPP);
                after = on.unwrap_or(after);
                let named = on.is_some() || on_whatsapp.is_some() || t.ends_with("on whatsapp");
                let joined: Vec<&str> = name.split(' ').chain(after.iter().copied()).collect();
                // "tell priya that ...": the words that follow are for her; "tell ravi a story" is not a message
                let that = past(after, SAYING).is_some_and(|m| m.len() >= 2);
                if after.is_empty() || !(named || that || matches!(first, "let" | "make") || is_clause(after)) {
                    continue;
                }
                return to_person(&joined, false, false);
            }
            None
        }
        _ => {
            for (name, k) in people(w) {
                let rest = &w[k..];
                if let Some((m, noted)) = hindi_message(rest) {
                    let m = past(m, SAYING).unwrap_or(m);
                    if m.is_empty() && noted {
                        return Some(format!("send {name} a whatsapp message"));
                    }
                    return (!m.is_empty()).then(|| format!("send {name} a whatsapp message saying {}", m.join(" ")));
                }
                // "vikram should know that the class is cancelled, message him"
                if let Some(m) = past(rest, &[&["should", "know", "that"], &["needs", "to", "know", "that"], &["must", "know", "that"], &["should", "be", "told", "that"], &["must", "be", "told", "that"], &["has", "to", "be", "told", "that"], &["has", "to", "know", "that"]]) {
                    for end in [&["message", "him"][..], &["message", "her"], &["message", "them"], &["text", "him"], &["text", "her"], &["tell", "him"], &["tell", "her"], &["tell", "them"], &["let", "him", "know"], &["let", "her", "know"], &["let", "them", "know"], &["whatsapp", "him"], &["whatsapp", "her"]] {
                        if let Some(m) = m.strip_suffix(end).filter(|m| !m.is_empty()) {
                            return Some(format!("send {name} a whatsapp message saying {}", m.join(" ")));
                        }
                    }
                    if rest.get(1) == Some(&"be") || rest.get(2) == Some(&"be") {
                        return Some(format!("send {name} a whatsapp message saying {}", m.join(" ")));
                    }
                }
            }
            None
        }
    }
}

/// "Open the chat with mom", "what did rohan send me": `t` is bare.
pub(super) fn chat(t: &str) -> Option<String> {
    let t = t.replace("whatsapp's", "whatsapp");
    let w: Vec<&str> = t.split(' ').collect();
    let whole = |rest: &[&str]| people(rest).into_iter().find(|(_, k)| *k == rest.len()).map(|(n, _)| n);
    if let Some(k) = theirs(&w) {
        return Some(k);
    }
    // the person's own name: "ravi's chat", "ravi chat", "chat with ravi", "ravi ka chat"
    let of_chat = |rest: &[&str]| -> Option<String> {
        let rest = rest.strip_prefix(&["the"]).or_else(|| rest.strip_prefix(&["my"]).filter(|r| !r.first().is_some_and(|x| RELATIVES.contains(&x.trim_end_matches("'s"))))).unwrap_or(rest);
        let rest = rest.strip_prefix(&["whatsapp"]).unwrap_or(rest);
        const CHAT: &[&str] = &["chat", "chats", "conversation", "dm", "dms", "thread", "inbox"];
        if let Some((_, after)) = rest.split_first().filter(|(c, _)| CHAT.contains(c)) {
            let after = after.strip_prefix(&["window"]).unwrap_or(after);
            let after = after.strip_prefix(&["with"]).or_else(|| after.strip_prefix(&["of"])).or_else(|| after.strip_prefix(&["for"])).or_else(|| after.strip_prefix(&["from"]))?;
            let after = ON_WHATSAPP.iter().find_map(|o| after.strip_suffix(*o)).unwrap_or(after);
            return whole(after);
        }
        let rest = ON_WHATSAPP.iter().find_map(|o| rest.strip_suffix(*o)).unwrap_or(rest);
        let (last, name) = rest.split_last()?;
        if !CHAT.contains(last) || name.is_empty() {
            return None;
        }
        let name = name.strip_suffix(&["whatsapp"]).or_else(|| name.strip_suffix(&["ka"])).unwrap_or(name);
        let owned: Vec<String> = name.iter().enumerate().map(|(i, x)| if i + 1 == name.len() { x.trim_end_matches("'s").trim_end_matches('\'').to_string() } else { x.to_string() }).collect();
        let name = whole(&owned.iter().map(String::as_str).collect::<Vec<_>>())?;
        // "the google chat", "the team chat" are no person's unless it says so: "the team's chat"
        let general = super::is_app(&name) || super::SITES.contains(&name.as_str()) || matches!(name.as_str(), "team" | "family" | "live" | "voice" | "work" | "office" | "school" | "class" | "support" | "ai" | "secret" | "private" | "side");
        (!general || rest.iter().any(|x| x.ends_with("'s"))).then_some(name)
    };
    if let Some(rest) = past(&w, &[&["read", "my", "chat", "with"], &["read", "the", "chat", "with"], &["read", "the", "chat", "of"], &["read", "chat", "with"], &["read", "out", "the", "chat", "with"], &["read", "out", "my", "chat", "with"]]) {
        return whole(rest).map(|n| format!("what did {n} say on whatsapp"));
    }
    let opens: &[&[&str]] = &[
        &["open", "up"], &["open"], &["show", "me"], &["show"], &["let", "me", "see"], &["see"], &["go", "to"], &["take", "me", "to"], &["bring", "up"], &["pull", "up"], &["i", "want", "to", "see"], &["i", "want", "to", "open"], &["i", "want"],
        &["launch"], &["start"], &["get", "me"], &["get"], &["check"], &["view"], &["read"], &["switch", "to"], &["jump", "to"],
    ];
    if let Some(name) = past(&w, opens).and_then(of_chat) {
        return Some(format!("open chat with {name}"));
    }
    // "open ayesha in whatsapp"
    if let Some(rest) = past(&w, opens).and_then(|r| ON_WHATSAPP.iter().find_map(|o| r.strip_suffix(*o))) {
        if let Some(name) = whole(rest) {
            return Some(format!("open chat with {name}"));
        }
    }
    // "i want to chat with my brother", "on whatsapp open ayesha", "open whatsapp and go to farhan"
    let whatsapp = super::has_word(&t, "whatsapp");
    if let Some(rest) = past(&w, &[&["i", "want", "to", "chat", "with"], &["chat", "with"], &["i", "want", "to", "talk", "to"], &["talk", "to"]]) {
        let on = ON_WHATSAPP.iter().find_map(|o| rest.strip_suffix(*o));
        if t.contains("chat") || on.is_some() {
            return whole(on.unwrap_or(rest)).map(|n| format!("open chat with {n}"));
        }
        return None;
    }
    if let Some(rest) = past(&w, &[&["on", "whatsapp", "open"], &["in", "whatsapp", "open"], &["open", "whatsapp", "and", "go", "to"], &["open", "whatsapp", "and", "open"], &["on", "whatsapp", "show", "me"], &["on", "whatsapp", "go", "to"], &["open", "whatsapp", "for"], &["open", "whatsapp", "and", "show", "me"], &["open", "whatsapp", "with"]]) {
        return whole(rest).or_else(|| of_chat(rest)).map(|n| format!("open chat with {n}"));
    }
    // what somebody wrote
    const READING: &[&[&str]] = &[&["tell", "me"], &["show", "me"], &["read", "out"], &["read", "me"], &["read"], &["check"], &["show"], &["see"], &["let", "me", "see"], &["let", "me", "know"], &["i", "want", "to", "know"], &["i", "want", "to", "see"], &["get", "me"], &["open"], &["any"], &["check", "if"], &["see", "if"], &["let", "me", "hear"], &["i", "want", "to", "hear"], &["check", "if", "there", "is", "any"], &["see", "if", "there", "is", "any"], &["see", "if", "there", "is", "a"], &["was"], &["what", "was"], &["what", "does"], &["go", "through"], &["summarize"], &["is", "there", "any"], &["is", "there", "a"], &["did", "i", "get", "a"], &["did", "i", "get", "any"], &["do", "i", "have", "a"], &["do", "i", "have", "any"], &["are", "there", "any"], &["have", "i", "got", "any"], &["what", "is"]];
    // "anything from deepika", "did i get a message from amma", "what is the latest from tanvi"
    if let Some(at) = w.iter().position(|x| *x == "from").filter(|at| *at > 0) {
        const ANY: &[&str] = &["did", "i", "get", "a", "any", "anything", "message", "messages", "msg", "text", "texts", "come", "came", "have", "got", "received", "receive", "do", "is", "there", "are", "word", "words", "update", "updates", "response", "reply", "new", "what", "the", "latest", "give", "me", "whatsapp", "whatsapps", "check", "see", "if", "tell", "read", "out", "show", "aaya", "kya", "last", "on", "unread", "recent", "yet", "something"];
        const NEWS: &[&str] = &["anything", "message", "messages", "word", "response", "reply", "latest", "whatsapp", "text", "texts", "msg", "something", "updates", "update"];
        let front = &w[..at];
        let tail = ON_WHATSAPP.iter().find_map(|o| w[at + 1..].strip_suffix(*o)).unwrap_or(&w[at + 1..]);
        // an update or something from a company is news, not a chat, unless it says so
        let vague = !front.iter().any(|x| matches!(*x, "message" | "messages" | "reply" | "response" | "whatsapp" | "text" | "texts" | "msg")) && !whatsapp;
        let asks = front.iter().any(|x| matches!(*x, "any" | "anything" | "what" | "did" | "do" | "have" | "is" | "are" | "if" | "read" | "give" | "check" | "show" | "tell" | "see"));
        if asks && front.iter().all(|x| ANY.contains(x)) && front.iter().any(|x| NEWS.contains(x)) && !(vague && front.iter().any(|x| matches!(*x, "update" | "updates"))) {
            if let Some(n) = whole(tail) {
                return Some(format!("what did {n} say on whatsapp"));
            }
        }
    }
    if let Some(r) = past(&w, &[&["did"], &["has"], &["check", "if"], &["see", "if"], &["tell", "me", "if"]]) {
        if let Some((n, k)) = people(r).into_iter().find(|(_, k)| matches!(r[*k..], ["get" | "got" | "gotten", "back", "to", "me"] | ["get" | "got", "back"])) {
            let _ = k;
            return Some(format!("what did {n} say on whatsapp"));
        }
    }
    // "look at what harini sent", "read my chat with amma"
    let w: Vec<&str> = past(&w, &[&["look", "at"], &["look", "through"], &["go", "over"]]).map_or_else(|| w.clone(), |r| [&["read"], r].concat());
    if let Some(name) = w.strip_prefix(&["read"]).and_then(|r| r.strip_suffix(&["messages"]).or_else(|| r.strip_suffix(&["message"]))).and_then(whole) {
        return Some(format!("what did {name} say on whatsapp"));
    }
    let mut rest = &w[..];
    while let Some(r) = past(rest, READING) {
        rest = r;
    }
    let reads = rest.len() < w.len() && !w.starts_with(&["what", "is"]);
    // "what is asha saying": the name is behind it
    let w: Vec<&str> = if rest.len() == 2 && rest[1] == "saying" { [&["is"], rest].concat() } else { rest.to_vec() };
    const WROTE: &[&str] = &["send", "sent", "message", "messaged", "text", "texted", "whatsapp", "whatsapped", "write", "wrote", "written", "ping", "pinged", "sending", "reply", "replied", "respond", "responded", "say", "said", "saying"];
    const AFTER: &[&str] = &["me", "to", "on", "whatsapp", "in", "yet", "today", "just", "now", "back", "a", "message", "text", "any", "something", "anything", "last", "my", "messages"];
    let wrote = |rest: &[&str]| -> Option<String> {
        for (name, k) in people(rest) {
            let mut r = &rest[k..];
            r = past(r, &[&["has"], &["have"], &["is"], &["just"]]).unwrap_or(r);
            if let Some((v, tail)) = r.split_first() {
                // "what did einstein say" is about the world, "read what ravi said" about a chat
                let sure = !matches!(*v, "say" | "said" | "saying") || w.first() == Some(&"did") && tail == ["anything"] || whatsapp || reads || name.starts_with("my ") || tail.contains(&"me");
                if WROTE.contains(v) && sure && tail.iter().all(|x| AFTER.contains(x)) {
                    return Some(format!("what did {name} say on whatsapp"));
                }
            }
        }
        None
    };
    if let Some(rest) = past(&w, &[&["what", "all", "did"], &["what", "all", "has"], &["what", "messages", "did"], &["what", "messages", "has"], &["what", "message", "did"], &["whatever"], &["what", "did"], &["what", "has"], &["what", "is"], &["did"], &["has"], &["if"], &["whether"], &["what"], &["is"]]) {
        return wrote(rest);
    }
    if let Some(n) = wrote(&w).filter(|_| reads) {
        return Some(n);
    }
    // "the whatsapp from meera", "messages from meera", "meera's messages"
    let mut i = 0;
    while w.get(i).is_some_and(|x| matches!(*x, "the" | "my" | "new" | "unread" | "latest" | "last" | "whatsapp" | "all" | "recent" | "any" | "a")) && !(w[i] == "my" && w.get(i + 1).is_some_and(|x| RELATIVES.contains(&x.trim_end_matches("'s")))) {
        i += 1;
    }
    let noted = w.get(i).is_some_and(|x| matches!(*x, "message" | "messages" | "msgs" | "msg" | "text" | "texts" | "chat" | "whatsapps" | "reply"));
    let from = if noted { i + 1 } else { i };
    // "what does the message from rahul say"
    let w = if w.last() == Some(&"say") { &w[..w.len() - 1] } else { &w[..] };
    if noted || i > 0 && w[..i].contains(&"whatsapp") {
        let rest = w.get(from..)?.strip_prefix(&["from"]).or_else(|| w[from..].strip_prefix(&["of"])).or_else(|| w[from..].strip_prefix(&["by"]))?;
        let rest = ON_WHATSAPP.iter().find_map(|o| rest.strip_suffix(*o)).unwrap_or(rest);
        return whole(rest).map(|n| format!("what did {n} say on whatsapp"));
    }
    let rest = ON_WHATSAPP.iter().find_map(|o| w[i..].strip_suffix(*o)).unwrap_or(&w[i..]);
    if let Some((_, name)) = rest.split_last().filter(|(l, n)| matches!(**l, "message" | "messages" | "msgs" | "text" | "texts" | "whatsapps") && n.last().is_some_and(|x| x.ends_with("'s"))) {
        let owned: Vec<&str> = name.iter().map(|x| x.trim_end_matches("'s")).collect();
        return whole(&owned).map(|n| format!("what did {n} say on whatsapp"));
    }
    None
}

/// "Go through rahul's messages", "rahul ka message padho", "i need rahul's chat": the one whose message or chat it is,
/// and nothing but words about reading or opening around it.
fn theirs(w: &[&str]) -> Option<String> {
    const READ: &[&str] = &[
        "read", "out", "check", "show", "me", "tell", "let", "hear", "see", "play", "open", "and", "go", "through", "summarize", "summary", "of", "catch", "up", "on", "get", "give", "i", "want", "to", "what", "does", "do", "did", "is", "was", "are", "say", "says", "in", "the", "any", "there", "new", "please", "whatsapp", "look", "at",
        "padho", "sunao", "batao", "dikhao", "aaya", "kya", "koi", "hai", "hain", "aloud", "now", "just", "can", "you", "have", "from", "if", "my", "know", "view", "pull", "bring", "dekho", "padh", "do", "ka", "ke", "bata", "suna",
    ];
    const OPEN: &[&str] = &["open", "show", "me", "see", "want", "need", "i", "to", "go", "take", "get", "load", "display", "view", "launch", "bring", "pull", "up", "start", "please", "find", "switch", "jump", "should", "be", "opened", "kholo", "khol", "karo", "dikhao", "do", "kar", "now", "the", "my", "let", "in", "on", "whatsapp", "pe", "par", "mein", "at", "look", "over", "bring", "put", "have", "search", "into", "dekhna"];
    let says_whose = |i: usize| -> Option<(String, usize)> {
        // the name begins at i: "rahul's", "neha gupta's", "rahul ka"
        for k in [2, 1] {
            let Some(name) = w.get(i..i + k).filter(|n| k == 1 || !READ.contains(&n[0]) && !OPEN.contains(&n[0])) else { continue };
            let end = name[k - 1];
            let (last, used) = match end.strip_suffix("'s").or_else(|| end.strip_suffix("s'").filter(|n| n.len() > 2)) {
                Some(n) => (n, k),
                None if matches!(w.get(i + k), Some(&("ka" | "ki" | "ke"))) => (end, k + 1),
                None => continue,
            };
            let mut owned: Vec<&str> = name.to_vec();
            owned[k - 1] = last;
            if let Some((n, _)) = people(&owned).into_iter().find(|(_, used)| *used == k) {
                return Some((n, used));
            }
        }
        None
    };
    for i in 0..w.len().min(9) {
        let Some((name, k)) = says_whose(i) else { continue };
        let mut j = i + k;
        while w.get(j).is_some_and(|x| matches!(*x, "last" | "latest" | "new" | "unread" | "recent" | "whatsapp" | "koi" | "naya" | "previous" | "newest")) {
            j += 1;
        }
        let kind = *w.get(j).or_else(|| w.get(j - 1).filter(|x| **x == "whatsapp"))?;
        let rest: Vec<&str> = w[..i].iter().chain(w.get(j + 1..).unwrap_or(&[])).copied().collect();
        // "i read rahul's message", "what is wrong with rahul's message" say something else
        if rest.first() == Some(&"i") && !rest.iter().any(|x| matches!(*x, "want" | "need")) {
            return None;
        }
        let of = |list: &[&str]| rest.iter().all(|x| list.contains(x));
        return match kind {
            "whatsapp" if rest.first() == Some(&"read") && of(READ) => Some(format!("what did {name} say on whatsapp")),
            "message" | "messages" | "msg" | "msgs" | "text" | "texts" | "reply" | "jawab" if of(READ) => Some(format!("what did {name} say on whatsapp")),
            "chat" | "chats" | "conversation" | "dm" | "whatsapp" if of(OPEN) && !(rest.is_empty() && kind == "whatsapp") => Some(format!("open chat with {name}")),
            _ => None,
        };
    }
    // "rahul ne kya bheja", "rahul ne message kiya kya"
    let (name, k) = people(w).into_iter().find(|(_, k)| w.get(*k) == Some(&"ne"))?;
    let rest = &w[k + 1..];
    let sent = rest.iter().any(|x| matches!(*x, "bheja" | "likha" | "message" | "msg" | "text" | "whatsapp"));
    let replied = matches!(rest, ["reply", "kiya", "kya"] | ["kya", "reply", "kiya"] | ["reply", "kiya"] | ["reply", "diya", "kya"]);
    (replied || sent && rest.contains(&"kya") && rest.iter().all(|x| matches!(*x, "kya" | "bheja" | "likha" | "message" | "msg" | "text" | "whatsapp" | "kiya" | "hai" | "pe" | "par" | "koi" | "mujhe" | "batao" | "bola"))).then(|| format!("what did {name} say on whatsapp"))
}

// ── reminders ──

/// "Set a reminder for 5 pm to call mom", "after two hours remind me to call mom", "i have to call mom at 5, remind me":
/// "remind me to call mom at 5 pm". `t` is bare.
pub(super) fn reminder(t: &str) -> Option<String> {
    let all: Vec<&str> = t.split(' ').collect();
    if !["remind", "reminder", "reminded", "tell", "ping", "alert", "notify", "nudge", "know", "shout", "forget", "sure", "yaad", "buzz", "inform", "reminding", "remember", "poke", "prompt", "ask", "get", "see", "ensure", "warn", "heads", "call", "alert"].iter().any(|k| all.contains(k)) {
        return None;
    }
    let time = when::split(&all)?;
    let w: &[&str] = &time.rest;
    // a request for a reminder in so many words, whatever the time
    let plain: &[&[&str]] = &[
        &["remember", "to", "remind", "me"], &["do", "remind", "me"], &["be", "reminding", "me"], &["remind", "me"], &["remind"], &["i", "want", "to", "be", "reminded"], &["i", "need", "to", "be", "reminded"], &["reminder"],
        &["do", "not", "let", "me", "forget"], &["make", "sure", "i", "do", "not", "forget"], &["make", "sure", "i", "remember"], &["do", "not", "forget", "to", "remind", "me"], &["yaad", "dilana"], &["yaad", "dilao"], &["mujhe", "yaad", "dilana"], &["mujhe", "yaad", "dilao"], &["you", "remind", "me"], &["help", "me", "remember"], &["help", "me", "to", "remember"],
        &["mujhe", "remind", "karo"], &["mujhe", "remind", "karna"], &["remind", "karo"], &["remind", "karna"], &["remind", "kar", "do"], &["mujhe", "remind", "kar", "do"], &["yaad", "dila", "do"], &["yaad", "dila", "dena"], &["yaad", "karwana"], &["mujhe", "yaad", "dila", "dena"],
        &["make", "sure", "you", "remind", "me"], &["make", "sure", "to", "remind", "me"], &["i", "need", "reminding"], &["i", "want", "reminding"], &["i", "would", "like", "to", "be", "reminded"], &["do", "not", "allow", "me", "to", "forget"], &["make", "a", "note", "to", "remind", "me"],
        &["send", "me", "an", "alert"], &["send", "me", "a", "notification"], &["send", "me", "an", "notification"], &["give", "me", "an", "alert"], &["give", "me", "a", "notification"], &["you", "must", "remind", "me"], &["you", "have", "to", "remind", "me"], &["you", "should", "remind", "me"],
    ];
    // "mujhe 5 baje call mom remind karo"
    let turned: Vec<&str>;
    let mut w = w;
    for end in [&["remind", "karo"][..], &["remind", "karna"], &["remind", "kar", "do"], &["yaad", "dilana"], &["yaad", "dilao"], &["yaad", "dila", "do"]] {
        if let Some(task) = w.strip_suffix(end) {
            let task = task.strip_prefix(&["mujhe"]).unwrap_or(task);
            let task = task.strip_suffix(&["ka"]).or_else(|| task.strip_suffix(&["ke", "liye"])).or_else(|| task.strip_suffix(&["ko"])).unwrap_or(task);
            if !task.is_empty() {
                turned = ["remind", "me", "to"].iter().chain(task).copied().collect();
                w = &turned;
                break;
            }
        }
    }
    // these ask for one only together with a time: "tell me to stop" does not
    let timed: &[&[&str]] = &[
        &["tell", "me"], &["ping", "me"], &["alert", "me"], &["notify", "me"], &["nudge", "me"], &["let", "me", "know"], &["give", "me", "a", "shout"], &["give", "me", "a", "nudge"], &["give", "me", "a", "ping"], &["give", "me", "a", "buzz"], &["shout"], &["shout", "at", "me"], &["buzz", "me"],
        &["inform", "me"], &["make", "sure", "i"], &["make", "sure", "that", "i"], &["give", "me", "a", "heads", "up"], &["poke", "me"], &["warn", "me"], &["prompt", "me"], &["ask", "me"], &["get", "me"], &["see", "that", "i"], &["see", "to", "it", "that", "i"], &["ensure", "i"], &["ensure", "that", "i"], &["give", "me", "a", "call"], &["call", "me"],
    ];
    let exact = time.wait.is_some() || time.clock.is_some();
    let mut task: Option<&[&str]> = past(w, plain).or_else(|| (time.any()).then(|| past(w, timed)).flatten().filter(|r| w.starts_with(&["make", "sure"]) || w.starts_with(&["see"]) || w.starts_with(&["ensure"]) || r.first().is_some_and(|x| matches!(*x, "to" | "about" | "that") || matches!(*x, "for") && !w.starts_with(&["tell"]) || *x == "i" && matches!(r.get(1), Some(&("have" | "need" | "must" | "should")))) && (exact || !matches!(w[0], "tell" | "ask" | "get"))));
    if task.is_none() {
        // "(set|put|keep|give me ...) (a|one) reminder ..."
        let at = w.iter().position(|x| *x == "reminder")?;
        let before: &[&str] = &["set", "put", "keep", "add", "give", "create", "make", "schedule", "note", "down", "need", "want", "get", "have", "a", "an", "one", "the", "me", "i", "can", "we", "new", "quick", "up", "my", "us", "for", "on", "start", "let", "place", "leave", "drop", "fix", "gimme", "write", "would", "like", "save", "turn", "wake", "with", "book", "send", "pop", "stick", "chuck", "throw", "in", "slap", "bung", "fix", "arrange", "record", "register"];
        if at == 0 || !w[..at].iter().all(|x| before.contains(x)) || w[..at].contains(&"have") && w[0] == "i" {
            return None;
        }
        task = Some(&w[at + 1..]);
    }
    let mut task = task?;
    let mut about = false;
    loop {
        let before = task.len();
        if let Some(r) = past(task, &[
            &["to", "remember"], &["that", "i", "have", "to"], &["that", "i", "need", "to"], &["that", "i", "must"], &["that", "i", "should"], &["that", "i", "am", "supposed", "to"], &["i", "have", "to"], &["i", "need", "to"], &["i", "must"], &["i", "should"], &["once"], &["only"], &["itself"], &["on"], &["back"],
            &["please"], &["saying", "to"], &["saying"], &["that", "says"], &["called"], &["to"], &["now"], &["also"], &["again"], &["just"], &["exactly"], &["sharp"], &["and", "say"], &["that"], &["then"], &["and"], &["so", "that", "i"], &["so", "i"],
        ]).filter(|r| !r.is_empty()) {
            task = r;
        } else if let Some(r) = past(task, &[&["about"], &["for"], &["of"], &["regarding"]]).filter(|r| !r.is_empty()) {
            task = r;
            about = true;
        }
        if task.len() == before {
            break;
        }
    }
    while let [rest @ .., "please" | "once" | "only" | "itself" | "sharp" | "on" | "at" | "in" | "for" | "exactly" | "now" | "ok"] = task {
        task = rest;
    }
    // what is asked about, or somebody else's reminder, is no task
    if task.is_empty() || matches!(task[0], "me" | "you" | "him" | "her" | "them" | "us" | "how" | "what" | "why" | "who" | "where" | "if" | "when" | "whether" | "i" | "is" | "was" | "are" | "my" | "again") && !(about && task[0] == "my") {
        return None;
    }
    if w.starts_with(&["reminder"]) && !(time.any()) && !(t.starts_with("reminder to ") || t.starts_with("reminder for ")) {
        return None;
    }
    let said = time.said();
    if !exact && task.iter().any(|x| *x == "every" || *x == "daily" || x.ends_with("days")) {
        return None; // repeating ones are not known here
    }
    Some(format!("remind me to {}{} {said}", if about { "remember " } else { "" }, task.join(" ")).trim().to_string())
}

/// "Stop reminding me about the meeting", "remove the reminder for the gas booking": "cancel the reminder about the meeting".
pub(super) fn no_reminder(t: &str) -> Option<String> {
    let w: Vec<&str> = t.split(' ').collect();
    let w = past(&w, &[&["you", "can"], &["i", "want", "you", "to"], &["please"]]).unwrap_or(&w);
    let ends: &[&[&str]] = &[&["cancel"], &["delete"], &["remove"], &["drop"], &["scrap"], &["clear"], &["turn", "off"], &["switch", "off"], &["kill"], &["stop"], &["forget"], &["get", "rid", "of"], &["i", "do", "not", "need"], &["i", "do", "not", "want"], &["i", "no", "longer", "need"], &["take", "off"], &["call", "off"], &["undo"], &["bin"]];
    let about: &[&[&str]] = &[&["about"], &["of"], &["to"], &["for"], &["regarding"]];
    let mut what = if let Some(rest) = past(w, &[&["stop", "reminding", "me"], &["do", "not", "remind", "me"], &["no", "need", "to", "remind", "me"], &["you", "need", "not", "remind", "me"], &["quit", "reminding", "me"]]) {
        past(rest, about)?
    } else {
        let rest = past(w, ends)?;
        let rest = past(rest, &[&["the"], &["my"], &["that"]]).unwrap_or(rest);
        match (past(rest, &[&["reminder"], &["reminders"]]), rest.split_last()) {
            (Some(after), _) => past(after, about)?,
            (None, Some((last, name))) if *last == "reminder" => name,
            _ => return None,
        }
    };
    while let [rest @ .., "anymore" | "again" | "now" | "today" | "tomorrow" | "please"] = what {
        what = rest;
    }
    let what = past(what, &[&["the"], &["my"], &["a"]]).unwrap_or(what);
    (!what.is_empty() && what.len() <= 7 && !matches!(what[0], "all" | "it" | "that" | "this" | "every" | "last" | "next")).then(|| format!("cancel the reminder about {}", what.join(" ")))
}

/// "I have to take the medicine after 15 minutes, remind me", "i have the interview at 5 pm, remind me".
pub(super) fn reminder_after(t: &str) -> Option<String> {
    let w: Vec<&str> = t.split(' ').collect();
    let mut w = w.as_slice();
    for tail in [&["about", "it"][..], &["of", "it"], &["about", "that"], &["for", "that"], &["so"]] {
        w = w.strip_suffix(tail).unwrap_or(w);
    }
    // "i keep forgetting to call mom, remind me at 6 pm": the time may stand behind the order as well
    let timed = when::split(w).filter(when::When::any)?;
    let w = timed.rest.as_slice();
    let w = w.strip_suffix(&["do", "not", "let", "me", "forget"]).or_else(|| w.strip_suffix(&["reminder"]).filter(|w| w.len() >= 2 && shape::is_verb(w[0]))).or_else(|| w.strip_suffix(&["remind", "me"])).or_else(|| w.strip_suffix(&["please", "remind", "me"])).or_else(|| w.strip_suffix(&["set", "a", "reminder"])).or_else(|| w.strip_suffix(&["put", "a", "reminder"])).or_else(|| w.strip_suffix(&["give", "me", "a", "reminder"])).or_else(|| w.strip_suffix(&["set", "reminder"]))?;
    let w = w.strip_suffix(&["so"]).or_else(|| w.strip_suffix(&["please"])).unwrap_or(w);
    let (time, rest) = (&timed, w);
    // "call mom at 6 pm, remind me"
    if shape::is_verb(rest.first()?) && !matches!(rest[0], "remind" | "set" | "put" | "keep" | "tell" | "let" | "give" | "show") && rest.len() <= 7 && (time.clock.is_some() || time.wait.is_some()) {
        return Some(format!("remind me to {} {}", rest.join(" "), time.said()));
    }
    if let Some(task) = past(rest, &[&["i", "keep", "forgetting", "to"], &["i", "always", "forget", "to"], &["i", "might", "forget", "to"], &["i", "may", "forget", "to"], &["i", "will", "forget", "to"], &["i", "would", "forget", "to"]]).filter(|r| !r.is_empty()) {
        return Some(format!("remind me to {} {}", task.join(" "), time.said()));
    }
    if let Some(task) = past(rest, &[&["i", "have", "to"], &["i", "need", "to"], &["i", "must"], &["i", "should"], &["i", "am", "supposed", "to"], &["i", "want", "to"]]).filter(|r| !r.is_empty()) {
        return Some(format!("remind me to {} {}", task.join(" "), time.said()));
    }
    // "the interview tomorrow at noon, set a reminder"
    if matches!(rest.first(), Some(&("the" | "my"))) && (2..=5).contains(&rest.len()) && (time.clock.is_some() || time.wait.is_some()) && !rest.iter().any(|x| matches!(*x, "is" | "was" | "will" | "are" | "has" | "to")) {
        return Some(format!("remind me to remember {} {}", rest.join(" "), time.said()));
    }
    let what = past(rest, &[&["i", "have", "got"], &["i", "have"], &["there", "is"], &["i", "got"]]).filter(|r| !r.is_empty())?;
    Some(format!("remind me to remember {} {}", what.join(" "), time.said()))
}

/// "Set an alarm for half past six", "wake me up at seven am", "9 am alarm": with the time in digits.
pub(super) fn alarm(t: &str) -> Option<String> {
    let all: Vec<&str> = t.split(' ').collect();
    let alarm = all.contains(&"alarm") || all.contains(&"alarms");
    let wakes = all.contains(&"wake") || all.contains(&"up") && all.contains(&"get") || t.contains("sleep past") || t.contains("sleep beyond") || t.starts_with("ring me") || ["woken", "uthana", "uthao", "jagana", "jagao", "utha", "jaga", "awake"].iter().any(|x| all.contains(x)) || t.contains("need to be up") || t.contains("want to be up");
    if !(alarm || wakes) {
        return None;
    }
    // here "for half past six" and "alarm six thirty" are times too
    let mut w: Vec<&str> = Vec::with_capacity(all.len());
    for (i, x) in all.iter().enumerate() {
        let next_is_time = when::clock(&all[i + 1..], true).is_some();
        let of_the_time = i > 0 && matches!(all[i - 1], "half" | "quarter"); // "half past six"
        w.push(if next_is_time && !of_the_time && matches!(*x, "for" | "to" | "of" | "past" | "beyond" | "till") { "at" } else { x });
    }
    let time = when::split(&w)?;
    const SMALL: &[&str] = &[
        "set", "put", "keep", "make", "create", "add", "give", "need", "want", "ring", "start", "an", "a", "the", "one", "my", "alarm", "alarms", "wake", "me", "up", "get", "out", "of", "bed", "i", "can", "have", "to", "for", "please", "call", "ka", "lagao", "laga", "do", "not", "let",
        "sleep", "on", "at", "us", "fix", "schedule", "karo", "wakeup", "daily", "new", "in", "sure", "am", "be", "should", "you", "must", "ko", "utha", "uthao", "uthana", "jaga", "jagana", "jagao", "dena", "do", "kar", "mujhe", "woken", "turn", "go", "off", "ek", "tomorrow's", "by", "with", "going", "pe", "par", "so", "gimme", "oversleep", "after", "beyond", "sleep", "sound", "stick", "chuck", "pop", "morning", "awake", "past", "exactly", "sharp", "waking", "mind", "would", "like", "must", "will", "is", "ring", "early", "set", "has", "making",
    ];
    if !time.rest.iter().all(|x| SMALL.contains(x)) || t.starts_with("i ") && !time.rest.iter().any(|x| matches!(*x, "want" | "need" | "have" | "must" | "like")) || t.starts_with("i have") && !alarm && !t.starts_with("i have to ") {
        return None;
    }
    if t.contains("do not") && !t.contains("sleep") || all.contains(&"off") && !t.contains("go off") && !t.contains("going off") {
        return None;
    }
    if let Some(secs) = time.wait {
        return Some(format!("set an alarm in {}", when::spoken_length(secs)));
    }
    let clock = time.clock.as_ref()?;
    Some(match time.day {
        Some(d) if when::WEEKDAYS.contains(&d) => return None, // an alarm for a weekday is not known
        Some("tomorrow") => format!("set an alarm for tomorrow at {clock}"),
        _ => format!("set an alarm for {clock}"),
    })
}

// ── the calendar ──

const EVENTS: &[&str] = &[
    "meeting", "appointment", "call", "event", "review", "session", "interview", "lunch", "dinner", "breakfast", "party", "match", "class", "visit", "standup", "sync", "conference", "webinar", "lecture", "exam", "demo", "presentation", "discussion", "checkup", "game", "trip", "wedding", "birthday", "anniversary", "practice", "workshop", "catchup",
    "training", "function", "ceremony", "flight", "test", "consultation", "coffee", "hangout", "rehearsal",
];

/// "Put a yoga class on friday at 7 pm in the calendar", "fix one meeting with suresh at 5 pm":
/// "add yoga class friday at 7 pm to my calendar".
pub(super) fn event(t: &str) -> Option<String> {
    let all: Vec<&str> = t.split(' ').collect();
    let calendar = all.contains(&"calendar") || all.contains(&"diary") || all.contains(&"schedule") && all[0] != "schedule" && super::has_word(t, "my");
    let verbs: &[&[&str]] = &[
        &["set", "up"], &["note", "down"], &["write", "down"], &["pencil", "in"], &["add"], &["put"], &["note"], &["mark"], &["keep"], &["pop"], &["enter"], &["block"], &["schedule"], &["save"], &["make"], &["create"], &["book"], &["fix"], &["arrange"], &["set"], &["place"], &["organise"], &["organize"], &["plan"], &["reserve"], &["insert"], &["include"], &["slot"], &["chuck"], &["save", "the", "date"],
    ];
    let time = when::split(past(&all, &[&["can", "we"], &["could", "we"], &["shall", "we"], &["let", "us"], &["i", "want", "to"], &["i", "need", "to"], &["i", "would", "like", "to"], &["i", "have", "to"]]).unwrap_or(&all))?;
    // "rahul ke saath meeting add karo", "meeting with rahul put it in my calendar"
    let mut w = time.rest.clone();
    let ends: &[&[&str]] = &[&["add", "karo"], &["add", "kar", "do"], &["rakho"], &["rakh", "do"], &["schedule", "karo"], &["schedule", "kar", "do"], &["fix", "karo"], &["set", "karo"], &["add", "it"], &["book", "karo"]];
    let mut hindi = false;
    if let Some(e) = ends.iter().find(|e| w.ends_with(e)) {
        w.truncate(w.len() - e.len());
        hindi = !w.is_empty();
    }
    if let Some(i) = w.windows(2).position(|x| x == ["ke", "saath"]).filter(|i| *i > 0) {
        // the event may stand on either side of the person
        let (who, what) = (w[..i].to_vec(), w[i + 2..].to_vec());
        let at = who.iter().position(|x| !EVENTS.contains(x)).unwrap_or(0);
        let event = if what.is_empty() { who[..at].to_vec() } else { what };
        w = [event, vec!["with"], who[at..].to_vec()].concat();
    }
    while hindi && matches!(w.last(), Some(&("ki" | "ka" | "ke" | "ko"))) {
        w.pop();
    }
    let w = &w;
    let (verb, rest): (&str, &[&str]) = match past(w, verbs) {
        Some(rest) => (w[0], rest),
        // "i have a client call at 11 am, put it in the calendar"
        None if hindi && w.iter().any(|x| EVENTS.contains(x)) => ("schedule", &w[..]),
        None if past(w, &[&["new"], &["save", "the", "date"], &["get"], &["i", "need", "a"], &["have", "a"], &["have", "one"]]).is_some_and(|r| r.iter().any(|x| EVENTS.contains(x))) && (w[0] != "have" || all.starts_with(&["let", "us"]) || all.starts_with(&["can", "we"]) || all.starts_with(&["shall", "we"])) => ("schedule", past(w, &[&["new"], &["get"], &["i", "need"], &["have"]]).expect("just seen")),
        None => {
            let own = past(w, &[&["i", "have", "a"], &["i", "have", "an"], &["i", "have", "got", "a"], &["i", "have"], &["there", "is", "a"], &["we", "have", "a"], &["we", "have"], &["calendar", "mein"], &["my", "calendar", "mein"]])?;
            ("add", own)
        }
    };
    let books = matches!(verb, "schedule" | "book" | "fix" | "arrange" | "set" | "organise" | "organize" | "plan" | "block" | "reserve")
        // "keep a meeting", "put one appointment": a thing that is only ever put in a calendar
        || matches!(verb, "add" | "put" | "keep" | "make" | "create" | "insert" | "save" | "place" | "note" | "mark" | "enter" | "slot" | "pop" | "pencil") && !w.iter().any(|x| matches!(*x, "reminder" | "note" | "notes" | "list" | "alarm" | "file" | "folder" | "document")) && (rest.iter().take(4).any(|x| matches!(*x, "meeting" | "appointment" | "event")) || verb == "put" && time.clock.is_some() && time.day.is_some() && rest.iter().any(|x| EVENTS.contains(x)) || w.starts_with(&["save", "the", "date"]));
    let mut title: Vec<&str> = Vec::new();
    let mut i = 0;
    let marker: &[&[&str]] = &[
        &["put", "it", "in", "the", "calendar"], &["put", "it", "in", "my", "calendar"], &["put", "it", "on", "my", "calendar"], &["put", "it", "on", "the", "calendar"], &["add", "it", "to", "the", "calendar"], &["add", "it", "to", "my", "calendar"], &["add", "it", "to", "calendar"], &["put", "it", "in", "calendar"], &["add", "it", "in", "my", "calendar"], &["add", "it", "in", "the", "calendar"], &["add", "it", "in", "calendar"],
        &["to", "my", "calendar"], &["on", "my", "calendar"], &["in", "my", "calendar"], &["into", "my", "calendar"], &["to", "the", "calendar"], &["on", "the", "calendar"], &["in", "the", "calendar"], &["into", "the", "calendar"], &["in", "calendar"], &["to", "calendar"], &["on", "calendar"], &["my", "calendar"], &["the", "calendar"], &["calendar"],
        &["to", "my", "schedule"], &["in", "my", "schedule"], &["on", "my", "schedule"], &["in", "my", "diary"], &["in", "the", "diary"], &["to", "my", "diary"], &["daal", "do"], &["add", "karo"], &["dalo"], &["add", "kar", "do"],
    ];
    while i < rest.len() {
        if let Some(after) = past(&rest[i..], marker) {
            i = rest.len() - after.len();
        } else {
            title.push(rest[i]);
            i += 1;
        }
    }
    let mut title = title.as_slice();
    loop {
        let before = title.len();
        title = past(title, &[
            &["a"], &["an"], &["the"], &["one"], &["me"], &["new"], &["entry", "for"], &["event", "for"], &["event", "called"], &["event", "named"], &["event"], &["entry"], &["for"], &["my"], &["called"], &["named"], &["about"], &["that", "i", "have"], &["slot", "for"], &["time", "for"], &["down"], &["on"], &["in"], &["at"], &["some", "time", "for"], &["to"],
        ]).filter(|r| !r.is_empty()).unwrap_or(title);
        while let [rest @ .., "for" | "on" | "at" | "in" | "to" | "please" | "the" | "this" | "and"] = title {
            title = rest;
        }
        if title.len() == before {
            break;
        }
    }
    let has_event = title.iter().any(|x| EVENTS.contains(x) || EVENTS.contains(&x.trim_end_matches('s')));
    if title.is_empty() || title.len() > 10 || title.iter().any(|x| matches!(*x, "remind" | "reminder" | "alarm" | "timer" | "not" | "i" | "you" | "calendar" | "if" | "what" | "who" | "nothing" | "anything" | "it" | "app" | "integration")) {
        return None;
    }
    if !(calendar || books && has_event && (time.clock.is_some() || time.day.is_some())) {
        return None;
    }
    Some(format!("add {} {}", title.join(" "), time.said()).trim().to_string() + " to my calendar")
}

/// No order at all: "don't open chrome", "never send it". A few orders are said with "don't".
pub(super) fn refused(t: &str) -> bool {
    let Some(rest) = t.strip_prefix("do not ").or_else(|| t.strip_prefix("never ")).or_else(|| t.strip_prefix("no do not ")) else {
        return false;
    };
    let first = rest.split(' ').next().unwrap_or("");
    let order = shape::is_verb(first) && !matches!(first, "let" | "remind" | "mind" | "go" | "have" | "get" | "make" | "tell" | "keep");
    // "don't type anymore" ends the typing
    let ends = matches!(first, "type" | "write") && matches!(rest.rsplit(' ').next(), Some("anymore" | "more" | "now" | "longer"));
    order && !ends || rest.starts_with("tell me about this")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_and_the_one_it_is_for() {
        for (said, want) in [
            ("send this to dev, happy birthday".replace(',', ""), "send dev a whatsapp message saying happy birthday"),
            ("reply to amma's message saying the train is delayed".into(), "send amma a whatsapp message saying the train is delayed"),
            ("tell the meeting is cancelled to vikram".into(), "send vikram a whatsapp message saying the meeting is cancelled"),
        ] {
            assert_eq!(message(&said).as_deref(), Some(want), "{said}");
        }
        // a mail, a question to NEXUS, a story
        for said in ["send an email to harpreet saying the meeting is moved to four", "tell me if it is going to rain", "tell ravi a story", "send flowers to my mother"] {
            assert_eq!(message(said), None, "{said}");
        }
    }

    #[test]
    fn what_someone_wrote() {
        for said in ["anything from deepika", "did deepika get back to me", "read my chat with deepika", "deepika ne reply kiya kya"] {
            assert_eq!(chat(said).as_deref(), Some("what did deepika say on whatsapp"), "{said}");
        }
        assert_eq!(chat("anything from the bakery"), None);
    }

    #[test]
    fn reminders_and_alarms_in_other_words() {
        assert_eq!(reminder("make sure you remind me to water the plants at 5 pm").as_deref(), Some("remind me to water the plants at 5 pm"));
        assert_eq!(reminder_after("the interview tomorrow at 5 pm set a reminder").as_deref(), Some("remind me to remember the interview tomorrow at 5 pm"));
        assert_eq!(alarm("stick an alarm on for 7 am").as_deref(), Some("set an alarm for 7 am"));
        assert_eq!(alarm("the alarm in the building was loud"), None);
    }
}
