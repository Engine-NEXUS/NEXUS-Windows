//! What the model may answer: one step on one line, or up to eight numbered steps, from a closed list. Everything else
//! is refused, and of an answer with one bad line nothing runs.
//!
//! ```text
//! open "Notepad" -> window "Notepad"
//! click 7 "Save" -> gone "Unsaved"
//! type 4 "118.40" -> value 4 "118.40"
//! key ctrl+s -> change
//! scroll down -> text "Privacy"
//! wait 1000 -> text "Ready"
//! done
//! ask "Which of the two invoices?"
//!
//! 1: open "Notepad" -> window "Notepad"
//! 2 after 1: type "Text editor" "Buy milk" -> value "Buy milk"
//! 3 after 2 risky: click "Delete" at "old.txt" -> gone "old.txt"
//! ```
//!
//! A control on the screen is named twice, by its number and by its name, and both must fit: a model that lost track of
//! the list is caught here (Opensky binds a reference to one picture for the same reason, `app/commands.js`
//! `referenceStep`). Only a numbered step may name a control without its number, because it may not be there yet.

use super::finish::{norm, same_value};
use super::plan::{Action, Seen, Step, Target, MOST_PLANNED, OWN};
use super::{prompt, Control, Outcome, View};

/// The most an answer may cost; the request should set its `max_tokens` to this.
pub const MOST_TOKENS: u32 = 500;
/// One line.
const MOST_CHARS: usize = 640;
const MOST_TYPED: usize = 500;
const MOST_NAME: usize = 80;

/// Keys that may be pressed. No Alt+F4, no Windows key, no Ctrl+W: closing and leaving go through named buttons.
pub const KEYS: &[&str] = &[
    "enter", "tab", "shift+tab", "escape", "up", "down", "left", "right", "home", "end", "pageup", "pagedown",
    "backspace", "delete", "ctrl+a", "ctrl+c", "ctrl+v", "ctrl+s", "ctrl+f", "ctrl+l", "ctrl+n", "ctrl+t",
    "ctrl+o", "ctrl+enter",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Open { app: String },
    Click { control: u64 },
    Type { control: u64, text: String },
    Key { key: String },
    Scroll { down: bool },
    Wait { ms: u64 },
}

/// What the model expects to see after the step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    Window(String),
    Value(u64, String),
    Switched(u64, bool),
    Text(String),
    Gone(String),
    Change,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reply {
    /// At least one.
    Steps(Vec<Step>),
    Done,
    Ask(String),
}

impl Act {
    /// The step in words, from the screen and not from the model.
    pub(crate) fn describe(&self, view: &View) -> String {
        let name = |id: &u64| {
            view.control(*id).map_or("a control".to_string(), |c| {
                let name = prompt::clean(&c.name, 40);
                if c.near.is_empty() { format!("\"{name}\"") } else { format!("\"{name}\" at {}", prompt::clean(&c.near, 40)) }
            })
        };
        match self {
            Act::Open { app } => format!("open {}", super::files::last(app)),
            Act::Click { control } => format!("press {}", name(control)),
            Act::Type { control, text } => {
                let short: String = text.chars().take(60).collect();
                let more = if text.chars().count() > 60 { "…" } else { "" };
                format!("type \"{short}{more}\" into {}", name(control))
            }
            Act::Key { key } => format!("press {key}"),
            Act::Scroll { down } => format!("scroll {}", if *down { "down" } else { "up" }),
            Act::Wait { .. } => "wait".into(),
        }
    }

