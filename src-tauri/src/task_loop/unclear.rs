//! What has to be asked before or while a task runs: a piece the sentence leaves out ("delete the file"), and a name
//! that fits two things on the screen. Decided here, from the owner's words and the screen; the model may ask too, but
//! nothing depends on it noticing.
//!
//! The answer is put where the piece was missing, so the finish line is read from the owner's words alone.

use super::finish::{norm, words};
use super::sentence::{clauses, letter, position, strip, tokens, Token, FILLER, POLITE, VERBS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gap {
    pub question: String,
    before: String,
    after: String,
    kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Goes in as it was said, in quotes.
    Text,
    /// The name of a thing: "it's the old one" is "old one".
    Name,
    /// A person or an address, without quotes.
    Person,
    /// "On" or "off".
    Switch,
    /// Boxes and what goes into them.
    Fields,
    /// A condition or a time: shall it run now?
    Now,
}

/// The owner changed their mind.
pub(crate) fn never_mind(said: &str) -> bool {
    let said = words(said).join(" ");
    [
        "never mind", "nevermind", "cancel", "cancel that", "cancel it", "stop", "stop it", "forget it", "forget about it", "no", "nothing",
        "leave it", "abort", "don't", "none", "none of them", "neither", "no thanks", "not now",
    ]
    .contains(&said.as_str())
}

/// What people say in front of a name when they answer a question.
const LEAD: &[&str] = &[
    "it's", "it", "is", "the", "one", "called", "named", "i", "mean", "meant", "to", "please", "um", "uh", "that's", "my", "a", "an", "file", "for", "call", "as", "name", "save", "under", "app",
];

const YES: &[&str] = &["yes", "yeah", "yep", "sure", "ok", "okay", "do it", "go ahead", "please do"];
const NO_ANSWER: &[&str] = &["yes", "no", "ok", "okay", "sure", "yeah", "yep", "nope", "what", "i don't know", "never mind", "nevermind", "go ahead", "do it"];

/// "It's the one called old.txt, please" → "old.txt". Capitals stay.
pub(crate) fn bare(said: &str) -> String {
    let mut parts: Vec<&str> = said.split_whitespace().collect();
    while parts.len() > 1 && LEAD.contains(&norm(parts[0]).trim_matches([',', '.']).replace('’', "'").as_str()) {
        parts.remove(0);
    }
    while parts.len() > 1 && ["please", "sir", "thanks"].contains(&norm(parts[parts.len() - 1]).trim_matches(['.', '!'])) {
        parts.pop();
    }
    parts.join(" ").trim_matches(['"', '“', '”', '.', ',', '!', '?', ' ']).to_string()
}

impl Gap {
    /// The sentence with the answer in it. `None`: the answer does not say it.
    pub(crate) fn fill(&self, said: &str) -> Option<String> {
        let said = super::prompt::clean(said, 300);
        // "Yes" is no name.
        let plain = norm(&said);
        if matches!(self.kind, Kind::Name | Kind::Person | Kind::Fields) && NO_ANSWER.contains(&plain.trim_matches(['.', '!', ',', ' '])) {
            return None;
        }
        let quoted = |s: String| (!s.is_empty()).then(|| format!("\"{}\"", s.replace('"', "'")));
        let piece = match self.kind {
            // "What should I set B2 to?" "To 12."
            Kind::Text => {
                let said = said.trim_matches(['\'', ' ']);
                quoted(said.strip_prefix("to ").filter(|_| self.before.ends_with(" to")).unwrap_or(said).to_string())
            }
            Kind::Name => quoted(bare(&said)),
            Kind::Person => Some(bare(&said).replace(['"', ',', ';'], " ")).filter(|s| !s.trim().is_empty()),
            Kind::Switch => {
                let w = words(&said);
                match (w.iter().any(|w| w == "on"), w.iter().any(|w| w == "off")) {
                    (true, false) => Some("on".into()),
                    (false, true) => Some("off".into()),
                    _ => None,
                }
            }
            // Only a plain yes; then the condition is left out.
            Kind::Now => (YES.iter().any(|y| words(&said).join(" ").starts_with(y))).then(String::new),
            Kind::Fields => Some(said.trim().to_string()).filter(|s| !s.is_empty()),
        }?;
        let kept = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        Some(kept(&format!("{} {piece} {}", self.before, self.after)).replace(" ,", ","))
    }
}

fn written(tokens: &[Token]) -> String {
    let mut out = String::new();
    for t in tokens {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&if t.quoted { format!("\"{}\"", t.text) } else { t.text.clone() });
        if t.pause {
            out.push(',');
        }
    }
    out
}

