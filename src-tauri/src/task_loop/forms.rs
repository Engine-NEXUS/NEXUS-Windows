//! Everyday wordings, put into the one form `sentence` reads: "get rid of" is "delete", "ping Ben" is "message Ben".
//! A wording is only here when it can mean nothing else. Quoted words are never touched.

use super::sentence::{cell, Token, LINKS, PICKS_UP, POLITE, VERBS};

/// At the beginning of an errand: these words, and what they stand for.
const SAME: &[(&[&str], &[&str])] = &[
    (&["get", "rid", "of"], &["delete"]),
    (&["throw", "away"], &["delete"]),
    (&["throw", "out"], &["delete"]),
    (&["trash"], &["delete"]),
    (&["fetch"], &["take"]),
    (&["transfer"], &["copy"]),
    (&["grab"], &["take"]),
    (&["flip"], &["turn"]),
    (&["google"], &["search", "google", "for"]),
    (&["shoot", "an", "email"], &["send", "an", "email"]),
    (&["shoot", "a", "mail"], &["send", "a", "mail"]),
    (&["fire", "off", "an", "email"], &["send", "an", "email"]),
    (&["cross", "off"], &["check"]),
    (&["go", "ahead", "and"], &[]),
    (&["make", "sure", "to"], &[]),
    (&["make", "sure", "you"], &[]),
    (&["be", "sure", "to"], &[]),
    (&["don't", "forget", "to"], &[]),
    (&["remember", "to"], &[]),
    (&["do", "me", "a", "favor", "and"], &[]),
    (&["do", "me", "a", "favour", "and"], &[]),
    (&["i", "want", "you", "to"], &[]),
    (&["i", "need", "you", "to"], &[]),
    (&["i'd", "like", "you", "to"], &[]),
    (&["i", "would", "like", "you", "to"], &[]),
    (&["i", "want", "to"], &[]),
    (&["i", "need", "to"], &[]),
    (&["i'd", "like", "to"], &[]),
    (&["let's"], &[]),
    (&["quickly"], &[]),
    (&["first"], &[]),
    (&["firstly"], &[]),
    (&["lastly"], &[]),
    (&["last"], &[]),
];

/// At the beginning of an errand, and nothing else in it.
const WHOLE: &[(&[&str], &[&str])] = &[
    (&["submit"], &["submit", "it"]),
    (&["send"], &["send", "it"]),
    (&["save"], &["save"]),
];
const PRONOUNS: &[&str] = &["i", "i'm", "i'll", "i've", "we", "we're", "we'll", "it's", "he", "she", "they", "there", "the", "my", "our"];

const SAYS: &[&str] = &["that", "saying"];
const DONE: &[&str] = &["done", "complete", "completed", "finished"];

fn starts(t: &[Token], i: usize, words: &[&str]) -> bool {
    words.len() <= t.len().saturating_sub(i) && words.iter().zip(&t[i..]).all(|(w, t)| t.is(&[w]))
}

/// `t[from..to]` becomes `words`. The comma behind it stays where it was.
fn swap(t: &mut Vec<Token>, from: usize, to: usize, words: &[&str]) {
    let pause = to > from && t[to - 1].pause;
    t.splice(from..to, words.iter().map(|w| Token::word(w)));
    if let Some(last) = (from + words.len()).checked_sub(1).and_then(|i| t.get_mut(i)) {
        last.pause |= pause;
    }
}

/// Where the errand that begins at `i` ends: at the next comma or link with a verb behind it.
fn end(t: &[Token], i: usize) -> usize {
    (i + 1..t.len())
        .find(|&k| {
            let next = (k..t.len()).find(|&n| !t[n].is(LINKS)).unwrap_or(t.len());
            let verb = t.get(next).is_some_and(|x| x.is(VERBS) || SAME.iter().any(|(w, _)| starts(t, next, w)) || x.is(DROPS));
            verb && (t[k - 1].pause || t[k].is(LINKS))
        })
        .unwrap_or(t.len())
}