    /// Two steps with the same signature do the same thing (Opensky's `repeats`, by name instead of by place).
    pub(crate) fn signature(&self, view: &View) -> String {
        let place = |id: &u64| {
            let c = view.control(*id);
            format!("{}|{}", view.window.title, c.map_or(String::new(), |c| format!("{:?}|{}|{}", c.role, c.near, c.name)))
        };
        match self {
            Act::Open { app } => format!("open|{}", norm(app)),
            Act::Click { control } => format!("click|{}", place(control)),
            Act::Type { control, text } => format!("type|{}|{text}", place(control)),
            Act::Key { key } => format!("key|{key}"),
            Act::Scroll { down } => format!("scroll|{down}"),
            Act::Wait { .. } => "wait".into(),
        }
    }

    /// Steps that are normal to repeat: they move on by one each time.
    pub(crate) fn moves_on(&self) -> bool {
        match self {
            Act::Key { key } => matches!(key.as_str(), "tab" | "down" | "right" | "up" | "left" | "pagedown" | "pageup"),
            Act::Scroll { .. } => true,
            _ => false,
        }
    }
}

impl Expect {
    /// Only what was named and then seen is `AsExpected`. That something changed proves nothing (DeskDive's
    /// `Uncertain`: "Target pixels changed. The requested effect is unverified").
    pub(crate) fn met(&self, act: &Act, before: &View, after: &View) -> Outcome {
        // Typed text has to be there, whatever the model expected.
        if let Act::Type { control, text } = act {
            if let Some(c) = after.control(*control) {
                if c.value.as_deref().is_some_and(|v| !same_value(v, text) && !norm(v).contains(&norm(text))) {
                    return Outcome::Otherwise;
                }
            }
        }
        let has = |v: &View, t: &str| {
            let t = norm(t);
            norm(&v.window.title).contains(&t) || v.strings().any(|s| norm(s).contains(&t))
        };
        let proven = |yes: bool| if yes { Outcome::AsExpected } else { Outcome::Otherwise };
        match self {
            Expect::Window(t) => proven(super::finish::names(t, &after.window)),
            Expect::Value(id, text) => match after.control(*id).and_then(|c| c.value.as_deref()) {
                Some(v) => proven(same_value(v, text) || norm(v).contains(&norm(text))),
                None => Outcome::Changed,
            },
            Expect::Switched(id, on) => match after.control(*id).and_then(|c| c.on) {
                Some(now) => proven(now == *on),
                None => Outcome::Changed,
            },
            Expect::Text(t) if has(before, t) => Outcome::Changed,
            Expect::Text(t) => proven(has(after, t)),
            Expect::Gone(t) if !has(before, t) => Outcome::Changed,
            Expect::Gone(t) => proven(!has(after, t)),
            Expect::Change => Outcome::Changed,
        }
    }
}

#[derive(Default)]
struct Line<'a> {
    rest: &'a str,
}

impl<'a> Line<'a> {
    fn word(&mut self) -> &'a str {
        let s = self.rest.trim_start_matches(' ');
        let end = s.find(' ').unwrap_or(s.len());
        self.rest = &s[end..];
        &s[..end]
    }

    fn next_is(&mut self, word: &str) -> bool {
        let rest = self.rest.trim_start_matches(' ').strip_prefix(word).filter(|r| r.starts_with(' '));
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    /// A text with a space or the end behind it.
    fn quoted(&mut self, most: usize) -> Result<String, String> {
        let out = self.quoted_loose(most)?;
        if !(self.rest.is_empty() || self.rest.starts_with(' ')) {
            return Err("a stray character after a quote".into());
        }
        Ok(out)
    }

    fn quoted_loose(&mut self, most: usize) -> Result<String, String> {
        let s = self.rest.trim_start_matches(' ');
        let mut chars = s.char_indices();
        if chars.next().map(|(_, c)| c) != Some('"') {
            return Err("a text must stand in double quotes".into());
        }
        let mut out = String::new();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => {
                    self.rest = &s[i + 1..];
                    if out.trim().is_empty() {
                        return Err("an empty text".into());
                    }
                    if out.chars().count() > most {
                        return Err("a text that is too long".into());
                    }
                    return Ok(out);
                }
                '\\' => match chars.next() {
                    Some((_, e @ ('"' | '\\'))) => out.push(e),
                    _ => return Err("only \\\" and \\\\ may be escaped".into()),
                },
                c => out.push(c),
            }
        }
        Err("a quote that is never closed".into())
    }

    /// `click 10 "Delete" (Pay rent)`: what SCREEN shows beside the name. It has to be the right one.
    fn beside(&mut self, near: &str) -> Result<(), String> {
        let Some(rest) = self.rest.trim_start_matches(' ').strip_prefix('(') else { return Ok(()) };
        let Some(end) = rest.find(") ") else { return Err("a bracket that is never closed".into()) };
        if rest[..end] != prompt::clean(near, prompt::NAME) {
            return Err(format!("it does not stand beside {}", &rest[..end]));
        }
        self.rest = &rest[end + 1..];
        Ok(())
    }

    fn number(&mut self) -> Result<u64, String> {
        let w = self.word();
        if w.is_empty() || w.len() > 5 || !w.bytes().all(|b| b.is_ascii_digit()) {
            return Err("a number is missing".into());
        }
        w.parse().map_err(|_| "a number is missing".into())
    }

    fn end(&self) -> Result<(), String> {
        if self.rest.trim_matches(' ').is_empty() { Ok(()) } else { Err("something after the end of the step".into()) }
    }
}

