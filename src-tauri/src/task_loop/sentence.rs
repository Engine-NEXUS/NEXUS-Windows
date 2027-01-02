//! The owner's sentence, read into what has to be seen at the end. What this file does not understand it hands back in
//! `open`, and then nothing is ever called done.
//!
//! Only words the owner said count here. How the checks are held against the screen is in `finish`.

use super::doubt;
use super::files;
use super::forms::CHATS;
use super::finish::{norm, words, Check};
use super::risk::Risk;
use super::sums;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub text: String,
    pub low: String,
    pub quoted: bool,
    /// A comma, a semicolon or a full stop behind it.
    pub pause: bool,
    /// A colon behind it.
    pub colon: bool,
}

impl Token {
    pub(crate) fn is(&self, any: &[&str]) -> bool {
        !self.quoted && any.contains(&self.low.as_str())
    }
    pub(crate) fn is_to(&self) -> bool {
        self.is(&["to"])
    }
    pub(crate) fn word(text: &str) -> Self {
        Self { text: text.into(), low: text.into(), quoted: false, pause: false, colon: false }
    }
}

pub(crate) fn tokens(request: &str) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let text = request.replace(['“', '”', '„'], "\"");
    for (i, part) in text.split('"').enumerate() {
        if i % 2 == 1 && !part.trim().is_empty() {
            out.push(Token { text: part.trim().to_string(), low: norm(part), quoted: true, pause: false, colon: false });
            continue;
        }
        // A list, one errand on each line. Its marks say nothing.
        let mut lines: Vec<String> = part.lines().map(String::from).collect();
        for l in &mut lines {
            let first = l.trim_start().trim_start_matches(['-', '•', '*']).trim_start();
            if l.trim_start().len() > first.len() && first.split_whitespace().next().is_some_and(|w| VERBS.contains(&w.to_lowercase().as_str())) {
                *l = first.to_string();
            }
        }
        let listed = numbered(part);
        for (w, starts_line) in lines.iter().enumerate().flat_map(|(n, l)| l.split_whitespace().enumerate().map(move |(k, w)| (w, n > 0 && k == 0))) {
            if starts_line && (VERBS.contains(&w.to_lowercase().as_str()) || w.ends_with(['.', ')']) && w.len() < 4 && w.as_bytes()[0].is_ascii_digit()) {
                if let Some(last) = out.last_mut() {
                    last.pause = true;
                }
            }
            if listed && w.len() < 4 && w.ends_with('.') && w[..w.len() - 1].chars().all(|c| c.is_ascii_digit()) && w.len() > 1 {
                // Each on its own line, as people write such a list.
                let line = if w == "1." { "" } else { "\n" };
                out.push(Token { text: format!("{line}{w}"), low: w[..w.len() - 1].into(), quoted: false, pause: false, colon: false });
                continue;
            }
            let bare = w.trim_end_matches([',', ';', '.', '!', '?', ':']);
            let pause = w.len() > bare.len() && !w.ends_with(':');
            if bare.is_empty() {
                if let Some(last) = out.last_mut() {
                    last.pause |= pause;
                }
                continue;
            }
            out.push(Token { text: bare.to_string(), low: norm(bare).replace('’', "'"), quoted: false, pause, colon: w.ends_with(':') });
        }
    }
    // "Microsoft To Do" is a name.
    let mut i = 0;
    while i + 1 < out.len() {
        if out[i].is(&["to"]) && !out[i].pause && out[i + 1].is(&["do"]) {
            let next = out.remove(i + 1);
            out[i] = Token { text: format!("{} {}", out[i].text, next.text), low: "to do".into(), quoted: false, pause: next.pause, colon: next.colon };
        }
        i += 1;
    }
    out
}

pub(crate) const VERBS: &[&str] = &[
    "open", "launch", "start", "go", "switch", "write", "type", "put", "enter", "set", "change", "fill", "paste",
    "copy", "take", "turn", "enable", "disable", "check", "uncheck", "tick", "untick", "delete", "remove", "erase",
    "save", "send", "email", "message", "pay", "buy", "merge", "shut", "shutdown", "restart", "reboot", "submit",
    "post", "publish", "rename", "move", "close", "find", "search", "click", "press", "play", "pause", "create",
    "make", "add", "book", "cancel", "reply", "forward", "print", "read", "show", "tell", "scroll", "select", "choose",
    "download", "upload", "share", "archive", "mark", "look", "quit", "exit", "note", "jot", "draft", "prepare", "compose",
    "order", "activate", "deactivate", "bring", "get", "summarize", "translate",
];

/// Errands nobody here can read. They still end the errand before them, unless that one holds a text.
pub(crate) const OTHER_VERBS: &[&str] = &["log", "sign", "sort", "run", "work", "pick", "calculate", "rotate", "draw", "crop", "resize", "replace", "refresh", "install", "undo", "zoom", "pin", "attach", "filter", "highlight",
    "multiply", "divide", "subtract", "mute", "unmute", "clear", "join", "leave", "record", "reload", "reset", "duplicate", "minimize", "maximize", "edit", "format", "underline", "align", "lock", "unlock",
    "call", "dial", "answer", "skip", "rewind", "subscribe", "follow", "export", "import", "convert", "compress", "extract", "zip", "unzip", "empty", "swap", "connect", "disconnect", "pair", "eject",
    "stop", "cut", "arrange", "split", "let", "say", "use", "try", "wait", "sit", "drive", "wash", "clean", "come", "stir",
];
/// "The first result", "the newest pdf", "next week": which one that is, only somebody who sees it can say.
pub(crate) const WHICH: &[&str] = &[
    "first", "second", "third", "last", "next", "previous", "latest", "newest", "oldest", "cheapest", "biggest", "largest", "smallest", "highest", "lowest", "nearest", "later",
];
/// What the words behind may be a text or a search.
const HOLD_TEXT: &[&str] = &["write", "type", "put", "enter", "add", "note", "jot", "message", "email", "tell", "send", "draft", "compose", "search", "look", "create", "say", "reply",
    "tick", "untick", "check", "uncheck", "delete", "remove", "mark", "rename"];

pub(crate) const FILLER: &[&str] = &[
    "the", "a", "an", "my", "this", "that", "please", "field", "box", "cell", "setting", "option", "app", "program",
    "window", "file", "folder", "document", "page", "called", "named", "it", "them", "new", "text", "for", "me", "from", "sheet", "spreadsheet", "workbook",
    "into", "in", "on", "to", "of", "and", "with", "as", "to", "now", "value",
];
/// Before the first verb: "Nexus, can you please …".
pub(crate) const POLITE: &[&str] = &["nexus", "please", "can", "could", "would", "will", "you", "hey", "now", "then", "and", "ok", "okay", "just", "kindly"];
/// Between two errands.
pub(crate) const LINKS: &[&str] = &["and", "then", "afterwards", "also", "next", "finally", "but"];

pub(crate) fn strip(tokens: &[Token]) -> Vec<String> {
    let own = |t: &Token| words(if t.low == "wifi" { "wi-fi" } else { &t.text });
    let plain = |w: String| w.strip_suffix("'s").map_or(w.clone(), String::from);
    // A quoted name stays whole: "Fix the bike".
    tokens.iter().flat_map(|t| own(t).into_iter().map(plain).filter(|w| t.quoted || !FILLER.contains(&w.as_str())).collect::<Vec<_>>()).collect()
}

/// The text these words stand for. A quoted text is meant exactly as it stands; words beside it that say something
/// more ("tomorrow at nine") were not understood, and then there is no text.
fn join(tokens: &[Token]) -> Option<String> {
    if tokens.iter().any(|t| t.quoted) {
        let beside: Vec<Token> = tokens.iter().filter(|t| !t.quoted).cloned().collect();
        let mut quoted = tokens.iter().filter(|t| t.quoted);
        return quoted.next().filter(|_| quoted.next().is_none() && strip(&beside).iter().all(|w| KINDS.contains(&w.as_str()))).map(|q| q.text.clone());
    }
    // "a poem about rain" and "ten good names" say what to write and are not themselves the text.
    let about = tokens.iter().any(|t| t.low == "about") && tokens.iter().take(3).any(|t| WRITINGS.contains(&t.low.as_str()));
    // "some tea would be nice" is a whole sentence.
    let says = !about && tokens.len() > 3 && tokens[0].is(&["a", "an", "some"]) && !tokens.iter().take(3).any(|t| WRITINGS.contains(&t.low.as_str())) && !tokens.iter().any(|t| t.is(&["that", "which", "who"]))
        && tokens[1..tokens.len() - 1].iter().any(|t| t.is(&["is", "are", "was", "were", "will", "would", "has", "had", "can", "could"]));
    let describes = (!says && tokens.first().is_some_and(|t| ["a", "an", "some", "something", "what", "everything", "anything"].contains(&t.low.as_str())))
        || about
        // "the cheapest one", "the latest picture"
        || (tokens.len() <= 5 && tokens.first().is_some_and(|t| t.is(&["the"])) && tokens.iter().any(|t| t.is(&["latest", "cheapest", "newest", "biggest", "largest", "smallest", "lowest", "highest", "nearest", "oldest"])))
        || (tokens.len() == 2 && tokens[0].low == "my")
        // "the total", "the due date": what it stands for has to be read somewhere.
        || (tokens.len() <= 5 && tokens.first().is_some_and(|t| t.low == "the") && !tokens.iter().any(|t| t.is(&["is", "are", "was", "were", "will", "has", "had"])) && tokens.iter().any(|t| VALUES.contains(&t.low.as_str())))
        || (tokens.first().is_some_and(|t| COUNTS.contains(&t.low.as_str())) && tokens.iter().any(|t| ["names", "ideas", "words", "reasons", "examples", "questions", "titles", "lines", "sentences"].contains(&t.low.as_str())));
    // "milk, eggs and bread" keeps its comma.
    let last = tokens.len().saturating_sub(1);
    let all = tokens.iter().enumerate().map(|(i, t)| if t.pause && i < last { format!("{},", t.text) } else { t.text.clone() }).collect::<Vec<_>>().join(" ").replace(" \n", "\n");
    (!all.is_empty() && !describes).then_some(all)
}

