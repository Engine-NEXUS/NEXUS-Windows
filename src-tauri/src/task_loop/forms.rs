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
    (&["google", "for"], &["search", "google", "for"]),
    (&["google"], &["search", "google", "for"]),
    (&["mail"], &["email"]),
    (&["type", "out"], &["type"]),
    (&["shut", "off"], &["turn", "off"]),
    (&["wipe"], &["delete"]),
    (&["bin"], &["delete"]),
    (&["dump"], &["delete"]),
    (&["ditch"], &["delete"]),
    (&["erase"], &["delete"]),
    (&["drop", "an", "email"], &["send", "an", "email"]),
    (&["drop", "a", "mail"], &["send", "a", "mail"]),
    (&["check", "out", "in"], &["pay", "in"]),
    (&["new", "event"], &["create", "a", "event"]),
    (&["new", "appointment"], &["create", "a", "appointment"]),
    (&["new", "task"], &["create", "a", "task"]),
    (&["new", "note"], &["create", "a", "note"]),
    (&["do", "a", "search"], &["search"]),
    (&["search", "the", "web"], &["search"]),
    (&["search", "the", "internet"], &["search"]),
    (&["append"], &["add"]),
    (&["store"], &["save"]),
    (&["insert"], &["put"]),
    (&["purchase"], &["buy"]),
    (&["ensure"], &["make", "sure"]),
    (&["new", "email", "to"], &["send", "an", "email", "to"]),
    (&["new", "mail", "to"], &["send", "an", "email", "to"]),
    (&["quit", "out", "of"], &["close"]),
    (&["get", "out", "of"], &["close"]),
    (&["update"], &["change"]),
    (&["go", "into"], &["open"]),
    (&["fire", "up"], &["open"]),
    (&["pull", "up"], &["open"]),
    (&["get", "me", "to"], &["open"]),
    (&["take", "me", "to"], &["open"]),
    (&["head", "over", "to"], &["open"]),
    (&["head", "to"], &["open"]),
    (&["key", "in"], &["type"]),
    (&["punch", "in"], &["type"]),
    (&["punch"], &["type"]),
    (&["schedule"], &["create", "a", "event"]),
    (&["kill"], &["turn", "off"]),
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
            // "… and in Notepad, write": an errand of its own
            let next = if t.get(next).is_some_and(|x| x.is(&["in", "inside"])) {
                (next + 1..t.len().min(next + 5)).find(|&n| t[n].pause || t.get(n + 1).is_some_and(|x| x.is(VERBS))).map_or(next, |n| n + 1)
            } else {
                next
            };
            let verb = t.get(next).is_some_and(|x| x.is(VERBS) || SAME.iter().any(|(w, _)| starts(t, next, w)) || x.is(DROPS));
            verb && (t[k - 1].pause || t[k].is(LINKS))
        })
        .unwrap_or(t.len())
}

const DROPS: &[&str] = &["drop", "stick", "place", "plug", "hit"];

pub(crate) fn plain(mut t: Vec<Token>) -> Vec<Token> {
    // "… but leave it as a draft"
    for i in 0..t.len() {
        let long = [&["leave", "it", "as", "a", "draft"][..], &["keep", "it", "as", "a", "draft"], &["leave", "it", "as", "draft"]];
        if let Some(w) = long.iter().find(|w| i > 0 && starts(&t, i, w)) {
            t[i - 1].pause = true;
            swap(&mut t, i, i + w.len(), &["don't", "send", "it"]);
            break;
        }
    }
    gerunds(&mut t);
    let mut i = 0;
    while i < t.len() {
        if t[i].low == "&" && t.get(i + 1).is_some_and(|x| x.is(VERBS)) {
            swap(&mut t, i, i + 1, &["and"]);
        }
        let begins = i == 0 || t[i - 1].pause || t[i - 1].is(LINKS) || t[i - 1].is(POLITE);
        if begins && !t[i].quoted {
            wording(&mut t, i);
            order(&mut t, i);
            if i >= t.len() {
                break;
            }
            one(&mut t, i);
        }
        i += 1;
    }
    t
}

/// "Would you mind opening Notepad and typing hello": the same errands.
fn gerunds(t: &mut Vec<Token>) {
    let lead = if starts(t, 0, &["mind"]) { 1 } else if starts(t, 0, &["how", "about"]) { 2 } else { return };
    let plain = |w: &str| {
        let stem = w.strip_suffix("ing")?;
        let once = stem.get(..stem.len().checked_sub(1)?)?;
        VERBS.iter().find(|v| **v == stem || v.strip_suffix('e') == Some(stem) || (**v == once && once.chars().last() == stem.chars().last())).copied()
    };
    if !t.get(lead).is_some_and(|x| plain(&x.low).is_some()) {
        return;
    }
    swap(t, 0, lead, &[]);
    for i in 0..t.len() {
        if (i == 0 || t[i - 1].pause || t[i - 1].is(LINKS)) && !t[i].quoted {
            if let Some(v) = plain(&t[i].low) {
                swap(t, i, i + 1, &[v]);
            }
        }
    }
}