const DROPS: &[&str] = &["drop", "stick", "place", "plug"];

pub(crate) fn plain(mut t: Vec<Token>) -> Vec<Token> {
    let mut i = 0;
    while i < t.len() {
        let begins = i == 0 || t[i - 1].pause || t[i - 1].is(LINKS) || t[i - 1].is(POLITE);
        if begins && !t[i].quoted {
            one(&mut t, i);
        }
        i += 1;
    }
    t
}

fn one(t: &mut Vec<Token>, i: usize) {
    // "with subject Lunch, text See you": the parts of a mail are no errands.
    let mail = t[..i].iter().any(|x| x.is(&["subject"]));
    for (words, stands) in SAME {
        if starts(t, i, words) && t.len() > i + words.len() && (!stands.is_empty() || t[i + words.len()].is(VERBS) || SAME.iter().any(|(w, s)| !s.is_empty() && starts(t, i + words.len(), w))) {
            swap(t, i, i + words.len(), stands);
            if t.get(i).is_none_or(|x| x.quoted) {
                return;
            }
            break;
        }
    }
    let stop = end(t, i);
    let find = |t: &[Token], any: &[&str]| (i + 1..stop.min(t.len())).find(|&k| t[k].is(any));
    let article = |x: &Token| x.is(&["a", "an", "the", "some"]);
    if t[i].is(&["put", "enter", "type", "write"]) && value_of(t, i, stop) {
        return;
    }
    match t[i].low.as_str() {
        // "grab the total off the receipt"
        "take" => {
            if let Some(k) = find(t, &["off"]).filter(|&k| k > i + 1 && k + 1 < stop) {
                swap(t, k, k + 1, &["from"]);
            }
        }
        "what's" | "what" if t.get(stop).is_some() => {
            // "What's the total on the invoice? Put it in B2"
            let head = if starts(t, i, &["what", "is"]) { 2 } else { 1 };
            let next = (stop..t.len()).find(|&n| !t[n].is(LINKS)).unwrap_or(stop);
            if let Some(k) = find(t, &["on", "in", "of", "from"]).filter(|&k| k > i + head && t.get(next).is_some_and(|x| x.is(PICKS_UP))) {
                swap(t, k, k + 1, &["from"]);
                swap(t, i, i + head, &["take"]);
            }
        }
        "drop" | "stick" | "place" | "plug" if t.get(i + 1).is_some_and(|x| x.is(&["it", "that", "them", "this"])) && t.get(i + 2).is_some_and(|x| x.is(&["in", "into"])) => swap(t, i, i + 1, &["put"]),
        // "drop Anna a line in Slack", "write Anna a message on WhatsApp"
        "write" if t.get(i + 1).is_some_and(Token::is_to) => said(t, i),
        "drop" | "shoot" | "write" | "give" => {
            let kind = (i + 2..stop.min(i + 5)).find(|&k| article(&t[k]) && t.get(k + 1).is_some_and(|x| x.is(&["line", "message", "email", "mail", "note", "text"])));
            if let Some(k) = kind.filter(|&k| !t[i + 1..k].iter().any(|x| x.quoted || article(x) || x.is(&["to", "in", "that", "it"]))) {
                let mail = t[k + 1].is(&["email", "mail"]);
                let colon = t[k + 1].colon;
                swap(t, k, k + 2, &[]);
                t[k - 1].colon |= colon;
                swap(t, i, i + 1, &[if mail { "email" } else { "message" }]);
                said(t, i);
            }
        }
        "text" | "ping" | "whatsapp" | "dm" if !mail && t.get(i + 1).is_some_and(|x| !x.quoted && !article(x) && !x.is(VERBS) && !x.is(&["in", "on", "to", "is", "field", "box"])) => {
            swap(t, i, i + 1, &["message"]);
            said(t, i);
        }
        // "press Submit"
        "press" | "click" | "hit" => {
            let words: Vec<&str> = t[i + 1..stop].iter().filter(|x| !x.quoted && !article(x) && !x.is(&["button", "on"])).map(|x| x.low.as_str()).collect();
            if let Some((_, stands)) = WHOLE.iter().find(|(w, _)| *w == words.as_slice()) {
                swap(t, i, stop, stands);
            }
        }
        // "add a task to Todoist: buy milk"
        "add" => {
            if let Some(k) = (i + 1..stop).find(|&k| t[k].colon && k + 1 < stop) {
                if let Some(to) = find(t, &["to", "in"]).filter(|&to| to < k && t[i + 1..to].iter().all(|x| article(x) || x.is(&["new", "task", "item", "entry", "reminder"]))) {
                    let pause = t[stop - 1].pause;
                    let place: Vec<Token> = t.drain(to..=k).collect();
                    t.drain(i + 1..to);
                    let at = i + 1 + (stop - k - 1);
                    t[at - 1].pause = false;
                    t.splice(at..at, place);
                    t[stop - (to - i - 1) - 1].pause |= pause;
                }
            }
        }
        "message" | "tell" | "email" | "send" => {
            // "send the text "on my way" to Anna"
            if let Some(q) = (i + 1..stop.min(i + 4)).find(|&q| t[q].quoted).filter(|&q| q > i + 1 && t[i + 1..q].iter().all(|x| article(x) || x.is(&["text", "message", "words"]))) {
                swap(t, i + 1, q, &[]);
                return;
            }
            // "through Telegram"
            if let Some(k) = find(t, &["through", "via", "using"]).filter(|&k| k > i + 1 && k + 1 < stop) {
                swap(t, k, k + 1, &["in"]);
            }
            // "email Tom and tell him the meeting is at 5"
            if let Some(k) = (stop..t.len().min(stop + 1)).find(|&k| t[k].is(&["and"]) && t.get(k + 1).is_some_and(|x| x.is(&["tell", "say"]))) {
                let him = t.get(k + 2).is_some_and(|x| x.is(&["him", "her", "them"]));
                let that = usize::from(him) + usize::from(t.get(k + 2 + usize::from(him)).is_some_and(|x| x.is(&["that"])));
                if (him || t[k + 1].is(&["say"])) && !(i + 1..k).any(|n| t[n].quoted || t[n].is(&["that", "saying", "subject", "text", "body"])) {
                    swap(t, k, k + 2 + that, &["saying"]);
                    return;
                }
            }
            // "tell Anna on Teams I'm on my way"
            if t[i].is(&["tell", "message"]) && find(t, &["that", "saying"]).is_none() {
                if let Some(k) = find(t, &["in", "on"]).filter(|&k| k <= i + 3 && t.get(k + 2).is_some_and(|x| x.is(PRONOUNS)) && k + 2 < stop) {
                    t.insert(k + 2, Token::word("that"));
                    return;
                }
            }
            if let Some(k) = find(t, &["over"]).filter(|&k| t.get(k + 1).is_some_and(|x| x.is(&["to"]))) {
                swap(t, k, k + 1, &[]);
            }
            said(t, i);
        }
        // "let Anna know that …"
        "let" => {
            if let Some(k) = find(t, &["know"]).filter(|&k| k > i + 1 && k <= i + 4) {
                let that = t.get(k + 1).is_some_and(|x| x.is(SAYS));
                swap(t, k, k + 1 + usize::from(that), &["that"]);
                swap(t, i, i + 1, &["tell"]);
            }
        }
        "reply" | "respond" | "answer" if t.get(i + 1).is_some_and(Token::is_to) && find(t, &["in", "on"]).is_some() => {
            if let Some(k) = find(t, &["with", "that", "saying"]) {
                swap(t, k, k + 1, &["saying"]);
                swap(t, i, i + 2, &["message"]);
            }
        }
        // "move notes.txt to the recycle bin"
        "move" | "put" => {
            if let Some(k) = find(t, &["to", "in", "into"]).filter(|&k| k > i + 1) {
                let rest: Vec<&str> = t[k + 1..stop].iter().filter(|x| !article(x) && !x.quoted).map(|x| x.low.as_str()).collect();
                if matches!(rest.as_slice(), ["recycle", "bin"] | ["bin"] | ["trash"] | ["rubbish"] | ["recycling", "bin"]) {
                    swap(t, k, stop, &[]);
                    if let Some(last) = t.get_mut(k - 1) {
                        last.pause = true;
                    }
                    swap(t, i, i + 1, &["delete"]);
                    return;
                }
            }
            // "put dark mode on"
            if t[i].is(&["put"]) && stop > i + 2 && t[stop - 1].is(&["on", "off"]) && !t[i + 1..stop].iter().any(|x| x.quoted) {
                swap(t, i, i + 1, &["turn"]);
            }
        }
        // "mark buy milk done", "cross buy milk off"
        "mark" if find(t, &["as"]).is_none() => {
            if let Some(k) = find(t, DONE).filter(|&k| k > i + 1 && (k + 1 == stop || t[k + 1].is(&["in", "on"]))) {
                t.insert(k, Token::word("as"));
            }
        }
        "cross" | "tick" | "check" => {
            if let Some(k) = find(t, &["off"]).filter(|&k| k > i + 1 && (k + 1 == stop || t[k + 1].is(&["in", "on"]))) {
                swap(t, k, k + 1, &[]);
                swap(t, i, i + 1, &["check"]);
            }
        }
        // "make cell B2 say 12", "B2 should be 12"
        _ => {}
    }
    let from = if starts(t, i, &["make"]) { i + 1 } else { i };
    let at = from + usize::from(t.get(from).is_some_and(|x| x.is(&["cell"])));
    if t.get(at).is_some_and(|x| !x.quoted && cell(&x.low)) {
        let says: &[&[&str]] = if from > i { &[&["say"], &["be"], &["read"], &["equal"]] } else { &[&["should", "be"], &["should", "say"], &["must", "be"], &["gets"]] };
        if let Some(w) = says.iter().find(|w| starts(t, at + 1, w)) {
            swap(t, at + 1, at + 1 + w.len(), &["to"]);
            swap(t, i, at, &["set"]);
        }
    }
}

