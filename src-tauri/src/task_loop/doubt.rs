//! A second look at what was read. The arms of `sentence::read` know how an errand is said; here stands what no reading may
//! look like, however it came about: a program called "uninstall teams", a text put "into downloads", an amount called "the
//! 450 away". Such an errand was not understood, and it is better said than done.

use super::finish::{words, Check};
use super::forms::CHATS;
use super::risk::Risk;
use super::sentence::{cell, extension, Token, FOLDERS, OTHER_VERBS, VERBS, WHEN, WHICH};

/// In the name of a program, a page or a box these are left over from an errand nobody read.
const NO_NAME: &[&str] = &[
    "then", "leave", "uninstall", "install", "remove", "rename", "move", "delete", "sort", "filter", "bold", "italic", "italics", "underlined", "underline", "line", "lines", "twice", "thrice", "times",
    "percent", "away", "without", "except", "instead", "again", "which", "whose", "after", "when", "until", "unless", "while", "because", "everything", "nothing", "named", "called",
];
/// And these in the name of a program or a page. A box may be called "font size".
const NO_PLACE: &[&str] = &["or", "if", "no", "wait", "asks", "centre", "font", "size", "row", "rows", "column", "columns", "call"];
/// Where something is, and no name: "close the window on the left", "go to next week".
const SPOTS: &[&str] = &["week", "month", "day", "year", "left", "right", "top", "bottom", "next", "previous", "back"];
/// Words that stand for something said before.
const POINTS: &[&str] = &["it", "that", "them", "this", "those", "down", "up", "there", "here", "one"];
/// "send Ravi the location": a thing somebody would have to look up or work out first.
const WORKED_OUT: &[&str] = &["result", "answer", "total", "sum", "photo", "photos", "picture", "pictures", "image", "location", "address", "number", "group", "link", "screenshot"];
/// "write the names Asha and Binod", "type today's date": a word about the text, and not the text.
const ABOUT: &[&str] = &["names", "numbers", "words", "letters", "digits", "alphabet", "date", "time", "following", "sentence", "text"];
/// Programs people write in. Behind such a name nothing follows that belongs to it: "word centre it".
const PROGRAMS: &[&str] = &["word", "notepad", "excel", "calculator", "paint", "whatsapp", "telegram", "slack", "teams", "powerpoint"];
const HOW_OFTEN: &[&str] = &["times", "twice", "thrice"];
const BOXES: &[&str] = &["name", "phone", "email", "city", "address", "subject", "body", "pin", "state", "country", "title", "date", "username", "company", "bold", "italic", "italics", "caps", "capitals", "red", "blue", "green", "code"];

fn has(words: &[String], any: &[&str]) -> bool {
    words.iter().any(|w| any.contains(&w.as_str()))
}

/// A text nobody put in quotes.
fn text(text: &str, inner: &str, place: &[String], chat: bool) -> bool {
    let words: Vec<String> = text.split_whitespace().map(|w| w.trim_matches([',', '.', '!', '?']).to_lowercase()).collect();
    let n = words.len();
    let is = |i: usize, any: &[&str]| words.get(i).is_some_and(|w| any.contains(&w.as_str()));
    // "Om Namah Shivaya three times", "hello twice"
    let often = n > 1 && is(n - 1, HOW_OFTEN);
    // "Fatima in first name and Sheikh in last name", "Invoice in bold"
    let inner: Vec<String> = inner.split_whitespace().map(|w| w.trim_matches([',', '.', '!', '?']).to_lowercase()).collect();
    let n_in = inner.len();
    let boxed = (1..n_in).any(|i| {
        let n = n_in;
        let is = |i: usize, any: &[&str]| inner.get(i).is_some_and(|w| any.contains(&w.as_str()));
        let named = |k: usize| is(k, BOXES) && (k + 1 == n || is(k + 1, &["and", "in", "code", "number", "field", "box"]));
        is(i, &["in", "into", "as"]) && (i..n).skip(1).take(3).any(named)
    });
    // "the alphabet", "the minutes"
    let thing = n == 2 && is(0, &["the"]) && !is(n - 1, &["end"]);
    // "hello ji to Simran" in a chat is not what Simran is to read.
    let last = text.split_whitespace().last().unwrap_or("");
    let to_somebody = chat && n > 2 && (is(n - 2, &["to"]) && last.starts_with(char::is_uppercase) || is(0, &["to"]));
    // "the pdfs" are not written into a folder.
    let folder = place.last().is_some_and(|p| FOLDERS.contains(&p.as_str())) || has(place, &["folder"]);
    // "hello, then clear it"
    let goes_on = (1..n).any(|i| is(i, &["then"]) && (is(i + 1, VERBS) || is(i + 1, OTHER_VERBS)));
    // "… at the top", "… in the first empty row", "… in column A"
    let spot = (1..n).any(|i| is(i, &["at", "on", "to"]) && is(i + 1, &["the"]) && is(i + 2, &["top", "bottom", "end", "beginning", "start"]) && (i + 3 == n || is(i + 3, &["of"]) && !is(i + 5, &["day", "week", "month", "year", "road", "street"])))
        || (1..n).any(|i| is(i, &["in", "on", "into"]) && (i + 1..n.min(i + 5)).any(|k| is(k, &["column", "row", "cell", "columns", "rows"])));
    let first = usize::from(is(0, &["the", "my", "all", "some", "today's", "todays"]));
    let about = first > 0 && is(first, ABOUT) && !(first + 1..n).any(|i| is(i, &["is", "are", "was", "were", "has", "have"]));
    // "the minutes of the meeting for me", "it down"
    let is_said = |from: usize| (from..n).any(|i| is(i, &["is", "are", "was", "were", "has", "have", "will", "can", "must", "should", "comes", "starts"]));
    let to_make = n > 3 && is(0, &["the"]) && is(2, &["of", "for"]) && !is_said(3) && place.is_empty() && is(n - 1, &["me", "us"]);
    let points = n > 0 && words.iter().all(|w| POINTS.contains(&w.as_str()));
    to_make || points || often || goes_on || spot || about || boxed || thing || to_somebody || folder
}