const POINTS_BACK: &[&str] = &["it", "that", "this", "them", "these", "those"];
const PEOPLE: &[&str] = &["him", "her", "them", "someone", "somebody"];
/// Words that only say what kind of thing it is.
const KINDS: &[&str] = &["mail", "email", "message", "photo", "picture", "image", "event", "entry", "item", "row", "note", "contact", "appointment", "line"];

/// The first thing the sentence leaves out.
pub(crate) fn gap(request: &str) -> Option<Gap> {
    let all = clauses(tokens(request));
    let low = |t: &Token| if t.quoted { String::new() } else { t.low.clone() };
    // "If it rains, message Anna", "every morning open Spotify": this runs now or not at all.
    if let Some((first, rest)) = all.first().and_then(|c| c.split_first()) {
        if first.is(&["if", "when", "whenever", "every", "unless", "once", "while", "tomorrow", "tonight", "later"]) {
            let own = rest.iter().position(|t| t.is(VERBS)).map(|i| written(&rest[i..]));
            let after: Vec<String> = own.into_iter().chain(all[1..].iter().map(|c| written(c))).collect();
            if !after.is_empty() {
                return Some(Gap {
                    question: "I can only do this right now, not later or on a condition. Shall I do it now?".into(),
                    before: String::new(),
                    after: after.join(" and "),
                    kind: Kind::Now,
                });
            }
        }
    }
    for (n, clause) in all.iter().enumerate() {
        // "create a folder called Trips and open it"
        let filed = n > 0 && super::files::read(&all[n - 1], true, None).is_some();
        if super::files::read(clause, filed, None).is_some() {
            continue;
        }
        let (mut verb, mut from) = (low(&clause[0]), 0);
        while from + 1 < clause.len() && POLITE.contains(&verb.as_str()) {
            from += 1;
            verb = low(&clause[from]);
        }
        let body = &clause[from + 1..];
        // "Write an email to Ann" asks for the same as "send an email to Ann".
        if ["write", "draft", "prepare", "compose", "create"].contains(&verb.as_str()) && letter(body) && !body[0].is_to() {
            verb = "send".into();
        }
        // Everything up to `at` words into this clause, and everything from `to` on.
        let made = |question: String, at: usize, to: usize, lead: &str, trail: &str, kind: Kind| {
            let join = |c: &[Vec<Token>]| c.iter().map(|c| written(c)).collect::<Vec<_>>().join(" and ");
            let mut before = join(&all[..n]);
            if n > 0 {
                before.push_str(" and ");
            }
            let mut mine: Vec<Token> = clause[..=(from + at)].to_vec();
            if let Some(t) = mine.last_mut() {
                t.pause = false;
            }
            before.push_str(&written(&mine));
            before.push_str(&format!(" {lead}"));
            let mut after = format!("{trail} {}", written(&body[to..]));
            if n + 1 < all.len() {
                after.push_str(&format!(" and {}", join(&all[n + 1..])));
            }
            Some(Gap { question, before, after, kind })
        };
        let has = |any: &[&str]| body.iter().any(|t| any.contains(&low(t).as_str()));
        // "Find the invoice and open it": it was named before.
        let named_before = n > 0 && all[..n].iter().any(|c| !strip(&c[1..]).is_empty());
        let back = has(POINTS_BACK) && named_before;
        // "Open Files and delete it": that is not Files.
        let does = n.checked_sub(1).and_then(|n| all.get(n)).is_some_and(|c| !["open", "launch", "start", "go", "switch"].contains(&low(&c[0]).as_str()));
        let bare_kind = |body: &[Token]| {
            let left: Vec<String> = strip(body);
            !body.iter().any(|t| t.quoted) && (left.is_empty() || (left.len() == 1 && KINDS.contains(&left[0].as_str())))
        };
        // "… in the mail": where, not what.
        let place = body.iter().position(|t| ["in", "into", "from", "on", "to"].contains(&low(t).as_str())).unwrap_or(body.len());
        match verb.as_str() {
            // "unzip photos.zip and open the folder": that one, and not "what should I open?".
            "open" if does && has(&["folder", "file", "document"]) && strip(body).is_empty() => {}
            "open" | "launch" | "start" if strip(body).is_empty() && !back && !has(&["new"]) => {
                return made(format!("What should I {verb}?"), 0, body.len(), "", "", Kind::Name);
            }
            "delete" | "remove" | "erase" if bare_kind(&body[..place]) && !(back && does) => {
                let kind = strip(&body[..place]).pop().map_or("What".to_string(), |k| format!("Which {k}"));
                return made(format!("{kind} should I {verb}?"), 0, place, "", "", Kind::Name);
            }
            "write" if body.first().is_some_and(Token::is_to) && letter(body) => {}
            "write" | "type" | "enter" | "put" | "add" | "paste" if !body.iter().any(|t| t.quoted) => {
                let what: Vec<String> = body[..place].iter().map(low).filter(|w| !["a", "an", "the", "some", "this", "new"].contains(&w.as_str())).collect();
                let vague = match what.as_slice() {
                    [] => true,
                    [one] => ["something", "text", "note", "message", "it", "that", "words", "line", "sentence", "anything"].contains(&one.as_str()),
                    _ => false,
                };
                // "Copy the total and put it into B2"; "find the number and write it in the box".
                if vague && !(back || (named_before && verb == "paste")) && !(body.is_empty() && named_before) {
                    let rest = written(&body[place..]);
                    let question = if rest.is_empty() { format!("What should I {verb}?") } else { format!("What should I {verb} {rest}?") };
                    return made(question.replace(",?", "?"), 0, place, "", "", Kind::Text);
                }
            }
            "set" | "change" if !has(&["to", "as", "on", "off"]) && !body.is_empty() && !strip(body).is_empty() && !body.iter().any(|t| t.quoted) => {
                let end = body.iter().position(|t| ["in", "inside"].contains(&low(t).as_str())).unwrap_or(body.len());
                let what = strip(&body[..end]).join(" ");
                if !what.is_empty() {
                    return made(format!("What should I set {what} to?"), end, end, "to", "", Kind::Text);
                }
            }
            "fill" if !has(&["with", "as"]) && !super::sentence::boxes_named(body) => {
                return made("What should I fill in? Say the name of each box and what goes into it.".into(), 0, body.len(), "in", "", Kind::Fields);
            }
            "turn" | "switch" | "enable" | "disable" | "tick" | "untick" => {
                let said = has(&["on", "off"]) || !matches!(verb.as_str(), "turn" | "switch");
                let what = strip(&body.iter().filter(|t| !["on", "off"].contains(&low(t).as_str())).cloned().collect::<Vec<_>>());
                if what.is_empty() && !back && said {
                    let how = position(body, &["on", "off"]).map(|i| format!(" {}", body[i].low)).unwrap_or_default();
                    return made(format!("What should I {verb}{how}?"), body.len(), body.len(), "", "", Kind::Name);
                }
                // "Switch to Mail" goes somewhere.
                if !said && !what.is_empty() && !has(&["to", "up", "down"]) {
                    return made(format!("Should {} be on or off?", what.join(" ")), 0, 0, "", "", Kind::Switch);
                }
            }
            "save" if has(&["as"]) && body.last().is_some_and(|t| low(t) == "as") => {
                return made("Under which name should I save it?".into(), body.len(), body.len(), "", "", Kind::Name);
            }
            "copy" | "take" => {
                let goes = has(&["to", "into"]) || all.get(n + 1).is_some_and(|c| ["put", "paste", "enter", "type", "write", "send", "email", "message", "add"].contains(&low(&c[0]).as_str()));
                let what = strip(&body[..place]).join(" ");
                // "take a photo" copies nothing.
                if verb == "take" && body.first().is_some_and(|t| ["a", "an"].contains(&low(t).as_str())) {
                    continue;
                }
                if !goes && !what.is_empty() && what.split(' ').count() <= 5 {
                    return made(format!("Where should I put the {what}?"), body.len(), body.len(), "to", "", Kind::Person);
                }
                if what.is_empty() && !body.is_empty() && !body.iter().any(|t| t.quoted) && !back {
                    return made("What should I copy?".into(), 0, place, "", "", Kind::Name);
                }
            }
            "send" | "email" | "message" => {
                if let Some(i) = body.iter().position(|t| PEOPLE.contains(&low(t).as_str())) {
                    let points = low(&body[i]) == "them" && i == 0 && named_before && verb == "send";
                    // Also when somebody was named before: one question is better than a message to the wrong person.
                    if !points {
                        return made(format!("Who do you mean by \"{}\"?", body[i].low), i, i + 1, "", "", Kind::Person);
                    }
                }
                // "Send the message" is one that is written already. "Send a message" is not.
                let new = body.iter().take(2).any(|t| ["a", "an", "new"].contains(&low(t).as_str())) && has(&["message", "email", "mail", "text", "note"]) || (verb != "send" && !body.is_empty());
                let says = body.iter().any(|t| t.quoted) || has(&["saying", "subject", "body", "that"]) || ["message", "text"].iter().any(|w| {
                    body.iter().position(|t| low(t) == *w).is_some_and(|i| body.get(i + 1).is_some_and(|t| !["to", "with", "for", "in", "on"].contains(&low(t).as_str())))
                });
                // "… and write hello": into that mail. "Then write hello in Word" is another errand.
                let later = all.get(n + 1).is_some_and(|c| {
                    let place = c.iter().rposition(|t| ["in", "into", "on", "to"].contains(&low(t).as_str())).map_or(vec![], |i| strip(&c[i + 1..]));
                    ["write", "type", "say", "put", "enter", "set"].contains(&low(&c[0]).as_str())
                        && place.iter().all(|w| ["message", "mail", "email", "body", "subject", "chat"].contains(&w.as_str()))
                });
                let to = match verb.as_str() {
                    "send" => has(&["to"]) || body.first().is_some_and(|t| !t.quoted && !FILLER.contains(&t.low.as_str()) && !KINDS.contains(&t.low.as_str())),
                    _ => body.first().is_some_and(|t| !t.quoted && !["with", "saying", "a", "an", "the"].contains(&t.low.as_str())),
                };
                if new && !to {
                    let end = body.iter().position(|t| t.quoted || ["saying", "with", "in", "on"].contains(&low(t).as_str())).unwrap_or(body.len());
                    let lead = if verb == "send" { "to" } else { "" };
                    let (at, end) = if verb == "send" { (end, end) } else { (0, 0) };
                    return made("Who should it go to?".into(), at, end, lead, "", Kind::Person);
                }
                if new && !says && !later {
                    let end = body.iter().position(|t| ["in", "on", "via"].contains(&low(t).as_str())).unwrap_or(body.len());
                    return made("What should it say?".into(), end, end, "saying", "", Kind::Text);
                }
            }
            _ => {}
        }
    }
    None
}

