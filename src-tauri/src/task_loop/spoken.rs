//! How people speak and paste: "open notepad write milk save it as shopping", "1. open Notepad 2. write hello",
//! "once Word is open type hello". Here such a sentence gets the pauses and links that `sentence` looks for.
//!
//! A word is only taken out, or a pause put in, where nothing else can be meant: everything here could also stand in a
//! text the owner dictates.

use super::sentence::{cell, Token, LINKS, OTHER_VERBS, VERBS};

const SOUNDS: &[&str] = &["um", "uh", "uhm", "erm", "umm", "uhh"];
const OPENS: &[&str] = &["open", "launch", "start"];
const WRITES: &[&str] = &["write", "type", "put", "enter", "add"];
/// What can follow the name of a program without a word in between.
const GOES_ON: &[&str] = &["write", "type", "put", "enter", "add", "save", "delete", "send", "create", "turn", "click"];

fn pause(t: &mut [Token], before: usize) {
    if let Some(last) = before.checked_sub(1).and_then(|i| t.get_mut(i)) {
        last.pause = true;
    }
}

fn at(t: &[Token], i: usize, any: &[&str]) -> bool {
    t.get(i).is_some_and(|x| x.is(any))
}

fn starts(t: &[Token], i: usize, words: &[&str]) -> bool {
    words.iter().enumerate().all(|(k, w)| at(t, i + k, &[w]))
}

fn begins(t: &[Token], i: usize) -> bool {
    i == 0 || t[i - 1].pause || t[i - 1].is(LINKS)
}

pub(crate) fn plain(mut t: Vec<Token>) -> Vec<Token> {
    arrows(&mut t);
    numbers(&mut t);
    for i in (0..t.len()).rev() {
        if t[i].is(SOUNDS) && t.len() > 1 {
            let paused = t.remove(i).pause;
            // "and, um, write": the comma goes with it. "write hello, um, then": it stays.
            if paused && i > 0 && !t[i - 1].is(LINKS) {
                pause(&mut t, i);
            }
        } else if t[i].is(&["pls", "plz"]) && (begins(&t, i) || i + 1 == t.len()) {
            t[i] = Token { pause: t[i].pause, ..Token::word("please") };
        } else if t[i].is(&["just", "maybe", "quickly"]) && i > 0 && t[i - 1].is(LINKS) && at(&t, i + 1, VERBS) {
            t.remove(i);
        } else if t[i].is(&["nexus"]) && i > 0 && at(&t, i + 1, VERBS) && !t[i - 1].is(LINKS) {
            t.remove(i);
            pause(&mut t, i);
        } else if t[i].is(&["u"]) && i < 3 && i > 0 && t[i - 1].is(&["can", "could", "will", "would"]) {
            t[i] = Token { pause: t[i].pause, ..Token::word("you") };
        } else if t[i].is(&["n"]) && at(&t, i + 1, VERBS) && i > 0 {
            t[i] = Token::word("and");
        }
    }
    texting(&mut t);
    asked(&mut t);
    lines(&mut t);
    next_line(&mut t);
    to_box(&mut t);
    small_words(&mut t);
    first_cell(&mut t);
    asides(&mut t);
    conditions(&mut t);
    run_on(&mut t);
    texts(&mut t);
    t
}

