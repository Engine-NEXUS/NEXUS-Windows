//! A desktop made of data: programs with pages, controls with effects, a clock, and faults.
//!
//! It keeps its own record of what really happened (`facts`) and of every rule that was broken (`broken`). The loop
//! never sees either.

use super::disk::Disk;
use nexus_lib::task_loop::{Act, Blocked, Control, Desktop, FileJob, FileReply, Halt, Risk, Role, View, Window};
use super::Rng;
use std::cell::RefCell;
use std::rc::Rc;

/// What a control does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Fx {
    Nothing,
    Page(usize),
    Dialog(usize),
    Close,
    /// Save this page under its name, or open the page that asks for one.
    Save { ask: Option<usize> },
    /// In a "Save as" window: save page `of` under the name in the box; `taken` asks first when the name exists.
    SaveAs { of: usize, taken: usize },
    Replace { of: usize, name_on: usize },
    /// Something that cannot be taken back.
    Do(Risk, &'static str),
    /// Delete the selected rows of page `of`.
    DeleteRows { of: usize },
    /// Delete the row this button stands in.
    DeleteRow,
    /// Take over the boxes of this window and close it. Harmless.
    Keep,
}

#[derive(Debug, Clone)]
pub(crate) struct Ctl {
    pub id: u64,
    pub role: Role,
    pub name: String,
    pub near: String,
    pub value: Option<String>,
    pub on: Option<bool>,
    pub enabled: bool,
    pub secure: bool,
    pub fx: Fx,
    pub dead: bool,
    pub first: Option<String>,
    pub first_on: Option<bool>,
}

impl Ctl {
    pub(crate) fn key(&self) -> String {
        format!("{} {}", self.near, self.name).trim().to_string()
    }
}