/// `shown`: the control behind each number of the request, starting at 1.
pub(crate) fn parse(raw: &str, shown: &[u64], view: &View) -> Result<Reply, String> {
    let text = raw.trim_matches([' ', '\n', '\r']);
    if text.is_empty() {
        return Err("an empty answer".into());
    }
    if text.len() > MOST_CHARS * MOST_PLANNED {
        return Err("too long".into());
    }
    let mut lines: Vec<&str> = text.split('\n').map(|l| l.trim_matches([' ', '\r'])).filter(|l| !l.is_empty()).collect();
    if lines.iter().any(|l| l.len() > MOST_CHARS) {
        return Err("too long".into());
    }
    if lines.iter().any(|l| risk_hidden(l)) {
        return Err("hidden characters".into());
    }
    let numbered = |l: &str| l.starts_with(|c: char| c.is_ascii_digit());
    // Real models write the steps they expect one below the other, without numbers, and often with "done" at the end. They
    // were written for the screen as it is now, so only the first one runs; then the model sees what came of it.
    let verb = |l: &str| ["open ", "click ", "type ", "key ", "scroll ", "wait "].iter().any(|v| l.starts_with(v));
    if verb(lines[0]) && lines.iter().all(|l| verb(l) || *l == "done") {
        lines.truncate(1);
    }
    // "6 after 5: done": the loop sees that for itself
    if lines.len() > 1 && numbered(lines[0]) && lines.last().is_some_and(|l| *l == "done" || numbered(l) && l.ends_with(": done")) {
        lines.pop();
    }
    if lines.len() == 1 && !numbered(lines[0]) {
        let mut line = Line { rest: lines[0] };
        match line.word() {
            "done" => return line.end().map(|()| Reply::Done),
            "ask" => {
                let q = line.quoted(200)?;
                return line.end().map(|()| Reply::Ask(q));
            }
            _ => {}
        }
        return step(Step1 { id: 1, line: Line { rest: lines[0] }, ..Step1::default() }, true, shown, view).map(|s| Reply::Steps(vec![s]));
    }
    if lines.len() > MOST_PLANNED {
        return Err(format!("more than {MOST_PLANNED} steps"));
    }
    if !lines.iter().all(|l| numbered(l)) {
        return Err("several lines, and not every one is a numbered step".into());
    }
    // `2 "Later" -> …` is the number and the name of a button, and only the word "click" is missing
    if lines.len() == 1 && lines[0].trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(" \"") {
        let whole = format!("click {}", lines[0]);
        return step(Step1 { id: 1, line: Line { rest: &whole }, ..Step1::default() }, true, shown, view).map(|s| Reply::Steps(vec![s]));
    }
    // A list is run step by step and looked at after each one: what stands before the first bad line is still good.
    let mut steps = Vec::new();
    for l in &lines {
        match head(l).and_then(|h| step(h, false, shown, view)) {
            Ok(s) => steps.push(s),
            Err(why) if steps.is_empty() => return Err(why),
            Err(_) => break,
        }
    }
    // "2 after 1" as the first line goes on counting from the answer before: that step is behind us
    let first = steps[0].id;
    for s in &mut steps {
        s.after.retain(|n| *n >= first);
    }
    let ids: Vec<u32> = steps.iter().map(|s| s.id).collect();
    steps.retain(|s| s.after.iter().all(|n| ids.contains(n)));
    if steps.is_empty() { Err("a step waits for one that does not exist".into()) } else { Ok(Reply::Steps(steps)) }
}