/// Is this no errand anybody gave? `clause`: the words it was read from. `chat`: a program for messages is in the sentence.
pub(crate) fn doubtful(c: &Check, clause: &[Token], chat: bool) -> bool {
    if clause.iter().any(|t| t.quoted) {
        return false;
    }
    let which = |words: &[String]| has(words, WHICH);
    let no_name = |words: &[String]| has(words, NO_NAME);
    let place = c.place();
    let behind = place.iter().position(|w| PROGRAMS.contains(&w.as_str())).is_some_and(|i| i + 1 < place.len() && !place[i + 1].chars().all(|c| c.is_ascii_digit()));
    // "delete a.txt from documents and empty the trash"
    const NAMES_TOO: &[&str] = &["note", "mail", "email", "message", "post", "order", "book", "call", "zoom", "read", "search", "play", "draft", "check", "share", "log", "sign", "run", "work", "record", "store", "print", "form", "set", "list", "start", "format"];
    let verb = place.len() > 1 && place[1..].iter().any(|w| (VERBS.contains(&w.as_str()) || OTHER_VERBS.contains(&w.as_str())) && !NAMES_TOO.contains(&w.as_str()));
    if no_name(place) || has(place, NO_PLACE) || behind || verb {
        return true;
    }
    match c {
        Check::Window { place } => which(place) || matches!(place.as_slice(), [one] if SPOTS.contains(&one.as_str())) || matches!(place.as_slice(), [one] if cell(one)),
        Check::Closed { place } => which(place) || matches!(place.as_slice(), [one] if SPOTS.contains(&one.as_str())),
        Check::Switched { label, .. } => which(label) || label.len() > 1 && no_name(label),
        // "all completed tasks", "the blurry ones", "row 4": more than one, or nothing with a name.
        Check::Gone { name, .. } => {
            let first = name.split(' ').next().unwrap_or("");
            ["all", "every", "both", "row", "column", "line", "any"].contains(&first) || name.ends_with(" ones") || name.ends_with(" one") || name.split(' ').any(|w| WHICH.contains(&w))
        }
        // "add the meeting to my calendar on Friday at 10": a day and a time are boxes of their own.
        Check::Added { place, text } => {
            let words = words(text);
            let first = words.first().is_some_and(|w| ["the", "two", "three", "four", "five"].contains(&w.as_str()));
            // "add dentist to my calendar for Tuesday"
            let listed = (1..words.len()).any(|i| ["to", "on", "in"].contains(&words[i - 1].as_str()) && words[i..].iter().take(2).any(|w| ["calendar", "list"].contains(&w.as_str())));
            let amounts = words.len() > 1 && words.iter().all(|w| w == "and" || w.chars().all(|c| c.is_ascii_digit() || c == '.'));
            amounts || listed || has(place, &["calculator", "calc"]) || self::text(text, text, place, false) || has(place, WHEN) || place.last().is_some_and(|p| FOLDERS.contains(&p.as_str())) || words.last().is_some_and(|w| extension(w)) || first && words.get(1).is_some_and(|w| WHICH.contains(&w.as_str()) || ["tasks", "items", "things", "entries"].contains(&w.as_str()))
        }
        // "google in Edge"
        Check::Searched { text, .. } => text.to_lowercase().starts_with("in ") && text.split(' ').count() < 3,
        // "the cat is on the roof": the roof may belong to the text, then that is what was meant.
        Check::Text { label, place, text: said, whole } => label.iter().any(|w| extension(w))
            // "change the word draft to final": in a text, and no box
            || clause[0].is(&["change", "set", "replace"]) && matches!(place.as_slice(), [one] if ["word", "notepad"].contains(&one.as_str())) && !has(label, &["font", "size", "color", "colour", "margin", "margins", "spacing", "zoom", "language", "style", "theme"])
            // "put lunch with Omar in my calendar on Thursday"
            || has(place, WHEN) && said.to_lowercase().contains("calendar") || matches!(place.as_slice(), [one] if cell(one)) || !label.is_empty() && words(said).first().is_some_and(|w| ["up", "down", "off"].contains(&w.as_str())) || no_name(label) || has(label, FOLDERS) || label.is_empty() && text(whole.as_ref().unwrap_or(said), said, place, chat && clause[0].is(&["write", "type", "put", "enter"])),
        Check::Copied { what, label, place, .. } => {
            let amount = what.iter().any(|w| w.chars().all(|c| c.is_ascii_digit() || c == '.') || extension(w));
            which(what) || no_name(what) || amount || label.is_empty() && place.last().is_some_and(|p| FOLDERS.contains(&p.as_str()))
        }
        Check::Did { risk: Risk::PowerOff, about, .. } => which(about),
        Check::Did { risk: Risk::Send, about, place, .. } => {
            // "send good night to Amma and Appa": two messages. "the group Cousins on WhatsApp happy Holi": where does the text begin?
            // "with subject Trip to Rome and message …": that "to" is in the subject.
            let to = clause.iter().take_while(|t| !t.is(&["with", "subject", "saying"])).position(Token::is_to).map_or(1, |i| i + 1);
            let names = clause[to..].iter().take_while(|t| !t.is(&["in", "on", "that", "saying", "via", "with", "about"])).take(4);
            let two = chat && names.skip(1).any(|t| t.is(&["and"]));
            // "fill in name Zubin and email zubin@example.com in the form": the address is a box.
            let form = clause[0].is(&["email", "mail"]) && clause.iter().any(|t| t.is(&["form"]));
            // "send Vidya the address", "tell everyone that …"
            let all = clause[0].is(&["tell", "message", "email", "send", "text"]) && has(about, &["everyone", "everybody", "all"]);
            let mixed = about.iter().take(about.len().saturating_sub(1)).any(|w| CHATS.contains(&w.as_str()) && !place.contains(w));
            which(about) || has(about, WORKED_OUT) || has(about, &["voice", "video", "call", "by", "is", "are", "was"]) || two || mixed || form || all
        }
        _ => false,
    }
}