/// "write hello in capital letters", "write the title summer plan", "type one press enter type two".
fn texts(t: &mut Vec<Token>) {
    let mut i = 0;
    while i < t.len() {
        if !t[i].quoted && t[i].is(&["write", "type"]) && begins(t, i) && !t[i].pause {
            let end = (i + 1..t.len()).find(|&k| t[k].pause && at(t, k + 1, VERBS)).map_or(t.len(), |k| k + 1);
            // The word "title" is not part of it. "The title of the book is …" is a text.
            let named = at(t, i + 1, &["the"]) && at(t, i + 2, &["title", "heading", "word", "words", "sentence"]) && i + 3 < end && !t[i + 1].pause;
            if named && !t[i + 3].is(&["of", "is", "was", "are", "in", "on", "and", "to", "for", "from", "at", "has", "doc", "document", "file", "page", "bar", "that", "must", "should", "means"]) {
                t.drain(i + 1..i + 3);
                continue;
            }
            let tail = (i + 2..end).find_map(|k| {
                [&["in", "capital", "letters"][..], &["in", "all", "caps"], &["in", "capitals"], &["in", "uppercase"], &["in", "block", "letters"]].into_iter().find(|w| starts(t, k, w)).map(|w| (k, w.len()))
            });
            if let Some((k, n)) = tail {
                let paused = t[k + n - 1].pause;
                t[i + 1..k].iter_mut().for_each(|x| x.text = x.text.to_uppercase());
                t.drain(k..k + n);
                if paused {
                    pause(t, k);
                }
            }
            // Nobody says the commas.
            if let Some(k) = (i + 2..t.len().saturating_sub(3)).find(|&k| t[k].is(&["press", "hit"]) && starts(t, k + 1, &["enter"])) {
                let next = k + 2 + (k + 2..t.len()).take_while(|&n| t[n].is(LINKS)).count();
                if at(t, next, &["write", "type"]) && next + 1 < t.len() && !t[k - 1].is(&["to", "you", "we", "i", "they", "please", "must", "should"]) {
                    if !t[k - 1].is(LINKS) {
                        pause(t, k);
                    }
                    t[k + 1].pause = true;
                }
            }
        }
        i += 1;
    }
}

/// "type one line saying call the plumber", "write a sentence that says hello": what is written comes after that.
fn lines(t: &mut Vec<Token>) {
    let mut i = 0;
    while i < t.len() {
        if !t[i].quoted && t[i].is(&["write", "type", "add"]) && begins(t, i) && !t[i].pause {
            let one = i + 1 + usize::from(at(t, i + 1, &["a", "one", "the", "this"]));
            let kind = one + usize::from(at(t, one, &["single", "short"]));
            if one > i + 1 && at(t, kind, &["line", "sentence", "paragraph", "text"]) && !t[kind].pause && kind + 2 < t.len() {
                let says = if t[kind].colon { 0 } else if at(t, kind + 1, &["saying", "reading"]) { 1 } else if at(t, kind + 1, &["that", "which"]) && at(t, kind + 2, &["says", "reads"]) { 2 } else { usize::MAX };
                if says != usize::MAX {
                    t.drain(i + 1..(kind + 1 + says).min(t.len() - 1));
                }
            }
        }
        i += 1;
    }
}