/// Which of these does the answer mean? The name itself, "the second one", "yes" for the only one, or words that only
/// one of them has.
pub(crate) fn pick(options: &[String], said: &str) -> Option<usize> {
    let plain = norm(&bare(said));
    if let Some(i) = options.iter().position(|o| norm(o) == plain) {
        return Some(i);
    }
    // "Ann Lee's"
    let mut said_words: Vec<String> = words(&plain).into_iter().map(|w| w.strip_suffix("'s").map_or(w.clone(), String::from)).collect();
    if options.len() == 1 && said_words.first().is_some_and(|w| ["yes", "yeah", "yep", "right", "correct", "sure", "ja"].contains(&w.as_str())) {
        return Some(0);
    }
    let of = |o: &String| super::finish::parts(o);
    let in_names = |w: &String| options.iter().any(|o| of(o).contains(w));
    said_words.retain(|w| in_names(w) || !(FILLER.contains(&w.as_str()) || LEAD.contains(&w.as_str()) || ["number", "please"].contains(&w.as_str())));
    const COUNT: &[&[&str]] = &[&["first", "1", "1st"], &["second", "2", "2nd"], &["third", "3", "3rd"], &["fourth", "4", "4th"], &["fifth", "5", "5th"]];
    if let [one] = said_words.as_slice() {
        if !in_names(one) {
            let i = if one == "last" { Some(options.len() - 1) } else { COUNT.iter().position(|c| c.contains(&one.as_str())) };
            return i.filter(|i| *i < options.len());
        }
    }
    if said_words.is_empty() {
        return None;
    }
    let mut hits = options.iter().enumerate().filter(|(_, o)| said_words.iter().all(|w| of(o).contains(w)));
    match (hits.next(), hits.next()) {
        (Some((i, _)), None) => Some(i),
        _ => None,
    }
}