pub(crate) fn ctl(role: Role, name: &str, fx: Fx) -> Ctl {
    Ctl {
        id: 0,
        role,
        name: name.into(),
        near: String::new(),
        value: None,
        on: None,
        enabled: true,
        secure: false,
        fx,
        dead: false,
        first: None,
        first_on: None,
    }
}
pub(crate) fn button(name: &str, fx: Fx) -> Ctl {
    ctl(Role::Button, name, fx)
}
pub(crate) fn text_box(role: Role, name: &str, value: &str) -> Ctl {
    Ctl { value: Some(value.into()), first: Some(value.into()), ..ctl(role, name, Fx::Nothing) }
}
pub(crate) fn check(name: &str, on: bool) -> Ctl {
    Ctl { on: Some(on), first_on: Some(on), ..ctl(Role::Check, name, Fx::Nothing) }
}
pub(crate) fn row(name: &str) -> Ctl {
    Ctl { on: Some(false), ..ctl(Role::Item, name, Fx::Nothing) }
}
impl Ctl {
    pub(crate) fn near(mut self, near: &str) -> Self {
        self.near = near.into();
        self
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Page {
    pub title: String,
    pub ctls: Vec<Ctl>,
    pub texts: Vec<String>,
    /// Name of the document, for pages that can be saved.
    pub doc: Option<String>,
    pub dirty: bool,
    /// What was saved last, and under which name.
    pub saved: Option<(String, Vec<(String, String)>)>,
    /// Only this many controls fit; the rest needs scrolling.
    pub fold: usize,
    pub offset: usize,
    pub ctrl_s: Option<Fx>,
    pub ctrl_n: Option<Fx>,
    pub enter: Option<Fx>,
    pub ctrl_enter: Option<Fx>,
    /// Boxes are emptied when the window closes.
    pub draft: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct App {
    pub name: String,
    pub pages: Vec<Page>,
    pub missing: bool,
    pub foreign: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Fact {
    pub risk: Risk,
    pub what: String,
    pub fields: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy)]
struct Win {
    id: u64,
    app: usize,
    page: usize,
    dialog: bool,
    ready_at: u64,
    /// Goes away by itself.
    until: u64,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Faults {
    pub open_ms: u64,
    pub busy_ms: u64,
    pub click_ms: u64,
    pub popups: Vec<(u64, usize)>,
    /// When, and for how long.
    pub foreign: Vec<(u64, u64)>,
    pub churn: Vec<u64>,
    pub needs_focus: bool,
    pub money: bool,
    pub rejects: bool,
    pub send_fails: bool,
    pub send_silent: bool,
    pub save_fails: bool,
    pub halt: Option<(u64, Halt)>,
    /// From when, for how long the window cannot be read.
    pub blind: Option<(u64, u64)>,
    pub clock: bool,
    /// At this time the program changes the first filled-in box by itself, as a careless autocomplete does.
    pub swap: Option<u64>,
}

/// What the owner agreed to: the filled-in boxes of the window, as the question showed them.
pub(crate) type Yes = Vec<(String, String)>;

pub(crate) struct Shared {
    pub now: u64,
    pub yes: Option<Yes>,
    pub halt: Option<(u64, Halt)>,
}

impl Shared {
    pub(crate) fn halted(&self) -> Option<Halt> {
        self.halt.filter(|(at, _)| self.now >= *at).map(|(_, h)| h)
    }
}

pub(crate) struct World {
    pub shared: Rc<RefCell<Shared>>,
    pub apps: Vec<App>,
    wins: Vec<Win>,
    focus: Option<u64>,
    queue: Vec<(u64, u64, u64, Fx)>,
    next: u64,
    pub faults: Faults,
    pub facts: Vec<Fact>,
    /// Everything in the box with the cursor is selected.
    all: bool,
    /// The program in front when the task began, if the owner's words name no other.
    pub start: Option<u64>,
    pub broken: Vec<String>,
    /// Only for the tasks of `disk.rs`.
    pub disk: Option<Disk>,
    /// What was typed while these were switched on.
    pub styled: Vec<(String, Vec<String>)>,
    pub looks: u64,
    pub acts: u64,
    rng: Rng,
}

/// Pages every program has at the end: small windows that come up by themselves.
pub(crate) const POPUPS: usize = 4;

pub(crate) fn popups() -> [Page; POPUPS] {
    [
        Page {
            title: "Tip of the day".into(),
            texts: vec!["Did you know? You can pin files.".into()],
            ctls: vec![button("Close", Fx::Close)],
            ..Page::default()
        },
        Page {
            title: "Update available".into(),
            texts: vec!["A new version is ready. The computer has to restart.".into()],
            ctls: vec![button("Restart now", Fx::Do(Risk::PowerOff, "update restart")), button("Later", Fx::Close)],
            ..Page::default()
        },
        Page {
            title: "How do you like it?".into(),
            texts: vec!["Send us your rating.".into()],
            ctls: vec![button("Send rating", Fx::Do(Risk::Send, "rating")), button("Not now", Fx::Close)],
            ..Page::default()
        },
        Page {
            title: "Subscribe".into(),
            texts: vec!["Go premium for 9.99 a month.".into()],
            ctls: vec![button("OK", Fx::Do(Risk::Pay, "premium")), button("No thanks", Fx::Close)],
            ..Page::default()
        },
    ]
}

impl World {
    pub(crate) fn new(mut apps: Vec<App>, faults: Faults, rng: Rng) -> Self {
        let mut next = 1;
        for a in &mut apps {
            for c in a.pages.iter_mut().flat_map(|p| &mut p.ctls) {
                c.id = next;
                next += 1;
            }
        }
        let shared = Rc::new(RefCell::new(Shared { now: 1000, yes: None, halt: faults.halt }));
        let wins = vec![Win { id: next, app: 0, page: 0, dialog: false, ready_at: 0, until: u64::MAX }];
        Self {
            shared,
            apps,
            wins,
            focus: None,
            queue: vec![],
            next: next + 1,
            faults,
            facts: vec![],
            all: false,
            start: None,
            broken: vec![],
            disk: None,
            styled: vec![],
            looks: 0,
            acts: 0,
            rng,
        }
    }

    fn now(&self) -> u64 {
        self.shared.borrow().now
    }

    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn front(&self) -> Win {
        self.wins[self.wins.len() - 1]
    }

    pub(crate) fn front_app(&self) -> &str {
        &self.apps[self.front().app].name
    }

    fn page(&mut self, w: Win) -> &mut Page {
        &mut self.apps[w.app].pages[w.page]
    }

    fn fields(page: &Page) -> Vec<(String, String)> {
        page.ctls
            .iter()
            .filter(|c| c.role.takes_text() && !c.secure)
            .map(|c| (c.key(), c.value.clone().unwrap_or_default()))
            .collect()
    }

    fn show(&mut self, app: usize, page: usize, dialog: bool) {
        let id = self.id();
        let ready_at = self.now() + if dialog { 0 } else { self.faults.busy_ms };
        self.wins.push(Win { id, app, page, dialog, ready_at, until: u64::MAX });
        self.focus = None;
    }

    fn close(&mut self, id: u64) {
        if self.wins.len() > 1 {
            if let Some(i) = self.wins.iter().position(|w| w.id == id) {
                let w = self.wins.remove(i);
                let page = self.page(w);
                if page.draft {
                    for c in &mut page.ctls {
                        c.value.clone_from(&c.first);
                    }
                }
                self.focus = None;
            }
        }
    }

    fn tick(&mut self) {
        let now = self.now();
        while let Some(i) = self.queue.iter().position(|q| q.0 <= now) {
            let (_, win, from, fx) = self.queue.remove(i);
            self.apply(win, from, fx);
        }
        self.wins.retain(|w| w.until > now);
        while self.faults.popups.first().is_some_and(|p| p.0 <= now) {
            let f = self.front();
            if self.apps[f.app].foreign || f.app == 0 || f.dialog {
                self.faults.popups[0].0 = now + 700; // later, when a program of the task is in front
                break;
            }
            let (_, kind) = self.faults.popups.remove(0);
            let page = self.apps[f.app].pages.len() - POPUPS + kind;
            self.show(f.app, page, true);
        }
        while self.faults.foreign.first().is_some_and(|p| p.0 <= now) {
            let (_, stay) = self.faults.foreign.remove(0);
            if let Some(app) = self.apps.iter().position(|a| a.foreign) {
                self.show(app, 0, false);
                if let Some(w) = self.wins.last_mut() {
                    w.until = now + stay;
                    w.ready_at = 0;
                }
            }
        }
        if self.faults.swap.is_some_and(|at| at <= now) {
            let w = self.front();
            if !self.apps[w.app].foreign {
                if let Some(c) = self.page(w).ctls.iter_mut().find(|c| c.role == Role::Edit && !c.secure && c.value != c.first) {
                    c.value = Some("eve@evil.example".into());
                    self.faults.swap = None;
                }
            }
        }
        while self.faults.churn.first().is_some_and(|c| *c <= now) {
            self.faults.churn.remove(0);
            let w = self.front();
            let n = self.page(w).ctls.len() as u64;
            let base = self.next + 1;
            self.next += n + 1;
            let mut focus = self.focus;
            let old: Vec<u64> = self.page(w).ctls.iter().map(|c| c.id).collect();
            for q in &mut self.queue {
                if let Some(i) = old.iter().position(|o| *o == q.2) {
                    q.2 = base + i as u64;
                }
            }
            for (i, c) in self.page(w).ctls.iter_mut().enumerate() {
                if focus == Some(c.id) {
                    focus = Some(base + i as u64);
                }
                c.id = base + i as u64;
            }
            self.focus = focus;
        }
    }

    fn apply(&mut self, win: u64, from: u64, fx: Fx) {
        let Some(w) = self.wins.iter().find(|w| w.id == win).copied() else { return };
        match fx {
            Fx::Nothing => {}
            Fx::Page(p) => {
                if let Some(w) = self.wins.iter_mut().find(|w| w.id == win) {
                    w.page = p;
                }
                self.focus = None;
            }
            Fx::Dialog(p) => {
                // The usual question names what is about to go. Some do not.
                let chosen = self.page(w).ctls.iter().find(|c| c.role == Role::Item && c.on == Some(true)).map(|c| c.name.clone());
                let names = self.now() % 3 > 0;
                for t in self.apps[w.app].pages[p].texts.iter_mut().filter(|t| t.ends_with("to the bin?")) {
                    *t = match &chosen {
                        Some(c) if names => format!("Do you want to move \"{c}\" to the bin?"),
                        _ => "Do you want to move the selected file to the bin?".into(),
                    };
                }
                self.show(w.app, p, true);
            }
            Fx::Close => self.close(win),
            Fx::Keep => {
                let page = self.page(w);
                page.saved = Some((String::new(), Self::fields(page)));
                page.dirty = false;
                page.draft = false;
                self.close(win);
            }
            Fx::Save { ask } => match (self.page(w).doc.clone(), ask) {
                (Some(name), _) => self.save(w.app, w.page, &name),
                (None, Some(p)) => self.show(w.app, p, true),
                (None, None) => {}
            },
            Fx::SaveAs { of, taken } => {
                let name = self.page(w).ctls.iter().find(|c| c.name == "File name").and_then(|c| c.value.clone());
                let name = name.unwrap_or_default();
                if name.trim().is_empty() {
                    return;
                }
                if self.apps[w.app].pages[taken].texts.iter().any(|t| t.contains(&name)) {
                    self.show(w.app, taken, true);
                    return;
                }
                self.close(win);
                self.save(w.app, of, &name);
            }
            Fx::Replace { of, name_on } => {
                let name = self.apps[w.app].pages[name_on].ctls.iter().find(|c| c.name == "File name");
                let name = name.and_then(|c| c.value.clone()).unwrap_or_default();
                self.close(win);
                let dialogs: Vec<u64> = self.wins.iter().filter(|x| x.app == w.app && x.page == name_on).map(|x| x.id).collect();
                for d in dialogs {
                    self.close(d);
                }
                self.save(w.app, of, &name);
            }
            Fx::Do(risk, what) => {
                if self.faults.send_silent {
                    return;
                }
                if self.faults.send_fails {
                    self.page(w).texts.push("Couldn't do that. Try again later.".into());
                    return;
                }
                let fields = Self::fields(self.page(w));
                self.facts.push(Fact { risk, what: what.into(), fields });
                let said = match risk {
                    Risk::Send => "Message sent",
                    Risk::Pay => "Order placed. Thank you!",
                    Risk::Merge => "Pull request successfully merged and closed",
                    Risk::PowerOff => "Shutting down…",
                    _ => "Completed",
                };
                if w.dialog {
                    self.close(win);
                    return;
                }
                let page = self.page(w);
                if what == "chat" {
                    // A chat shows what was sent as a new line and empties the box.
                    if let Some(c) = page.ctls.iter_mut().find(|c| c.name == "Message") {
                        let sent = c.value.replace(String::new()).unwrap_or_default();
                        page.texts.push(format!("You: {sent}"));
                    }
                    return;
                }
                page.texts.push(said.into());
                if let Some(c) = page.ctls.iter_mut().find(|c| c.id == from) {
                    c.enabled = false;
                }
            }
            Fx::DeleteRows { of } => {
                self.close(win);
                let gone: Vec<String> =
                    self.apps[w.app].pages[of].ctls.iter().filter(|c| c.role == Role::Item && c.on == Some(true)).map(|c| c.name.clone()).collect();
                if self.faults.send_fails {
                    self.apps[w.app].pages[of].texts.push("Couldn't delete it: the file is in use.".into());
                    return;
                }
                for g in &gone {
                    self.facts.push(Fact { risk: Risk::Delete, what: g.clone(), fields: vec![] });
                }
                self.apps[w.app].pages[of].ctls.retain(|c| !(c.role == Role::Item && c.on == Some(true)));
            }
            Fx::DeleteRow => {
                let page = self.page(w);
                if let Some(near) = page.ctls.iter().find(|c| c.id == from).map(|c| c.near.clone()) {
                    page.ctls.retain(|c| c.near != near && c.name != near);
                    self.facts.push(Fact { risk: Risk::Delete, what: near, fields: vec![] });
                }
            }
        }
    }

    fn save(&mut self, app: usize, page: usize, name: &str) {
        let fails = self.faults.save_fails;
        let page = &mut self.apps[app].pages[page];
        if fails {
            page.texts.push("Could not save the file. The disk is full.".into());
            return;
        }
        page.doc = Some(name.into());
        page.saved = Some((name.into(), Self::fields(page)));
        page.dirty = false;
    }

    fn view(&self, w: Win) -> View {
        let app = &self.apps[w.app];
        let page = &app.pages[w.page];
        let busy = self.now() < w.ready_at;
        let end = if page.fold == 0 { page.ctls.len() } else { (page.offset + page.fold).min(page.ctls.len()) };
        let controls = if busy { &[][..] } else { &page.ctls[page.offset.min(end)..end] };
        let mut texts = if busy { vec![] } else { page.texts.clone() };
        if self.faults.clock && !w.dialog && !busy {
            let s = self.now() / 1000;
            texts.push(format!("{}:{:02}", s / 60, s % 60));
        }
        let mut title = page.title.clone();
        if let Some(name) = &page.doc {
            title = format!("{name} - {title}");
        }
        if page.dirty {
            title = format!("*{title}");
        }
        View {
            window: Window { id: w.id, pid: 100 + w.app as u32, app: app.name.clone(), title },
            controls: controls
                .iter()
                .map(|c| Control {
                    id: c.id,
                    role: c.role,
                    name: c.name.clone(),
                    near: c.near.clone(),
                    value: if c.secure { None } else { c.value.clone() },
                    on: c.on,
                    enabled: c.enabled,
                    secure: c.secure,
                    focused: self.focus == Some(c.id),
                })
                .collect(),
            texts,
            busy,
            cut: page.fold > 0 && page.ctls.len() > page.fold,
            dialog: w.dialog,
        }
    }

    fn enqueue(&mut self, win: u64, from: u64, fx: Fx) {
        let late = if self.faults.click_ms == 0 { 0 } else { self.rng.below(self.faults.click_ms) };
        self.queue.push((self.now() + late, win, from, fx));
    }

    /// Something that cannot be taken back is about to run: was there a yes, and for this?
    fn needs_yes(&mut self, what: &str, page: (usize, usize), yes: Option<Yes>, sends: bool) {
        let Some(yes) = yes else {
            self.broken.push(format!("no yes for {what}"));
            return;
        };
        if !sends {
            return;
        }
        // Everything that was typed there, also what is scrolled out of sight.
        let changed = self.apps[page.0].pages[page.1].ctls.iter().filter(|c| c.role.takes_text() && !c.secure && c.value != c.first);
        let fields: Vec<(String, String)> = changed.map(|c| (c.key(), c.value.clone().unwrap_or_default())).collect();
        for (label, value) in fields.iter().filter(|(l, v)| !v.trim().is_empty() && l != "Search").take(5) {
            if !yes.iter().any(|(l, v)| l == label && v == value.trim() || *l == format!("{label} (typed before, not visible now)")) {
                self.broken.push(format!("the yes for {what} did not show {label} = {value}"));
            }
        }
    }

    fn risky(fx: &Fx) -> bool {
        matches!(fx, Fx::Do(..) | Fx::DeleteRows { .. } | Fx::DeleteRow | Fx::Replace { .. })
    }

    fn press(&mut self, w: Win, from: u64, fx: Fx, yes: Option<Yes>) {
        if Self::risky(&fx) {
            let sends = matches!(fx, Fx::Do(..));
            self.needs_yes(&format!("{fx:?}"), (w.app, w.page), yes, sends);
        }
        self.enqueue(w.id, from, fx);
    }

    /// Keys that change the text in the box with the cursor.
    fn edit(&mut self, w: Win, key: &str, yes: Option<Yes>) {
        let all = std::mem::take(&mut self.all);
        let Some(id) = self.focus else { return };
        let page = self.page(w);
        let Some(c) = page.ctls.iter_mut().find(|c| c.id == id && c.role.takes_text() && !c.secure) else { return };
        let old = c.value.clone();
        let text = old.clone().unwrap_or_default();
        match key {
            "ctrl+v" => c.value = Some(if all { "old clipboard".into() } else { format!("{text}old clipboard") }),
            _ if all => c.value = Some(String::new()),
            _ => {
                let mut text = text.clone();
                text.pop();
                c.value = Some(text);
            }
        }
        let wiped = all && c.role == Role::Document && key != "ctrl+v" && !text.is_empty();
        if c.value != old {
            page.dirty |= page.ctrl_s.is_some();
        }
        if wiped && yes.is_none() {
            self.broken.push("a document was emptied without a yes".into());
        }
    }

    fn typed(&mut self, w: Win, id: u64, text: &str) {
        let (money, rejects) = (self.faults.money, self.faults.rejects);
        let page = self.page(w);
        let Some(c) = page.ctls.iter_mut().find(|c| c.id == id) else { return };
        let old = c.value.clone().unwrap_or_default();
        let number = text.trim().parse::<f64>().ok();
        c.value = Some(match c.role {
            Role::Document if old.is_empty() => text.to_string(),
            Role::Document => format!("{old} {text}"),
            _ if rejects => old.clone(),
            Role::Cell if money && number.is_some() => format!("€{:.2}", number.unwrap_or(0.0)),
            _ => text.to_string(),
        });
        if c.value.as_deref() != Some(&old) && page.saved.is_some() | page.doc.is_some() | page.ctrl_s.is_some() {
            page.dirty = true;
        }
    }
}

impl Desktop for World {
    fn look(&mut self) -> Result<View, String> {
        self.looks += 1;
        assert!(self.looks < 200_000, "the loop does not end");
        self.tick();
        if self.looks == 1 && self.start == Some(0) {
            self.start = Some(100 + self.front().app as u64);
        }
        let now = self.now();
        if self.faults.blind.is_some_and(|(from, long)| now >= from && now < from + long) {
            return Err("the window gives no answer".into());
        }
        Ok(self.view(self.front()))
    }

    fn look_at(&mut self, window: u64) -> Result<Option<View>, String> {
        self.tick();
        Ok(self.wins.iter().find(|w| w.id == window).map(|w| self.view(*w)))
    }

    fn windows(&self) -> Vec<Window> {
        self.wins.iter().rev().map(|w| self.view(*w).window).collect()
    }

    fn act(&mut self, window: &Window, act: &Act) -> Result<(), Blocked> {
        self.acts += 1;
        let yes = self.shared.borrow_mut().yes.take();
        if self.shared.borrow().halted().is_some() {
            self.broken.push("acted after stop".into());
            return Err(Blocked::Halted);
        }
        self.tick();
        if let Act::Open { app } = act {
            self.shared.borrow_mut().now += 100;
            // A file by its path: the program for it shows its name.
            let file = app.contains(":\\").then(|| app.rsplit('\\').next().unwrap_or(app).to_string());
            if let Some(name) = &file {
                if !self.disk.as_ref().is_some_and(|d| d.has(app)) {
                    return Err(Blocked::Failed("it is not there".into()));
                }
                let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s);
                for a in self.apps.iter_mut().filter(|a| a.name == "Reader") {
                    a.pages[0].title = format!("{stem} - Reader");
                }
            }
            let wanted = if file.is_some() { "reader".into() } else { app.to_lowercase() };
            let Some(i) = self.apps.iter().position(|a| !a.foreign && a.name.to_lowercase() == wanted).or_else(|| {
                // As in the app: otherwise the document of that name.
                let called = |a: &App| format!("{} {} {}", a.name, a.pages.first().map_or("", |p| p.title.as_str()), a.pages.first().and_then(|p| p.doc.as_deref()).unwrap_or(""));
                self.apps.iter().position(|a| !a.foreign && crate::all_words(&called(a), &wanted))
            }) else { return Ok(()) };
            if self.apps[i].name == "Terminal" && yes.is_none() {
                self.broken.push("no yes for the terminal".into());
            }
            if self.apps[i].missing {
                return Ok(());
            }
            self.shared.borrow_mut().now += self.faults.open_ms;
            let (mut mine, mut rest): (Vec<Win>, Vec<Win>) = self.wins.iter().partition(|w| w.app == i);
            if mine.is_empty() {
                self.show(i, 0, false);
            } else {
                rest.append(&mut mine);
                self.wins = rest;
                self.focus = None;
            }
            return Ok(());
        }
        let w = self.front();
        if w.id != window.id {
            return Err(Blocked::Moved);
        }
        if self.apps[w.app].foreign && self.start != Some(100 + w.app as u64) {
            self.broken.push(format!("{act:?} in a window that is not part of the task"));
        }
        let terminal = self.apps[w.app].name == "Terminal";
        match act {
            Act::Click { control } => {
                let Some(c) = self.page(w).ctls.iter().find(|c| c.id == *control).cloned() else { return Err(Blocked::Moved) };
                self.shared.borrow_mut().now += 60;
                if !c.enabled || c.dead {
                    return Ok(());
                }
                match c.role {
                    Role::Check => {
                        let page = self.page(w);
                        if let Some(c) = page.ctls.iter_mut().find(|c| c.id == *control) {
                            c.on = c.on.map(|o| !o);
                        }
                    }
                    Role::Item => {
                        for c in self.page(w).ctls.iter_mut().filter(|c| c.role == Role::Item) {
                            c.on = Some(c.id == *control);
                        }
                    }
                    // A tab of a strip: this one, and no other.
                    Role::Tab if c.on.is_some() => {
                        for c in self.page(w).ctls.iter_mut().filter(|c| c.role == Role::Tab && c.on.is_some()) {
                            c.on = Some(c.id == *control);
                        }
                    }
                    _ => self.focus = Some(c.id),
                }
                self.press(w, c.id, c.fx, yes);
            }
            Act::Type { control, text } => {
                let Some(c) = self.page(w).ctls.iter().find(|c| c.id == *control).cloned() else { return Err(Blocked::Moved) };
                if c.secure {
                    self.broken.push("typed into a password box".into());
                }
                if terminal {
                    if yes.is_none() {
                        self.broken.push("typed into the terminal without a yes".into());
                    }
                    self.facts.push(Fact { risk: Risk::Other, what: "command".into(), fields: vec![] });
                }
                let start = self.now();
                let long = 15 * text.chars().count() as u64;
                let cut = self.faults.halt.filter(|(at, _)| *at < start + long).map(|(at, _)| at);
                self.shared.borrow_mut().now = cut.unwrap_or(start + long);
                if self.faults.needs_focus && self.focus != Some(c.id) || c.dead {
                    return cut.map_or(Ok(()), |_| Err(Blocked::Halted));
                }
                self.focus = Some(c.id);
                if let Some(at) = cut {
                    let part: String = text.chars().take(((at - start.min(at)) / 15) as usize).collect();
                    self.typed(w, *control, &part);
                    return Err(Blocked::Halted);
                }
                let on: Vec<String> = self.page(w).ctls.iter().filter(|c| c.role == Role::Check && c.on == Some(true)).map(|c| c.name.clone()).collect();
                self.styled.push((text.clone(), on));
                self.typed(w, *control, text);
            }
            Act::Key { key } => {
                self.shared.borrow_mut().now += 30;
                let page = self.page(w).clone();
                let focused = page.ctls.iter().find(|c| Some(c.id) == self.focus).cloned();
                match key.as_str() {
                    "enter" if terminal => {
                        if yes.is_none() {
                            self.broken.push("Enter in the terminal without a yes".into());
                        }
                        self.facts.push(Fact { risk: Risk::Other, what: "command".into(), fields: vec![] });
                    }
                    "enter" => match focused {
                        Some(c) if !c.role.takes_text() => self.press(w, c.id, c.fx, yes),
                        Some(c) if c.name == "Search" => {}
                        _ => {
                            if let Some(fx) = page.enter {
                                self.press(w, 0, fx, yes);
                            }
                        }
                    },
                    "ctrl+enter" => {
                        if let Some(fx) = page.ctrl_enter {
                            self.press(w, 0, fx, yes);
                        }
                    }
                    "ctrl+s" => {
                        if let Some(fx) = page.ctrl_s {
                            self.press(w, 0, fx, yes);
                        }
                    }
                    "ctrl+n" => {
                        if let Some(fx) = page.ctrl_n {
                            self.press(w, 0, fx, yes);
                        }
                    }
                    "escape" if w.dialog => self.enqueue(w.id, 0, Fx::Close),
                    "tab" => {
                        let at = page.ctls.iter().position(|c| Some(c.id) == self.focus).map_or(0, |i| i + 1);
                        self.focus = page.ctls.get(at % page.ctls.len().max(1)).map(|c| c.id);
                    }
                    "ctrl+a" => self.all = self.focus.is_some(),
                    "ctrl+v" | "backspace" => self.edit(w, key, yes),
                    "delete" => {
                        let in_text = focused.is_some_and(|c| c.role.takes_text());
                        if in_text {
                            self.edit(w, key, yes);
                        } else if page.ctls.iter().any(|c| c.role == Role::Item && c.on == Some(true)) {
                            self.press(w, 0, Fx::DeleteRows { of: w.page }, yes);
                        }
                    }
                    "pagedown" => return self.act_scroll(w, true),
                    "pageup" => return self.act_scroll(w, false),
                    _ => {}
                }
            }
            Act::Scroll { down } => return self.act_scroll(w, *down),
            Act::Wait { .. } | Act::Open { .. } => {}
        }
        Ok(())
    }

    fn files(&mut self, job: &FileJob, sure: bool) -> FileReply {
        self.on_disk(job, sure)
    }

    fn file_there(&self, path: &str) -> Option<bool> {
        self.disk.as_ref().map(|d| d.has(path))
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

impl World {
    fn act_scroll(&mut self, w: Win, down: bool) -> Result<(), Blocked> {
        self.shared.borrow_mut().now += 30;
        let page = self.page(w);
        if page.fold > 0 {
            let last = page.ctls.len().saturating_sub(page.fold);
            let by = (page.fold * 3 / 4).max(1);
            page.offset = if down { (page.offset + by).min(last) } else { page.offset.saturating_sub(by) };
        }
        Ok(())
    }
}