/// Words in between that change nothing about the errand, and wordings of one errand that need more than another verb.
fn wording(t: &mut Vec<Token>, i: usize) {
    let stop = end(t, i);
    let at = |t: &[Token], k: usize, any: &[&str]| t.get(k).is_some_and(|x| x.is(any));
    let quoted = t[i..stop].iter().any(|x| x.quoted);
    let on_off = |x: &Token| x.is(&["on", "off"]);
    // "turn off camera access there", "remove "old.txt" from there", "type "hello" in it", "… please and thank you"
    for tail in [&["from", "there"][..], &["in", "there"], &["there"], &["in", "it"], &["please", "and", "thank", "you"]] {
        let from = stop.saturating_sub(tail.len());
        // In a text these words may be meant.
        let switches = at(t, i, &["turn", "switch", "enable", "disable", "activate", "deactivate", "set", "delete", "remove", "trash", "tick", "check", "untick", "uncheck", "close"]);
        let keeps = switches || (tail == ["in", "it"] && at(t, i, &["write", "type", "enter"])) || tail.ends_with(&["you"]);
        if from > i + 1 && starts(t, from, tail) && keeps && !t[i..stop].iter().any(|x| x.is(&["that", "saying"])) && (from..stop).all(|k| !t[k].quoted) {
            t.drain(from..stop);
            t[from - 1].pause = true;
            return wording(t, i);
        }
    }
    if at(t, i, &["type", "write", "enter", "put", "add"]) {
        // "add hello at the end of notepad": there is where text goes anyway.
        if let Some(k) = (i + 2..stop).find(|&k| at(t, k, &["at", "to"]) && starts(t, k + 1, &["the", "end", "of"]) && k + 4 < stop) {
            swap(t, k, k + 4, &["in"]);
            swap(t, i, i + 1, &["write"]);
            return wording(t, i);
        }
        // "type in hello world", "write in it hello", "write down that …", "type this: hello", "add the line hello"
        for lead in [&["in", "it"][..], &["this"], &["the", "following"], &["in", "the", "text"], &["the", "line"], &["the", "item"], &["the", "text"], &["the", "sentence"], &["the", "phrase"], &["down", "that"], &["in", "that"]] {
            let n = i + 1 + lead.len();
            let sign = match lead {
                ["this"] => t.get(i + 1).is_some_and(|x| x.colon) || at(t, n, &["down"]),
                ["the", "following"] => t.get(n - 1).is_some_and(|x| x.colon),
                _ => true,
            };
            if sign && starts(t, i + 1, lead) && n < stop && !at(t, n, &["in", "into", "on", "from", "of", "to", "field", "box"]) {
                t.drain(i + 1..n);
                return;
            }
        }
        // "type in hello", but not "type in cell B4 …" and not "in the budget"
        if at(t, i, &["type"]) && at(t, i + 1, &["in"]) && i + 2 < stop && !at(t, i + 2, &["the", "my", "cell", "a"]) && t.get(i + 2).is_some_and(|x| !cell(&x.low)) {
            t.remove(i + 1);
            return;
        }
        // "put first name "Mia" and city "Berlin"", "enter the first name "Mia" and …"
        if quoted && !t[i + 1].quoted && !at(t, i, &["write", "add"]) && !at(t, i + 1, &["in", "into", "on", "to", "as"]) {
            let gap = t[i + 1..stop].iter().take_while(|x| !x.quoted).count();
            let box_first = gap <= 3 && t[i + 1..i + 1 + gap].iter().any(|x| BOXES.contains(&x.low.as_str())) && !t[i + 1..i + 1 + gap].iter().any(|x| x.is(&["in", "into", "as"]));
            if box_first {
                swap(t, i, i + 1, &["fill", "in"]);
                return;
            }
        }
    }
    match t[i].low.as_str() {
        // "save "hello" as list.txt in Notepad"
        "save" if t.get(i + 1).is_some_and(|x| x.quoted) && at(t, i + 2, &["as", "under"]) && i + 3 < stop => {
            let text = t.remove(i + 1);
            let place = (i + 3..stop - 1).rfind(|&k| t[k].is(&["in", "on"]));
            let to: Vec<Token> = place.map(|p| t.drain(p..stop - 1).collect()).unwrap_or_default();
            let mut head = vec![Token::word("write"), text];
            head.extend(to);
            if let Some(last) = head.last_mut() {
                last.pause = true;
            }
            t.splice(i..i, head);
        }
        // "save it to list.txt", "save it in a file called list.txt"
        "save" => {
            let it = i + 1 + usize::from(at(t, i + 1, &["it", "that", "this"]));
            for w in [&["in", "a", "file", "called"][..], &["in", "a", "file", "named"], &["to", "a", "file", "called"], &["to", "a", "file", "named"], &["into"], &["to"], &["in"]] {
                if starts(t, it, w) && it + w.len() < stop && (w.len() > 2 || super::sentence::extension(&t[it + w.len()].text)) {
                    swap(t, it, it + w.len(), &["as"]);
                    return;
                }
            }
        }
        // "message Ann in Teams and say I'm late", "email Ann with the subject Lunch and say see you": one errand
        "message" | "email" | "send" | "text" | "tell" | "write" | "compose" | "draft" if (!matches!(t[i].low.as_str(), "write" | "compose" | "draft") || super::sentence::letter(&t[i + 1..])) && (at(t, stop, &["and"]) || (i + 2..t.len()).any(|k| at(t, k, &["and"]) && at(t, k + 1, &["say"]))) => {
            if let Some(k) = (i + 2..t.len().min(stop + 1)).find(|&k| at(t, k, &["and"]) && at(t, k + 1, &["say"]) && k + 2 < t.len()) {
                if !t[i..k].iter().any(|x| x.quoted || x.is(SAYS)) {
                    swap(t, k, k + 2, &["saying"]);
                }
            }
        }
        // "ask Ann on Slack "are you free?"", "text "I'm late" to Ann on WhatsApp"
        "ask" if quoted => swap(t, i, i + 1, &["message"]),
        "text" if t.get(i + 1).is_some_and(|x| x.quoted) && at(t, i + 2, &["to"]) => swap(t, i, i + 1, &["send"]),
        // "turn dark mode on and Bluetooth off in Settings"
        "turn" | "switch" if !quoted => {
            let states: Vec<usize> = (i + 2..t.len()).filter(|&k| on_off(&t[k])).take(2).collect();
            if let [a, b] = states[..] {
                if at(t, a + 1, &["and"]) && b > a + 2 && b <= a + 5 && b < stop && b + 1 >= a + 3 {
                    let place: Vec<Token> = if at(t, b + 1, &["in"]) { t[b + 1..stop].to_vec() } else { vec![] };
                    let verb = t[i].clone();
                    t.insert(a + 2, verb);
                    t.splice(a + 1..a + 1, place.into_iter().map(|x| Token { pause: false, ..x }));
                }
            }
        }
        // "have dark mode turned on", "get Bluetooth switched off"
        "have" | "get" | "keep" if (i + 2..stop).any(|k| t[k].is(&["turned", "switched"]) && t.get(k + 1).is_some_and(on_off)) => {
            if let Some(k) = (i + 2..stop).find(|&k| t[k].is(&["turned", "switched"])) {
                t.remove(k);
                swap(t, i, i + 1, &["turn"]);
            }
        }
        // "shut down Spotify" closes it.
        "shut" if at(t, i + 1, &["down"]) && i + 2 < stop && !t[i + 2..stop].iter().any(|x| x.is(&["computer", "pc", "laptop", "machine", "windows", "system", "it", "now", "everything", "this", "in", "at"])) => swap(t, i, i + 2, &["close"]),
        "close" | "quit" | "exit" if at(t, i + 1, &["both"]) => {
            t.remove(i + 1);
        }
        // "tick the box next to "buy milk"", "set "buy milk" to done", "finish "buy milk""
        "tick" | "check" | "untick" | "uncheck" => {
            for w in [&["the", "box", "next", "to"][..], &["the", "box", "for"], &["the", "checkbox", "for"], &["the", "checkbox", "next", "to"], &["the", "box", "of"]] {
                if starts(t, i + 1, w) {
                    t.drain(i + 1..i + 1 + w.len());
                    return;
                }
            }
            // "check the invoice for the total and put it in B2"
            if let Some(k) = (i + 2..stop).find(|&k| at(t, k, &["for"])).filter(|&k| k + 1 < stop && !quoted) {
                let next = (stop..t.len()).find(|&n| !t[n].is(LINKS));
                if next.is_some_and(|n| t[n].is(PICKS_UP) && at(t, n + 1, &["it", "that", "them"])) {
                    let pause = std::mem::take(&mut t[stop - 1].pause);
                    let doc: Vec<Token> = t.drain(i + 1..=k).collect();
                    let to = stop - doc.len();
                    let mut from = vec![Token::word("from")];
                    from.extend(doc[..doc.len() - 1].iter().cloned());
                    if let Some(last) = from.last_mut() {
                        last.pause = pause;
                    }
                    t.splice(to..to, from);
                    swap(t, i, i + 1, &["take"]);
                }
            }
        }
        "set" if t.get(i + 1).is_some_and(|x| x.quoted) && at(t, i + 2, &["to"]) && at(t, i + 3, DONE) => {
            swap(t, i + 2, i + 3, &["as"]);
            swap(t, i, i + 1, &["mark"]);
        }
        "finish" if t.get(i + 1).is_some_and(|x| x.quoted) => swap(t, i, i + 1, &["check"]),
        // "merge fix login into main on GitHub"
        "merge" => {
            if let Some(k) = (i + 2..stop).find(|&k| at(t, k, &["into"]) && at(t, k + 1, &["main", "master"])) {
                let pause = t[k + 1].pause;
                t.drain(k..k + 2);
                t[k - 1].pause |= pause;
            }
        }
        // "from the invoice, copy the total to B2"
        "from" => {
            let verb = (i + 2..t.len().min(i + 5)).find(|&k| t[k].is(&["copy", "take", "put"]) && t[k - 1].pause);
            if let Some(v) = verb {
                let stop = end(t, v);
                if let Some(to) = (v + 2..stop).find(|&k| t[k].is(&["to", "into", "in", "and"])).or(Some(stop)) {
                    let mut doc: Vec<Token> = t[i..v].iter().map(|x| Token { pause: false, colon: false, ..x.clone() }).collect();
                    if let (true, Some(last)) = (to == stop, doc.last_mut()) {
                        last.pause = std::mem::take(&mut t[stop - 1].pause);
                    }
                    t.splice(to..to, doc);
                    t.drain(i..v);
                }
            }
        }
        // "I need the total from the invoice in B2 of the budget"
        "i" if starts(t, i, &["i", "need", "the"]) && (i + 3..stop).any(|k| at(t, k, &["from"])) && (i + 3..stop).any(|k| at(t, k, &["in"]) && t.get(k + 1).is_some_and(|x| cell(&x.low))) => swap(t, i, i + 2, &["put"]),
        "set" | "change" => {
            // "change the value in B2 to 7"
            for w in [&["the", "value", "in"][..], &["the", "value", "of"], &["the", "content", "of"], &["the", "number", "in"]] {
                if starts(t, i + 1, w) && t.get(i + 1 + w.len()).is_some_and(|x| cell(&x.low) || x.is(&["cell"])) {
                    t.drain(i + 1..i + 1 + w.len());
                    return;
                }
            }
            // "set the phone of Ann Lee in Contacts to 555 1234"
            let to: Vec<usize> = (i + 2..stop).filter(|&k| t[k].is_to()).collect();
            let place = (i + 2..stop).find(|&k| at(t, k, &["in"]));
            if let ([to], Some(p)) = (&to[..], place) {
                if p < *to && to - p <= 4 && to + 1 < stop && !t[i..p].iter().any(|x| cell(&x.low)) {
                    let pause = std::mem::take(&mut t[stop - 1].pause);
                    let mut place: Vec<Token> = t.drain(p..*to).collect();
                    let n = place.len();
                    if let Some(last) = place.last_mut() {
                        last.pause = pause;
                    }
                    t.splice(stop - n..stop - n, place);
                }
            }
        }
        // "complete the form in Edge: first name Mia, city Berlin"
        "complete" | "fill" if t[i + 1..stop].iter().take(4).any(|x| x.is(&["form"])) => {
            if let Some(c) = (i + 2..stop).find(|&c| t[c].colon && c + 1 < t.len()) {
                t[c].colon = false;
                t.insert(c + 1, Token::word("with"));
            }
            if t[i].is(&["complete"]) && (i + 1..stop).any(|k| at(t, k, &["with"])) {
                swap(t, i, i + 1, &["fill", "in"]);
            }
        }
        _ => {}
    }
    // "fill in Mia for first name and Berlin for city"
    if at(t, i, &["fill"]) {
        let stop = end(t, i);
        let has = |any: &[&str]| t[i..stop].iter().any(|x| x.is(any));
        if has(&["for"]) && !has(&["with", "to", "as", "form"]) {
            let from = i + 1 + usize::from(at(t, i + 1, &["in", "out"]));
            let fits = (from..stop).filter(|&k| at(t, k, &["for"])).all(|k| t[k + 1..stop].iter().take(3).any(|x| BOXES.contains(&x.low.as_str())));
            if fits {
                for k in from..stop {
                    if at(t, k, &["for"]) {
                        swap(t, k, k + 1, &["as"]);
                    }
                }
                swap(t, i, from, &["enter"]);
            }
        }
    }
}