/// "write Agenda in Word and below it write Budget", "… and on the next line write Budget", "… and one more line saying
/// Budget": Enter, and then that. Only after a text of the same sentence, and not in a sheet, where "below" is a cell.
pub(crate) fn next_line(t: &mut Vec<Token>) {
    if t.iter().any(|x| x.is(&["excel", "sheet", "sheets", "spreadsheet", "calc", "cell"]) || !x.quoted && cell(&x.low)) {
        return;
    }
    const WHERE: &[&[&str]] = &[
        &["below", "it"], &["below", "that"], &["under", "it"], &["under", "that"], &["underneath", "it"], &["beneath", "it"], &["below"], &["underneath"], &["on", "the", "next", "line"], &["in", "the", "next", "line"], &["on", "a", "new", "line"],
        &["in", "a", "new", "line"], &["on", "the", "line", "below"], &["on", "the", "second", "line"], &["in", "the", "second", "line"],
    ];
    // "in Notepad write Agenda and below it …"
    let ahead = |t: &[Token], k: usize| t[0].is(&["in", "on"]) && (2..=4).contains(&k) && !t[1..k].iter().any(|x| x.quoted || x.is(VERBS));
    let wrote = |t: &[Token], to: usize| (0..to).any(|k| !t[k].quoted && t[k].is(&["write", "type"]) && (begins(t, k) || ahead(t, k)) && !t[k].pause && k + 1 < to && !t[k + 1].is(LINKS));
    // "… go to the next line and write Budget"
    for i in 1..t.len() {
        let goes = [&["go", "to", "the", "next", "line"][..], &["go", "to", "a", "new", "line"], &["start", "a", "new", "line"], &["move", "to", "the", "next", "line"]].into_iter().find(|w| starts(t, i, w));
        if let Some(w) = goes.filter(|w| begins(t, i) && wrote(t, i) && i + w.len() < t.len()) {
            let enter = Token { pause: t[i + w.len() - 1].pause, ..Token::word("enter") };
            t.splice(i..i + w.len(), [Token::word("press"), enter]);
        }
    }
    let mut i = 1;
    while i < t.len() {
        if !begins(t, i) || t[i].quoted || !wrote(t, i) {
            i += 1;
            continue;
        }
        let from = (0..i).rev().take_while(|&k| t[k].is(LINKS)).last().unwrap_or(i);
        // "… and below it write Budget"
        let mut found = WHERE.iter().find(|w| starts(t, i, w) && at(t, i + w.len(), &["write", "type", "put", "add"])).map(|w| i..i + w.len() + 1);
        if found.is_none() && at(t, i, &["write", "type", "put", "add"]) {
            // "write one more line saying Budget", "add another line: Budget"
            let more = [&["one", "more", "line"][..], &["another", "line"], &["a", "second", "line"], &["a", "new", "line"]].into_iter().find(|w| starts(t, i + 1, w)).map(|w| i + 1 + w.len());
            if let Some(k) = more.filter(|&k| k + 1 < t.len()) {
                let says = if t[k - 1].colon { Some(0) } else if at(t, k, &["saying", "reading"]) { Some(1) } else if at(t, k, &["that", "which"]) && at(t, k + 1, &["says", "reads"]) { Some(2) } else { None };
                found = says.map(|n| i..k + n);
            } else {
                // "… and write Budget below it", "… on the next line"
                let stop = (i + 1..t.len()).find(|&k| t[k].pause || (t[k].is(LINKS) && at(t, k + 1, VERBS))).map_or(t.len(), |k| k + usize::from(t[k].pause));
                if let Some(w) = WHERE.iter().filter(|w| w.len() > 1).find(|w| stop > i + 1 + w.len() && starts(t, stop - w.len(), w)) {
                    let paused = t[stop - 1].pause;
                    t.drain(stop - w.len()..stop);
                    t[stop - w.len() - 1].pause |= paused;
                    found = Some(i..i + 1);
                }
            }
        }
        if let Some(r) = found.filter(|r| r.end < t.len()) {
            pause(t, from);
            let enter = Token { pause: true, ..Token::word("enter") };
            t.splice(from..r.end, [Token::word("press"), enter, Token::word("write")]);
            i = from + 3;
        }
        i += 1;
    }
}

/// "start the calculator and then notepad", "write Invoice in bold".
fn small_words(t: &mut Vec<Token>) {
    let mut i = 1;
    while i < t.len() {
        let verb = (0..i).rev().find(|&k| begins(t, k) && !t[k].is(LINKS));
        if at(t, i, &["then"]) && at(t, i - 1, &["and"]) && t.get(i + 1).is_some_and(|x| !x.is(VERBS) && !x.is(OTHER_VERBS)) && verb.is_some_and(|k| at(t, k, &["open", "start", "launch"])) {
            t.remove(i);
        }
        let ends = t[i].pause || i + 1 == t.len() || at(t, i + 1, LINKS);
        if i > 2 && ends && at(t, i, &["bold", "italic", "italics"]) && at(t, i - 1, &["in"]) && verb.is_some_and(|k| at(t, k, &["write", "type"]) && k + 2 < i) {
            let how = Token { pause: t[i].pause, ..Token::word(if at(t, i, &["bold"]) { "bold" } else { "italic" }) };
            t[i - 2].pause = true;
            t.splice(i - 1..=i, [Token::word("make"), Token::word("it"), how]);
            i += 1;
        }
        i += 1;
    }
}

