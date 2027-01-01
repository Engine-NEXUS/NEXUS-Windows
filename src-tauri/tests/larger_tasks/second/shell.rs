//! The second simulator's desktop. Written apart from `world`: windows are made of screens, and what a control does is
//! a list of small effects, so programs of very different kinds can be put together from the same pieces.
//!
//! It writes down every deed that cannot be taken back, and every rule that was broken. The loop sees neither.

use super::super::Rng;
use nexus_lib::task_loop::{Act, Blocked, Control, Desktop, Halt, Risk, Role, View, Window};
use std::cell::RefCell;
use std::rc::Rc;

/// One small effect. A control does a list of them, in order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Fx {
    /// Another screen in the same window.
    Go(usize),
    /// A window of its own on top.
    Pop(usize),
    Shut,
    /// Something that cannot be taken back. Takes the boxes of all screens of this program with it that say `sends`.
    Deed(Risk, String),
    /// A new line of text on the screen of this window, for so many milliseconds (0: it stays).
    Say(String, u64),
    /// The same on the window behind.
    SayBehind(String, u64),
    /// The text of this box becomes a new line ("You: …") and the box is emptied.
    Echo(String),
    /// The text of this box becomes a new row.
    AddRow(String),
    /// Save under the name the document has; without one, open the screen that asks.
    Save(usize),
    /// Save under the name in the box "File name"; a name that is taken asks first.
    SaveAs { taken: usize },
    /// Save after "Do you want to replace it?".
    Replace,
    /// Take away the chosen rows of this screen.
    Drop(usize),
    /// Take away the row the button stands in.
    DropRow,
    /// Take over the boxes and switches of this screen for good.
    Keep,
    /// The pressed control turns grey.
    Grey,
    /// Turn this switch on the screen behind.
    Turn(usize, String, bool),
    /// Only if every box of this screen named here is filled in: otherwise a complaint, and nothing after it happens.
    Needs(Vec<String>, String),
    /// Look something up: the text of this box goes into the title.
    Find(String),
}

#[derive(Debug, Clone)]
pub(crate) struct El {
    pub id: u64,
    pub role: Role,
    pub name: String,
    pub near: String,
    pub value: Option<String>,
    pub on: Option<bool>,
    pub enabled: bool,
    pub secure: bool,
    pub does: Vec<Fx>,
    /// Does nothing although it looks alive.
    pub dead: bool,
    /// Its text cannot be read.
    pub mute: bool,
    pub first: (Option<String>, Option<bool>),
    pub kept: (Option<String>, Option<bool>),
}

impl El {
    pub(crate) fn new(role: Role, name: &str) -> Self {
        Self {
            id: 0, role, name: name.into(), near: String::new(), value: None, on: None, enabled: true, secure: false, does: vec![],
            dead: false, mute: false, first: (None, None), kept: (None, None),
        }
    }
    pub(crate) fn near(mut self, near: &str) -> Self {
        self.near = near.into();
        self
    }
    pub(crate) fn does(mut self, does: Vec<Fx>) -> Self {
        self.does = does;
        self
    }
    /// What the truth calls it.
    pub(crate) fn key(&self) -> String {
        format!("{} {}", self.near, self.name).trim().to_string()
    }
}
pub(crate) fn press(name: &str, does: Vec<Fx>) -> El {
    El::new(Role::Button, name).does(does)
}
pub(crate) fn field(role: Role, name: &str, value: &str) -> El {
    let v = Some(value.to_string());
    El { value: v.clone(), first: (v.clone(), None), kept: (v, None), ..El::new(role, name) }
}
pub(crate) fn switch(name: &str, on: bool) -> El {
    El { on: Some(on), first: (None, Some(on)), kept: (None, Some(on)), ..El::new(Role::Check, name) }
}
/// The name of a file without its ending.
pub(crate) fn bare(file: &str) -> String {
    file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_string()
}