/// Words that carry nothing a check could hold: what joins an errand, and what only says which kind of thing something is.
const LITTLE: &[&str] = &[
    "a", "an", "the", "my", "me", "to", "in", "into", "on", "onto", "at", "of", "from", "with", "for", "and", "then", "it", "its", "it's", "that", "that's", "this", "them", "these", "those", "as", "is", "are", "be", "has", "have",
    "please", "pls", "plz", "can", "could", "you", "i", "i'd", "we", "let's", "your", "up", "down", "out", "off", "over", "by", "via", "through", "using", "inside", "under", "underneath", "below", "above", "nexus", "hey",
    "saying", "says", "called", "named", "titled", "so", "would", "want", "need", "like", "will", "should", "must", "now", "just", "also", "next", "new", "after", "before", "do", "does", "done", "did", "don't", "dont", "not",
    "but", "there", "here", "about", "both", "each", "again", "once", "ahead", "okay", "ok", "um", "uh", "n", "u", "maybe", "quickly", "quick", "real", "finally", "thanks", "thank", "her", "him", "his", "their", "whatever",
    "back", "away", "rid", "sure", "make", "know", "give", "kindly", "sir", "what", "what's", "if", "mind", "without", "via", "such", "all", "any", "some", "one", "two", "first",
    "file", "files", "folder", "document", "documents", "text", "task", "item", "list", "cell", "mail", "e-mail", "email", "form", "field", "box", "window", "app", "program", "application", "line", "word", "words", "name", "value",
    "number", "entry", "event", "appointment", "request", "invoice", "receipt", "contact", "sentence", "paragraph", "sheet", "end", "following", "spreadsheet", "presentation", "workbook", "separate", "yet", "capital", "letters", "title", "head", "main", "key", "button", "page", "site", "website",
    "trash", "bin", "recycle", "pc", "computer", "laptop", "machine", "power", "web", "control", "center", "centre", "changes", "everything", "rest", "explorer", "microsoft", "google", "windows", "preferences", "settings", "setting",
    "more", "complete", "completed", "enabled", "turned", "purchase", "result", "twice", "percent", "plus", "minus", "times", "divided", "multiplied", "today", "update", "shopping", "option", "store",
];
/// Verbs `forms` and `spoken` put into other words.
const SAID_AS: &[&str] = &[
    "pull", "drop", "opening", "grab", "saving", "hit", "schedule", "ping", "shoot", "throw", "transfer", "fire", "insert", "flip", "fetch", "sending", "append", "keep", "wipe", "dump", "kill", "punch", "shows", "typing", "toggle",
    "ask", "ensure", "finish", "begin", "going", "going", "writing", "closing", "turning", "putting", "text", "jotting", "bring", "pop", "stick", "slap", "chuck", "toss", "ring", "see", "saved", "opened", "written", "reading", "reads",
];