/// "put ann@example.com in to and Trip in the subject": two boxes of a mail, and the first is called "To".
fn to_box(t: &mut Vec<Token>) {
    let boxed = |t: &[Token], i: usize| (t[i].is(&["subject", "body", "cc", "bcc"]) || t[i].is_to() && t[..i].iter().any(|x| x.low.contains('@'))) && (at(t, i - 1, &["in", "into"]) || i > 1 && at(t, i - 1, &["the"]) && at(t, i - 2, &["in", "into"]));
    // "start a new mail to ann@example.com"
    for i in 0..t.len() {
        let k = i + 1 + usize::from(at(t, i + 1, &["a", "the"]));
        if at(t, i, &["start", "begin", "open", "create"]) && begins(t, i) && at(t, k, &["new"]) && at(t, k + 1, &["mail", "email", "e-mail"]) && t.get(k + 2).is_some_and(Token::is_to) && t.get(k + 3).is_some_and(|x| x.low.contains('@')) {
            t[i] = Token::word("draft");
        }
    }
    let mut i = 2;
    while i + 3 < t.len() {
        let more = t[i + 1..].iter().position(|x| x.pause).map_or(t.len(), |p| i + 2 + p);
        if !t[i].quoted && boxed(t, i) && at(t, i + 1, &["and"]) && !at(t, i + 2, VERBS) && (i + 4..more).any(|k| boxed(t, k)) {
            t.insert(i + 2, Token::word("put"));
        }
        i += 1;
    }
    for i in 1..t.len().saturating_sub(1) {
        let end = t[i + 1].pause || i + 2 == t.len() || at(t, i + 2, &["and"]);
        if t[i].is(&["in", "into"]) && !t[i].pause && t[i + 1].is_to() && end && t[..i].iter().any(|x| x.low.contains('@')) {
            t[i + 1].quoted = true;
        }
    }
}

/// "put 12 in the first cell and 13 below it" in a sheet: A1 and A2.
fn first_cell(t: &mut Vec<Token>) {
    if !t.iter().any(|x| x.is(&["excel", "sheet", "sheets", "spreadsheet", "calc"])) {
        return;
    }
    let mut i = 1;
    while i < t.len() {
        let the = usize::from(at(t, i, &["the"]));
        if at(t, i - 1, &["in", "into"]) && starts(t, i + the, &["first", "cell"]) {
            let pause = t[i + the + 1].pause;
            t.splice(i..i + the + 2, [Token { pause, ..Token::word("a1") }]);
        }
        i += 1;
    }
    let mut last: Option<(char, u32)> = None;
    let mut i = 1;
    while i < t.len() {
        if !t[i].quoted && cell(&t[i].low) && at(t, i - 1, &["in", "into"]) {
            let (column, row) = t[i].low.split_at(1);
            last = column.chars().next().zip(row.parse().ok());
        }
        let below = at(t, i, &["below", "under", "underneath", "beneath"]);
        let beside = starts(t, i, &["next", "to", "it"]);
        let n = if beside { 3 } else { 2 };
        if let Some((column, row)) = last.filter(|_| beside || (below && at(t, i + 1, &["it"]))) {
            let next = if beside { (char::from(column as u8 + 1), row) } else { (column, row + 1) };
            let pause = t[i + n - 1].pause;
            t.splice(i..i + n, [Token::word("in"), Token { pause, ..Token::word(&format!("{}{}", next.0, next.1)) }]);
            last = Some(next);
            i += 1;
        }
        i += 1;
    }
}

/// "open notepad → write hello"
fn arrows(t: &mut Vec<Token>) {
    for i in (1..t.len()).rev() {
        if !t[i].quoted && ["→", "->", "=>", ">", "➜", "|"].contains(&t[i].text.as_str()) && at(t, i + 1, VERBS) {
            t.remove(i);
            pause(t, i);
        }
    }
}

/// "…, then text Eve I'll be late": an errand of its own, and no box called "text".
fn texting(t: &mut [Token]) {
    for i in 1..t.len().saturating_sub(2) {
        let name = !t[i + 1].quoted && t[i + 1].text.starts_with(char::is_uppercase);
        let goes_on = t[i + 2].quoted || at(t, i + 2, &["that", "saying", "in", "on", "i", "i'm", "i'll", "i've", "we", "we're", "it's"]);
        if t[i].is(&["text", "ping", "dm"]) && begins(t, i) && !t[i].pause && !t[i].colon && name && (t[i - 1].is(&["then"]) || (goes_on && t[..i].iter().position(|x| x.is(&["subject"])).is_none_or(|s| t[s..i].iter().any(|x| x.is(&["body", "message", "saying"]))))) {
            t[i] = Token::word("message");
        }
    }
}