const VALUES: &[&str] = &["total", "date", "number", "price", "amount", "sum", "result", "tax", "address", "value", "code", "balance", "average"];
const WRITINGS: &[&str] = &["poem", "story", "note", "paragraph", "essay", "text", "letter", "summary", "report", "joke", "song", "article", "email", "mail", "message", "sentence", "sentences", "words", "lines", "post", "speech"];
const COUNTS: &[&str] = &["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "twenty", "3", "5", "10", "20"];
/// Words that only say what kind of thing a name stands for.
pub(crate) const KINDS: &[&str] = &["task", "item", "entry", "row", "line", "reminder", "contact", "words", "word", "name", "sentence", "message", "number", "down", "event", "appointment", "photo", "picture", "tab"];

/// The errands of a sentence, each beginning with its verb. "In opera, set …" is "open opera and set …".
pub(crate) fn clauses(tokens: Vec<Token>) -> Vec<Vec<Token>> {
    let mut tokens = super::spoken::plain(tokens);
    // "please" and "thanks" at the very end belong to nobody's text.
    while tokens.len() > 1 && tokens.last().is_some_and(|t| t.is(&["please", "sir", "thanks", "nexus"])) {
        tokens.pop();
    }
    let greeting = tokens.iter().take_while(|t| t.is(POLITE)).count();
    if greeting < tokens.len() {
        tokens.drain(..greeting);
    }
    let tokens = super::forms::plain(tokens);
    let mut tokens = tokens;
    let verb = |t: &[Token], k: usize| t.get(k).is_some_and(|x| x.is(VERBS));
    let other = |t: &[Token], k: usize, before: Option<&Vec<Token>>| {
        let holds = before.and_then(|c| c.first()).is_some_and(|v| v.is(HOLD_TEXT));
        let rest = t.get(k).is_some_and(|x| x.is(&["leave"])) && t.get(k + 1).is_some_and(|x| x.is(&["the"])) && t.get(k + 2).is_some_and(|x| x.is(&["rest", "others", "other"]));
        // "write hello and underline it"
        let points = t.get(k).is_some_and(|x| x.is(ON_TEXT)) && t.get(k + 1).is_some_and(|x| x.is(&["it", "that", "this"])) && t.get(k + 2).is_none_or(|x| t[k + 1].pause || x.is(LINKS) || x.is(&["in"]));
        let results = clause_is(t, k, &["search", "look", "google"]) && t.get(k).is_some_and(|x| x.is(ON_RESULTS)) && t.get(k + 1).is_some_and(|x| x.is(&["by", "it", "them"]));
        rest || points || results || (!holds && k + 1 < t.len() && t.get(k).is_some_and(|x| x.is(OTHER_VERBS)))
    };
    let mut out: Vec<Vec<Token>> = vec![Vec::new()];
    let mut i = 0;
    while i < tokens.len() {
        let mut k = i;
        loop {
            if tokens.get(k).is_some_and(|t| t.is(LINKS)) {
                k += 1;
            } else if tokens.get(k).is_some_and(|t| t.is(&["after"])) && tokens.get(k + 1).is_some_and(|t| t.is(&["that", "this"])) {
                k += 2;
            } else {
                break;
            }
        }
        let paused = i > 0 && tokens[i - 1].pause;
        // "in opera, set …"
        if (k > i || paused || i == 0) && tokens.get(k).is_some_and(|t| t.is(&["in", "on", "inside"])) {
            let end = (k + 1..tokens.len().min(k + 6)).find(|&e| tokens[e].quoted || tokens[e].pause || verb(&tokens, e + 1));
            // "in ten minutes turn off my computer" names no program.
            let time = |e: usize| {
                let words: Vec<String> = tokens[k + 1..=e].iter().map(|t| t.low.clone()).collect();
                // "in the hours, set B2 to 7": a sheet
                when(&words) && !(words == ["the", "hours"] && tokens[e + 1..].iter().any(|t| cell(&t.low)))
            };
            if let Some(e) = end.filter(|&e| !tokens[e].quoted && verb(&tokens, e + 1) && !time(e)) {
                tokens[k] = Token::word("open");
                tokens[e].pause = true;
            }
        }
        // "with subject X and message Y": still the same mail. "…, then message Dan" after that is another one.
        let mail_part = tokens.get(k).is_some_and(|t| t.is(&["message"]))
            && out.last().is_some_and(|c| {
                let says = (1..c.len()).any(|i| c[i].is(&["message", "text", "body", "saying", "that"]) && !c[i - 1].is(&["a", "an", "new"]));
                position(c, &["subject"]).is_some() && !says
            });
        // "fill in the form with name "Tom" and message "Hello"": a box.
        let box_name = tokens.get(k).is_some_and(|t| t.is(&["message", "email", "note", "text"])) && tokens.get(k + 1).is_some_and(|t| t.quoted) && out.last().is_some_and(|c| c.first().is_some_and(|t| t.is(&["fill"])));
        let mail_part = mail_part || box_name;
        let no = tokens.get(k).is_some_and(|t| t.is(&["don't", "dont", "never", "without"])) || (tokens.get(k).is_some_and(|t| t.is(&["do"])) && tokens.get(k + 1).is_some_and(|t| t.is(&["not"])));
        let without = i == k && tokens[i].is(&["without"]) && tokens.get(i + 1).is_some_and(|t| t.low.ends_with("ing"));
        if (((k > i || paused) && (verb(&tokens, k) || no || other(&tokens, k, out.last()))) || without) && !mail_part && !out.last().is_some_and(Vec::is_empty) {
            out.push(Vec::new());
            i = k;
        }
        if let (Some(t), Some(last)) = (tokens.get(i), out.last_mut()) {
            last.push(t.clone());
        }
        i += 1;
    }
    out.retain(|c| !c.is_empty());
    // "add buy milk, pay rent and call Nani": three rows of one list, and nothing is paid.
    for n in 1..out.len() {
        let list = out[n - 1][0].is(&["add"]) && out[n - 1].len() > 2 && !out[n - 1][1].quoted && out[n - 1][1].is(CHORES) && !out[n - 1][2..].iter().any(|t| t.is(&["to", "in", "into", "on"]));
        if list && out[n].len() > 1 && out[n][0].is(CHORES) {
            out[n].insert(0, Token::word("add"));
        }
    }
    // "add pay school fees, call the electrician": no verb of a program, and still two rows.
    let mut n = 0;
    while n < out.len() {
        let c = &out[n];
        let list = c[0].is(&["add"]) && c.len() > 2 && !c[1].quoted && c[1].is(CHORES);
        let next = (3..c.len()).find(|&k| list && c[k].is(CHORES) && (c[k - 1].pause || c[k - 1].is(&["and"])));
        if let Some(k) = next {
            let mut rest = out[n].split_off(k);
            // "… to Todoist" at the end is where all of them go.
            let tail = rest.iter().rposition(|t| t.is(&["to", "on", "in"])).filter(|&i| i > 0 && rest.len() - i <= 4 && !rest[i].pause);
            let tail = tail.map(|i| rest[i..].to_vec()).unwrap_or_default();
            while out[n].last().is_some_and(|t| t.is(&["and"])) {
                out[n].pop();
            }
            if let Some(t) = out[n].last_mut() {
                t.pause = false;
            }
            out[n].extend(tail);
            rest.insert(0, Token::word("add"));
            out.insert(n + 1, rest);
        }
        n += 1;
    }
    out
}

/// The words a check was read from.
fn clause_of<'a>(all: &'a [Vec<Token>], last: Option<&(usize, Check)>) -> &'a [Token] {
    last.and_then(|(n, _)| all.get(*n)).map_or(&[], Vec::as_slice)
}

/// What people write on a list of things to do.
const CHORES: &[&str] = &["buy", "pay", "call", "order", "get", "book", "wash", "clean", "fix", "renew", "return", "water", "feed", "visit", "email", "check", "send", "finish", "submit", "print"];
/// Said about a text that was just written.
const ON_TEXT: &[&str] = &["underline", "undo", "highlight", "align", "format", "print", "italicize", "italicise", "bold", "translate"];
/// Said about what a search found.
const ON_RESULTS: &[&str] = &["sort", "filter"];

/// "… in the subject", "… in to" at the end: what goes into that box of a mail.
fn mail_box(body: &[Token]) -> Option<(&[Token], String)> {
    let (last, rest) = body.split_last()?;
    let rest = rest.strip_suffix(&[Token::word("the")][..]).unwrap_or(rest);
    let (link, text) = rest.split_last()?;
    let to = last.low == "to" && text.iter().any(|t| t.low.contains('@'));
    ((last.is(&["subject", "body", "cc", "bcc"]) || to) && link.is(&["in", "into"]) && !text.is_empty()).then(|| (text, last.low.clone()))
}

fn clause_is(t: &[Token], k: usize, verbs: &[&str]) -> bool {
    (0..k).rev().find(|&i| i == 0 || t[i - 1].pause || t[i - 1].is(LINKS)).is_some_and(|i| t[i].is(verbs))
}

/// "1. idli 2. dosa 3. vada", when no errand follows the numbers.
fn numbered(part: &str) -> bool {
    let w: Vec<&str> = part.split_whitespace().collect();
    let item = |n: &str| w.iter().position(|x| *x == n).filter(|i| w.get(i + 1).is_some_and(|x| !VERBS.contains(&x.to_lowercase().trim_matches(|c: char| !c.is_alphanumeric()))));
    matches!((item("1."), item("2.")), (Some(a), Some(b)) if a < b)
}

/// "make it bold", "underline the heading": how the text that was just written is to look.
fn style(clause: &[Token]) -> Option<Vec<&'static str>> {
    let (verb, body) = clause.split_first()?;
    let how = |t: &Token| [("bold", "bold"), ("italic", "italic"), ("italics", "italic"), ("underlined", "underline")].iter().find(|(w, _)| t.is(&[w])).map(|(_, l)| *l);
    let (what, label) = if verb.is(&["make", "turn", "format", "set"]) {
        // "bold and italic"
        let from = body.iter().position(|t| how(t).is_some())?;
        let all: Option<Vec<&str>> = body[from..].iter().filter(|t| !t.is(&["and"])).map(how).collect();
        (body[..from].strip_suffix(&[Token::word("in")][..]).unwrap_or(&body[..from]), all?)
    } else {
        (body, [("underline", "underline"), ("bold", "bold"), ("italicize", "italic"), ("italicise", "italic")].iter().find(|(w, _)| verb.is(&[w])).map(|(_, l)| vec![*l])?)
    };
    let it = matches!(what, [one] if one.is(&["it", "that", "this"])) || matches!(what, [a, b] if a.is(&["the", "that", "this"]) && b.is(&["text", "title", "heading", "line", "sentence", "word"]));
    it.then_some(label)
}

/// "the second tab in Edge", "tab 3": which one from the left (0: the last one), and where.
fn tab(body: &[Token]) -> Option<(usize, Vec<String>)> {
    let mut t = body;
    while t.first().is_some_and(|x| x.is(&["to", "on", "over", "up", "the", "my"])) {
        t = &t[1..];
    }
    const NTH: &[&[&str]] = &[&["last"], &["first", "one", "1", "1st"], &["second", "two", "2", "2nd"], &["third", "three", "3", "3rd"], &["fourth", "four", "4", "4th"], &["fifth", "five", "5", "5th"]];
    let n = match t {
        [n, word, ..] if word.is(&["tab"]) => n,
        [word, n, ..] if word.is(&["tab"]) => n,
        _ => return None,
    };
    let nth = NTH.iter().position(|w| n.is(w))?;
    let place = match &t[2..] {
        [] => vec![],
        [link, rest @ ..] if link.is(&["in", "of", "on"]) => strip(rest),
        _ => return None,
    };
    let known = !place.iter().any(|w: &String| w == "then" || WHICH.contains(&w.as_str()));
    (known && (t.len() == 2 || !place.is_empty())).then_some((nth, place))
}

/// Searched for is whatever is said: "a new car", "the total of B2".
fn sought(tokens: &[Token]) -> Option<String> {
    let plain = || tokens.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ");
    join(tokens).or_else(|| (tokens.len() > 1 && !tokens.iter().any(|t| t.quoted) && tokens[0].is(&["a", "an", "some", "the", "what"])).then(plain))
}