/// What the boxes of a form are called.
const BOXES: &[&str] = &["name", "city", "company", "email", "phone", "address", "street", "country", "state", "zip", "age", "username", "town"];

const DOCS: &[&str] = &["invoice", "receipt", "order", "bill", "contract", "calculator", "quote", "statement"];
const CHOOSES: &[&[&str]] = &[
    &["select"], &["choose"], &["pick"], &["highlight"], &["click", "on"], &["click"], &["find"], &["open", "the", "chat", "with"], &["open", "the", "conversation", "with"], &["go", "to", "the", "chat", "with"], &["go", "to"], &["open"],
];

/// The same words in another order: "with Notepad open, type …", "Notepad: write …", "in cell B4 type 42".
fn order(t: &mut Vec<Token>, i: usize) {
    if t[i].low == "e-mail" {
        swap(t, i, i + 1, &["email"]);
    }
    let stop = end(t, i);
    let on_off = |x: &Token| x.is(&["on", "off"]);
    let quoted = t[i..stop].iter().any(|x| x.quoted);
    // "shut Photos again"
    if stop > i + 2 && t[stop - 1].is(&["again"]) && t[i].is(&["close", "shut", "open", "quit", "exit"]) {
        t.remove(stop - 1);
        t[stop - 2].pause = true;
        return order(t, i);
    }
    // "Notepad: write "hello"", "with Notepad open, …", "using Notepad, …", "get Notepad open and …"
    let verb = |t: &[Token], k: usize| t.get(k).is_some_and(|x| x.is(VERBS) || SAME.iter().any(|(w, _)| starts(t, k, w)));
    let colon = (i..t.len().min(i + 3)).find(|&k| t[k].colon).filter(|&k| i == 0 && verb(t, k + 1) && !verb(t, i));
    if let Some(k) = colon {
        (t[k].colon, t[k].pause) = (false, true);
        t.insert(i, Token::word("open"));
        return;
    }
    if t[i].is(&["with", "using", "get", "have"]) && !quoted {
        let using = t[i].is(&["using"]);
        let last = (i + 1..t.len().min(i + 5)).find(|&k| t[k].is(&["open"]) || (using && t[k].pause));
        if let Some(k) = last.filter(|&k| k > i + 1 || using).filter(|&k| (k + 1..t.len()).find(|&n| !t[n].is(LINKS)).is_some_and(|n| verb(t, n))) {
            if t[k].is(&["open"]) {
                t.remove(k);
                t[k - 1].pause = true;
            }
            swap(t, i, i + 1, &["open"]);
            return;
        }
    }
    // "leave a note in Notepad saying …"
    if t[i].is(&["leave", "take", "jot", "make"]) && t.get(i + 1).is_some_and(article) && t.get(i + 2).is_some_and(|x| x.is(&["note"])) {
        swap(t, i, i + 1, &["create"]);
        return;
    }
    // "I want dark mode on", "toggle Bluetooth on", "Bluetooth off"
    if stop > i + 1 && on_off(&t[stop - 1]) && !quoted {
        let lead = if starts(t, i, &["i", "want"]) { 2 } else { usize::from(t[i].is(&["toggle", "flip", "have", "keep", "get"])) };
        if lead > 0 || (i == 0 && stop == t.len() && stop <= 4 && !verb(t, i)) {
            swap(t, i, i + lead, &["turn"]);
            return;
        }
    }
    if t[i].is(&["toggle", "flip"]) && !quoted && t[i + 1..stop].iter().any(on_off) {
        swap(t, i, i + 1, &["turn"]);
        return;
    }
    if t[i].is(&["shut"]) && stop > i + 1 && !t[i + 1..stop].iter().any(|x| x.is(&["down", "off", "up", "door", "doors", "window", "windows", "curtains", "blinds", "lid", "gate", "computer", "pc", "laptop", "machine", "it"])) {
        swap(t, i, i + 1, &["close"]);
        return;
    }
    // "for Ann Lee set the phone to 555 1234"
    if t[i].is(&["for"]) {
        if let Some(v) = (i + 2..t.len().min(i + 5)).find(|&k| t[k].is(&["set", "change", "update"])) {
            let stop = end(t, v);
            if let Some(to) = (v + 2..stop).find(|&k| t[k].is_to()) {
                let who: Vec<Token> = t[i..v].iter().map(|x| Token { pause: false, colon: false, ..x.clone() }).collect();
                t.splice(to..to, who);
                t.drain(i..v);
            }
        }
        return;
    }
    // "go to B2 and type 7"
    if starts(t, i, &["go", "to"]) {
        let c = i + 2 + usize::from(t.get(i + 2).is_some_and(|x| x.is(&["cell"])));
        let next = (stop..t.len()).find(|&n| !t[n].is(LINKS));
        if let Some(n) = next.filter(|&n| c + 1 == stop && t.get(c).is_some_and(|x| cell(&x.low)) && t[n].is(&["type", "write", "enter", "put"])) {
            let (over, to) = (end(t, n), Token { pause: false, colon: false, ..t[c].clone() });
            let pause = std::mem::replace(&mut t[over - 1].pause, false);
            t.splice(over..over, [Token::word("in"), Token { pause, ..to }]);
            t.drain(i..n);
            return;
        }
    }
    // "in cell B4 type 42"
    if t[i].is(&["in", "into"]) {
        let c = i + 1 + usize::from(t.get(i + 1).is_some_and(|x| x.is(&["cell"])));
        if t.get(c).is_some_and(|x| cell(&x.low)) && t.get(c + 1).is_some_and(|x| x.is(&["type", "write", "enter", "put"])) {
            let stop = end(t, c + 1);
            let pause = std::mem::replace(&mut t[stop - 1].pause, false);
            let to = Token { pause, colon: false, ..t[c].clone() };
            t.splice(stop..stop, [Token::word("in"), to]);
            t.drain(i..=c);
        }
        return;
    }
    // "make B4 42"
    if t[i].is(&["make"]) && t.get(i + 1).is_some_and(|x| cell(&x.low)) && t.get(i + 2).is_some_and(|x| x.quoted || x.low.starts_with(|c: char| c.is_ascii_digit())) {
        t.insert(i + 2, Token::word("to"));
        swap(t, i, i + 1, &["set"]);
        return;
    }
    // "get the invoice total and write it in B4". An "invoice number" stands on the order too.
    if i == 0 && t.get(3).is_some_and(|x| x.is(&["total", "sum", "amount", "price"])) && t[i].is(&["get", "take", "copy", "grab", "fetch", "read", "find", "check"]) && t.get(i + 1).is_some_and(|x| x.is(&["the"])) && t.get(i + 2).is_some_and(|x| DOCS.contains(&x.low.trim_end_matches("'s"))) {
        if let Some(k) = (i + 3..(stop + 1).min(i + 6)).find(|&k| k == stop || t[k].is(&["to", "into", "and"])).filter(|&k| k > i + 3) {
            let low = t[i + 2].low.trim_end_matches("'s").to_string();
            let pause = std::mem::take(&mut t[k - 1].pause);
            t.splice(k..k, [Token::word("from"), Token { pause, ..Token::word(&low) }]);
            t.remove(i + 2);
        }
        return;
    }
    chosen(t, i, stop);
}