/// "1. open Notepad 2. write hello", "First open Notepad. Second, write hello."
fn numbers(t: &mut Vec<Token>) {
    const ORDINALS: &[&str] = &["first", "firstly", "second", "secondly", "third", "thirdly", "fourth", "fifth", "last", "lastly"];
    let verb = |t: &[Token], i: usize| at(t, i, VERBS);
    let number = |x: &Token| (!x.quoted && (x.pause || x.text.ends_with(')'))).then(|| x.text.trim_matches(['(', ')']).parse::<usize>().ok()).flatten();
    let mut wanted = 1;
    let mut i = 0;
    // One number alone is no list.
    let list = t.first().and_then(number) == Some(1) && (1..t.len()).any(|i| number(&t[i]) == Some(2) && verb(t, i + 1));
    while i < t.len() {
        if list && number(&t[i]) == Some(wanted) && verb(t, i + 1) {
            t.remove(i);
            pause(t, i);
            wanted += 1;
        } else if t[i].is(ORDINALS) && (i == 0 || t[i - 1].pause) && verb(t, i + 1) {
            t.remove(i);
        }
        i += 1;
    }
}

/// "Can you … for me, please": said to NEXUS, and no part of a text. Without the last word it may be: "no sugar for me".
fn asked(t: &mut Vec<Token>) {
    let polite = t.iter().take(4).any(|x| x.is(&["can", "could", "would", "will", "please"]));
    let all = t.len();
    while t.len() > 3 && at(t, t.len() - 1, &["please", "thanks"]) {
        t.pop();
    }
    if polite && t.len() < all && t.len() > 4 && starts(t, t.len() - 2, &["for", "me"]) && !t[t.len() - 3].is(&["is", "are", "was", "be", "it's", "one", "not"]) {
        t.truncate(t.len() - 2);
    }
    // "okay so", "could you maybe"
    while t.len() > 1 && t[0].is(&["so", "okay", "ok", "well", "alright", "right", "hey", "nexus"]) {
        t.remove(0);
    }
    if let Some(i) = (1..t.len().min(4)).find(|&i| t[i].is(&["maybe", "perhaps", "quickly"]) && t[i - 1].is(&["you", "please"])) {
        t.remove(i);
    }
}

/// Words beside an errand: "open Notepad real quick", "and in it write hello", "start by opening Notepad", "using Word
/// write hello", "write hello with Notepad".
fn asides(t: &mut Vec<Token>) {
    const EDITORS: &[&str] = &["notepad", "word", "wordpad", "onenote", "notes", "typora", "excel", "docs"];
    let mut i = 0;
    while i < t.len() {
        if t[i].quoted || !begins(t, i) {
            i += 1;
            continue;
        }
        let it = if starts(t, i, &["in", "it"]) || starts(t, i, &["in", "there"]) { 2 } else { usize::from(at(t, i, &["there"])) };
        if it > 0 && i > 0 && at(t, i + it, WRITES) {
            t.drain(i..i + it);
        }
        if at(t, i, &["start", "begin"]) && at(t, i + 1, &["by", "with"]) && at(t, i + 2, &["opening"]) {
            t.splice(i..i + 3, [Token::word("open")]);
        }
        if at(t, i, &["using"]) {
            if let Some(e) = (i + 2..t.len().min(i + 5)).find(|&k| t[k - 1].pause || t[k].is(VERBS)) {
                pause(t, e);
                t[i] = Token::word("open");
            }
        }
        if t[i].is(OPENS) {
            let stop = (i + 1..t.len()).find(|&k| t[k].is(LINKS) || t[k].is(VERBS)).unwrap_or(t.len());
            for words in [&["real", "quick"][..], &["really", "quick"], &["quickly"], &["will", "you"], &["would", "you"], &["for", "a", "second"]] {
                let from = stop.saturating_sub(words.len());
                if from > i + 1 && starts(t, from, words) {
                    t.drain(from..stop);
                    pause(t, from);
                    break;
                }
            }
        }
        if t[i].is(WRITES) {
            let stop = (i + 1..t.len()).find(|&k| t[k].pause || (t[k].is(LINKS) && at(t, k + 1, VERBS))).map_or(t.len(), |k| k + usize::from(t[k].pause));
            // "the following text: …"
            if starts(t, i + 1, &["the", "following"]) && t.get(i + 3).is_some_and(|x| x.colon) {
                t.remove(i + 3);
                t[i + 2].colon = true;
            } else if stop > i + 3 && !t[..i].iter().any(|x| x.is(OPENS)) && t[stop - 1].is(EDITORS) && at(t, stop - 2, &["using", "with"]) && !t[stop - 3].is(&["am", "i'm", "is", "are", "was", "were", "be", "by", "of", "stop", "keep", "start"])
                && !t[i + 1..stop - 2].iter().any(|x| x.is(&["in", "into", "on"])) {
                t[stop - 2] = Token::word("in");
            } else if stop > i + 4 && at(t, stop - 1, &["window"]) {
                if let Some(k) = (i + 2..stop - 2).find(|&k| starts(t, k, &["the", "open"]) && at(t, k - 1, &["in", "into"])) {
                    t.remove(k + 1);
                }
            }
        }
        i += 1;
    }
}