pub(crate) fn position(tokens: &[Token], any: &[&str]) -> Option<usize> {
    tokens.iter().position(|t| t.is(any))
}

fn last_position(tokens: &[Token], any: &[&str]) -> Option<usize> {
    tokens.iter().rposition(|t| t.is(any))
}

/// "on Friday", "in May", "to noon", "on the 1st": when, and not where.
fn when(place: &[String]) -> bool {
    const TIMES: &[&str] = &[
        "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "january", "february", "march", "april", "may", "june", "july",
        "august", "september", "october", "november", "december", "noon", "midnight", "morning", "evening", "afternoon", "night", "today", "tomorrow",
        "week", "weekend", "month", "year", "hour", "hours", "minutes", "time",
    ];
    let ordinal = |w: &str| ["st", "nd", "rd", "th"].iter().any(|e| w.strip_suffix(e).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())));
    !place.iter().any(|w| cell(w)) && place.last().is_some_and(|w| (TIMES.contains(&w.as_str()) && (place.len() > 1 || w != "hours")) || ordinal(w))
}

/// "B2": a cell of a sheet.
pub(crate) fn cell(w: &str) -> bool {
    let letters = w.chars().take_while(char::is_ascii_lowercase).count();
    (1..=2).contains(&letters) && w.len() > letters && w.len() <= letters + 4 && w[letters..].chars().all(|c| c.is_ascii_digit())
}

/// Split "… in the budget" off the end.
fn place_of(tokens: &[Token]) -> (&[Token], Vec<String>) {
    let quoted = tokens.iter().rposition(|t| t.quoted).map_or(0, |i| i + 1);
    match last_position(&tokens[quoted..], &["in", "into", "on", "to", "inside"]) {
        // "put the kettle on and …" names no place.
        Some(i) if quoted + i > 0 && quoted + i + 1 < tokens.len() && !tokens[quoted + i + 1].is(LINKS) => {
            let place = strip(&tokens[quoted + i + 1..]);
            // "I put it in the box", but "write hello in the document"
            let thing = quoted == 0 && i > 2 && place.is_empty() && tokens.last().is_some_and(|t| t.is(&["box", "folder", "option", "value"]));
            if quoted == 0 && (when(&place) || thing) { (tokens, Vec::new()) } else { (&tokens[..quoted + i], place) }
        }
        _ => (tokens, Vec::new()),
    }
}

/// Does this part of a sentence name a box for certain: "cell d3", "the notes field"?
fn box_words(tokens: &[Token]) -> bool {
    tokens.first().is_some_and(|t| t.is(&["cell", "field", "box"])) || tokens.last().is_some_and(|t| t.is(&["field", "box", "cell"])) || matches!(strip(tokens).as_slice(), [one] if cell(one))
}

/// "city to Berlin and street to Main": pairs of a box and its text.
fn pairs(tokens: &[Token], links: &[&str], place: &[String]) -> Option<Vec<Check>> {
    let mut out = Vec::new();
    let mut rest = tokens;
    while !rest.is_empty() {
        let link = position(rest, links)?;
        let label = strip(&rest[..link]);
        // "fill in the form with …": the form is no box.
        if label == ["form"] {
            return None;
        }
        let after = &rest[link + 1..];
        // The next pair starts at an "and" (or a comma) with another link behind it.
        let next = (0..after.len()).find(|&i| {
            let starts = after[i].is(&["and"]) || (i > 0 && after[i - 1].pause);
            starts && position(&after[i + 1..], links).is_some_and(|p| p > 0 || !after[i].is(&["and"]))
        });
        let text = join(&after[..next.unwrap_or(after.len())])?;
        if label.is_empty() {
            return None;
        }
        out.push(match text.to_lowercase().as_str() {
            "on" | "off" => Check::Switched { label, on: text.eq_ignore_ascii_case("on"), place: place.to_vec() },
            _ => Check::text(label, place.to_vec(), text),
        });
        rest = match next {
            Some(n) if after[n].is(&["and"]) => &after[n + 1..],
            Some(n) => &after[n..],
            None => &[],
        };
    }
    (!out.is_empty()).then_some(out)
}

/// `first name "Mia", city "Berlin" and company "Acme"`: every text in quotes, with its box before it.
fn listed(tokens: &[Token], place: &[String]) -> Option<Vec<Check>> {
    let mut out = Vec::new();
    let mut label: Vec<Token> = Vec::new();
    for t in tokens {
        if !t.quoted {
            label.push(t.clone());
            continue;
        }
        let name = strip(&label);
        if name.is_empty() {
            return None;
        }
        out.push(Check::text(name, place.to_vec(), t.text.clone()));
        label.clear();
    }
    (strip(&label).is_empty() && !out.is_empty()).then_some(out)
}

/// "name Tom and city Oslo": without quotes only boxes every form has.
fn known_boxes(tokens: &[Token], place: &[String]) -> Option<Vec<Check>> {
    const FIRST: &[&str] = &["first", "last", "full", "phone", "zip", "postal", "street", "user", "job", "company", "email", "home"];
    const BOXES: &[&str] = &["name", "city", "company", "email", "phone", "address", "street", "country", "state", "zip", "code", "number", "age", "title", "username", "location", "subject", "description", "date", "time"];
    // "with the name Tom and the city Oslo"
    let bare: Vec<Token> = (0..tokens.len())
        .filter(|&i| !(tokens[i].is(&["the", "my"]) && (i == 0 || tokens[i - 1].pause || tokens[i - 1].is(&["and"])) && tokens.get(i + 1).is_some_and(|t| t.is(BOXES) || t.is(FIRST))))
        .map(|i| tokens[i].clone())
        .collect();
    let tokens = &bare[..];
    let label = |t: &[Token]| if t.len() > 2 && t[0].is(FIRST) && t[1].is(BOXES) { 2 } else { usize::from(t.len() > 1 && t[0].is(BOXES)) };
    let mut out = Vec::new();
    let mut rest = tokens;
    while !rest.is_empty() {
        let n = label(rest);
        let next = (n + 1..rest.len()).find(|&i| (rest[i].is(&["and"]) && label(&rest[i + 1..]) > 0) || ((rest[i - 1].pause || (n == 2 && rest[i].is(FIRST))) && label(&rest[i..]) > usize::from(!rest[i - 1].pause)));
        if n == 0 {
            return None;
        }
        out.push(Check::text(strip(&rest[..n]), place.to_vec(), join(&rest[n..next.unwrap_or(rest.len())])?));
        rest = next.map_or(&[], |i| if rest[i].is(&["and"]) { &rest[i + 1..] } else { &rest[i..] });
    }
    (!out.is_empty()).then_some(out)
}

/// "the task buy milk"
fn without_kind(mut words: Vec<String>) -> Vec<String> {
    if words.len() > 1 && ["task", "item", "entry", "reminder"].contains(&words[0].as_str()) {
        words.remove(0);
    }
    words
}

/// "plan.txt"
pub(crate) fn extension(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(a, b)| !a.is_empty() && (2..=5).contains(&b.len()) && b.chars().all(|c| c.is_ascii_alphanumeric()) && b.chars().any(|c| c.is_ascii_alphabetic()) && !a.contains('@'))
}

/// The quoted texts at the beginning, with nothing but "and" and commas between them, and what follows.
fn quoted_list(tokens: &[Token]) -> Option<(Vec<String>, &[Token])> {
    let end = (0..tokens.len()).find(|&i| !tokens[i].quoted && !tokens[i].is(&["and"])).unwrap_or(tokens.len());
    let texts: Vec<String> = tokens[..end].iter().filter(|t| t.quoted).map(|t| t.text.clone()).collect();
    (!texts.is_empty()).then_some((texts, &tokens[end..]))
}

/// "12 into B4 and 13 into B5 in Excel", "Tom in the name box, Oslo in the city box", "Tom as the name and Oslo as the
/// city": several texts, each with its box.
fn several(body: &[Token]) -> Option<Vec<Check>> {
    let mut parts: Vec<&[Token]> = Vec::new();
    let mut from = 0;
    for i in 1..body.len() {
        if body[i].is(&["and"]) || body[i - 1].pause {
            if from < i {
                parts.push(&body[from..i]);
            }
            from = i + usize::from(body[i].is(&["and"]));
        }
    }
    parts.push(body.get(from..).filter(|p| !p.is_empty())?);
    let mut place = Vec::new();
    let mut found = Vec::new();
    let last = parts.len() - 1;
    for (n, part) in parts.iter().enumerate() {
        let link = position(part, &["in", "into", "as"]).filter(|&l| l > 0)?;
        let mut label = &part[link + 1..];
        // "… into B5 in Excel"
        if let (true, Some(l)) = (n == last, last_position(label, &["in", "of", "on"]).filter(|&l| l > 0)) {
            place = strip(&label[l + 1..]);
            label = &label[..l];
        }
        let known = part[link].is(&["as"]) && known_boxes(&[label, &[Token::word("x")]].concat().into_iter().filter(|t| !t.is(&["the"])).collect::<Vec<_>>(), &[]).is_some();
        // "into" names a box; "in" may also be part of the text.
        let into = part[link].is(&["into"]) && (1..=3).contains(&label.len());
        if !(box_words(label) || known || into) {
            return None;
        }
        found.push((strip(label), join(&part[..link])?));
    }
    let sole = found.len() < 2 && !body.iter().any(|t| t.is(&["as"]));
    (!sole).then(|| found.into_iter().map(|(label, text)| Check::text(label, place.clone(), text)).collect())
}

/// "fill in name Tom, city Oslo"
pub(crate) fn boxes_named(body: &[Token]) -> bool {
    let body = if body.first().is_some_and(|t| t.is(&["in", "out"])) { &body[1..] } else { body };
    let (short, _) = trailing_place(body);
    listed(short, &[]).is_some() || known_boxes(short, &[]).is_some()
}

const MAIL_PARTS: &[&str] = &["subject", "body", "text", "message", "saying", "that"];
const LETTERS: &[&str] = &["email", "e-mail", "mail", "message", "sms", "chat", "note", "letter"];

/// What a deed is about, without the words that only say what kind of thing it is.
fn thing(tokens: &[Token]) -> Vec<String> {
    let kinds = ["form", "order", "mail", "email", "message", "pull", "request", "pr", "cart", "basket", "post", "off", "out"];
    strip(tokens).into_iter().filter(|w| !kinds.contains(&w.as_str())).collect()
}

/// "submit it", "merge the pull request in github".
fn did(risk: Risk, body: &[Token], home: &[String]) -> Check {
    let named = place_of(body).1;
    Check::Did { risk, about: thing(body), home: if named.is_empty() { home.to_vec() } else { vec![] }, place: named, by: &[] }
}

