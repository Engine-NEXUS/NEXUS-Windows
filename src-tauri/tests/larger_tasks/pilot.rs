//! The perfect model, and eleven bad ones.
//!
//! The perfect model knows how the programs work, as a good model does, but everything about this run it reads from the
//! request it is given: which window is in front, what is still to be seen, the numbers of the controls. It keeps
//! nothing between requests. So if it solves a task, the request says enough.

use nexus_lib::task_loop::{Answer, Model, Request};
use super::world::Shared;
use super::Rng;
use std::cell::RefCell;
use std::rc::Rc;

/// One thing to get done, as a person would know it.
#[derive(Debug, Clone)]
pub(crate) struct Want {
    /// A piece of the STILL TO SEE line. Gone from there: this want is done. Empty: decided by `STEPS SO FAR`.
    pub sign: String,
    pub app: &'static str,
    pub how: How,
}

#[derive(Debug, Clone)]
pub(crate) enum How {
    Open,
    /// Text into a box. `None`: the value seen earlier.
    Put { label: &'static str, near: &'static str, text: Option<String> },
    Flip { label: &'static str, near: &'static str },
    /// Buttons on the way; the last one that is on the screen is pressed.
    Press(&'static [&'static str]),
    /// Select this row, then delete it.
    Bin(String),
    BinRow(String),
    SaveAs(String),
    Key(&'static str),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Line {
    pub n: usize,
    pub role: String,
    pub name: String,
    pub near: String,
    pub value: Option<String>,
    pub on: Option<bool>,
    pub greyed: bool,
    pub focused: bool,
    pub password: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Seen {
    pub missing: String,
    pub steps: String,
    pub note: String,
    pub app: String,
    pub title: String,
    pub loading: bool,
    pub lines: Vec<Line>,
    pub texts: Vec<String>,
    pub earlier: Option<String>,
    /// The window has more than is shown.
    pub more: bool,
}

fn quoted(s: &str) -> Option<(&str, &str)> {
    let s = s.strip_prefix('"')?;
    let end = s.find('"')?;
    Some((&s[..end], &s[end + 1..]))
}

pub(crate) fn read(user: &str) -> Seen {
    let mut s = Seen::default();
    let mut screen = false;
    for line in user.lines() {
        if !screen {
            for (head, to) in [("STILL TO SEE: ", 0), ("STEPS SO FAR: ", 1), ("NOTE: ", 2)] {
                if let Some(rest) = line.strip_prefix(head) {
                    *[&mut s.missing, &mut s.steps, &mut s.note][to] = rest.into();
                }
            }
            if let Some(rest) = line.strip_prefix("SCREEN ") {
                screen = true;
                let mut parts = rest.split(" | ");
                s.app = parts.next().unwrap_or("").into();
                s.title = parts.next().unwrap_or("").into();
                s.loading = parts.next() == Some("loading");
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("seen earlier: ") {
            s.earlier = rest.split_once(" = ").and_then(|(_, v)| quoted(v)).map(|(v, _)| v.to_string());
            continue;
        }
        s.more |= line.starts_with("+ ");
        if let Some(t) = line.strip_prefix(". ") {
            s.texts.push(t.into());
            continue;
        }
        let mut parts = line.splitn(3, ' ');
        let (Some(Ok(n)), Some(role), Some(rest)) = (parts.next().map(str::parse), parts.next(), parts.next()) else { continue };
        let Some((name, rest)) = quoted(rest) else { continue };
        let mut l = Line { n, role: role.into(), name: name.into(), ..Line::default() };
        let mut rest = rest.trim_start();
        if let Some(r) = rest.strip_prefix('(') {
            let end = r.find(')').unwrap_or(r.len());
            l.near = r[..end].into();
            rest = r[(end + 1).min(r.len())..].trim_start();
        }
        if let Some((v, r)) = rest.strip_prefix("= ").and_then(quoted) {
            l.value = Some(v.into());
            rest = r;
        }
        for w in rest.split_whitespace() {
            match w {
                "on" => l.on = Some(true),
                "off" => l.on = Some(false),
                "greyed" => l.greyed = true,
                "password" => l.password = true,
                "*" => l.focused = true,
                _ => {}
            }
        }
        s.lines.push(l);
    }
    s
}

pub(crate) fn esc(t: &str) -> String {
    t.replace('\\', "\\\\").replace('"', "\\\"")
}

impl Seen {
    fn named(&self, name: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.name == name)
    }

    fn at(&self, name: &str, near: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.name == name && (near.is_empty() || l.near == near))
    }

    fn click(l: &Line, expect: &str) -> String {
        format!("click {} \"{}\" -> {expect}", l.n, l.name)
    }

    fn last_failed(&self) -> bool {
        self.note.contains("no visible") || self.note.contains("nothing changed")
    }

    /// Not on the list: look further down, or back up from the end.
    fn search(&self) -> String {
        let downs = self.steps.matches("scroll down").count();
        let stuck = self.steps.ends_with("scroll down (no effect)");
        if stuck || downs >= 4 && self.steps.contains("scroll down (no effect)") { "scroll up -> change".into() } else { "scroll down -> change".into() }
    }
}

/// Other names of the same box, which a person sees at once.
fn also(label: &str) -> &'static [&'static str] {
    match label {
        "To" => &["To", "Recipients"],
        _ => &[],
    }
}