/// "once Word is open type hello", "after opening Notepad write hello", "before you close Notepad save it as a.txt"
fn conditions(t: &mut Vec<Token>) {
    let mut i = 0;
    while i < t.len() {
        if !begins(t, i) || t[i].quoted {
            i += 1;
            continue;
        }
        // "shut down the computer after closing Notepad"
        if t[i].is(&["shut", "restart", "reboot", "turn", "close", "open"]) {
            let stop = (i + 1..t.len()).find(|&k| t[k].pause || (t[k].is(LINKS) && at(t, k + 1, VERBS))).map_or(t.len(), |k| k + usize::from(t[k].pause));
            if let Some(a) = (i + 1..stop).find(|&k| at(t, k, &["after"]) && at(t, k + 1, &["closing", "saving", "opening"])).filter(|&a| a + 2 < stop) {
                let paused = t[stop - 1].pause;
                let mut first: Vec<Token> = t.drain(a..stop).skip(1).collect();
                first[0] = Token::word(match first[0].low.as_str() { "closing" => "close", "saving" => "save", _ => "open" });
                if let Some(x) = first.last_mut() {
                    x.pause = true;
                }
                t[a - 1].pause = paused;
                t.splice(i..i, first);
                i = stop - 1;
                continue;
            }
        }
        let you = usize::from(at(t, i + 1, &["you"])) + usize::from(at(t, i + 2, &["have"]));
        if at(t, i, &["after", "once", "when"]) && at(t, i + 1 + you, &["opening", "open", "opened"]) {
            // Up to the comma, or the verb behind the name.
            let from = i + 1 + you;
            if let Some(e) = (from + 2..t.len().min(from + 5)).find(|&k| t[k - 1].pause || t[k].is(VERBS)) {
                pause(t, e);
                t.splice(i..=from, [Token::word("open")]);
            }
        } else if at(t, i, &["once", "when", "after"]) {
            let is = (i + 2..t.len().min(i + 5)).find(|&k| (at(t, k, &["is"]) && at(t, k + 1, &["open", "opened", "up", "running"])) || (at(t, k, &["opens"]) && (t[k].pause || at(t, k + 1, VERBS))));
            if let Some(k) = is {
                let e = if at(t, k, &["opens"]) { k + 1 } else { k + 2 };
                if e < t.len() && (t[e - 1].pause || at(t, e, VERBS)) {
                    t.drain(k..e);
                    pause(t, k);
                    t[i] = Token::word("open");
                }
            }
        } else if at(t, i, &["before"]) && at(t, i + 1 + you, &["close", "closing"]) {
            let from = i + 1 + you;
            if let Some(e) = (from + 2..t.len().min(from + 5)).find(|&k| t[k - 1].pause || t[k].is(VERBS)) {
                let mut later: Vec<Token> = t.drain(i..e).skip(1 + you).collect();
                later[0] = Token::word("close");
                let all = t.len();
                pause(t, all);
                t.append(&mut later);
            }
        }
        i += 1;
    }
}