/// "to ann@x.com with subject Lunch and text See you at noon". `home`: the program was named before.
fn mail(tokens: &[Token], home: bool) -> Option<(Vec<Check>, Vec<String>, Vec<String>)> {
    let mut checks = Vec::new();
    let mut about = Vec::new();
    // "… "On my way" to Ann in chat": where to. Without quotes it may belong to the text: not when it says when, and
    // not when the program was named already.
    let quoted = tokens.iter().rposition(|t| t.quoted);
    let ends_quoted = quoted.is_some_and(|q| !tokens[q + 1..].iter().any(|t| t.is(MAIL_PARTS)));
    let from = quoted.filter(|_| ends_quoted).unwrap_or(0);
    let speaks = position(tokens, &["saying", "that", "text", "message", "body", "subject"]);
    // "tell Ann in chat that …": said already.
    let trailing = last_position(&tokens[from..], &["in", "on", "via"]).map(|i| from + i);
    // "… that she is in the garden", "… the cat is on the roof": with an article it is only a program when it is called one.
    let scene = trailing.is_some_and(|i| {
        let rest = &tokens[i + 1..];
        let app = rest.iter().any(|t| t.is(super::forms::CHATS) || t.is(&["mail", "app", "program", "chat"]));
        speaks.is_some_and(|s| s < i) && !app && rest.first().is_some_and(|t| t.is(&["the", "a", "an", "my", "your", "our", "his", "her", "their", "this", "that"]))
    });
    let home = home || scene || speaks.is_some_and(|s| position(&tokens[..s], &["in", "on", "via"]).is_some_and(|i| i > 0));
    let (tokens, place) = match last_position(&tokens[from..], &["in", "on", "via"]).map(|i| from + i) {
        Some(i) if i + 1 < tokens.len() && (ends_quoted || matches!(&tokens[i + 1..], [app] if app.is(super::forms::CHATS) || app.is(&["mail"])) || !(home || when(&strip(&tokens[i + 1..]))) || speaks.is_none()) && !tokens[i + 1..].iter().any(|t| t.is(MAIL_PARTS)) => {
            (&tokens[..i], strip(&tokens[i + 1..]))
        }
        _ => (tokens, vec![]),
    };
    // "send Ann the message On my way", "send a message to Ann saying …", "send "On my way" to Ann"
    let first = tokens.iter().enumerate().position(|(i, t)| {
        // "a message to Ann": here the word is what is sent and not its content.
        let noun = tokens.get(i + 1).is_none_or(|n| !n.quoted && matches!(n.low.as_str(), "to" | "saying" | "with" | "in" | "on" | "that"));
        t.is(MAIL_PARTS) && !(noun && matches!(t.low.as_str(), "message" | "text"))
    });
    let at = first.unwrap_or(tokens.len());
    let (head, mut rest) = (tokens[..at].to_vec(), &tokens[at..]);
    let quoted = head.iter().find(|t| t.quoted).cloned();
    if let Some(q) = &quoted {
        checks.push(Check::text(vec![], vec![], q.text.clone()));
    }
    let mut people: Vec<Token> = head.into_iter().filter(|t| !t.quoted && !LETTERS.contains(&t.low.as_str())).collect();
    // "text Ann on WhatsApp saying …", "send a mail via Outlook to Ann": the program between the other words.
    let mut place = place;
    if place.is_empty() {
        let at = people.iter().position(|t| t.is(&["in", "on", "via", "using", "through"]));
        let named = at.map(|i| (i, (i + 1..people.len()).find(|&k| people[k].is(&["to", "about", "with"])).unwrap_or(people.len())));
        if let Some((i, e)) = named.filter(|(i, e)| e - i <= 4 && !when(&strip(&people[i + 1..*e]))) {
            place = strip(&people[i + 1..e]);
            people.drain(i..e);
        } else if let Some(k) = people.iter().position(|t| t.is(super::forms::CHATS)).filter(|&k| k > 0 && people.len() > 1 && people[k - 1].is(&["a", "an"])) {
            place = vec![people.remove(k).low];
        }
    }
    let to = strip(&people);
    if let Some(address) = to.iter().find(|w| w.contains('@')) {
        checks.push(Check::text(vec!["to".into()], vec![], address.clone()));
    }
    about.extend(to);
    while !rest.is_empty() {
        let key = rest[0].low.clone();
        let next = (2..rest.len()).find(|&i| {
            let before = &rest[i - 1];
            // "subject Report message it is ready"
            let content = key == "subject" && !before.is(&["a", "an", "new"]) && !rest[i].quoted && i + 2 < rest.len()
                && (rest[i].is(&["body"]) || (rest[i].is(&["message"]) && !rest[i + 1].is(&["is", "was", "to", "from", "for", "about"]))) && !rest[i + 1..].iter().any(|t| t.is(&["body", "message", "saying", "text"]));
            rest[i].is(MAIL_PARTS) && !rest[i].is(&["that"]) && (content || before.is(&["and", "with", "the"]) || before.pause || before.quoted || rest[i].is(&["saying"]))
        });
        let mut part = &rest[1..next.unwrap_or(rest.len())];
        // "… Lunch and the" before "text"
        while next.is_some() && part.last().is_some_and(|t| t.is(&["and", "with", "the"])) {
            part = &part[..part.len() - 1];
        }
        let part = if part.first().is_some_and(|t| t.is(&["saying"])) { &part[1..] } else { part };
        // "the subject is Report and the body is …"
        let is = part.len() > 1 && part[0].is(&["is"]) && matches!(key.as_str(), "subject" | "body" | "message" | "text");
        let part = if is { &part[1..] } else { part };
        // Behind "text" and "saying" stands the text itself, also when it begins with "a".
        let first = part.first().map(|t| t.low.clone()).unwrap_or_default();
        let told = !part.iter().any(|t| t.quoted) && ["a", "an", "what", "everything", "anything"].contains(&first.as_str()) && !part.iter().any(|t| t.low == "about");
        let text = if told { part.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ") } else { join(part)? };
        let label = match key.as_str() {
            "subject" => vec!["subject".to_string()],
            _ if next.is_some() || checks.iter().any(|c| matches!(c, Check::Text { label, .. } if !label.is_empty())) => vec!["body".into()],
            _ => vec![],
        };
        checks.push(Check::text(label, vec![], text));
        rest = next.map_or(&[], |n| &rest[n..]);
    }
    about.extend(place.iter().cloned());
    for c in &mut checks {
        if let Check::Text { place: at, .. } = c {
            at.clone_from(&place);
        }
    }
    Some((checks, about, place))
}

/// "the total and the tax": two things.
fn list(tokens: &[Token]) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<Token>> = vec![vec![]];
    for t in tokens {
        if !t.is(&["and"]) {
            if let Some(last) = out.last_mut() {
                last.push(Token { pause: false, ..t.clone() });
            }
        }
        if t.pause || t.is(&["and"]) {
            out.push(vec![]);
        }
    }
    out.iter().map(|t| strip(t)).filter(|w| !w.is_empty()).collect()
}

/// "B2 and B3 in the budget": the boxes and the window.
fn targets(tokens: &[Token]) -> (Vec<Vec<String>>, Vec<String>) {
    match last_position(tokens, &["in", "of", "on"]) {
        Some(i) if i > 0 => (list(&tokens[..i]), strip(&tokens[i + 1..])),
        // One word that is a cell is a box, whatever window it is in.
        _ if list(tokens).iter().all(|l| matches!(l.as_slice(), [one] if cell(one))) => (list(tokens), vec![]),
        _ => (vec![], strip(tokens)),
    }
}

/// What is to be copied: "the total and the tax from the invoice".
#[derive(Debug, Clone, Default)]
struct Source {
    what: Vec<Vec<String>>,
    from: Vec<String>,
}

fn source(tokens: &[Token], last_place: &[String]) -> Source {
    let split = position(tokens, &["from"]).or_else(|| last_position(tokens, &["in", "of", "on"]).filter(|i| *i > 0));
    match split {
        Some(i) => Source { what: list(&tokens[..i]), from: strip(&tokens[i + 1..]) },
        None => Source { what: list(tokens), from: last_place.to_vec() },
    }
}

/// One value for one box each, or one value for one place.
fn copied(s: &Source, to: &[Token]) -> Vec<Check> {
    let (labels, place) = targets(to);
    if s.what.is_empty() || (labels.is_empty() && place.is_empty()) {
        return vec![];
    }
    let one = |what: &Vec<String>, label: Vec<String>| Check::Copied { what: what.clone(), from: s.from.clone(), label, place: place.clone() };
    if labels.len() == s.what.len() {
        s.what.iter().zip(labels).map(|(w, l)| one(w, l)).collect()
    } else if labels.is_empty() && s.what.len() == 1 {
        vec![one(&s.what[0], vec![])]
    } else {
        vec![]
    }
}

/// "the total from the invoice to B2 in the budget and the tax to B3"
fn copy_all(body: &[Token], last_place: &[String]) -> Vec<Check> {
    let mut parts: Vec<&[Token]> = Vec::new();
    let mut rest = body;
    while let Some(t) = position(rest, &["to", "into"]) {
        // The next one starts at an "and" with another "to" behind it.
        let next = (t + 1..rest.len()).find(|&i| rest[i].is(&["and"]) && position(&rest[i + 1..], &["to", "into"]).is_some());
        parts.push(&rest[..next.unwrap_or(rest.len())]);
        rest = next.map_or(&[], |n| &rest[n + 1..]);
    }
    let mut out: Vec<Check> = Vec::new();
    let mut before = Source { what: vec![], from: last_place.to_vec() };
    for p in parts {
        let Some(t) = position(p, &["to", "into"]) else { return vec![] };
        let s = source(&p[..t], &before.from);
        let mut made = copied(&s, &p[t + 1..]);
        if made.is_empty() {
            return vec![];
        }
        for c in &mut made {
            if let (Check::Copied { place, .. }, Some(Check::Copied { place: earlier, .. })) = (c, out.first()) {
                if place.is_empty() {
                    place.clone_from(earlier);
                }
            }
        }
        before = s;
        out.extend(made);
    }
    out
}