/// "enter the total of the invoice in B4", "the invoice total": a value that is read somewhere else.
fn value_of(t: &mut Vec<Token>, i: usize, stop: usize) -> bool {
    const SUMS: &[&str] = &["total", "sum", "amount", "price"];
    if !t.get(i + 1).is_some_and(|x| x.is(&["the"])) || t[i..stop].iter().any(|x| x.quoted || x.is(&["from"])) {
        return false;
    }
    let Some(into) = (i + 2..stop).find(|&k| t[k].is(&["in", "into"])) else { return false };
    if let Some(of) = (i + 3..into).find(|&k| t[k].is(&["of", "on"])).filter(|&k| k + 1 < into) {
        swap(t, of, of + 1, &["from"]);
        true
    } else if into == i + 4 && t[i + 3].is(SUMS) {
        // the invoice total → the total from the invoice
        let source = t.remove(i + 2);
        t.splice(i + 3..i + 3, [Token::word("from"), Token::word("the"), source]);
        true
    } else {
        false
    }
}

/// "message Anna on WhatsApp: running late", "message Ben with "are you up"": what comes now is the message.
fn said(t: &mut Vec<Token>, i: usize) {
    let stop = end(t, i);
    if (i + 1..stop).any(|k| t[k].is(&["that", "saying", "subject", "text", "body"])) {
        return;
    }
    if let Some(k) = (i + 1..stop).find(|&k| t[k].colon && k + 1 < t.len()) {
        t.insert(k + 1, Token::word("saying"));
    } else if let Some(k) = (i + 2..stop).find(|&k| t[k].is(&["with"]) && t.get(k + 1).is_some_and(|x| x.quoted)) {
        swap(t, k, k + 1, &["saying"]);
    }
}