/// "select old.txt and delete it", "find Ann, type "hello" and hit send": one thing is pointed at, and the next errand is about it.
fn chosen(t: &mut Vec<Token>, i: usize, stop: usize) {
    let Some(lead) = CHOOSES.iter().find(|w| starts(t, i, w)).map(|w| w.len()) else { return };
    let Some(next) = (stop..t.len()).find(|&n| !t[n].is(LINKS)) else { return };
    let from = i + lead + usize::from(t.get(i + lead).is_some_and(|x| x.is(&["the", "file"])));
    let what: Vec<Token> = t[from.min(stop)..stop].iter().map(|x| Token { pause: false, colon: false, ..x.clone() }).collect();
    if what.is_empty() || what.len() > 3 || what.iter().any(|x| x.is(&["in", "on", "for", "to", "from", "and"])) {
        return;
    }
    let it = |k: usize| t.get(k).is_some_and(|x| x.is(&["it", "that"]));
    // "open fix login and merge it"
    if t[i].is(&["open", "find", "select", "click"]) && t[next].is(&["merge"]) && it(next + 1) {
        let pause = t[next + 1].pause;
        t.splice(next + 1..next + 2, what);
        t[next + stop - from.min(stop)].pause = pause;
        t.drain(i..next);
        return;
    }
    if !t[i].is(&["go", "open"]) && t[next].is(&["delete", "remove", "trash", "erase"]) && it(next + 1) {
        let pause = t[next + 1].pause;
        t.splice(next + 1..next + 2, what);
        let last = next + stop - from.min(stop);
        t[last].pause = pause;
        t.drain(i..next);
        return;
    }
    let chat = t[..i].iter().any(|x| x.is(CHATS));
    let name = what.iter().all(|x| !x.quoted && x.text.starts_with(char::is_uppercase) && !x.is(CHATS));
    if !chat || !name {
        return;
    }
    // "send Ann … in Slack, then open WordPad and type …": a program, unless the chat itself was opened just before.
    let before = t[..i].iter().rposition(|x| !x.is(LINKS));
    let in_chat = before.is_some_and(|k| t[k].is(CHATS) && k > 0 && t[k - 1].is(&["open", "launch", "start", "to", "up", "use"]));
    if !in_chat && (t[i].is(&["open"]) || starts(t, i, &["go", "to"])) && lead <= 2 && !starts(t, i, &["go", "to", "the"]) {
        return;
    }
    if t[next].is(&["send", "message", "tell"]) && t.get(next + 1).is_some_and(|x| x.is(&["him", "her", "them"])) {
        t.splice(next + 1..next + 2, what);
        t.drain(i..next);
    } else if t[next].is(&["write", "type", "say"]) {
        let over = end(t, next);
        let after = (over..t.len()).find(|&n| !t[n].is(LINKS));
        if over > next + 1 && after.is_some_and(|n| t[n].is(&["send", "submit", "hit", "press"])) {
            let pause = std::mem::replace(&mut t[over - 1].pause, false);
            let mut to = vec![Token::word("to")];
            to.extend(what);
            if let Some(last) = to.last_mut() {
                last.pause = pause;
            }
            t.splice(over..over, to);
            swap(t, next, next + 1, &["write"]);
            t.drain(i..next);
        }
    }
}