/// The verbs of `OTHER_VERBS` that are understood after all. Any other one that is not in a check was left out.
const WORKED: &[&str] = &["multiply", "divide", "subtract", "calculate", "work", "underline", "say", "let", "use", "try", "leave", "mute", "unmute", "stop", "wait", "come", "call", "answer", "sign", "log", "pick", "run", "edit"];

/// What was said and stands nowhere in what was read: "… and then the third one", "… and cc it to Sita". Every name, number
/// and thing somebody says is there for something.
pub(crate) fn lost(request: &str, checks: &[(usize, Check)]) -> Option<String> {
    const NTH: &[&[&str]] = &[&["last", "final"], &["first", "one", "1", "1st"], &["second", "two", "2", "2nd"], &["third", "three", "3", "3rd"], &["fourth", "four", "4", "4th"], &["fifth", "five", "5", "5th"], &["sixth", "six", "6"], &["seventh", "seven", "7"], &["eighth", "eight", "8"], &["ninth", "nine", "9"]];
    let mut held = format!("{checks:?}").replace("\\n", " ");
    for (_, c) in checks {
        match c {
            Check::Tab { nth, .. } => held.push_str(&format!(" {}", NTH.get(*nth).map(|n| n.join(" ")).unwrap_or_default())),
            Check::Worked { sum } => held.push_str(&format!(" {}", sum.percent())),
            // "a new tab"
            Check::Pressed { key } if key == "ctrl+t" => held.push_str(" tab"),
            _ => {}
        }
    }
    // "1. open Notepad 2. write hello", "First open Notepad. Second write hello"
    let said: Vec<&str> = request.split_whitespace().collect();
    let counts = |i: usize| {
        let w = said[i];
        let digit = w.len() < 4 && w.trim_end_matches(['.', ')', ':']).chars().all(|c| c.is_ascii_digit()) && !w.ends_with(|c: char| c.is_ascii_digit());
        let word = ["second", "third", "fourth", "fifth"].contains(&w.trim_end_matches(',').to_lowercase().as_str()) && (i == 0 || said[i - 1].ends_with(['.', ',', ';']));
        // "create a meeting "Yoga""
        let kind = w == "meeting" && i > 1 && said[i - 1] == "a" && VERBS.contains(&said[i - 2].to_lowercase().as_str());
        digit || word || kind
    };
    // "fill in the newsletter form with …": which form that is, the window shows.
    let fills = (0..said.len()).filter(|&i| said[i].eq_ignore_ascii_case("fill") && said.get(i + 1).is_some_and(|w| ["in", "out"].contains(w)) && said.get(i + 2).is_some_and(|w| ["the", "my", "a"].contains(w)));
    let forms: Vec<_> = fills.map(|i| i + 3..(i + 3..said.len()).find(|&k| ["in", "with", "on", "and"].contains(&said[k]) || said[k - 1].ends_with(',')).unwrap_or(said.len())).collect();
    let counts = |i: usize| counts(i) || forms.iter().any(|f| f.contains(&i));
    let request = (0..said.len()).filter(|&i| !counts(i)).map(|i| said[i]).collect::<Vec<_>>().join(" ");
    let held: Vec<String> = words(&held);
    let joined = held.concat();
    let bare = |w: &str| w.trim_end_matches("'s").trim_end_matches("s'").to_string();
    words(&request)
        .into_iter()
        .find(|w| {
            let b = bare(w);
            let little = [w.as_str(), b.as_str()].iter().any(|w| LITTLE.contains(w) || SAID_AS.contains(w) || VERBS.contains(w) || WORKED.contains(w));
            !little && (w.len() > 1 || w.chars().all(|c| c.is_ascii_digit())) && !held.iter().any(|h| h == w || bare(h) == b) && !(b.len() > 3 && joined.contains(&b))
        })
}
