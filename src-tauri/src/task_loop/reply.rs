//! What the model may answer: one line, one action, from a closed list. Everything else is refused.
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
//! ```
//!
//! A control is named twice, by its number and by its name, and both must fit: a model that lost track of the list
//! is caught here (Opensky binds a reference to one picture for the same reason, `app/commands.js` `referenceStep`).

use super::finish::{norm, same_value};
use super::{prompt, Outcome, View};

/// The most an answer may cost; the request should set its `max_tokens` to this.
pub const MOST_TOKENS: u32 = 220;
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
    Step(Act, Expect),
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
            Act::Open { app } => format!("open {app}"),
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

    fn quoted(&mut self, most: usize) -> Result<String, String> {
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
                    if !(self.rest.is_empty() || self.rest.starts_with(' ')) {
                        return Err("a stray character after a quote".into());
                    }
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
    if text.len() > MOST_CHARS {
        return Err("too long".into());
    }
    if text.contains(['\n', '\r']) {
        return Err("more than one line".into());
    }
    if risk_hidden(text) {
        return Err("hidden characters".into());
    }
    let control = |n: u64| {
        let id = n.checked_sub(1).and_then(|i| shown.get(i as usize)).ok_or(format!("there is no control {n}"))?;
        view.control(*id).ok_or(format!("there is no control {n}"))
    };
    let mut line = Line { rest: text };
    let act = match line.word() {
        "done" => {
            line.end()?;
            return Ok(Reply::Done);
        }
        "ask" => {
            let q = line.quoted(200)?;
            line.end()?;
            return Ok(Reply::Ask(q));
        }
        "open" => {
            let app = line.quoted(40)?;
            if !app.chars().all(|c| c.is_alphanumeric() || " .+-&".contains(c)) || !app.chars().any(char::is_alphanumeric) {
                return Err("open takes the plain name of a program".into());
            }
            Act::Open { app: app.trim().to_string() }
        }
        "click" => {
            let n = line.number()?;
            let c = control(n)?;
            if line.quoted(MOST_NAME)? != prompt::clean(&c.name, prompt::NAME) {
                return Err(format!("control {n} has another name"));
            }
            if !c.enabled {
                return Err(format!("control {n} is greyed out"));
            }
            Act::Click { control: c.id }
        }
        "type" => {
            let n = line.number()?;
            let c = control(n)?;
            let text = line.quoted(MOST_TYPED)?;
            if !c.role.takes_text() || !c.enabled {
                return Err(format!("control {n} takes no text"));
            }
            Act::Type { control: c.id, text }
        }
        "key" => {
            let key = line.word();
            if !KEYS.contains(&key) {
                return Err("that key is not on the list".into());
            }
            Act::Key { key: key.to_string() }
        }
        "scroll" => match line.word() {
            "down" => Act::Scroll { down: true },
            "up" => Act::Scroll { down: false },
            _ => return Err("scroll takes up or down".into()),
        },
        "wait" => match line.number()? {
            ms @ 100..=5000 => Act::Wait { ms },
            _ => return Err("wait takes 100 to 5000".into()),
        },
        _ => return Err("that action is not on the list".into()),
    };
    if line.word() != "->" {
        return Err("after the step must come -> and what you expect to see".into());
    }
    let expect = match line.word() {
        "window" => Expect::Window(line.quoted(MOST_NAME)?),
        "value" => {
            let id = control(line.number()?)?.id;
            Expect::Value(id, line.quoted(MOST_TYPED)?)
        }
        w @ ("on" | "off") => Expect::Switched(control(line.number()?)?.id, w == "on"),
        "text" => Expect::Text(line.quoted(MOST_NAME)?),
        "gone" => Expect::Gone(line.quoted(MOST_NAME)?),
        "change" => Expect::Change,
        _ => return Err("the expectation is not on the list".into()),
    };
    line.end()?;
    Ok(Reply::Step(act, expect))
}

/// Control characters and characters nobody can see.
fn risk_hidden(text: &str) -> bool {
    super::risk::visible(text) != text
}