fn forbidden(word: &str) -> Option<Risk> {
    Some(match word {
        "send" | "sending" | "submit" | "submitting" | "post" | "posting" | "publish" | "publishing" => Risk::Send,
        "delete" | "deleting" | "remove" | "removing" => Risk::Delete,
        "pay" | "paying" | "buy" | "buying" | "order" | "ordering" => Risk::Pay,
        "merge" | "merging" => Risk::Merge,
        "restart" | "restarting" => Risk::PowerOff,
        _ => return None,
    })
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Reading {
    /// The number of the errand, and what has to be seen.
    pub checks: Vec<(usize, Check)>,
    /// Parts nobody here understood.
    pub open: Vec<String>,
    /// "… but don't send it."
    /// With the number of checks that stand before it.
    pub never: Vec<(usize, Risk)>,
}

/// The words that hold a value until a later errand says where it goes.
pub(crate) const PICKS_UP: &[&str] = &["put", "paste", "enter", "type", "write", "add"];

#[expect(clippy::too_many_lines, reason = "one arm for each kind of errand; apart they would be harder to compare")]
pub(crate) fn read(request: &str) -> Reading {
    let mut out: Vec<(usize, Check)> = Vec::new();
    let mut open: Vec<String> = Vec::new();
    let mut never: Vec<(usize, Risk)> = Vec::new();
    let mut last_place: Vec<String> = Vec::new();
    let mut copying: Option<Source> = None;
    // "write "hello" to Jonas and send it"
    let mut addressed: Vec<String> = Vec::new();
    let chat = request.split(|c: char| !c.is_alphanumeric()).any(|w| CHATS.contains(&w.to_lowercase().as_str()) && !["outlook", "gmail", "thunderbird"].contains(&w.to_lowercase().as_str()));
    // The errand nobody understood last.
    let mut missed: Option<usize> = None;
    let mut held: Option<String> = None;
    // "make it bold", and how many checks there were then.
    let mut styled: Option<String> = None;
    let mut said = tokens(request);
    super::spoken::next_line(&mut said);
    if let Some(all) = super::spoken::layout(&said) {
        return Reading { open: vec![all], ..Default::default() };
    }
    let mut all = clauses(said);
    for c in &mut all {
        while c.len() > 1 && c[0].is(POLITE) {
            c.remove(0);
        }
    }
    for (n, clause) in all.iter().enumerate() {
        let verb = if clause[0].quoted { "" } else { clause[0].low.as_str() };
        let mut body = &clause[1..];
        // "open up", "note down", "check off"
        let particle = body.first().filter(|t| t.is(&["up", "down", "off", "out"])).map(|t| t.low.clone()).unwrap_or_default();
        let before = out.len();
        // "Open Outlook and email Ann saying …": the program is said. After other errands a new one may follow.
        // "Open Opera, enter Oslo in city, then submit it": "city" may be a box in Opera. Then it only goes on where the
        // last errand was.
        let mut home: Vec<String> = Vec::new();
        for (_, c) in out.iter().rev().filter(|(_, c)| !c.place().is_empty()) {
            match c {
                Check::Text { label, .. } if label.is_empty() => {
                    if home.is_empty() {
                        home = c.place().to_vec();
                    }
                    continue;
                }
                Check::Window { .. } => home = c.place().to_vec(),
                _ if home.is_empty() => home = c.place().to_vec(),
                _ => {}
            }
            break;
        }
        let opened = n.checked_sub(1).and_then(|n| all.get(n)).is_some_and(|c| c[0].is(&["open", "launch", "start", "go", "show", "bring"]) || (c[0].is(&["switch"]) && c.get(1).is_some_and(Token::is_to)));
        let next = all.get(n + 1).map_or("", |c| if c[0].quoted { "" } else { c[0].low.as_str() });
        // "work out 365 times 24" in a calculator, and its result.
        let (plain, inside) = match clause.iter().rposition(|t| t.is(&["in", "on", "with", "using"])) {
            Some(i) if matches!(strip(&clause[i + 1..]).as_slice(), [one] if ["calculator", "calc"].contains(&one.as_str())) => (&clause[..i], true),
            _ => (&clause[..], false),
        };
        let calculator = all[..n].iter().flatten().any(|t| t.is(&["calculator", "calc"]));
        if let Some(sum) = sums::read(plain).filter(|_| calculator || inside) {
            if !calculator {
                out.push((n, Check::Window { place: vec!["calculator".into()] }));
            }
            out.push((n, Check::Worked { sum }));
            continue;
        }
        // Files and folders themselves. With the folder that was opened just before: "open downloads and move a.pdf to …".
        let here = out.last().and_then(|(_, c)| match c {
            Check::Window { place } if clause_of(&all, out.last()).iter().any(|t| t.is(&["folder"])) || place.len() == 1 && FOLDERS.contains(&place[0].as_str()) => Some(place.join(" ")),
            Check::Filed { job } if job.deed == files::Deed::Open && job.what.is_folder => Some(job.what.name.clone()),
            _ => None,
        });
        let filed = matches!(out.last(), Some((_, Check::Filed { .. })));
        if let Some(job) = files::read(clause, filed, here.as_deref()) {
            last_place.clear();
            out.push((n, Check::Filed { job }));
            continue;
        }
        // "open Chrome, open a new tab"
        if verb == "open" && body.last().is_some_and(|t| t.is(&["tab"])) && strip(body) == ["tab"] {
            if matches!(out.last(), Some((_, Check::Window { .. }))) {
                out.push((n, Check::Pressed { key: "ctrl+t".into() }));
            } else {
                open.push(clause.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "));
            }
            continue;
        }
        // "take a screenshot": nothing of that stands anywhere to be copied.
        if verb == "take" && body.first().is_some_and(|t| t.is(&["a", "an", "some"])) {
            open.push(clause.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "));
            continue;
        }
        // "go to the second tab"
        if let Some((nth, place)) = tab(body).filter(|_| matches!(verb, "open" | "go" | "switch" | "show" | "select" | "choose" | "click" | "bring" | "press")) {
            out.push((n, Check::Tab { nth, place }));
            continue;
        }
        // "write Agenda in Word and make it bold": bold is switched on first, and then it is written.
        if let Some(labels) = style(clause) {
            let since = out.iter().rposition(|(_, c)| matches!(c, Check::Window { .. })).map_or(0, |i| i + 1);
            let texts = out[since..].iter().filter(|(_, c)| !matches!(c, Check::Switched { .. })).count();
            if let Some((at, (c, Check::Text { label: none, place, whole, .. }))) = out.iter().enumerate().next_back() {
                if none.is_empty() && texts == 1 {
                    let place = if whole.is_some() { vec![] } else { place.clone() };
                    let bold = labels.iter().map(|l| (*c, Check::Switched { label: vec![(*l).into()], on: true, place: place.clone() })).collect::<Vec<_>>();
                    out.splice(at..at, bold);
                    styled = Some(all[n].iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "));
                    continue;
                }
            }
        }
        // "copy it and paste it into Word": what NEXUS has just written or worked out.
        let points = body.first().is_some_and(|t| t.is(&["it", "that", "this"])) as usize;
        let names = if body.len() > 1 && body[0].is(&["the"]) && body[1].is(&["result", "answer", "sum", "total", "difference", "product"]) && out.iter().any(|(_, c)| matches!(c, Check::Worked { .. })) { 2 } else { points };
        if names > 0 && matches!(verb, "copy" | "paste" | "put" | "write" | "type") && (names == 1 || out.iter().any(|(_, c)| matches!(c, Check::Worked { .. }))) {
            let made = out.iter().rev().find_map(|(_, c)| match c {
                Check::Worked { sum } => Some(Some(sum.answer())),
                Check::Text { label, text, whole, .. } if label.is_empty() => Some(Some(whole.as_ref().unwrap_or(text).clone())),
                Check::Window { .. } => None,
                _ => Some(None),
            });
            if let Some(text) = made.flatten() {
                let rest = &body[names..];
                let to = rest.first().filter(|t| t.is(&["in", "into", "to"])).map(|_| strip(&rest[1..])).unwrap_or_default();
                if verb == "copy" && rest.is_empty() {
                    held = Some(text);
                    continue;
                }
                if (verb == "copy" || held.is_some() || names == 2 || matches!(out.last(), Some((_, Check::Worked { .. })))) && (rest.is_empty() || !to.is_empty()) {
                    // "into cell C2 in Excel", "in B3 of the budget in Excel"
                    let to: Vec<String> = to.into_iter().filter(|w| w != "cell").collect();
                    out.push((n, match to.split_first() {
                        Some((one, rest)) if cell(one) => Check::text(vec![one.clone()], rest.to_vec(), text),
                        _ => Check::text(vec![], to, text),
                    }));
                    continue;
                }
            }
        }
        // "press enter"
        if let ("press" | "hit", [keys @ ..]) = (verb, body) {
            let key = keys.iter().filter(|t| !t.is(&["the", "key", "and", "plus"])).map(|t| t.low.replace("control", "ctrl").replace("return", "enter")).collect::<Vec<_>>().join("+");
            if !keys.iter().any(|t| t.quoted) && super::KEYS.contains(&key.as_str()) {
                out.push((n, Check::Pressed { key }));
                continue;
            }
        }
        let after_a_file = matches!(out.last(), Some((_, Check::Filed { .. })));
        let after_a_tab = matches!(out.last(), Some((_, Check::Tab { .. })));
        let worked_out = matches!(out.last(), Some((_, Check::Worked { .. })));
        let mut add = |c: Check| out.push((n, c));
        let on_off = position(body, &["on", "off"]);
        match verb {
            "don't" | "dont" | "never" | "without" | "do" => {
                let word = body.iter().find(|t| !t.is(&["not"])).map(|t| t.low.clone()).unwrap_or_default();
                if let Some(risk) = forbidden(&word) {
                    never.push((out.len(), risk));
                    continue;
                }
                // NEXUS saves and closes only what it was told to.
                if matches!(word.as_str(), "save" | "saving") && all.iter().all(|c| !c[0].is(&["save", "close", "quit", "exit"])) || matches!(word.as_str(), "close" | "closing") && all.iter().all(|c| !c[0].is(&["close", "quit", "exit"])) {
                    continue;
                }
            }
            "open" | "launch" | "start" | "go" | "switch" | "show" | "bring"
                if verb != "switch" || on_off.is_none() || body.first().is_some_and(|t| t.is(&["to"])) =>
            {
                // "switch to dark mode"
                if verb == "switch" && body.last().is_some_and(|t| t.is(&["mode"])) && !body.iter().any(|t| t.is(&["light", "normal", "standard"])) {
                    add(Check::Switched { label: strip(body).into_iter().filter(|w| w != "to").collect(), on: true, place: vec![] });
                    continue;
                }
                // "go back", "my last document": no name that a window could have.
                if !body.iter().any(|t| t.quoted) && position(body, &["back", "last", "latest", "newest", "previous"]).is_some() {
                    open.push(clause.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "));
                    continue;
                }
                // "start directions", "open the file that I saved last", "open two Notepad windows"
                // "the pdf on my desktop": one of those that lie there
                let lies_there = last_position(body, &["on", "in"]).is_some_and(|i| i > 0 && matches!(strip(&body[i + 1..]).as_slice(), [one] if FOLDERS.contains(&one.as_str())));
                let action = lies_there || verb == "start" && body.last().is_some_and(|t| t.is(&["directions", "navigation", "recording", "timer", "download", "call", "meeting", "slideshow"]));
                let described = (1..body.len().saturating_sub(1)).any(|i| body[i].is(&["that", "which", "who"]));
                let several = body.len() > 2 && body[0].is(COUNTS) && body.last().is_some_and(|t| t.is(&["windows", "tabs", "times"]));
                if !body.iter().any(|t| t.quoted) && (action || described || several) {
                    open.push(clause.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "));
                    continue;
                }
                if !particle.is_empty() {
                    body = &body[1..];
                }
                // "open Notepad, Calculator and Paint"
                let parts: Vec<&[Token]> = body.split_inclusive(|t| t.pause || t.is(&["and"])).map(|p| p.strip_suffix(&[Token::word("and")][..]).unwrap_or(p)).filter(|p| !p.is_empty()).collect();
                if parts.len() > 2 && !body.iter().any(|t| t.quoted || t.is(&["with", "for", "to"])) && parts.iter().all(|p| p.len() <= 3 && !strip(p).is_empty()) {
                    for p in parts {
                        last_place = strip(p);
                        add(Check::Window { place: last_place.clone() });
                    }
                    continue;
                }
                // "open the calculator for me and work out 12 times 7": the second half is not known.
                let and = position(body, LINKS).unwrap_or(body.len());
                // "open Word and Excel"
                let second = (and + 1 < body.len() && body.len() - and <= 3).then(|| strip(&body[and + 1..])).filter(|p| !p.is_empty());
                if second.is_none() && and + 1 < body.len() {
                    open.push(body[and + 1..].iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "));
                }
                let place = strip(&body[..and]);
                for place in [place].into_iter().filter(|p| !p.is_empty()).chain(second) {
                    last_place.clone_from(&place);
                    add(Check::Window { place });
                }
            }
            // "close everything except Notepad": no window is called that.
            // "go to the second tab and close it": not the browser.
            "close" if after_a_tab && strip(body).iter().all(|w| w == "tab") => {}
            "close" | "quit" | "exit" if body.iter().any(|t| t.is(&["everything", "all", "except", "but", "other", "others", "every", "both"]))
                || (!body.iter().any(|t| t.quoted) && (1..body.len().saturating_sub(1)).any(|i| body[i].is(&["that", "which", "who"]))) => {}
            "close" | "quit" | "exit" => {
                for part in body.split_inclusive(|t| t.pause || t.is(&["and"])).chain(body.is_empty().then_some(body)).filter(|p| !matches!(p, [t] if t.is(&["and"]))) {
                    let place = strip(part);
                    // "type hello in Word and close it": Word, though nothing was opened by name.
                    let place = if !place.is_empty() { place } else if last_place.is_empty() { home.clone() } else { last_place.clone() };
                    if !place.is_empty() {
                        add(Check::Closed { place });
                    }
                }
            }
            "copy" | "take" | "get" | "read" | "look" | "find" if verb != "look" || particle == "up" => {
                let body = if particle == "up" { &body[1..] } else { body };
                if matches!(verb, "copy" | "take") && position(body, &["to", "into"]).is_some() {
                    for c in copy_all(body, &last_place) {
                        add(c);
                    }
                } else if PICKS_UP.contains(&next) || (next == "open" && all.get(n + 2).is_some_and(|c| !c[0].quoted && PICKS_UP.contains(&c[0].low.as_str()) && c.get(1).is_some_and(|t| t.is(&["it", "that", "them"])))) {
                    let s = source(body, &last_place);
                    if !s.what.is_empty() {
                        copying = Some(s);
                        continue;
                    }
                } else if verb == "look" {
                    let (text, place) = place_of(body);
                    if let Some(text) = join(text) {
                        let site = matches!(place.as_slice(), [one] if super::finish::SITES.contains(&one.as_str()));
                        let whole = join(body).filter(|_| !place.is_empty() && !site && !body.iter().any(|t| t.quoted));
                        add(Check::Searched { text, place, whole });
                    }
                }
            }
            "search" | "look" | "find" => {
                // "search for X in P", "search P for X", "look for X on P"
                let what = position(body, &["for"]);
                let named = what.map(|i| strip(&body[..i])).unwrap_or_default();
                let all = &body[what.map_or(0, |i| i + 1)..];
                let (text, place) = if named.is_empty() { trailing_place(all) } else { (all, named.clone()) };
                if let Some(text) = sought(text).filter(|_| verb != "find" && (verb == "search" || what.is_some())) {
                    // "weather in Oslo": Oslo is no program.
                    // "best biryani in Hyderabad on Google", "trains to Indore in Chrome": nobody looks for that.
                    let site = matches!(place.as_slice(), [one] if super::finish::SITES.contains(&one.as_str()));
                    let whole = sought(all).filter(|_| named.is_empty() && !place.is_empty() && !site && !all.iter().any(|t| t.quoted));
                    // "open YouTube and search for weather in Oslo": the place was said, so Oslo is none.
                    let said = opened && !place.iter().any(|w| super::finish::SITES.contains(&w.as_str()));
                    match whole {
                        Some(text) if said => add(Check::Searched { text, place: vec![], whole: None }),
                        whole => add(Check::Searched { text, place, whole }),
                    }
                }
            }
            "put" | "paste" | "enter" | "type" | "write" | "add"
                if copying.is_some() && body.first().is_some_and(|t| t.is(&["it", "that", "them", "both", "those", "in", "into", "to"])) =>
            {
                if let Some(s) = copying.take() {
                    let at = position(body, &["in", "into", "to"]).unwrap_or(body.len());
                    for c in copied(&s, body.get(at + 1..).unwrap_or(&[])) {
                        add(c);
                    }
                }
            }
            // "put the total from the invoice into B2 in the budget"
            "put" | "paste" | "enter" | "type" | "write" if !body.iter().any(|t| t.quoted) && matches!((position(body, &["from"]), position(body, &["into", "in", "to"])), (Some(f), Some(t)) if f < t) => {
                let t = position(body, &["into", "in", "to"]).unwrap_or(0);
                for c in copied(&source(&body[..t], &last_place), &body[t + 1..]) {
                    add(c);
                }
            }
            // "add "buy milk" and "call Ben" to my list"
            "add" | "put" if quoted_list(body).is_some_and(|(n, _)| n.len() > 1) => {
                let (texts, rest) = quoted_list(body).unwrap_or_default();
                let place: Vec<String> = strip(rest).into_iter().filter(|w| w != "list").collect();
                for text in texts {
                    add(Check::Added { text, place: place.clone() });
                }
            }
            // "add the first one to the cart": which one that is has to be seen.
            "add" | "put" if body.len() > 2 && body[0].is(&["the", "this", "that"]) && !body.iter().any(|t| t.quoted) && (body[1].is(&["one"]) || body[1].is(WHICH) && body[2].is(&["one", "two", "three", "item", "result", "product", "song", "video"])) => {}
            "add" | "put" if verb == "add" || on_list(body).is_some() => {
                // "add the task buy milk to Todoist"
                let kind = usize::from(body.first().is_some_and(|t| t.is(&["a", "an", "the", "my"])));
                let kind = kind + usize::from(kind > 0 && body.get(kind).is_some_and(|t| t.is(&["new"])));
                let named = body.len() > kind + 2 && body[kind].is(&["task", "item", "entry", "todo"]) && !body[kind].pause
                    && !body[kind + 1].quoted && !body[kind + 1].is(&["to", "in", "into", "on", "for", "about", "with", "called", "named", "that", "from", "at", "of", "and"]);
                let body = if named { &body[kind + 1..] } else { body };
                let (text, place) = match on_list(body) {
                    Some(i) => (&body[..i], strip(&body[i..]).into_iter().filter(|w| w != "list").collect()),
                    None => place_of(body),
                };
                // "open Todoist and add the keys are on the table": the program was said.
                let scene = opened && on_list(body).is_none() && !body.iter().any(|t| t.quoted) && body.get(text.len()).is_some_and(|t| t.is(&["in", "on"]));
                let (text, place) = if scene { (body, vec![]) } else { (text, place) };
                // "add dentist on Monday at five" to a calendar: a title, a day and a time.
                let calendar = all.iter().flatten().any(|t| t.is(&["calendar", "calender"])) && !text.iter().any(|t| t.quoted);
                let timed = calendar && (0..text.len()).any(|i| text[i].is(&["on", "at", "from", "tomorrow", "today", "tonight"]));
                if let Some(text) = join(text).filter(|_| !timed) {
                    add(Check::Added { text, place });
                }
            }
            // "write an email to …", "draft a mail to …", "write to Ann that …"
            "write" | "draft" | "prepare" | "compose" | "create" | "make" if letter(body) => {
                if let Some((mut contents, about, place)) = mail(body, opened) {
                    let empty = contents.is_empty();
                    // A draft to somebody by name: the name has to stand in it too.
                    let sent = body[0].is(&["to"]) || all[n + 1..].iter().any(|c| c[0].is(&["send"]));
                    let to: Vec<&str> = about.iter().filter(|w| !place.contains(w)).map(String::as_str).collect();
                    if !empty && !sent && !to.is_empty() && body.iter().any(|t| t.is(&["mail", "email", "e-mail", "subject"])) && !contents.iter().any(|c| matches!(c, Check::Text { label, .. } if label == &["to"])) {
                        let name = body.iter().filter(|t| to.contains(&t.low.as_str())).map(|t| t.text.clone()).take(to.len()).collect::<Vec<_>>().join(" ");
                        contents.insert(0, Check::text(vec!["to".into()], place.clone(), name));
                    }
                    for c in contents {
                        add(c);
                    }
                    // "Write to Ann that …" is told her only when it is sent.
                    if !empty && verb == "write" && body[0].is(&["to"]) && next != "send" {
                        add(Check::Did { risk: Risk::Send, about, place, home, by: &[] });
                    }
                }
            }
            // "it", and nobody knows what: the errand before was not understood.
            "write" | "type" | "put" | "enter" | "paste" | "add" if body.first().is_some_and(|t| t.is(&["it", "them", "that", "both"])) && body.get(1).is_none_or(|t| t.is(&["in", "into", "to", "on"])) => {}
            // "type of food he likes"
            "type" if body.first().is_some_and(|t| t.is(&["of"])) => {}
            // "put them side by side"
            "put" if body.len() > 1 && body[0].is(&["it", "them"]) && !body.iter().any(|t| t.quoted) => {}
            // "write the answer in Notepad", and the sum was not understood
            "write" | "type" | "put" | "enter" | "paste" if body.len() > 1 && body[0].is(&["the"]) && body[1].is(&["answer", "result", "sum", "total"]) && body.get(2).is_none_or(|t| t.is(&["in", "into", "to", "on"])) => {}
            // "put Rent in the subject": a box every mail has
            "write" | "type" | "put" | "enter" if mail_box(body).is_some() => {
                if let Some((text, label)) = mail_box(body).and_then(|(t, l)| Some((join(t)?, l))) {
                    add(Check::text(vec![label], vec![], text));
                }
            }
            // "write milk, eggs and bread each on a new line"
            "write" | "type" | "put" | "enter" | "add" if lines_of(body).is_some() => {
                let (text, place) = lines_of(body).unwrap_or_default();
                add(Check::text(vec![], place, text));
            }
            // How the text is to stand, and "3200 below it" when nobody knows where it is.
            "write" | "type" | "put" | "enter" | "add" if !body.iter().any(|t| t.quoted) && how_it_stands(body) => {}
            // "put the kettle on": no program, no box
            "put" if home.is_empty() && !opened && !body.iter().any(|t| t.quoted) && cells(body).is_none() && several(body).is_none() && place_of(body).1.is_empty() => {}
            // "put the computer to sleep"
            "put" if body.last().is_some_and(|t| t.is(&["sleep", "standby"])) && body.len() > 1 && body[body.len() - 2].is(&["to", "in", "into"]) => {}
            "type" | "put" | "enter" | "write" if cells(body).is_some() => {
                for c in cells(body).unwrap_or_default() {
                    add(c);
                }
            }
            "type" | "put" | "enter" | "write" if several(body).is_some() => {
                for c in several(body).unwrap_or_default() {
                    add(c);
                }
            }
            "write" | "type" | "put" | "enter" | "note" | "jot" => {
                let body = if particle == "down" { &body[1..] } else { body };
                let quoted = body.iter().any(|t| t.quoted);
                let (text, place) = place_of(body);
                let (shorter, label) = place_of(text);
                // "write "hello" into the subject in mail", "type 7 in cell d3 in the budget"
                // "put 555 1234 into Phone in Edge"
                let into = verb != "write" && (1..=3).contains(&label.len()) && text.get(shorter.len()).is_some_and(|t| t.is(&["into"]));
                let boxed = !place.is_empty() && !label.is_empty() && (quoted || into || box_words(&text[shorter.len() + 1..]));
                let (text, label, place) = match place.as_slice() {
                    // "put 12 in B4"
                    [one] if !boxed && cell(one) => (text, place, vec![]),
                    // "hello in B2 of the budget"
                    [one, rest @ ..] if !boxed && cell(one) => (text, vec![one.clone()], rest.to_vec()),
                    _ if boxed => (shorter, label, place),
                    // "put Lakshman in the name field"
                    [_, ..] if verb != "write" && body.last().is_some_and(|t| t.is(&["field", "box"])) && place.len() <= 3 => (text, place, vec![]),
                    _ => (text, vec![], place),
                };
                let to = text.len() < body.len() && body[text.len()].is_to() && label.is_empty() && !place.iter().any(|w| cell(w));
                let place = if to && next == "send" && verb == "write" { addressed = place; vec![] } else { place };
                // "enter "Dentist" in title and "Monday" in date"
                let starts: Vec<usize> = (0..body.len()).filter(|&i| body[i].quoted && (i == 0 || body[i - 1].pause || body[i - 1].is(&["and"]))).collect();
                if starts.len() > 1 && starts[0] == 0 {
                    let ends = starts[1..].iter().copied().chain([body.len()]);
                    let mut found = Vec::new();
                    for (from, to) in starts.iter().copied().zip(ends) {
                        let mut part = &body[from..to];
                        while part.last().is_some_and(|t| t.is(&["and"])) {
                            part = &part[..part.len() - 1];
                        }
                        let (text, place) = place_of(part);
                        if let (Some(text), false) = (join(text), place.is_empty()) {
                            found.push(Check::text(vec![], place, text));
                        }
                    }
                    if found.len() == starts.len() {
                        for c in found {
                            add(c);
                        }
                    }
                } else if let Some(text) = join(text) {
                    // "open notepad and write three boxes left in the garage": the garage may be part of it.
                    let whole = join(body).filter(|_| !quoted && !place.is_empty() && !last_place.is_empty() && label.is_empty());
                    add(Check::Text { label, place, text, whole });
                }
            }
            "set" | "change" | "fill" => {
                let body = if verb == "fill" && matches!(body.first(), Some(t) if t.is(&["in", "out"])) { &body[1..] } else { body };
                let (short, place) = trailing_place(body);
                // "set the city to Surat in the form in Edge"
                let short = short.strip_suffix(&[Token::word("in"), Token::word("the"), Token::word("form")][..]).unwrap_or(short);
                let found = pairs(short, if verb == "fill" { &["with", "as"] } else { &["to"] }, &place);
                // "fill in the form in opera with first name "Mia" and city "Berlin""
                let bare = position(body, &["with", "to", "as"]).is_none().then(|| listed(short, &place).or_else(|| known_boxes(short, &place))).flatten().filter(|_| verb == "fill");
                let form = position(body, &["with"]).filter(|_| verb == "fill").and_then(|w| {
                    let (_, place) = trailing_place(&body[..w]);
                    listed(&body[w + 1..], &place).or_else(|| known_boxes(&body[w + 1..], &place))
                });
                for c in form.or(bare).or(found).unwrap_or_default() {
                    add(c);
                }
            }
            "make" if position(body, &["is", "are"]).is_some() && body[0].is(&["sure"]) => {
                let is = position(body, &["is", "are"]).unwrap_or(0);
                let (state, place) = place_of(&body[is + 1..]);
                let on = match state {
                    [t] if t.is(&["on", "enabled", "active"]) => Some(true),
                    [t] if t.is(&["off", "disabled", "inactive"]) => Some(false),
                    _ => None,
                };
                let label = strip(&body[1..is]);
                if let (Some(on), false) = (on, label.is_empty()) {
                    add(Check::Switched { label, on, place });
                }
            }
            "mark" if last_position(body, &["as"]).is_some() => {
                let i = last_position(body, &["as"]).unwrap_or(0);
                let (state, place) = place_of(&body[i + 1..]);
                let label = strip(&body[..i]).into_iter().filter(|w| w != "task").collect::<Vec<_>>();
                if matches!(state, [t] if t.is(&["done", "complete", "completed", "finished"])) && !label.is_empty() {
                    add(Check::Switched { label, on: true, place });
                }
            }
            // "check for updates"
            "check" if body.first().is_some_and(|t| t.is(&["for", "if", "whether"])) => {}
            "turn" | "switch" | "enable" | "disable" | "activate" | "deactivate" | "check" | "uncheck" | "tick" | "untick" => {
                // "open Settings, then Bluetooth, and turn it off"
                if matches!(body, [it, state] if it.is(&["it", "that"]) && state.is(&["on", "off"])) && out.len() > 1 {
                    if let Some((_, Check::Window { place })) = out.last().cloned() {
                        out.pop();
                        out.push((n, Check::Switched { label: place, on: body[1].low == "on", place: vec![] }));
                        continue;
                    }
                }
                let mut add = |c: Check| out.push((n, c));
                let on = match verb {
                    "enable" | "activate" | "check" | "tick" => Some(true),
                    "disable" | "deactivate" | "uncheck" | "untick" => Some(false),
                    _ => on_off.map(|i| body[i].low == "on"),
                };
                let mut rest = body.to_vec();
                if let Some(i) = on_off.filter(|_| matches!(verb, "turn" | "switch") || !particle.is_empty()) {
                    let pause = rest.remove(i).pause;
                    if let Some(t) = i.checked_sub(1).and_then(|i| rest.get_mut(i)) {
                        t.pause |= pause;
                    }
                }
                let (label, place) = place_of(&rest);
                // "turn Wi-Fi and Bluetooth off"
                for part in label.split(|t| t.is(&["and"])) {
                    let label: Vec<String> = without_kind(strip(part).into_iter().filter(|w| w != "both").collect());
                    if let (Some(on), false) = (on, label.is_empty()) {
                        add(Check::Switched { label, on, place: place.clone() });
                    }
                }
            }
            "delete" | "remove" | "erase" => {
                let (what, place) = match last_position(body, &["from", "in"]) {
                    Some(i) if i > 0 => (&body[..i], strip(&body[i + 1..]).into_iter().filter(|w| w != "list").collect()),
                    _ => (body, vec![]),
                };
                // "delete old.txt and notes.txt"
                let files: Vec<&Token> = what.iter().filter(|t| !t.is(&["and", "the", "file", "files", "both"])).collect();
                if files.len() > 1 && files.iter().all(|t| t.quoted || extension(&t.text)) {
                    for t in files {
                        add(Check::Gone { name: if t.quoted { t.text.clone() } else { t.low.clone() }, place: place.clone() });
                    }
                    continue;
                }
                // "buy milk from my list in Todoist", "the task buy milk"
                let what = position(what, &["from"]).filter(|&f| f > 0 && !what[f..].iter().any(|t| t.quoted)).map_or(what, |f| &what[..f]);
                let name = if what.iter().any(|t| t.quoted) { join(what) } else { Some(without_kind(strip(what)).join(" ")) };
                if let Some(name) = name.filter(|n| !n.is_empty()) {
                    add(Check::Gone { name, place });
                }
            }
            "save" => match position(body, &["as", "under"]) {
                Some(i) => {
                    let rest = &body[i + 1..];
                    let rest = if rest.len() > 1 && !rest.iter().any(|t| t.quoted) && rest[0].is(&["the"]) && rest.get(1).is_some_and(|t| t.is(&["name"])) { &rest[2..] } else { rest };
                    // "on the desktop as plan", "as plan.txt in documents", "as plan on the desktop"
                    let before = last_position(&body[..i], &["in", "to", "on", "into"]).map(|k| strip(&body[k + 1..i])).unwrap_or_default();
                    let at = last_position(rest, &["in", "to", "on", "into"]).filter(|&k| k > 0 && !rest[k..].iter().any(|t| t.quoted));
                    let behind = at.map(|k| strip(&rest[k + 1..])).unwrap_or_default();
                    let known = |p: &[String]| matches!(p, [one] if FOLDERS.contains(&one.as_str()));
                    let named = at.is_some_and(|k| k == 1 && (rest[0].quoted || extension(&rest[0].text)));
                    let program = behind.clone();
                    let rest = if let Some(k) = at.filter(|_| named || known(&behind)) { &rest[..k] } else { rest };
                    // Any other place is the program: "save it as report.docx in Word".
                    let folder = [before, behind].into_iter().find(|p| known(p)).and_then(|mut p| p.pop());
                    // "save as hello.txt in Notepad": in that one, whatever else is open.
                    let program = Some(program).filter(|p| named && p.len() == 1 && !known(p));
                    if let Some(place) = program.filter(|p| !out.iter().any(|(_, c)| c.place().iter().any(|w| p.contains(w)))) {
                        out.push((n, Check::Window { place }));
                    }
                    // Most programs write a text into a file of that name and no pdf.
                    if let Some(name) = join(rest).filter(|n| !n.to_lowercase().ends_with(".pdf")) {
                        out.push((n, Check::Saved { name: Some(name), folder }));
                    }
                }
                _ if strip(body).iter().all(|w| ["changes", "event", "entry", "contact", "everything", "note", "settings", "appointment", "sheet"].contains(&w.as_str())) => {
                    add(Check::Saved { name: None, folder: None });
                }
                _ => {}
            },
            // "look up the weather and send it to Ann": what was found is no text anybody has.
            "send" | "email" | "message" if body.first().is_some_and(|t| t.is(&["it", "that"])) && n > 0 && (all[n - 1][0].is(&["search", "look", "find"]) || worked_out) => {}
            // "send Ravi the file": which one is not said, and a message without it is not what was meant.
            "send" | "email" | "message"
                if (1..body.len()).any(|i| {
                    let thing = body[i].is(&["file", "files", "folder", "document", "page", "sheet", "spreadsheet"]) && body[i - 1].is(&["the", "my", "this", "that", "a", "our"]);
                    thing && body.get(i + 1).is_none_or(|t| body[i].pause || t.is(&["to", "on", "in", "via", "over", "by"]))
                }) => {}
            // "move the newest pdf to documents and send it to Papa": nothing is open that could be sent.
            "send" | "email" | "message" if body.first().is_some_and(|t| t.is(&["it", "that", "them"])) && (after_a_file || n > 0 && missed == Some(n - 1)) => {}
            // "leave the rest"
            "leave" if body.len() > 1 && body[1].is(&["rest", "others", "other"]) => continue,
            "send" | "email" | "message" | "tell"
                if body.iter().any(|t| t.quoted || t.low.contains('@') || t.is(MAIL_PARTS) || t.is(LETTERS))
                    || strip(body).iter().any(|w| !["off", "out", "form"].contains(&w.as_str())) =>
            {
                // "tell Ann in slack that …"
                if let Some((contents, about, place)) = mail(body, opened) {
                    let says = !contents.is_empty();
                    for c in contents {
                        add(c);
                    }
                    if says || verb != "tell" {
                        add(Check::Did { risk: Risk::Send, about: about.into_iter().filter(|w| w != "off").collect(), place, home, by: &[] });
                    }
                }
            }
            // "put Lakshman in the name field and submit it", and the field was not understood: nothing half filled is sent.
            "send" | "submit" | "post" | "publish" if n > 0 && missed == Some(n - 1) && body.first().is_none_or(|t| t.is(&["it", "that", "them"])) => {}
            "send" | "submit" | "post" | "publish" => {
                let mut deed = did(Risk::Send, body, &home);
                if let Check::Did { about, .. } = &mut deed {
                    if about.is_empty() {
                        *about = std::mem::take(&mut addressed);
                    }
                }
                add(deed);
            }
            // "buy milk is done, tick it": nothing is bought.
            "pay" | "buy" | "order" if position(body, &["is", "was", "are"]).is_none() => add(did(Risk::Pay, body, &home)),
            "merge" => add(did(Risk::Merge, body, &home)),
            "shut" | "shutdown" | "restart" | "reboot" if verb != "shut" || body.first().is_none_or(|t| t.is(&["down", "it"]) || body.iter().any(|t| t.is(&["computer", "pc", "laptop", "machine", "down"]))) => {
                let about: Vec<String> = strip(body).into_iter().filter(|w| !matches!(w.as_str(), "down" | "computer" | "pc" | "laptop" | "machine")).collect();
                let by: &[&str] = if verb.starts_with("shut") { &["shut down", "shutdown", "power off", "turn off"] } else { &["restart", "reboot"] };
                // "at ten tonight" is not now.
                if !about.iter().any(|w| ["at", "after", "before", "when", "until", "if", "unless"].contains(&w.as_str()) || WHEN.contains(&w.as_str())) {
                    add(Check::Did { risk: Risk::PowerOff, about, place: vec![], home: vec![], by });
                }
            }
            _ => {}
        }
        // Not "the first name", which is a box.
        let described = out[before.min(out.len())..].iter().any(|(_, c)| doubt::doubtful(c, clause, chat));
        if described {
            out.truncate(before);
        }
        if out.len() == before {
            missed = Some(n);
            open.push(clause.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "));
        }
    }
    if let Some(s) = copying {
        open.push(format!("copy {}", s.what.concat().join(" ")));
    }
    one_text(&mut out);
    // "write Chapter 1, make it bold, then on a new line write …": only the first part, and that is not done here.
    if let Some(how) = styled {
        let first = out.iter().position(|(_, c)| matches!(c, Check::Switched { label, .. } if label.len() == 1 && ["bold", "italic", "underline"].contains(&label[0].as_str())));
        let texts = first.map_or(0, |i| out[i..].iter().filter(|(_, c)| matches!(c, Check::Text { .. } | Check::Added { .. })).count());
        // "write Invoice in bold and below it …": only the first line of it
        let lines = out.iter().any(|(_, c)| matches!(c, Check::Text { text, .. } if text.contains('\n')));
        if texts != 1 || lines {
            open.push(how);
        }
    }
    // "message Papa saying hello and send it" is one message.
    let sends = |c: &Check, bare: bool| matches!(c, Check::Did { risk: Risk::Send, about, .. } if about.is_empty() == bare);
    let mut i = 1;
    while i < out.len() {
        if sends(&out[i - 1].1, false) && sends(&out[i].1, true) {
            out.remove(i);
        } else {
            i += 1;
        }
    }
    // "fill in the form and don't submit it", and something was read as sending after all
    let crossed = |i: usize, c: &Check| matches!(c, Check::Did { risk, .. } if never.iter().any(|(n, r)| *n == i + 1 && r == risk));
    if let Some(i) = (0..out.len()).find(|&i| crossed(i, &out[i].1)) {
        let (n, c) = out.remove(i);
        for (k, _) in &mut never {
            *k -= usize::from(*k > i);
        }
        open.push(all.get(n).map_or_else(|| c.describe(), |c| c.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ")));
    }
    if let Some(word) = doubt::lost(request, &out).filter(|_| open.is_empty() && !out.is_empty()) {
        open.push(format!("the part with \"{word}\""));
    }
    Reading { checks: out, open, never }
}

/// "… on Friday at 10" is no program.
pub(crate) const WHEN: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "today", "tomorrow", "tonight", "morning", "evening", "afternoon"];

/// Folders everybody has.
pub(crate) const FOLDERS: &[&str] = &["desktop", "documents", "downloads", "pictures", "music", "videos"];

/// "milk, eggs and bread each on a new line", "one two three on separate lines": the text with its lines, and where.
fn lines_of(body: &[Token]) -> Option<(String, Vec<String>)> {
    const TAILS: &[&[&str]] = &[
        &["each", "on", "a", "new", "line"], &["each", "on", "its", "own", "line"], &["each", "on", "a", "separate", "line"], &["each", "in", "a", "new", "line"], &["on", "separate", "lines"], &["in", "separate", "lines"], &["one", "per", "line"],
    ];
    let (at, n) = TAILS.iter().find_map(|t| (1..body.len()).find(|&i| t.len() <= body.len() - i && t.iter().zip(&body[i..]).all(|(w, b)| b.is(&[w]))).map(|i| (i, t.len())))?;
    let behind = &body[at + n..];
    let place = match behind {
        [] => vec![],
        [link, rest @ ..] if link.is(&["in", "into"]) && !rest.is_empty() => strip(rest),
        _ => return None,
    };
    // "… in Notepad, each on a new line"
    let (items, place) = match body[..at].iter().rposition(|t| t.is(&["in", "into"])) {
        Some(i) if place.is_empty() && i > 1 && (i + 1..i + 3).contains(&(at - 1)) => (&body[..i], strip(&body[i + 1..at])),
        _ => (&body[..at], place),
    };
    let mut lines: Vec<Vec<&str>> = vec![vec![]];
    let listed = items[..items.len() - 1].iter().any(|t| t.pause || t.is(&["and"]));
    for (i, t) in items.iter().enumerate() {
        let split = i > 0 && (!listed || items[i - 1].pause || t.is(&["and"]));
        if split && lines.last().is_some_and(|l| !l.is_empty()) {
            lines.push(vec![]);
        }
        if !t.is(&["and"]) {
            lines.last_mut()?.push(&t.text);
        }
    }
    let text = lines.iter().filter(|l| !l.is_empty()).map(|l| l.join(" ")).collect::<Vec<_>>();
    (text.len() > 1).then(|| (text.join("\n"), place))
}

/// "type one, press enter and type two" is one text of two lines. An Enter that only ends a line cannot be seen.
fn one_text(checks: &mut Vec<(usize, Check)>) {
    let mut i = 0;
    while i + 2 < checks.len() {
        let next = match &checks[i..i + 3] {
            [(_, Check::Text { label, text: a, .. }), (_, Check::Pressed { key }), (_, Check::Text { label: l, text: b, whole, place })] if label.is_empty() && l.is_empty() && place.is_empty() && whole.is_none() && key == "enter" => Some(format!("{a}\n{b}")),
            _ => None,
        };
        if let (Some(all), Check::Text { text, whole, .. }) = (next, &mut checks[i].1) {
            (*text, *whole) = (all, None);
            checks.drain(i + 1..i + 3);
        } else {
            i += 1;
        }
    }
}

/// "one two three each on a new line", "3200 below it": more than a text.
fn how_it_stands(body: &[Token]) -> bool {
    let low: Vec<&str> = body.iter().map(|t| t.low.as_str()).collect();
    let n = low.len();
    let lines = n > 3 && ["line", "lines", "row", "rows"].contains(&low[n - 1]) && low[n.saturating_sub(7)..].windows(2).any(|w| matches!(w, ["each", _] | ["one", "per"] | ["on" | "in", "separate" | "different"]));
    let beside = n > 2 && low[n - 1] == "it" && ["below", "under", "beneath", "above", "beside", "underneath"].contains(&low[n - 2]) || n > 3 && low.ends_with(&["next", "to", "it"]);
    lines || beside
}

/// "12, 13 and 14 into B4, B5 and B6 in Excel". An empty list: the numbers and the cells do not match.
fn cells(body: &[Token]) -> Option<Vec<Check>> {
    let into = position(body, &["into", "in"])?;
    let mut names: Vec<String> = Vec::new();
    let mut at = into + 1;
    while let Some(t) = body.get(at).filter(|t| t.is(&["and", "cells"]) || (!t.quoted && cell(&t.low))) {
        if !t.is(&["and", "cells"]) {
            names.push(t.low.clone());
        }
        at += 1;
    }
    if names.len() < 2 {
        return None;
    }
    let texts: Vec<String> = body[..into].iter().filter(|t| !t.is(&["and", "the", "numbers", "values"])).map(|t| t.text.clone()).collect();
    let place = strip(body.get(at..).unwrap_or(&[]).iter().filter(|t| !t.is(&["in", "of"])).cloned().collect::<Vec<_>>().as_slice());
    if texts.len() != names.len() {
        return Some(Vec::new());
    }
    Some(names.into_iter().zip(texts).map(|(c, t)| Check::text(vec![c], place.clone(), t)).collect())
}

/// "… on my list": where the list begins.
fn on_list(body: &[Token]) -> Option<usize> {
    let i = body.iter().rposition(|t| t.is(&["list"]))?;
    let from = body[..i].iter().rposition(|t| t.is(&["on", "to", "in"]))?;
    (i - from <= 3).then_some(from)
}

/// "an email to …", "to ann@example.com that …": something that goes to somebody.
pub(crate) fn letter(body: &[Token]) -> bool {
    let kind = body.iter().take(4).position(|t| t.is(&["email", "e-mail", "mail", "message"]));
    let article = body.first().is_some_and(|t| t.is(&["a", "an", "the", "new"]));
    let goes = |i: usize| body.get(i).is_some_and(|t| t.is(&["to", "with", "saying"]));
    // "an email in Gmail to …"
    let to = kind.is_some_and(|k| goes(k + 1) || (body.get(k + 1).is_some_and(|t| t.is(&["in", "on"])) && (goes(k + 3) || goes(k + 4))));
    (article && to) || (body.first().is_some_and(|t| t.is(&["to"])) && body.iter().any(|t| t.is(&["that", "saying"])))
}

/// Like `place_of`, but "to" belongs to the text here.
fn trailing_place(tokens: &[Token]) -> (&[Token], Vec<String>) {
    let quoted = tokens.iter().rposition(|t| t.quoted).map_or(0, |i| i + 1);
    match last_position(&tokens[quoted..], &["in", "inside", "on"]) {
        Some(i) if quoted + i > 0 && quoted + i + 1 < tokens.len() && !when(&strip(&tokens[quoted + i + 1..])) => {
            (&tokens[..quoted + i], strip(&tokens[quoted + i + 1..]))
        }
        _ => (tokens, Vec::new()),
    }
}