fn one(t: &mut Vec<Token>, i: usize) {
    // "with subject Lunch, text See you": the parts of a mail are no errands.
    let mail = t[..i].iter().any(|x| x.is(&["subject"]));
    for (words, stands) in SAME {
        if starts(t, i, words) && t.len() > i + words.len() && (!stands.is_empty() || t[i + words.len()].is(VERBS) || SAME.iter().any(|(w, s)| !s.is_empty() && starts(t, i + words.len(), w))) {
            // "Mail" may be the program, "the update" a thing.
            let next = &t[i + words.len()];
            let deed = match words[0] {
                "mail" => next.quoted || next.low.contains('@') || next.is_to() || next.text.starts_with(char::is_uppercase),
                // A file, not "wipe the disk" and not the folder "Bin"
                "wipe" | "bin" | "dump" | "ditch" | "erase" => t[i + 1..end(t, i)].iter().any(|x| x.quoted || x.low.trim_matches('.').contains('.')),
                "punch" => next.quoted || next.low.starts_with(|c: char| c.is_ascii_digit()) || next.is(&["in"]),
                "schedule" => next.quoted,
                // "kill Notepad" closes it.
                "kill" => t[i + 1..end(t, i)].iter().any(|x| x.is(&["mode"])),
                "update" | "store" => t[i + 1..end(t, i)].iter().any(|x| x.is(&["to", "as"])),
                _ => true,
            };
            if !deed {
                break;
            }
            swap(t, i, i + words.len(), stands);
            if t.get(i).is_none_or(|x| x.quoted) {
                return;
            }
            break;
        }
    }
    small(t, i);
    let stop = end(t, i);
    let find = |t: &[Token], any: &[&str]| (i + 1..stop.min(t.len())).find(|&k| t[k].is(any));
    let article = |x: &Token| x.is(&["a", "an", "the", "some"]);
    if t[i].is(&["put", "enter", "type", "write", "add"]) && value_of(t, i, stop) {
        return;
    }
    let stop = end(t, i);
    if made_thing(t, i, stop) || to_somebody(t, i, stop) {
        return;
    }
    let stop = end(t, i);
    if other(t, i, stop) {
        return;
    }
    match t[i].low.as_str() {
        // "grab the total off the receipt", "pull the due date out of the order"
        "take" | "copy" | "read" | "pull" => {
            // "take whatever the calculator shows"
            if starts(t, i + 1, &["whatever"]) && stop > i + 3 && t[stop - 1].is(&["shows", "says", "displays"]) {
                let pause = t[stop - 1].pause;
                t.remove(stop - 1);
                t[stop - 2].pause |= pause;
                swap(t, i, i + 2, &["take", "the", "result", "from"]);
                return;
            }
            if let Some(k) = find(t, &["off", "out"]).filter(|&k| k > i + 1 && k + 1 < stop && (t[k].is(&["off"]) || t[k + 1].is(&["of"]))) {
                let of = usize::from(t[k].is(&["out"]) && t[k + 1].is(&["of"]));
                swap(t, k, k + 1 + of, &["from"]);
            }
            // "Read the mail from Anna out loud" carries nothing anywhere.
            let goes_on = (end(t, i)..t.len()).find(|&n| !t[n].is(LINKS)).is_some_and(|n| t[n].is(PICKS_UP));
            if t[i].is(&["read", "pull"]) && goes_on && find(t, &["from"]).is_some_and(|k| k > i + 1) {
                swap(t, i, i + 1, &["take"]);
            }
        }
        // "switch wifi back on"
        "switch" | "turn" => {
            if let Some(k) = find(t, &["back"]).filter(|&k| k > i && t.get(k + 1).is_some_and(|x| x.is(&["on", "off"]))) {
                swap(t, k, k + 1, &[]);
            }
        }
        // "shut the Notepad window"
        "shut" if t[i + 1..stop].iter().any(|x| x.is(&["window", "app", "program", "tab"])) => swap(t, i, i + 1, &["close"]),
        // "bring the total from the invoice over to B4"
        "bring" => {
            let to = |x: &Token| x.is(&["to", "into", "in"]);
            if let Some(k) = find(t, &["over"]).filter(|&k| t.get(k + 1).is_some_and(to)) {
                swap(t, k, k + 1, &[]);
            }
            if find(t, &["from"]).is_some_and(|k| (k + 1..stop.min(t.len())).any(|n| to(&t[n]) && t.get(n + 1).is_some_and(|x| cell(&x.low)))) {
                swap(t, i, i + 1, &["copy"]);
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
            let whatsapp = t[i].is(&["whatsapp"]);
            swap(t, i, i + 1, &["message"]);
            one(t, i);
            let says = (i + 2..end(t, i)).find(|&k| t[k].is(SAYS));
            if let Some(k) = says.filter(|&k| whatsapp && !t[i..k].iter().any(|x| x.is(&["in", "on"]))) {
                t.splice(k..k, [Token::word("in"), Token::word("whatsapp")]);
            }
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
// "move notes.txt to the recycle bin"
        "move" | "put" | "send" if !t[i].is(&["send"]) || t[i + 1..stop].iter().any(|x| x.is(&["bin", "trash", "rubbish"])) => {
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
            // "message Ann Lee I am here on Teams"
            let own = |x: &Token| !x.quoted && x.is(PRONOUNS) && !x.is(&["the", "my", "our"]);
            if t[i].is(&["message", "tell"]) && find(t, &["that", "saying"]).is_none() {
                if let Some(k) = (i + 2..stop.min(i + 4)).find(|&k| own(&t[k])).filter(|&k| k + 1 < stop && !t[i + 1..k].iter().any(|x| x.quoted || x.pause || x.is(&["in", "on"]))) {
                    t.insert(k, Token::word("that"));
                    return;
                }
            }
            // "tell Anna lunch is ready"
            let plain_text = |x: &Token| !x.quoted && !x.is(&["in", "on", "via", "about", "to", "that", "and", "saying", "a", "an", "with"]) && (!x.text.starts_with(char::is_uppercase) || x.is(PRONOUNS));
            if t[i].is(&["tell"]) && find(t, &["that", "saying"]).is_none() && i + 3 < stop && t[i + 1].text.starts_with(char::is_uppercase) && plain_text(&t[i + 2]) {
                t.insert(i + 2, Token::word("that"));
                return;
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
                // "let Anna know in Teams that …"
                let place = t.get(k + 1).is_some_and(|x| x.is(&["in", "on"])) && t.get(k + 3).is_some_and(|x| x.is(SAYS));
                let that = t.get(k + 1).is_some_and(|x| x.is(SAYS));
                swap(t, k, k + 1 + usize::from(that), if place { &[] } else { &["that"] });
                swap(t, i, i + 1, &["tell"]);
            }
        }
        "reply" | "respond" | "answer" if t.get(i + 1).is_some_and(Token::is_to) && find(t, &["in", "on"]).is_some() => {
            if let Some(k) = find(t, &["with", "that", "saying"]) {
                swap(t, k, k + 1, &["saying"]);
                swap(t, i, i + 2, &["message"]);
            }
        }
        // "mark buy milk done", "cross buy milk off"
        "mark" if find(t, &["as"]).is_none() => {
            if let Some(k) = find(t, DONE).filter(|&k| k > i + 1 && (k + 1 == stop || t[k + 1].is(&["in", "on"]))) {
                t.insert(k, Token::word("as"));
            }
        }
        // "check the total on the invoice and enter it in B4"
        "check" if find(t, &["on", "in"]).is_some_and(|k| k > i + 1 && k + 1 < stop) && (stop..t.len()).find(|&n| !t[n].is(LINKS)).is_some_and(|n| t[n].is(PICKS_UP) && t.get(n + 1).is_some_and(|x| x.is(&["it", "that"]))) => {
            if let Some(k) = find(t, &["on", "in"]) {
                swap(t, k, k + 1, &["from"]);
                swap(t, i, i + 1, &["take"]);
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
    if t[i].is(&["add"]) {
        // "add the total of the invoice to B4"
        let Some(to) = (i + 2..stop).find(|&k| t[k].is_to() && t.get(k + 1).is_some_and(|x| cell(&x.low))) else { return false };
        swap(t, i, i + 1, &["put"]);
        swap(t, to, to + 1, &["into"]);
    }
    const SUMS: &[&str] = &["total", "sum", "amount", "price"];
    if !t.get(i + 1).is_some_and(|x| x.is(&["the"])) || t[i..stop].iter().any(|x| x.quoted || x.is(&["from"])) {
        return false;
    }
    let Some(into) = (i + 2..stop).find(|&k| t[k].is(&["in", "into"])) else { return false };
    if let Some(of) = (i + 3..into).find(|&k| t[k].is(&["of", "on"])).filter(|&k| k + 1 < into && !t[i..k].iter().any(|x| x.is(&["is", "are", "was", "were", "has", "have"]))) {
        swap(t, of, of + 1, &["from"]);
        true
    } else if into == i + 4 && t[i + 3].is(SUMS) {
        // the invoice total → the total from the invoice
        let mut source = t.remove(i + 2);
        source.low = source.low.trim_end_matches("'s").to_string();
        source.text = source.text.trim_end_matches("'s").trim_end_matches("’s").to_string();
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

pub(crate) const CHATS: &[&str] = &["slack", "teams", "whatsapp", "discord", "telegram", "signal", "skype", "messenger", "outlook", "gmail", "thunderbird"];
const PARTS: &[&str] = &["subject", "body", "text", "message", "title"];

fn article(t: &Token) -> bool {
    t.is(&["a", "an", "the", "my", "new", "some"])
}

/// Mails and messages in other words. `true`: nothing else has to look at this errand.
fn to_somebody(t: &mut Vec<Token>, i: usize, stop: usize) -> bool {
    let first = |t: &[Token], from: usize, any: &[&str]| (from..stop.min(t.len())).find(|&k| t[k].is(any));
    // "say hi to Anna in Slack"
    if t[i].is(&["say"]) {
        let Some(to) = first(t, i + 1, &["to"]).filter(|&k| k > i + 1 && k + 1 < stop) else { return false };
        let pause = t[stop - 1].pause;
        let mut text: Vec<Token> = t.drain(i + 1..to).collect();
        t.remove(i + 1);
        let at = stop - (to - i);
        t[at - 1].pause = false;
        if let Some(last) = text.last_mut() {
            last.pause = pause;
        }
        text.insert(0, Token::word("saying"));
        t.splice(at..at, text);
        swap(t, i, i + 1, &["message"]);
        return true;
    }
    // "write I am in the train in WhatsApp to Papa": where it goes, and then to whom.
    if t[i].is(&["write", "type", "send"]) && !t[i + 1..stop.min(t.len())].iter().any(|x| x.is(SAYS) || x.is(PARTS)) {
        let k = (i + 2..stop).rev().find(|&k| t[k].is(&["in", "on"]) && t.get(k + 1).is_some_and(|x| x.is(CHATS)) && t.get(k + 2).is_some_and(Token::is_to));
        if let Some(k) = k.filter(|&k| (k + 4..=k + 6).contains(&stop) && !t[i + 1].is(&["it", "them", "that", "this", "a", "an"])) {
            let pause = t[stop - 1].pause;
            let mut who: Vec<Token> = t.drain(k..stop).collect();
            let place: Vec<Token> = who.drain(..3).take(2).collect();
            let mut text: Vec<Token> = t.drain(i + 1..k).collect();
            who.iter_mut().for_each(|x| x.pause = false);
            if let Some(last) = text.last_mut() {
                last.pause = pause;
            }
            let all = who.into_iter().chain(place.into_iter().map(|x| Token { pause: false, ..x })).chain([Token::word("saying")]).chain(text);
            t.splice(i + 1..i + 1, all);
            swap(t, i, i + 1, &["message"]);
            return true;
        }
    }
    if !t[i].is(&["send", "email", "write", "message"]) {
        return false;
    }
    // "open Teams and write Ann that I'm late"
    if t[i].is(&["write"]) && t.get(i + 1).is_some_and(|x| !x.quoted && x.text.starts_with(char::is_uppercase)) && first(t, i + 2, SAYS).is_some_and(|k| k <= i + 3) && t[..i].iter().any(|x| x.is(CHATS)) {
        swap(t, i, i + 1, &["message"]);
        return false;
    }
    // "send Ann the following message: I'm late"
    if let Some(k) = first(t, i + 1, &["following"]) {
        t.remove(k);
        return to_somebody(t, i, stop - 1);
    }
    // "email ann@example.com see you at ten": what follows the address is the text.
    if let Some(k) = (i + 1..stop.min(i + 3)).find(|&k| t[k].low.contains('@')).filter(|&k| t[i].is(&["email", "message"]) && !t[k].pause && !t[k].colon && k + 1 < stop) {
        let goes_on = ["in", "on", "via", "using", "through", "with", "about", "saying", "that", "and", "the", "a", "an", "to", "from", "subject", "text", "body", "message"];
        if !t[k + 1].quoted && !t[k + 1].is(&goes_on) {
            t.insert(k + 1, Token::word("saying"));
            return false;
        }
    }
    // "write "lunch is ready" to Anna in Slack"
    if t[i].is(&["write"]) && t.get(i + 1).is_some_and(|x| x.quoted) && t.get(i + 2).is_some_and(Token::is_to) && (i + 4..stop).any(|k| t[k].is(CHATS) && t[k - 1].is(&["in", "on"])) {
        swap(t, i, i + 1, &["send"]);
        return true;
    }
    // "write lunch is ready to Anna in Slack", "send Anna lunch is ready on WhatsApp"
    let name = |x: &Token| !x.quoted && x.text.starts_with(char::is_uppercase) && !x.is(PRONOUNS) && !x.is(CHATS);
    let chat = (i + 3..stop).rev().find(|&k| t[k].is(CHATS) && t[k - 1].is(&["in", "on"])).filter(|&k| k + 1 >= stop);
    if let Some(k) = chat.filter(|&k| !t[i + 1..k].iter().any(|x| x.quoted || x.colon || x.is(SAYS) || x.is(PARTS) || super::sentence::extension(&x.text))) {
        let to = (i + 2..k - 1).rev().find(|&n| t[n].is_to()).filter(|&n| n + 3 >= k - 1 && n + 1 < k - 1 && t[n + 1..k - 1].iter().all(name));
        let verbs = ["is", "are", "was", "were", "will", "has", "had", "can", "could", "would", "should"];
        if let Some(to) = to.filter(|&to| t[i].is(&["write"]) && !t[i + 1].is(&["it", "them", "that", "this", "to"]) && (!article(&t[i + 1]) || t[i + 2..to].iter().any(|x| x.is(&verbs)))) {
            let text = t[i + 1..to].iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ");
            t.splice(i + 1..to, [Token { quoted: true, text, ..Token::word("") }]);
            swap(t, i, i + 1, &["send"]);
            return true;
        }
        let text = &t[(i + 2).min(k - 1)..k - 1];
        let thing = text.first().is_some_and(|x| article(x) || x.is(&["it", "them", "this", "that", "these", "those", "to", "our", "your", "and", "from"]) || name(x));
        // "with subject Report and message Hello dear friends in Outlook": still the same mail.
        let of_a_mail = t[i].is(&["message"]) && t[..i].iter().rposition(|x| x.is(&["subject"])).is_some_and(|s| !t[s..i].iter().any(|x| x.is(&["then", "message", "text", "body", "saying"])));
        if !of_a_mail && t[i].is(&["send", "message"]) && name(&t[i + 1]) && !t[i + 1].pause && text.len() > 1 && !text.windows(2).any(|x| x[0].is_to() && name(&x[1])) && (!thing || text.iter().skip(1).any(|x| x.is(&verbs))) {
            t.insert(i + 2, Token::word("saying"));
            swap(t, i, i + 1, &["message"]);
            return true;
        }
    }
    // "open Teams and send Mr Iyer good morning": the chat was opened, and the words behind the name are the message.
    // Not "… with subject Lunch and message Hello world", which is a part of a mail.
    let in_a_mail = t[i].is(&["message"]) && t[..i].iter().any(|x| x.is(&["subject"]) || x.low.contains('@'));
    if !in_a_mail && t[i].is(&["send", "message"]) && chat.is_none() && t[..i].iter().any(|x| x.is(CHATS)) && !t[i + 1..stop].iter().any(|x| x.quoted || x.colon || x.is(SAYS) || x.is(PARTS) || x.is(CHATS) || x.is_to() || super::sentence::extension(&x.text)) {
        let to = (i + 1..stop).take_while(|&k| name(&t[k])).count();
        let text = &t[i + 1 + to..stop];
        let thing = text.first().is_none_or(|x| article(x) || x.is(&["it", "them", "this", "that", "these", "those", "our", "your", "and", "from", "in", "on", "via", "about", "his", "her", "their"]));
        if (1..=3).contains(&to) && !thing && !t[i + to].pause {
            t.insert(i + 1 + to, Token::word("saying"));
            swap(t, i, i + 1, &["message"]);
            return true;
        }
    }
    // "a Slack message to Anna", "a WhatsApp to Anna": where it goes comes before what it says.
    if let Some(k) = (i + 1..stop.min(i + 5)).find(|&k| article(&t[k]) && t.get(k + 1).is_some_and(|x| x.is(CHATS))) {
        let noun = t.get(k + 2).is_some_and(|x| x.is(&["message", "mail", "email", "note"]));
        if noun || t.get(k + 2).is_some_and(Token::is_to) {
            let app = t.remove(k + 1);
            if !noun {
                t.insert(k + 1, Token::word("message"));
            }
            let end = stop - usize::from(noun);
            let says = (k + 2..end).find(|&n| t[n].quoted || t[n].is(&["saying", "that", "with"]) || t[n - 1].colon).unwrap_or(end);
            let pause = std::mem::take(&mut t[says - 1].pause);
            let colon = std::mem::take(&mut t[says - 1].colon);
            t.splice(says..says, [Token::word("in"), Token { pause, colon, ..app }]);
        }
        return false;
    }
    // "write in Slack to Anna that …"
    if t[i].is(&["write"]) && t.get(i + 1).is_some_and(|x| x.is(&["in", "on"])) && t.get(i + 3).is_some_and(Token::is_to) && i + 4 < stop {
        let place: Vec<Token> = t.drain(i + 1..i + 3).collect();
        swap(t, i, i + 2, &["message"]);
        let says = (i + 1..stop - 3).find(|&n| t[n].quoted || t[n].is(SAYS) || t[n - 1].colon).unwrap_or(stop - 3);
        t.splice(says..says, place);
        return false;
    }
    // "titled Lunch that says pizza at noon", "with "Lunch" as the subject and "Pizza" as the text"
    for k in i + 1..stop.min(t.len()) {
        if t[k].quoted && t.get(k + 1).is_some_and(|x| x.is(&["as"])) {
            let the = usize::from(t.get(k + 2).is_some_and(article));
            if t.get(k + 2 + the).is_some_and(|x| x.is(PARTS)) && k + 2 + the < stop {
                let pause = t[k + 2 + the].pause;
                let part = if t[k + 2 + the].is(&["title"]) { Token::word("subject") } else { Token::word(&t[k + 2 + the].low.clone()) };
                let text = Token { pause, ..t[k].clone() };
                t.splice(k..k + 3 + the, [part, text]);
                return to_somebody(t, i, stop - 1 - the);
            }
        }
        if t[k].is(&["titled"]) {
            swap(t, k, k + 1, &["with", "subject"]);
            return to_somebody(t, i, stop + 1);
        }
        if k + 1 < stop && t[k].is(&["that", "which"]) && t[k + 1].is(&["says", "reads"]) {
            swap(t, k, k + 2, &["saying"]);
            return to_somebody(t, i, stop - 1);
        }
        // "email Tom about Lunch: pizza at noon"
        if t[k].is(&["about"]) && !t[i + 1..k].iter().any(|x| x.quoted || x.is(PARTS) || x.is(SAYS)) {
            if let Some(c) = (k + 1..stop).find(|&c| t[c].colon && c + 1 < stop) {
                t.insert(c + 1, Token::word("saying"));
                swap(t, k, k + 1, &["with", "subject"]);
                return false;
            }
        }
        // ""see you soon" from Outlook"
        if t[k].is(&["from"]) && t[k - 1].quoted && k + 2 >= stop.min(t.len()) {
            swap(t, k, k + 1, &["in"]);
        }
    }
    false
}

/// "Create a task called …", "make an appointment "Yoga" in the calendar", "start a new note in Obsidian saying …".
fn made_thing(t: &mut Vec<Token>, i: usize, stop: usize) -> bool {
    if !t[i].is(&["create", "make", "add", "put", "start", "write", "schedule", "book", "open"]) {
        return false;
    }
    let mut k = i + 1;
    while k < stop && article(&t[k]) {
        k += 1;
    }
    if k == i + 1 || k >= stop {
        return false;
    }
    let task = t[k].is(&["task", "todo", "to do", "reminder"]);
    let event = t[k].is(&["event", "appointment", "meeting", "entry"]);
    let page = t[k].is(&["note", "document", "page"]);
    if !(task || event || page) || (page && t[i].is(&["add", "put", "schedule", "book"])) || ((task || event) && t[i].is(&["write", "open", "start"])) {
        return false;
    }
    let mut rest: Vec<Token> = t[k + 1..stop].to_vec();
    let pause = rest.last().is_some_and(|x| x.pause);
    // "in Todoist", at the beginning or at the end
    let mut place: Vec<Token> = Vec::new();
    let into = |x: &Token| x.is(&["in", "into", "to", "on"]);
    if rest.first().is_some_and(into) {
        let end = rest.iter().position(|x| x.quoted || x.is(&["called", "named", "titled", "saying", "with", "that"])).unwrap_or(rest.len());
        let colon = rest.iter().take(end).position(|x| x.colon).map_or(end, |c| c + 1);
        place = rest.drain(..end.min(colon)).skip(1).collect();
    } else if let Some(p) = rest.iter().rposition(into).filter(|&p| p > 0 && rest.len() - p <= 4 && (rest[p - 1].quoted || rest[p].is(&["in", "to", "into"]))) {
        place = rest.drain(p..).skip(1).collect();
    }
    let lead: &[&[&str]] = &[&["with", "the", "title"], &["with", "title"], &["with", "the", "text"], &["with", "the", "name"], &["that", "says"], &["called"], &["named"], &["titled"], &["saying"], &["with"], &["to"]];
    let Some(n) = rest.first().and_then(|x| if x.quoted { Some(0) } else { lead.iter().find(|w| starts(&rest, 0, w)).map(|w| w.len()) }).or((!place.is_empty() && place.last().is_some_and(|x| x.colon)).then_some(0)) else {
        return false;
    };
    rest.drain(..n);
    if rest.is_empty() || (n == 1 && t[k + 1].is(&["with"]) && !rest[0].quoted) {
        return false;
    }
    let mut where_to: Vec<Token> = Vec::new();
    if event {
        // ", location Room 4", "and the location "Room 4"", "at Room 4" stays unread.
        if let Some(l) = rest.iter().position(|x| x.is(&["location", "place"])).filter(|&l| l > 0 && l + 1 < rest.len()) {
            where_to = rest.split_off(l).split_off(1);
            while rest.last().is_some_and(|x| x.is(&["and", "with", "the"])) {
                rest.pop();
            }
        }
        // A day or a time: not read, so not claimed either.
        if rest.iter().chain(&where_to).any(|x| x.is(&["on", "at", "from", "tomorrow", "today", "next", "every"])) {
            return false;
        }
    }
    let quote = |x: &[Token]| Token { quoted: true, pause: false, colon: false, ..Token::word(&x.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ")) };
    let mut out = if event { vec![Token::word("enter"), quote(&rest), Token::word("in"), Token::word("title")] } else { vec![Token::word(if task { "add" } else { "write" }), quote(&rest)] };
    if !where_to.is_empty() {
        out.extend([Token::word("and"), quote(&where_to), Token::word("in"), Token::word("location")]);
    }
    let tidy = |mut p: Vec<Token>| {
        p.iter_mut().for_each(|x| (x.pause, x.colon) = (false, false));
        p
    };
    if event && !place.is_empty() {
        let mut head = vec![Token::word("open")];
        head.extend(tidy(place));
        head.push(Token::word("and"));
        head.extend(out);
        out = head;
    } else if !place.is_empty() {
        out.push(Token::word(if task { "to" } else { "in" }));
        out.extend(tidy(place));
    }
    // An event is only there once it is saved.
    let next = (stop..t.len()).find(|&n| !t[n].is(LINKS));
    if event && !next.is_some_and(|n| t[n].is(&["save"])) {
        out.extend([Token::word("and"), Token::word("save"), Token::word("it")]);
    }
    if let Some(last) = out.last_mut() {
        last.pause = pause;
    }
    t.splice(i..stop, out);
    true
}

fn other(t: &mut Vec<Token>, i: usize, stop: usize) -> bool {
    let first = |t: &[Token], any: &[&str]| (i + 1..stop.min(t.len())).find(|&k| t[k].is(any));
    // "use Slack to tell Anna …"
    if t[i].is(&["use"]) {
        if let Some(k) = first(t, &["to"]).filter(|&k| k > i + 1 && k <= i + 4 && t.get(k + 1).is_some_and(|x| x.is(VERBS))) {
            swap(t, k, k + 1, &["and"]);
            swap(t, i, i + 1, &["open"]);
        }
        return true;
    }
    // "Bluetooth should be on"
    if let Some(k) = first(t, &["should"]).filter(|&k| k <= i + 3 && starts(t, k + 1, &["be"]) && t.get(k + 2).is_some_and(|x| x.is(&["on", "off"]))) {
        swap(t, k, k + 2, &[]);
        if !t[i].is(&["turn"]) {
            t.insert(i, Token::word("turn"));
        }
        return true;
    }
    // "buy milk is done, tick it in Todoist"
    if let Some(k) = first(t, &["is"]).filter(|&k| k > i + 1 && k + 2 == stop && t[k + 1].is(DONE)) {
        let next = (stop..t.len()).find(|&n| !t[n].is(LINKS)).filter(|&n| t[n].is(&["tick", "check", "mark"]) && t.get(n + 1).is_some_and(|x| x.is(&["it"])));
        if let Some(n) = next {
            let to = n + 2 + usize::from(t.get(n + 2).is_some_and(|x| x.is(&["off"])));
            t[k + 1].pause = false;
            swap(t, stop, to, &[]);
            swap(t, k, k + 1, &["as"]);
            t.insert(i, Token::word("mark"));
            return true;
        }
    }
    let on_off = |x: &Token| x.is(&["on", "off"]);
    match t[i].low.as_str() {
        // "set Bluetooth on"
        "set" if first(t, &["to", "as"]).is_none() && stop > i + 2 && on_off(&t[stop - 1]) => swap(t, i, i + 1, &["turn"]),
        // "change B4 in the budget to 12"
        "set" | "change" | "fill" => {
            let (Some(p), Some(to)) = (first(t, &["in", "of"]), first(t, if t[i].is(&["fill"]) { &["with"] } else { &["to"] })) else { return false };
            if p <= i + 1 || p + 1 >= to || to + 1 >= stop || t[i + 1..stop].iter().filter(|x| x.is_to()).count() > 1 || !cell(&t[p - 1].low) {
                return false;
            }
            let pause = std::mem::take(&mut t[stop - 1].pause);
            let mut place: Vec<Token> = t.drain(p..to).collect();
            place[0] = Token::word("in");
            if let Some(last) = place.last_mut() {
                last.pause = pause;
            }
            t.splice(stop - (to - p)..stop - (to - p), place);
        }
        // "append "bye" to the note in Obsidian"
        "add" if t.get(i + 1).is_some_and(|x| x.quoted) && t.get(i + 2).is_some_and(Token::is_to) => {
            let k = i + 3 + usize::from(t.get(i + 3).is_some_and(article));
            if !t.get(k).is_some_and(|x| x.is(&["note", "document", "page", "file", "text"])) || !t.get(k + 1).is_some_and(|x| x.is(&["in", "on"])) || k + 2 >= stop {
                return false;
            }
            swap(t, i + 2, k + 1, &[]);
            swap(t, i, i + 1, &["write"]);
        }
        // "take buy milk off my list"
        "take" => {
            let Some(k) = first(t, &["off"]).filter(|&k| k > i + 1 && (k + 1..stop.min(k + 5)).any(|n| t[n].is(&["list"]))) else { return false };
            swap(t, k, k + 1, &["from"]);
            swap(t, i, i + 1, &["delete"]);
        }
        "complete" => {
            let Some(k) = (i + 1..=stop).find(|&k| k == stop || t[k].is(&["in", "on"])).filter(|&k| k > i + 1 && !t[i + 1..k].iter().any(|x| x.is(&["form", "order", "purchase", "payment", "setup"]))) else { return false };
            let pause = std::mem::take(&mut t[k - 1].pause);
            t.splice(k..k, [Token::word("as"), Token { pause, ..Token::word("done") }]);
            swap(t, i, i + 1, &["mark"]);
        }
        // "name it plan.txt", "call the file plan.txt"
        "name" | "call" => {
            let n = if t.get(i + 1).is_some_and(|x| x.is(&["it"])) { 2 } else if starts(t, i + 1, &["the", "file"]) || starts(t, i + 1, &["the", "document"]) || starts(t, i + 1, &["the", "note"]) { 3 } else { return false };
            if i + n >= stop {
                return false;
            }
            swap(t, i, i + n, &["save", "it", "as"]);
            // "… and save it" is the same saving.
            let end = stop + 3 - n;
            let next = (end..t.len()).find(|&n| !t[n].is(LINKS)).filter(|&n| t[n].is(&["save"]));
            if let Some(next) = next {
                let over = (next + 1..t.len()).find(|&n| !t[n].is(&["it", "the", "file", "document"])).unwrap_or(t.len());
                let last = (next..over).rfind(|&n| t[n].pause).map_or(over, |_| over);
                if over == t.len() || t[over].is(LINKS) || t[over - 1].pause {
                    swap(t, end, last, &[]);
                    t[end - 1].pause = true;
                }
            }
        }
        "save" => {
            for w in [&["with", "the", "name"][..], &["by", "the", "name"], &["with", "name"]] {
                if let Some(k) = (i + 1..stop).find(|&k| starts(t, k, w)).filter(|&k| k + w.len() < stop) {
                    swap(t, k, k + w.len(), &["as"]);
                    return true;
                }
            }
            return false;
        }
        // "find lamps on Amazon"
        "find" if t.get(i + 1).is_some_and(|x| !x.is(&["the", "my", "a", "an", "out", "it"])) => {
            let next = (stop..t.len()).find(|&n| !t[n].is(LINKS));
            if first(t, &["on"]).is_none_or(|k| k == i + 1 || k + 3 < stop) || next.is_some_and(|n| t[n].is(PICKS_UP)) {
                return false;
            }
            swap(t, i, i + 1, &["search", "for"]);
        }
        // "turn off the computer"
        "turn" | "power" | "switch" | "shut" if t[i + 1..stop].iter().any(|x| x.is(&["computer", "pc", "laptop", "machine"])) && first(t, &["off"]).is_some() && t[i + 1..stop].iter().all(|x| x.is(&["off", "the", "my", "this", "computer", "pc", "laptop", "machine", "now"])) => {
            swap(t, i, stop, &["shut", "down", "the", "computer"]);
        }
        "type" | "enter" | "put" | "write" => {
            // "type lamps into the search box on Amazon and press Enter"
            if let Some(k) = (i + 2..stop).find(|&k| t[k].is(&["in", "into"]) && (starts(t, k + 1, &["the", "search"]) || starts(t, k + 1, &["search"]))) {
                let mut to = k + 1 + usize::from(t[k + 1].is(&["the"])) + 1;
                if t.get(to).is_some_and(|x| x.is(&["box", "bar", "field"])) {
                    to += 1;
                    let enter = (stop..t.len().min(stop + 3)).find(|&n| t[n].is(&["press", "hit"]) && t.get(n + 1).is_some_and(|x| x.is(&["enter", "return", "search"])));
                    if let Some(n) = enter {
                        swap(t, stop, n + 2, &[]);
                        if t.get(stop).is_some() {
                            t[stop - 1].pause = true;
                        }
                        swap(t, k, to, &[]);
                        swap(t, i, i + 1, &["search", "for"]);
                        return true;
                    }
                }
            }
            // "write "hello" at the end of the document in Word"
            let end = (i + 2..stop).find(|&k| starts(t, k, &["at", "the", "end"]) || starts(t, k, &["at", "the", "bottom"]));
            let Some(k) = end.filter(|&k| t[k - 1].quoted) else { return false };
            let to = (k + 3..stop).find(|&n| t[n].is(&["in", "on"])).unwrap_or(stop);
            swap(t, k, to, &[]);
        }
        _ => return false,
    }
    true
}

/// Words that say nothing: "the number 12", "cell B4", "the words buy milk"; and other names for saving.
fn small(t: &mut Vec<Token>, i: usize) {
    const INPUT: &[&str] = &["put", "enter", "type", "write", "set", "fill", "change"];
    let here = |t: &[Token], k: usize, any: &[&str]| t.get(k).is_some_and(|x| x.is(any));
    // "store it under plan.txt", "keep it as plan.txt", "saving it as plan.txt"
    if here(t, i, &["store", "keep", "saving", "save"]) && here(t, i + 1, &["it", "that", "this"]) && here(t, i + 2, &["as", "under"]) {
        swap(t, i, i + 3, &["save", "it", "as"]);
        return;
    }
    if here(t, i, &["save"]) && (here(t, i + 1, &["your", "my"]) && here(t, i + 2, &["work"])) {
        swap(t, i, i + 3, &["save"]);
        return;
    }
    // "write the following in Notepad: buy milk"
    if here(t, i, &["write", "type", "enter"]) && here(t, i + 1, &["the"]) && here(t, i + 2, &["following"]) {
        let stop = end(t, i);
        if let Some(c) = (i + 2..stop).find(|&c| t[c].colon && c + 1 < stop) {
            let pause = std::mem::take(&mut t[stop - 1].pause);
            let mut place: Vec<Token> = t.drain(i + 1..=c).skip(2).collect();
            if let Some(last) = place.last_mut() {
                (last.pause, last.colon) = (pause, false);
            } else {
                t[stop - 3 - 1].pause = pause;
            }
            let at = stop - (c - i);
            t.splice(at..at, place);
        }
        return;
    }
    // "press Ctrl S"
    if here(t, i, &["press", "hit"]) && here(t, i + 1, &["ctrl", "control"]) && t.get(i + 2).is_some_and(|x| !x.quoted && x.low.chars().count() == 1) {
        let key = format!("ctrl+{}", t[i + 2].low);
        swap(t, i + 1, i + 3, &[&key]);
        return;
    }
    if !here(t, i, INPUT) {
        return;
    }
    let mut k = i + 1;
    while k < end(t, i) {
        let number = |x: Option<&Token>| x.is_some_and(|x| !x.quoted && x.low.starts_with(|c: char| c.is_ascii_digit()));
        if here(t, k, &["cell"]) && t.get(k + 1).is_some_and(|x| cell(&x.low)) {
            swap(t, k, k + 1, &[]);
        } else if k == i + 1 && here(t, k, &["the"]) && here(t, k + 1, &["number", "value"]) && number(t.get(k + 2)) {
            swap(t, k, k + 2, &[]);
        } else if k == i + 1 && here(t, k, &["a", "an"]) && number(t.get(k + 1)) && here(t, k + 2, &["in", "into"]) {
            swap(t, k, k + 1, &[]);
        } else if k == i + 1 && here(t, k, &["the"]) && here(t, k + 1, &["words", "word"]) && k + 2 < end(t, i) && !here(t, k + 2, &["in", "into"]) {
            swap(t, k, k + 2, &[]);
        } else if here(t, k, &["under"]) && t.get(k + 1).is_some_and(|x| cell(&x.low)) {
            swap(t, k, k + 1, &["in"]);
        }
        k += 1;
    }
}