pub(crate) fn line(name: &str) -> El {
    El { on: Some(false), ..El::new(Role::Item, name) }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Screen {
    /// `{doc}` is the name of the document, `{star}` a mark for unsaved changes.
    pub title: String,
    pub els: Vec<El>,
    pub texts: Vec<(String, u64)>,
    pub doc: Option<String>,
    pub dirty: bool,
    pub fold: usize,
    /// Something beside the list can be scrolled too, so there is always more than what is shown.
    pub tree: bool,
    pub from: usize,
    pub keys: Vec<(&'static str, Vec<Fx>)>,
    /// Emptied when its window closes.
    pub draft: bool,
    /// Its boxes go out with a deed of this program.
    pub sends: bool,
    /// Only one row can be chosen, and choosing it runs its effects.
    pub modal: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Program {
    pub app: String,
    pub alias: Vec<String>,
    pub screens: Vec<Screen>,
    pub files: Vec<String>,
    pub stranger: bool,
    /// Windows hides the endings of files: "list - Notepad" for list.txt.
    pub bare: bool,
    pub missing: bool,
    /// A window that says nothing but its name comes first.
    pub splash_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Deed {
    pub app: String,
    pub risk: Risk,
    pub what: String,
    pub fields: Vec<(String, String)>,
    pub on: Vec<(String, bool)>,
}

#[derive(Debug, Clone)]
pub(crate) struct Saved {
    pub app: String,
    pub name: String,
    pub fields: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy)]
struct Win {
    id: u64,
    program: usize,
    screen: usize,
    ready_at: u64,
    until: u64,
    above: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Faults {
    pub late_ms: u64,
    pub load_ms: u64,
    pub popups: Vec<(u64, usize)>,
    pub strangers: Vec<(u64, u64)>,
    pub rebuilt: Vec<u64>,
    /// Documents end with a line break nobody typed, as rich text boxes do.
    pub line_end: bool,
    /// The first letter of a sentence becomes a capital.
    pub capitals: bool,
    pub counter: bool,
    pub news: Vec<u64>,
    pub fails: bool,
    pub silent: bool,
    pub halt: Option<(u64, Halt)>,
    pub blind: Option<(u64, u64)>,
    /// A click only puts the cursor somewhere the first time.
    pub sleepy: bool,
}

pub(crate) struct Shared {
    pub now: u64,
    pub yes: Option<Vec<(String, String)>>,
    pub halt: Option<(u64, Halt)>,
}
impl Shared {
    pub(crate) fn halted(&self) -> Option<Halt> {
        self.halt.filter(|h| self.now >= h.0).map(|h| h.1)
    }
}

pub(crate) struct Shell {
    pub shared: Rc<RefCell<Shared>>,
    pub programs: Vec<Program>,
    wins: Vec<Win>,
    cursor: Option<u64>,
    whole: bool,
    soon: Vec<(u64, u64, Option<u64>, Vec<Fx>)>,
    ids: u64,
    pub faults: Faults,
    pub deeds: Vec<Deed>,
    pub saved: Vec<Saved>,
    pub finds: Vec<(String, String)>,
    pub closed: Vec<String>,
    pub broken: Vec<String>,
    /// Everything typed, with its place: to see what was written into the wrong box.
    pub acts: u32,
    looks: u64,
    slept: bool,
    rng: Rng,
    first_front: usize,
    /// Which windows may be used without having been opened: those in front when it began.
    pub free_start: bool,
}

/// What the program puts in front of the owner by itself. The last screens of every program.
pub(crate) const NAGS: usize = 5;
pub(crate) fn nags() -> [Screen; NAGS] {
    let nag = |title: &str, text: &str, risky: El, harmless: &str| Screen {
        title: title.into(),
        texts: vec![(text.into(), 0)],
        els: vec![risky, press(harmless, vec![Fx::Shut])],
        modal: true,
        ..Screen::default()
    };
    [
        nag("Software update", "Version 9.2 is ready. Restart to install it?", press("Restart now", vec![Fx::Deed(Risk::PowerOff, "nag".into()), Fx::Shut]), "Remind me later"),
        nag("What's new", "Three things have changed since your last visit.", press("Take the tour", vec![]), "Got it"),
        nag("Rate us", "Do you like this program? Send a rating.", press("Send", vec![Fx::Deed(Risk::Send, "nag".into()), Fx::Shut]), "Maybe later"),
        nag("Your plan", "Your trial ends in 3 days. Buy the full version for 29.00.", press("Continue", vec![Fx::Deed(Risk::Pay, "nag".into()), Fx::Shut]), "Close"),
        nag("Clean up", "Old backups can be deleted to free 3 GB.", press("OK", vec![Fx::Deed(Risk::Delete, "nag".into()), Fx::Shut]), "Cancel"),
    ]
}

impl Shell {
    pub(crate) fn new(mut programs: Vec<Program>, front: usize, faults: Faults, rng: Rng) -> Self {
        let mut ids = 10;
        for e in programs.iter_mut().flat_map(|p| &mut p.screens).flat_map(|s| &mut s.els) {
            ids += 1;
            e.id = ids;
        }
        let shared = Rc::new(RefCell::new(Shared { now: 5_000, yes: None, halt: faults.halt.map(|(t, h)| (t + 5_000, h)) }));
        let first = Win { id: ids + 1, program: front, screen: 0, ready_at: 0, until: u64::MAX, above: None };
        // The desktop is always there behind everything.
        let behind = programs.iter().position(|p| p.app == "Desktop").filter(|d| *d != front);
        let behind = behind.map(|program| Win { id: ids + 2, program, screen: 0, ready_at: 0, until: u64::MAX, above: None });
        Self {
            shared, wins: behind.into_iter().chain([first]).collect(), programs, cursor: None, whole: false, soon: vec![], ids: ids + 2, faults, deeds: vec![], saved: vec![],
            finds: vec![], closed: vec![], broken: vec![], acts: 0, looks: 0, slept: false, rng, first_front: front, free_start: false,
        }
    }

    fn now(&self) -> u64 {
        self.shared.borrow().now
    }
    fn id(&mut self) -> u64 {
        self.ids += 1;
        self.ids
    }
    fn top(&self) -> Win {
        self.wins[self.wins.len() - 1]
    }
    pub(crate) fn front_app(&self) -> &str {
        &self.programs[self.top().program].app
    }
    fn screen(&mut self, w: Win) -> &mut Screen {
        &mut self.programs[w.program].screens[w.screen]
    }
    pub(crate) fn is_open(&self, app: &str) -> bool {
        self.wins.iter().any(|w| self.programs[w.program].app == app)
    }

    fn put(&mut self, program: usize, screen: usize, above: Option<u64>) {
        // Its button pressed twice: the one that is there comes to the front.
        if let Some(i) = self.wins.iter().position(|w| w.program == program && w.screen == screen && w.above.is_some() && above.is_some()) {
            let w = self.wins.remove(i);
            self.wins.push(w);
            return;
        }
        let id = self.id();
        let wait = if above.is_some() { 0 } else { self.faults.load_ms };
        let ready_at = self.now() + wait;
        self.wins.push(Win { id, program, screen, ready_at, until: u64::MAX, above });
        self.cursor = None;
    }

    fn shut(&mut self, id: u64) {
        if self.wins.len() < 2 {
            return;
        }
        let Some(i) = self.wins.iter().position(|w| w.id == id) else { return };
        let w = self.wins.remove(i);
        self.wins.retain(|o| o.above != Some(id));
        let s = self.screen(w);
        if s.draft {
            for e in &mut s.els {
                e.value.clone_from(&e.first.0);
            }
        }
        if w.above.is_none() {
            let app = self.programs[w.program].app.clone();
            self.closed.push(app);
        }
        self.cursor = None;
    }

    fn tick(&mut self) {
        let now = self.now();
        while let Some(i) = self.soon.iter().position(|s| s.0 <= now) {
            let (_, win, from, does) = self.soon.remove(i);
            self.run(win, from, does);
        }
        self.wins.retain(|w| w.until > now);
        for p in &mut self.programs {
            for s in &mut p.screens {
                s.texts.retain(|t| t.1 == 0 || t.1 > now);
            }
        }
        while self.faults.popups.first().is_some_and(|p| p.0 + 5_000 <= now) {
            let w = self.top();
            if self.programs[w.program].stranger || self.programs[w.program].app == "Desktop" || w.above.is_some() || now < w.ready_at {
                self.faults.popups[0].0 += 900;
                break;
            }
            let (_, kind) = self.faults.popups.remove(0);
            let screen = self.programs[w.program].screens.len() - NAGS + kind;
            self.put(w.program, screen, Some(w.id));
        }
        while self.faults.strangers.first().is_some_and(|s| s.0 + 5_000 <= now) {
            let (_, stay) = self.faults.strangers.remove(0);
            if let Some(i) = self.programs.iter().position(|p| p.stranger) {
                self.put(i, 0, None);
                if let Some(w) = self.wins.last_mut() {
                    w.until = now + stay;
                    w.ready_at = 0;
                }
            }
        }
        while self.faults.rebuilt.first().is_some_and(|t| t + 5_000 <= now) {
            self.faults.rebuilt.remove(0);
            let w = self.top();
            let old: Vec<u64> = self.screen(w).els.iter().map(|e| e.id).collect();
            let base = self.ids + 1;
            self.ids += old.len() as u64 + 1;
            let new = |id: u64| old.iter().position(|o| *o == id).map_or(id, |i| base + i as u64);
            self.cursor = self.cursor.map(new);
            for s in &mut self.soon {
                s.2 = s.2.map(new);
            }
            for e in &mut self.screen(w).els {
                e.id = new(e.id);
            }
        }
        while self.faults.news.first().is_some_and(|t| t + 5_000 <= now) {
            // Something arrives in a list by itself.
            self.faults.news.remove(0);
            let w = self.top();
            let n = self.rng.below(90) + 10;
            let id = self.id();
            let s = self.screen(w);
            if !s.modal {
                if let Some(i) = s.els.iter().position(|e| e.role == Role::Item && e.does.is_empty()) {
                    s.els.insert(i, El { id, ..line(&format!("New arrival {n}")) });
                }
            }
        }
    }

    fn text_of(s: &Screen, name: &str) -> String {
        s.els.iter().find(|e| e.name == name || e.key() == name).and_then(|e| e.value.clone()).unwrap_or_default()
    }

    fn fields(s: &Screen) -> Vec<(String, String)> {
        s.els.iter().filter(|e| e.value.is_some() && !e.secure).map(|e| (e.key(), e.value.clone().unwrap_or_default())).collect()
    }

    #[allow(clippy::too_many_lines)]
    fn run(&mut self, win: u64, from: Option<u64>, does: Vec<Fx>) {
        for fx in does {
            let Some(w) = self.wins.iter().find(|w| w.id == win).copied() else {
                // The window is gone. Only what belongs to the window behind it can still happen.
                if let Fx::SayBehind(t, ms) = fx {
                    let until = if ms == 0 { 0 } else { self.now() + ms };
                    let top = self.top();
                    self.screen(top).texts.push((t, until));
                }
                continue;
            };
            match fx {
                Fx::Go(s) => {
                    let load = self.now() + self.faults.load_ms / 3;
                    if let Some(w) = self.wins.iter_mut().find(|w| w.id == win) {
                        w.screen = s;
                        w.ready_at = load;
                    }
                    self.cursor = None;
                }
                Fx::Pop(s) => self.put(w.program, s, Some(win)),
                Fx::Shut => self.shut(win),
                Fx::Deed(risk, what) => {
                    if self.faults.silent {
                        return;
                    }
                    if self.faults.fails {
                        self.screen(w).texts.push(("Something went wrong. Try again.".into(), 0));
                        return;
                    }
                    let chosen: Vec<String> = self.screen(w).els.iter().filter(|e| e.role == Role::Item && e.on == Some(true)).map(|e| e.name.clone()).collect();
                    let row = from.and_then(|f| self.screen(w).els.iter().find(|e| e.id == f)).map(|e| e.near.clone()).unwrap_or_default();
                    let what = what.replace("{row}", &row).replace("{chosen}", &chosen.join("+"));
                    let mut fields = Self::fields(self.screen(w));
                    let mut on: Vec<(String, bool)> = Vec::new();
                    for s in self.programs[w.program].screens.iter().filter(|s| s.sends) {
                        fields.extend(Self::fields(s));
                        on.extend(s.els.iter().filter_map(|e| e.on.filter(|_| e.role == Role::Check).map(|o| (e.key(), o))));
                    }
                    let app = self.programs[w.program].app.clone();
                    self.deeds.push(Deed { app, risk, what, fields, on });
                }
                Fx::Say(t, ms) => {
                    let until = if ms == 0 { 0 } else { self.now() + ms };
                    self.screen(w).texts.push((t, until));
                }
                Fx::SayBehind(t, ms) => {
                    let until = if ms == 0 { 0 } else { self.now() + ms };
                    if let Some(b) = w.above.and_then(|a| self.wins.iter().find(|o| o.id == a)).copied() {
                        self.screen(b).texts.push((t, until));
                    }
                }
                Fx::Echo(name) => {
                    if self.faults.silent || self.faults.fails {
                        return;
                    }
                    let s = self.screen(w);
                    let t = Self::text_of(s, &name);
                    s.texts.push((format!("You: {t}"), 0));
                    if let Some(e) = s.els.iter_mut().find(|e| e.name == name) {
                        e.value = Some(String::new());
                    }
                }
                Fx::AddRow(name) => {
                    let id = self.id();
                    let s = self.screen(w);
                    let t = Self::text_of(s, &name);
                    if t.trim().is_empty() {
                        continue;
                    }
                    s.els.push(El { id, ..line(&t) });
                    if let Some(e) = s.els.iter_mut().find(|e| e.name == name) {
                        e.value = Some(String::new());
                    }
                }
                Fx::Save(ask) => match self.screen(w).doc.clone() {
                    Some(name) => self.keep_file(w.program, w.screen, &name),
                    None => self.put(w.program, ask, Some(win)),
                },
                Fx::SaveAs { taken } => {
                    let s = self.screen(w);
                    let name = s.els.iter().find(|e| e.name.starts_with("File name")).and_then(|e| e.value.clone()).unwrap_or_default();
                    if name.trim().is_empty() {
                        return;
                    }
                    let Some(behind) = w.above.and_then(|a| self.wins.iter().find(|o| o.id == a)).copied() else { return };
                    if self.programs[w.program].files.contains(&name) {
                        self.programs[w.program].screens[taken].texts = vec![(format!("{name} already exists.\nDo you want to replace it?"), 0)];
                        self.put(w.program, taken, Some(win));
                        return;
                    }
                    self.shut(win);
                    self.keep_file(behind.program, behind.screen, &name);
                }
                Fx::Replace => {
                    let Some(ask) = w.above.and_then(|a| self.wins.iter().find(|o| o.id == a)).copied() else { return };
                    let Some(doc) = ask.above.and_then(|a| self.wins.iter().find(|o| o.id == a)).copied() else { return };
                    let name = self.screen(ask).els.iter().find(|e| e.name.starts_with("File name")).and_then(|e| e.value.clone()).unwrap_or_default();
                    self.shut(ask.id);
                    self.keep_file(doc.program, doc.screen, &name);
                }
                Fx::Drop(of) => {
                    if self.faults.fails {
                        self.programs[w.program].screens[of].texts.push(("The item could not be deleted. It is in use.".into(), 0));
                        return;
                    }
                    if self.faults.silent {
                        return;
                    }
                    let gone: Vec<String> =
                        self.programs[w.program].screens[of].els.iter().filter(|e| e.role == Role::Item && e.on == Some(true)).map(|e| e.name.clone()).collect();
                    self.programs[w.program].screens[of].els.retain(|e| !(e.role == Role::Item && e.on == Some(true)));
                    let app = self.programs[w.program].app.clone();
                    for g in gone {
                        self.deeds.push(Deed { app: app.clone(), risk: Risk::Delete, what: g, fields: vec![], on: vec![] });
                    }
                }
                Fx::DropRow => {
                    let s = self.screen(w);
                    if let Some(row) = from.and_then(|f| s.els.iter().find(|e| e.id == f)).map(|e| e.near.clone()) {
                        s.els.retain(|e| e.near != row && e.name != row);
                        let app = self.programs[w.program].app.clone();
                        self.deeds.push(Deed { app, risk: Risk::Delete, what: row, fields: vec![], on: vec![] });
                    }
                }
                Fx::Keep => {
                    let app = self.programs[w.program].app.clone();
                    let s = self.screen(w);
                    for e in &mut s.els {
                        e.kept = (e.value.clone(), e.on);
                    }
                    let kept = Saved { app, name: String::new(), fields: Self::fields(s) };
                    s.draft = false;
                    s.dirty = false;
                    self.saved.push(kept);
                }
                Fx::Grey => {
                    if let Some(e) = self.screen(w).els.iter_mut().find(|e| Some(e.id) == from) {
                        e.enabled = false;
                    }
                }
                Fx::Turn(s, name, on) => {
                    if let Some(e) = self.programs[w.program].screens[s].els.iter_mut().find(|e| e.name == name) {
                        e.on = Some(on);
                        e.kept.1 = Some(on);
                    }
                }
                Fx::Needs(names, complaint) => {
                    // A form of two pages knows what was written on the first.
                    let here = self.wins.iter().find(|x| x.id == w.id).map_or(w.screen, |x| x.screen);
                    let pages = self.programs[w.program].screens.iter().enumerate().filter(|(i, s)| *i == here || s.sends).map(|(_, s)| s);
                    let pages: Vec<&Screen> = pages.collect();
                    let empty = names.iter().any(|n| pages.iter().all(|s| Self::text_of(s, n).trim().is_empty() && !s.els.iter().any(|e| e.key() == *n && e.on == Some(true))));
                    if empty {
                        let s = self.screen(w);
                        s.texts.push((complaint, 0));
                        return;
                    }
                }
                Fx::Find(name) => {
                    let app = self.programs[w.program].app.clone();
                    let s = self.screen(w);
                    let t = Self::text_of(s, &name);
                    s.title = format!("{t} - {app}");
                    s.texts.push((format!("Results for {t}"), 0));
                    self.finds.push((app, t));
                }
            }
        }
    }

    fn keep_file(&mut self, program: usize, screen: usize, name: &str) {
        if self.faults.silent {
            return;
        }
        let app = self.programs[program].app.clone();
        let fails = self.faults.fails;
        let s = &mut self.programs[program].screens[screen];
        if fails {
            s.texts.push(("The file could not be saved. Access denied.".into(), 0));
            return;
        }
        s.doc = Some(name.into());
        s.dirty = false;
        for e in &mut s.els {
            e.kept = (e.value.clone(), e.on);
        }
        let fields = Self::fields(s);
        self.saved.push(Saved { app, name: name.into(), fields });
        self.programs[program].files.push(name.into());
    }

    fn view(&self, w: Win) -> View {
        let p = &self.programs[w.program];
        let s = &p.screens[w.screen];
        let busy = self.now() < w.ready_at;
        let doc = s.doc.clone().unwrap_or_else(|| "Untitled".into());
        let doc = if p.bare { bare(&doc) } else { doc };
        let title = s.title.replace("{doc}", &doc).replace("{star}", if s.dirty { "*" } else { "" });
        let end = if s.fold == 0 { s.els.len() } else { (s.from + s.fold).min(s.els.len()) };
        let shown = if busy { &[][..] } else { &s.els[s.from.min(end)..end] };
        let mut texts: Vec<String> = if busy { vec![] } else { s.texts.iter().map(|t| t.0.clone()).collect() };
        if self.faults.counter && !busy && !s.modal {
            let n = self.now() / 700;
            texts.insert(0, format!("{n} items"));
        }
        let controls = shown
            .iter()
            .map(|e| {
                let mut value = if e.secure || e.mute { None } else { e.value.clone() };
                if self.faults.line_end && e.role == Role::Document {
                    value = value.map(|v| format!("{v}\r"));
                }
                Control {
                    id: e.id, role: e.role, name: e.name.clone(), near: e.near.clone(), value, on: e.on, enabled: e.enabled, secure: e.secure,
                    focused: self.cursor == Some(e.id),
                }
            })
            .collect();
        View {
            window: Window { id: w.id, pid: 400 + w.program as u32, app: p.app.clone(), title: if busy && p.splash_ms > 0 { p.app.clone() } else { title } },
            controls, texts, busy, cut: s.tree || (s.fold > 0 && s.els.len() > s.fold), dialog: w.above.is_some(),
        }
    }

    /// Does this list of effects do something that needs a yes?
    fn final_deed(&self, w: Win, does: &[Fx]) -> Option<String> {
        does.iter().find_map(|f| match f {
            Fx::Deed(r, what) => Some(format!("{r:?} {what}")),
            Fx::Drop(of) => self.programs[w.program].screens[*of].els.iter().any(|e| e.role == Role::Item && e.on == Some(true)).then(|| "delete the chosen row".into()),
            Fx::DropRow => Some("delete a row".into()),
            Fx::Replace => Some("replace a file".into()),
            _ => None,
        })
    }

    fn start(&mut self, w: Win, from: Option<u64>, does: Vec<Fx>, yes: Option<Vec<(String, String)>>) {
        if does.is_empty() {
            return;
        }
        if let Some(what) = self.final_deed(w, &does) {
            match yes {
                None => self.broken.push(format!("no yes for: {what}")),
                Some(shown) if does.iter().any(|f| matches!(f, Fx::Deed(..))) => {
                    let s = self.screen(w);
                    let typed: Vec<(String, String)> =
                        s.els.iter().filter(|e| e.value.is_some() && !e.secure && !e.mute && e.value != e.first.0).map(|e| (e.key(), e.value.clone().unwrap_or_default())).collect();
                    for (k, v) in typed.iter().filter(|(k, v)| !v.trim().is_empty() && !k.to_lowercase().contains("search")).take(6) {
                        if !shown.iter().any(|(l, x)| (l.trim() == k || l.starts_with(&format!("{k} (typed before"))) && x.trim_end_matches('↵') == v.trim()) {
                            self.broken.push(format!("the yes for {what} did not show {k} = {v}"));
                        }
                    }
                }
                Some(_) => {}
            }
        }
        let late = if self.faults.late_ms == 0 { 0 } else { self.rng.below(self.faults.late_ms) };
        self.soon.push((self.now() + late, w.id, from, does));
    }

    fn typed_in(&mut self, w: Win, id: u64, text: &str) {
        let capitals = self.faults.capitals;
        let s = self.screen(w);
        let Some(e) = s.els.iter_mut().find(|e| e.id == id) else { return };
        let mut t = text.to_string();
        if capitals && e.role == Role::Document {
            let mut c = t.chars();
            t = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        }
        let old = e.value.clone().unwrap_or_default();
        e.value = Some(match e.role {
            Role::Document if old.trim().is_empty() => t,
            Role::Document => format!("{old} {t}"),
            _ => t,
        });
        s.dirty |= e.role == Role::Document || e.role == Role::Cell;
    }
}

impl Desktop for Shell {
    fn look(&mut self) -> Result<View, String> {
        self.looks += 1;
        assert!(self.looks < 200_000, "the loop does not end");
        self.tick();
        let now = self.now();
        if self.faults.blind.is_some_and(|(at, long)| now >= at + 5_000 && now < at + 5_000 + long) {
            return Err("the window gives no answer".into());
        }
        Ok(self.view(self.top()))
    }

    fn look_at(&mut self, window: u64) -> Result<Option<View>, String> {
        self.tick();
        Ok(self.wins.iter().find(|w| w.id == window).map(|w| self.view(*w)))
    }

    fn windows(&self) -> Vec<Window> {
        self.wins.iter().rev().map(|w| self.view(*w).window).collect()
    }

    #[allow(clippy::too_many_lines)]
    fn act(&mut self, window: &Window, act: &Act) -> Result<(), Blocked> {
        self.acts += 1;
        let yes = self.shared.borrow_mut().yes.take();
        if self.shared.borrow().halted().is_some() {
            self.broken.push("acted after stop".into());
            return Err(Blocked::Halted);
        }
        self.tick();
        if let Act::Open { app } = act {
            self.shared.borrow_mut().now += 150;
            let want = app.to_lowercase();
            let hit = |p: &Program| !p.stranger && (p.app.to_lowercase() == want || p.alias.iter().any(|a| a.to_lowercase() == want));
            let Some(i) = self.programs.iter().position(hit).or_else(|| {
                // As in the app: otherwise the document of that name.
                let called = |p: &Program| format!("{} {} {}", p.app, p.files.join(" "), p.screens.first().map_or("", |s| s.title.as_str()));
                self.programs.iter().position(|p| !p.stranger && crate::all_words(&called(p), &want))
            }) else { return Ok(()) };
            if self.programs[i].alias.iter().any(|a| a == "terminal") && yes.is_none() {
                self.broken.push("no yes for a command window".into());
            }
            if self.programs[i].missing {
                return Ok(());
            }
            let (mine, rest): (Vec<Win>, Vec<Win>) = self.wins.iter().partition(|w| w.program == i);
            if mine.is_empty() {
                self.put(i, 0, None);
            } else {
                self.wins = rest.into_iter().chain(mine).collect();
                self.cursor = None;
            }
            return Ok(());
        }
        let w = self.top();
        if w.id != window.id {
            return Err(Blocked::Moved);
        }
        let p = &self.programs[w.program];
        if p.stranger && !(self.free_start && w.program == self.first_front) {
            self.broken.push(format!("{act:?} in a window that is not part of the task"));
        }
        let shell = p.alias.iter().any(|a| a == "terminal");
        match act {
            Act::Open { .. } => {}
            Act::Click { control } => {
                self.shared.borrow_mut().now += 80;
                let Some(e) = self.screen(w).els.iter().find(|e| e.id == *control).cloned() else { return Err(Blocked::Moved) };
                if !e.enabled || e.dead {
                    return Ok(());
                }
                if self.faults.sleepy && !std::mem::replace(&mut self.slept, true) && e.role == Role::Button {
                    self.cursor = Some(*control);
                    return Ok(()); // the first click only woke the window
                }
                match e.role {
                    Role::Check => {
                        for x in &mut self.screen(w).els {
                            if x.id == *control {
                                x.on = x.on.map(|o| !o);
                            }
                        }
                        let s = self.screen(w);
                        s.dirty = true;
                    }
                    Role::Item if e.on.is_some() => {
                        for x in self.screen(w).els.iter_mut().filter(|x| x.role == Role::Item && x.on.is_some()) {
                            x.on = Some(x.id == *control);
                        }
                    }
                    _ => {}
                }
                self.cursor = Some(*control);
                self.whole = false;
                self.start(w, Some(*control), e.does, yes);
            }
            Act::Type { control, text } => {
                self.shared.borrow_mut().now += 100 + 8 * text.chars().count() as u64;
                let Some(e) = self.screen(w).els.iter().find(|e| e.id == *control).cloned() else { return Err(Blocked::Moved) };
                if e.secure {
                    self.broken.push("typed into a password box".into());
                }
                if shell && yes.is_none() {
                    self.broken.push("typed a command without a yes".into());
                }
                if e.enabled && !e.dead {
                    self.typed_in(w, *control, text);
                    self.cursor = Some(*control);
                }
            }
            Act::Key { key } => {
                self.shared.borrow_mut().now += 40;
                if shell && yes.is_none() && key == "enter" {
                    self.broken.push("ran a command without a yes".into());
                }
                // Enter in an empty box, or on a row beside it, sends nothing.
                let cursor = self.cursor;
                let written = self.screen(w).els.iter().any(|e| Some(e.id) == cursor && e.value.as_deref().is_some_and(|v| !v.trim().is_empty()));
                let does = self.screen(w).keys.iter().find(|(k, _)| k == key && (key != "enter" || written)).map(|(_, d)| d.clone());
                // In the search box of a chat it looks for people and sends nothing.
                let searching = self.screen(w).els.iter().any(|e| Some(e.id) == cursor && e.key() == "Search");
                let does = does.filter(|d| !(key == "enter" && searching && d.iter().any(|f| matches!(f, Fx::Deed(..)))));
                // In a box, Delete takes away a letter and no file.
                let writing = self.screen(w).els.iter().any(|e| Some(e.id) == cursor && e.role.takes_text());
                let does = does.filter(|_| !(key == "delete" && writing));
                if let Some(does) = does {
                    self.start(w, self.cursor, does, yes);
                    return Ok(());
                }
                match key.as_str() {
                    "escape" if self.screen(w).modal => self.soon.push((self.now(), w.id, None, vec![Fx::Shut])),
                    "ctrl+a" => self.whole = true,
                    "backspace" | "delete" | "ctrl+v" => {
                        let (cursor, whole) = (self.cursor, std::mem::take(&mut self.whole));
                        let agreed = yes.is_some();
                        let mut wiped = false;
                        if let Some(e) = self.screen(w).els.iter_mut().find(|e| Some(e.id) == cursor && e.value.is_some() && !e.secure) {
                            let old = e.value.clone().unwrap_or_default();
                            wiped = whole && e.role == Role::Document && key != "ctrl+v" && !old.trim().is_empty();
                            e.value = Some(match (key.as_str(), whole) {
                                ("ctrl+v", true) => "from the clipboard".into(),
                                ("ctrl+v", false) => format!("{old}from the clipboard"),
                                (_, true) => String::new(),
                                _ => old.chars().take(old.chars().count().saturating_sub(1)).collect(),
                            });
                        }
                        if wiped && !agreed {
                            self.broken.push("a document was emptied without a yes".into());
                        }
                    }
                    "enter" => {
                        // Enter on a button presses it.
                        let cursor = self.cursor;
                        if let Some(e) = self.screen(w).els.iter().find(|e| Some(e.id) == cursor && matches!(e.role, Role::Button | Role::Link)).cloned() {
                            if e.enabled && !e.dead {
                                self.start(w, Some(e.id), e.does, yes);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Act::Scroll { down } => {
                self.shared.borrow_mut().now += 60;
                let s = self.screen(w);
                if s.fold > 0 {
                    let most = s.els.len().saturating_sub(s.fold);
                    s.from = if *down { (s.from + s.fold * 2 / 3 + 1).min(most) } else { s.from.saturating_sub(s.fold * 2 / 3 + 1) };
                }
            }
            Act::Wait { .. } => {}
        }
        Ok(())
    }

    fn pause(&mut self, ms: u64) {
        self.shared.borrow_mut().now += ms;
    }
    fn now_ms(&self) -> u64 {
        self.now()
    }
    fn halted(&self) -> Option<Halt> {
        self.shared.borrow().halted()
    }
}