/// What stands before the step itself.
#[derive(Default)]
struct Step1<'a> {
    id: u32,
    after: Vec<u32>,
    program: String,
    risky: bool,
    line: Line<'a>,
}

/// `3 after 1,2 in "Notepad" risky: …`
fn head(line: &str) -> Result<Step1<'_>, String> {
    let small = |w: &str| w.parse::<u32>().ok().filter(|n| (1..100).contains(n)).ok_or_else(|| "a step number is missing".to_string());
    let digits = line.find(|c: char| !c.is_ascii_digit()).unwrap_or(line.len());
    let mut s = Step1 { id: small(&line[..digits])?, line: Line { rest: &line[digits..] }, ..Step1::default() };
    loop {
        let rest = s.line.rest.trim_start_matches(' ');
        if let Some(rest) = rest.strip_prefix(':') {
            s.line.rest = rest;
            return Ok(s);
        }
        s.line.rest = rest;
        if let Some(rest) = rest.strip_prefix("risky") {
            s.risky = true;
            s.line.rest = rest;
        } else if let Some(rest) = rest.strip_prefix("in ") {
            s.line.rest = rest;
            s.program = program(s.line.quoted_loose(40)?)?;
        } else if let Some(rest) = rest.strip_prefix("after ") {
            let end = rest.find(|c: char| !(c.is_ascii_digit() || c == ',' || c == ' ')).unwrap_or(rest.len());
            for n in rest[..end].split(',') {
                s.after.push(small(n.trim())?);
            }
            s.line.rest = &rest[end..];
        } else {
            return Err("a numbered step looks like: 2 after 1: click 3 \"Save\" -> change".into());
        }
    }
}

fn program(name: String) -> Result<String, String> {
    if !name.chars().all(|c| c.is_alphanumeric() || " .+-&".contains(c)) || !name.chars().any(char::is_alphanumeric) {
        return Err("open takes the plain name of a program".into());
    }
    Ok(name.trim().to_string())
}