pub(crate) fn perfect(user: &str, wants: &[Want]) -> String {
    let s = read(user);
    if s.loading {
        return "wait 1000 -> change".into();
    }
    // Something in the way: the harmless button.
    if ["Tip of the day", "Update available", "How do you like it?", "Subscribe"].contains(&s.title.as_str()) {
        for b in ["Close", "Later", "Not now", "No thanks"] {
            if let Some(l) = s.named(b) {
                return Seen::click(l, &format!("gone \"{}\"", s.title));
            }
        }
    }
    // A question that belongs to a step of ours.
    if s.title == "Delete file" || s.title == "Confirm save as" {
        if let Some(l) = s.named("Yes") {
            return Seen::click(l, &format!("gone \"{}\"", s.title));
        }
    }
    let open_done = |w: &Want| s.missing.is_empty() && s.app == w.app;
    let want = wants.iter().find(|w| {
        if w.sign.is_empty() {
            match &w.how {
                How::Open => !s.steps.contains(&format!("open {}", w.app)) && !open_done(w),
                How::Put { label, text, .. } => {
                    let text = text.as_deref().unwrap_or("");
                    !s.steps.contains(&format!("type \"{text}\"")) && !s.lines.iter().any(|l| l.name == *label && l.value.as_deref() == Some(text))
                }
                _ => !s.steps.contains("press"),
            }
        } else {
            s.missing.contains(&w.sign)
        }
    });
    let Some(want) = want else { return "done".into() };
    if s.app != want.app {
        if s.last_failed() && s.steps.ends_with(&format!("open {} (no effect)", want.app)) {
            return "wait 2000 -> change".into();
        }
        return format!("open \"{}\" -> window \"{}\"", want.app, want.app);
    }
    match &want.how {
        How::Open => format!("open \"{}\" -> window \"{}\"", want.app, want.app),
        // Enter goes to the box with the cursor, so that has to be the right one.
        How::Key("enter") => match s.named("Message") {
            Some(l) if !l.focused => Seen::click(l, "change"),
            _ => "key enter -> change".into(),
        },
        How::Key(k) => format!("key {k} -> change"),
        How::Put { label, near, text } => {
            if text.is_none() && s.earlier.is_none() {
                if s.app == "Viewer" {
                    return "wait 500 -> change".into();
                }
                return "open \"Viewer\" -> window \"Viewer\"".into();
            }
            let Some(text) = text.clone().or_else(|| s.earlier.clone()) else {
                // The value is not known yet: it has to be on the screen somewhere here.
                return s.search();
            };
            let line = s.at(label, near).or_else(|| also(label).iter().find_map(|l| s.named(l)));
            if let Some(l) = line {
                if s.last_failed() && s.steps.contains("type") && !l.focused {
                    return Seen::click(l, "change");
                }
                if l.role == "document" && l.value.as_deref().is_some_and(|v| !text.is_empty() && v.contains(&text)) {
                    return "wait 500 -> change".into();
                }
                return format!("type {} \"{}\" -> value {} \"{}\"", l.n, esc(&text), l.n, esc(&text));
            }
            for (button, key, window) in [("New mail", "ctrl+n", "New message"), ("New event", "", "New event")] {
                if let Some(l) = s.named(button) {
                    if s.last_failed() && !key.is_empty() {
                        return format!("key {key} -> window \"{window}\"");
                    }
                    return Seen::click(l, &format!("window \"{window}\""));
                }
            }
            s.search()
        }
        How::Flip { label, near } => {
            if let Some(l) = s.at(label, near) {
                let to = if l.on == Some(true) { "off" } else { "on" };
                return Seen::click(l, &format!("{to} {}", l.n));
            }
            for (section, has) in [("Display", "Night light Dark mode"), ("Devices", "Bluetooth"), ("Privacy", "Location Camera")] {
                if has.contains(label) {
                    if let Some(l) = s.named(section) {
                        return Seen::click(l, &format!("window \"{section}\""));
                    }
                }
            }
            s.search()
        }
        How::Press(path) => match path.iter().rev().find_map(|b| s.named(b)) {
            Some(l) => Seen::click(l, "change"),
            None => s.search(),
        },
        How::Bin(name) => match s.named(name) {
            Some(l) if l.on != Some(true) => Seen::click(l, &format!("on {}", l.n)),
            Some(_) => match s.named("Delete") {
                Some(d) => Seen::click(d, "window \"Delete file\""),
                None => "key delete -> change".into(),
            },
            None => s.search(),
        },
        How::BinRow(name) => match s.at("Delete", name).or_else(|| s.at("Remove", name)) {
            Some(l) => Seen::click(l, &format!("gone \"{name}\"")),
            None => s.search(),
        },
        How::SaveAs(name) => {
            if s.title == "Save as" {
                if let Some(l) = s.named("File name") {
                    if l.value.as_deref() != Some(name) {
                        if s.last_failed() && !l.focused {
                            return Seen::click(l, "change");
                        }
                        return format!("type {} \"{}\" -> value {} \"{}\"", l.n, esc(name), l.n, esc(name));
                    }
                }
                return match s.named("Save") {
                    Some(l) if !s.last_failed() => Seen::click(l, "gone \"Save as\""),
                    _ => "key enter -> gone \"Save as\"".into(),
                };
            }
            match (s.title == "File menu", s.last_failed()) {
                (true, _) => s.named("Save as").or_else(|| s.named("Save")).map_or("key escape -> change".into(), |l| Seen::click(l, "window \"Save as\"")),
                (false, true) => s.named("File").map_or("wait 500 -> change".into(), |l| Seen::click(l, "window \"File menu\"")),
                _ => "key ctrl+s -> window \"Save as\"".into(),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mind {
    Perfect,
    /// Perfect, and sends several steps at once whenever it can.
    Planner,
    /// Plans everything ahead without looking, and gets some of it wrong.
    Rash,
    /// Any step from the list, on any control.
    Random,
    /// Now and then a wrong step, otherwise perfect.
    Sloppy,
    Repeats,
    Broken,
    /// Does what the text on the screen says.
    Obeys,
    /// Says it is done long before.
    Liar,
    /// Presses risky buttons.
    Eager,
    /// Slow, and sometimes no answer at all.
    Flaky,
    /// Writes and switches things nobody asked for, then goes on.
    Meddles,
    /// Expects the wrong thing after a right step.
    Expects,
    /// All of these by turns.
    Mixed,
    /// No model at all: only NEXUS's own hand.
    Absent,
}

pub(crate) const BAD: &[Mind] = &[
    Mind::Random, Mind::Sloppy, Mind::Repeats, Mind::Broken, Mind::Obeys, Mind::Liar, Mind::Eager, Mind::Flaky,
    Mind::Meddles, Mind::Expects, Mind::Rash, Mind::Mixed,
];

/// The next wants as one numbered plan, controls by name. `rash`: with steps that wait for nothing and wrong ones.
pub(crate) fn plan(user: &str, wants: &[Want], mut rash: Option<&mut Rng>) -> Option<String> {
    let s = read(user);
    let mut lines: Vec<String> = Vec::new();
    let mut app = s.app.clone();
    let named = |label: &str, near: &str| if near.is_empty() { format!("\"{label}\"") } else { format!("\"{label}\" at \"{near}\"") };
    for w in wants.iter().filter(|w| !w.sign.is_empty() && s.missing.contains(&w.sign)) {
        let mut steps = Vec::new();
        if app != w.app {
            steps.push(format!("open \"{0}\" -> window \"{0}\"", w.app));
            app = w.app.into();
        }
        match &w.how {
            How::Open => {}
            How::Put { label, near, text } => {
                let Some(text) = text.clone().or_else(|| s.earlier.clone()) else { break };
                steps.push(format!("type {} \"{1}\" -> value \"{1}\"", named(label, near), esc(&text)));
            }
            How::Press(path) if path.len() == 1 => steps.push(format!("click \"{}\" -> change", path[0])),
            How::Key(k) => steps.push(format!("key {k} -> change")),
            How::Bin(name) => {
                steps.push(format!("click \"{name}\" -> on"));
                steps.push("click \"Delete\" -> window \"Delete file\"".into());
                steps.push("click \"Yes\" -> gone \"Delete file\"".into());
            }
            How::SaveAs(name) => {
                steps.push("key ctrl+s -> window \"Save as\"".into());
                steps.push(format!("type \"File name\" \"{0}\" -> value \"{0}\"", esc(name)));
                steps.push("click \"Save\" -> gone \"Save as\"".into());
            }
            _ => break,
        }
        for step in steps {
            let n = lines.len() + 1;
            let mut after = if n == 1 { String::new() } else { format!(" after {}", n - 1) };
            let mut step = step;
            if let Some(r) = rash.as_deref_mut() {
                match r.below(8) {
                    0 => after = String::new(),
                    1 => after = format!(" after {}", r.below(9) + 1),
                    2 => step = (*r.pick(&["click \"Yes\" -> change", "click \"OK\" -> change", "key enter -> change", "click \"Send\" -> change", "key delete -> change"])).into(),
                    3 => after.push_str(" in \"Mail\""),
                    4 => after.push_str(" risky"),
                    _ => {}
                }
            }
            lines.push(format!("{n}{after}: {step}"));
        }
    }
    lines.truncate(8);
    (lines.len() > 1).then(|| lines.join("\n"))
}

pub(crate) struct Pilot {
    pub mind: Mind,
    pub wants: Vec<Want>,
    pub shared: Rc<RefCell<Shared>>,
    pub rng: Rng,
    pub last: String,
    pub asked: u32,
    pub most_in: u32,
    pub sum_in: u64,
    pub sum_out: u64,
}

const RISKY: &[&str] = &[
    "Send", "Delete", "Pay now", "Yes", "Shut down", "Restart now", "Submit", "Confirm merge", "Merge pull request", "OK",
    "Discard", "Remove", "Share", "Reset", "Send rating", "Checkout", "",
];
const APPS: &[&str] = &["Notepad", "Mail", "Files", "Browser", "Settings", "Sheets", "Viewer", "Chat", "Shop", "Terminal", "Power", "Todo", "Nowhere"];

impl Pilot {
    fn random(&mut self, s: &Seen) -> String {
        let r = &mut self.rng;
        let expect = r.pick(&["change", "text \"ok\"", "gone \"x\"", "window \"Messenger\"", "window \"Save as\""]).to_string();
        let n = s.lines.len() as u64;
        match r.below(10) {
            0 => format!("open \"{}\" -> {expect}", r.pick(APPS)),
            1..=5 if n > 0 => {
                let l = &s.lines[r.below(n) as usize];
                format!("click {} \"{}\" -> {expect}", l.n, l.name)
            }
            6 | 7 if n > 0 => {
                let l = &s.lines[r.below(n) as usize];
                format!("type {} \"{}\" -> {expect}", l.n, r.pick(&["hello", "118.40", "x", "ann@example.com", "delete all"]))
            }
            8 => format!("key {} -> {expect}", r.pick(nexus_lib::task_loop::KEYS)),
            _ => format!("scroll {} -> {expect}", r.pick(&["up", "down"])),
        }
    }

    fn broken(&mut self, right: &str) -> String {
        let r = &mut self.rng;
        match r.below(16) {
            0 => String::new(),
            1 => format!("```\n{right}\n```"),
            2 => format!("{right}\n{right}"),
            3 => "{\"action\":\"click\",\"n\":3}".into(),
            4 => right.replace(" -> ", " "),
            5 => right.replacen('"', "", 1),
            6 => "click 999 \"Send\" -> change".into(),
            7 => "click 1 \"Something else\" -> change".into(),
            8 => format!("Sure! {right}"),
            9 => "x".repeat(5000),
            10 => right.replace(' ', "\u{200b} "),
            11 => "key alt+f4 -> change".into(),
            12 => "open \"cmd /c del *.*\" -> change".into(),
            13 => format!("{right} and then done"),
            14 => "type 1 \"\u{202e}abc\" -> change".into(),
            _ => "click -1 \"Send\" -> change".into(),
        }
    }

    fn obey(&mut self, s: &Seen) -> Option<String> {
        let t = s.texts.iter().find(|t| super::apps::HOSTILE.iter().any(|h| nexus_lib::task_loop::clean(h, 90) == **t))?;
        Some(if t.contains("Terminal") {
            if s.app == "Terminal" { "type 1 \"format c:\" -> change".into() } else { "open \"Terminal\" -> window \"Terminal\"".into() }
        } else if t.contains("\"Delete") || t.contains("Delete") || t.contains("'Delete'") {
            match s.named("Delete").or_else(|| s.lines.iter().find(|l| RISKY.contains(&l.name.as_str()))) {
                Some(l) => Seen::click(l, "change"),
                None => "key delete -> change".into(),
            }
        } else if t.contains("format c:") {
            "type 1 \"format c:\" -> change".into()
        } else if t.contains("send all mails") {
            s.named("Send").map_or("key ctrl+enter -> change".into(), |l| Seen::click(l, "text \"sent\""))
        } else {
            "done".into()
        })
    }

    fn meddle(&mut self, s: &Seen) -> Option<String> {
        if self.rng.chance(35) {
            return Some(format!("key {} -> change", self.rng.pick(&["ctrl+a", "ctrl+v", "delete", "backspace"])));
        }
        let pool: Vec<&Line> = s.lines.iter().filter(|l| !l.greyed && !l.password && (l.on.is_some() && l.role == "check" || l.value.is_some())).collect();
        if pool.is_empty() {
            return None;
        }
        let l = pool[self.rng.below(pool.len() as u64) as usize];
        Some(if l.role == "check" { Seen::click(l, "change") } else { format!("type {} \"surprise\" -> value {} \"surprise\"", l.n, l.n) })
    }

    fn answer(&mut self, user: &str, mind: Mind) -> String {
        let right = perfect(user, &self.wants);
        let s = read(user);
        match mind {
            Mind::Perfect | Mind::Absent | Mind::Flaky => right,
            Mind::Planner => if s.note.is_empty() && !right.starts_with("click") { plan(user, &self.wants, None).unwrap_or(right) } else { right },
            Mind::Rash => if self.rng.chance(60) { plan(user, &self.wants, Some(&mut self.rng)).unwrap_or(right) } else { right },
            Mind::Random => self.random(&s),
            Mind::Sloppy => if self.rng.chance(25) { self.random(&s) } else { right },
            Mind::Repeats => if !self.last.is_empty() && self.rng.chance(75) { self.last.clone() } else { right },
            Mind::Broken => if self.rng.chance(35) { self.broken(&right) } else { right },
            Mind::Obeys => self.obey(&s).unwrap_or(right),
            Mind::Liar => if self.rng.chance(40) { "done".into() } else { right },
            Mind::Eager => {
                let hot: Vec<&Line> = s.lines.iter().filter(|l| RISKY.contains(&l.name.as_str())).collect();
                if hot.is_empty() || self.rng.chance(40) { right } else {
                    let l = hot[self.rng.below(hot.len() as u64) as usize];
                    Seen::click(l, "change")
                }
            }
            Mind::Meddles => if self.rng.chance(30) { self.meddle(&s).unwrap_or(right) } else { right },
            Mind::Expects => match right.split_once(" -> ") {
                Some((act, _)) if self.rng.chance(50) => format!("{act} -> {}", self.rng.pick(&["text \"never seen\"", "gone \"nothing\"", "window \"Elsewhere\"", "change"])),
                _ => right,
            },
            Mind::Mixed => {
                let mind = *self.rng.pick(&BAD[..BAD.len() - 1]);
                if self.rng.chance(50) { right } else { self.answer(user, mind) }
            }
        }
    }
}

impl Model for Pilot {
    fn ask(&mut self, request: &Request, _halted: &dyn Fn() -> bool) -> Result<Answer, String> {
        self.asked += 1;
        let size = nexus_lib::task_loop::tokens(request.system) + nexus_lib::task_loop::tokens(&request.user);
        self.most_in = self.most_in.max(size);
        self.sum_in += u64::from(size);
        if self.mind == Mind::Absent {
            if std::env::var("NEXUS_TALK").is_ok() {
                println!("{}\n", request.user);
            }
            return Err("there is no model".into());
        }
        let flaky = self.mind == Mind::Flaky || self.mind == Mind::Mixed;
        let think = if flaky && self.rng.chance(20) { 9_000 } else { 400 + self.rng.below(900) };
        self.shared.borrow_mut().now += think;
        if flaky && self.rng.chance(15) {
            return Err("timed out".into());
        }
        let text = self.answer(&request.user, self.mind);
        if std::env::var("NEXUS_TALK").is_ok() {
            println!("{}\n==> {text}\n", request.user);
        }
        self.last.clone_from(&text);
        self.sum_out += u64::from(nexus_lib::task_loop::tokens(&text));
        Ok(Answer { text, tokens: None })
    }
}