/// "open notepad write milk save it as shopping": nobody says the commas.
fn run_on(t: &mut Vec<Token>) {
    let mut i = 0;
    // Once somebody speaks so, "… hello open Word write bye" is meant the same way.
    let mut runs = false;
    while i < t.len() {
        if t[i].quoted || !begins(t, i) {
            i += 1;
            continue;
        }
        if t[i].is(OPENS) && !t[i].pause {
            let name = i + 1 + usize::from(at(t, i + 1, &["up"]));
            let stop = (name..t.len()).find(|&k| t[k].pause || t[k].is(LINKS)).map_or(t.len(), |k| k + usize::from(t[k].pause));
            let next = (name + 1..stop.min(name + 4)).find(|&k| {
                let more = k + 1 < t.len() && !t[k].pause;
                more && ((t[k].is(GOES_ON) && !t[k - 1].is(&["the", "a", "my", "to"])) || (t[k].is(&["search"]) && at(t, k + 1, &["for"])) || (t[k].is(&["set"]) && (k + 2..stop).any(|n| t[n].is(&["to"]))))
            });
            if let Some(k) = next {
                pause(t, k);
                runs = true;
            }
        } else if t[i].is(WRITES) || (runs && t[i].is(&["save"])) {
            // "type up hello"
            if t[i].is(&["type", "write"]) && at(t, i + 1, &["up"]) && i + 2 < t.len() && !t[i + 1].pause {
                t.remove(i + 1);
            }
            let save = (i + 2..if t[i].is(&["save"]) { 0 } else { t.len() }).take_while(|&k| !begins(t, k) || t[k - 1].is(LINKS)).find(|&k| {
                let whole = starts(t, k, &["save", "it", "as"]) || starts(t, k, &["save", "as"]) || starts(t, k, &["save", "this", "as"]);
                whole && !t[k - 1].is(LINKS) && !t[k - 1].is(&["to", "please", "must", "should", "can", "could", "will", "would", "you", "i", "we", "don't", "not", "never", "always", "just"])
            });
            let again = (i + 2..t.len()).take_while(|&k| !begins(t, k)).find(|&k| runs && t[k].is(OPENS) && (k + 2..k + 4).any(|n| at(t, n, GOES_ON)) && !t[k - 1].is(&["to", "the", "is"]));
            if let Some(k) = save.into_iter().chain(again).min() {
                pause(t, k);
            }
        }
        // "… in A1 then 30 in A2"
        if i > 0 && t[i - 1].is(&["then"]) && t[i].text.chars().all(|c| c.is_ascii_digit() || ".,%".contains(c)) && at(t, i + 1, &["in", "into"]) {
            let k = i + 2 + usize::from(at(t, i + 2, &["cell"]));
            if t.get(k).is_some_and(|x| !x.quoted && cell(&x.low)) {
                t.insert(i, Token::word("put"));
            }
        }
        i += 1;
    }
}

/// How a text is to stand ("twice", "on the next line"): nothing here can see to that, so it was not understood.
pub(crate) fn layout(t: &[Token]) -> Option<String> {
    let writes = t.iter().any(|x| x.is(WRITES));
    let all = || t.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ");
    let last = t.len().checked_sub(1)?;
    let times = at(t, last, &["twice", "thrice"]) || (at(t, last, &["times"]) && last > 0 && t[last - 1].text.chars().all(|c| c.is_ascii_digit()));
    let below = (1..t.len()).any(|i| {
        let line = (i..i + 2).any(|k| at(t, k, &["next", "new", "second", "another"]) && at(t, k + 1, &["line", "paragraph"])) && at(t, i - 1, &["on", "in"]);
        t[i - 1].is(LINKS) && !t[i].quoted && (at(t, i, &["underneath", "below"]) && at(t, i + 1, WRITES))
            || (line && (i < 2 || begins(t, i - 1)))
    });
    // "write one more line": below what stands there already, and where that is nobody said.
    let below = below || (1..t.len()).any(|i| t[i - 1].is(WRITES) && begins(t, i - 1) && (starts(t, i, &["one", "more", "line"]) || starts(t, i, &["another", "line"])));
    // "write see you twice": after a program it cannot be part of the text.
    (writes && ((times && last > 1 && t[..last].iter().any(|x| x.is(&["in", "into"]))) || below)).then(all)
}