fn step(head: Step1, only: bool, shown: &[u64], view: &View) -> Result<Step, String> {
    let Step1 { id, after, program: mut place, risky, mut line } = head;
    let control = |n: u64| {
        let id = n.checked_sub(1).and_then(|i| shown.get(i as usize)).ok_or(format!("there is no control {n}"))?;
        view.control(*id).ok_or(format!("there is no control {n}"))
    };
    let on_screen = |c: &Control| Target { name: c.name.clone(), near: c.near.clone(), seen: Some(Seen { id: c.id, role: c.role, on: c.on }) };
    // Only what runs right now has to be usable right now.
    let now = only || after.is_empty();
    let by_name = |line: &mut Line| -> Result<Option<Target>, String> {
        if !line.rest.trim_start_matches(' ').starts_with('"') {
            return Ok(None);
        }
        // `"" at "First name"`: a box without a name of its own.
        let unnamed = line.rest.trim_start_matches(' ').strip_prefix("\"\" at ");
        let name = match unnamed {
            Some(rest) => {
                line.rest = rest;
                return Ok(Some(Target { name: String::new(), near: line.quoted_loose(MOST_NAME)?, seen: None }));
            }
            None => line.quoted_loose(MOST_NAME)?,
        };
        let near = if line.next_is("at") { line.quoted_loose(MOST_NAME)? } else { String::new() };
        Ok(Some(Target { name, near, seen: None }))
    };
    let mut target = None;
    let action = match line.word() {
        "open" => {
            place = program(line.quoted(40)?)?;
            Action::Open
        }
        "click" => {
            target = by_name(&mut line)?;
            if target.is_none() {
                let n = line.number()?;
                let c = control(n)?;
                if line.quoted(MOST_NAME)? != prompt::clean(&c.name, prompt::NAME) {
                    return Err(format!("control {n} has another name"));
                }
                line.beside(&c.near)?;
                if !c.enabled && now {
                    return Err(format!("control {n} is greyed out"));
                }
                target = Some(on_screen(c));
            }
            Action::Click
        }
        "type" => {
            target = by_name(&mut line)?;
            if target.is_none() {
                let n = line.number()?;
                let c = control(n)?;
                if !c.role.takes_text() || (!c.enabled && now) {
                    return Err(format!("control {n} takes no text"));
                }
                target = Some(on_screen(c));
            }
            let mut text = line.quoted(MOST_TYPED)?;
            // `type 3 "First name" "Jo"`: the name of the box first, as with a click
            let named = target.as_ref().is_some_and(|t| t.seen.is_some() && !t.name.is_empty() && prompt::clean(&t.name, prompt::NAME) == text);
            if named && line.rest.trim_start_matches(' ').starts_with('"') {
                text = line.quoted(MOST_TYPED)?;
            }
            Action::Type(text)
        }
        "key" => {
            let key = line.word().trim_matches('"').to_lowercase();
            if !KEYS.contains(&key.as_str()) {
                return Err("that key is not on the list".into());
            }
            Action::Key(key)
        }
        "scroll" => match line.word() {
            "down" => Action::Scroll { down: true },
            "up" => Action::Scroll { down: false },
            _ => return Err("scroll takes up or down".into()),
        },
        "wait" => match line.number()? {
            ms @ 100..=5000 => Action::Wait { ms },
            _ => return Err("wait takes 100 to 5000".into()),
        },
        "done" | "ask" if !only => return Err("done and ask stand alone".into()),
        _ => return Err("that action is not on the list".into()),
    };
    if line.word() != "->" {
        return Err("after the step must come -> and what you expect to see".into());
    }
    let own = || if target.is_some() { Ok(OWN) } else { Err("the expectation names no control".to_string()) };
    let expect = match line.word() {
        "window" => Expect::Window(line.quoted(MOST_NAME)?),
        "value" => {
            let id = if line.rest.trim_start_matches(' ').starts_with('"') { own()? } else { control(line.number()?)?.id };
            Expect::Value(id, line.quoted(MOST_TYPED)?)
        }
        w @ ("on" | "off") => {
            let id = if line.end().is_ok() { own()? } else { control(line.number()?)?.id };
            Expect::Switched(id, w == "on")
        }
        "text" => Expect::Text(line.quoted(MOST_NAME)?),
        "gone" => Expect::Gone(line.quoted(MOST_NAME)?),
        "change" => Expect::Change,
        _ => return Err("the expectation is not on the list".into()),
    };
    // "window "Save" | text "saved"": the first of several guesses is the expectation
    if !line.rest.trim_start_matches(' ').starts_with("| ") {
        line.end()?;
    }
    Ok(Step { id, program: place, target, action, after, risky, expect })
}

/// Control characters and characters nobody can see.
fn risk_hidden(text: &str) -> bool {
    super::risk::visible(text) != text
}
