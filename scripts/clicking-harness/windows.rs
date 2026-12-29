//! Millions of windows, each with a spoken request: is the right control chosen, and is a question asked when two fit?
//!
//!   cargo run --release --bin windows -- --layouts <folder> --cases 4000000 --seed 1 [--ask] [--held] [--faults out.txt]
//!
//! What is right is worked out here from the raw parts alone, the way a person sees the window, without a line of
//! `control_tree` or `click_target`. `--ask` makes only windows in which two controls fit. `--held` uses the layouts kept
//! aside; their faults are counted, and never written down.
use nexus_clicking::click_target::{choose, choose_place, parse, Act, Before, Choice, Hit};
use nexus_clicking::control_tree::{read, Area, Color, Raw, Reading, Role};
use nexus_clicking::Rng;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

#[derive(Deserialize, Clone)]
struct Layout {
    name: String,
    #[serde(default)]
    window: Option<Area4>,
    raw: Vec<Raw>,
}
#[derive(Deserialize, Clone, Copy)]
struct Area4 { x: i32, y: i32, w: i32, h: i32 }

/// What a person would call a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum K { Button, Link, Field, Check, Radio, Switch, Drop, Slider, Tab, Menu, Item, Row, Cell, Header, Image }

fn kind_of(r: &Raw, parent: Option<&Raw>) -> Option<K> {
    let switch = r.word.to_lowercase().contains("switch");
    Some(match r.kind.as_str() {
        "Button" | "CheckBox" if switch => K::Switch,
        "Button" | "SplitButton" => K::Button,
        "Hyperlink" => K::Link,
        "Edit" | "Spinner" => K::Field,
        "CheckBox" => K::Check,
        "RadioButton" => K::Radio,
        "ComboBox" => K::Drop,
        "Slider" => K::Slider,
        "TabItem" => K::Tab,
        "MenuItem" => K::Menu,
        "ListItem" | "TreeItem" => K::Item,
        "DataItem" if parent.is_some_and(|p| p.kind == "DataItem") => K::Cell,
        "DataItem" => K::Row,
        "HeaderItem" => K::Header,
        "Image" => K::Image,
        _ => return None,
    })
}

fn nouns(k: K) -> &'static [&'static str] {
    match k {
        K::Button => &["button", "button", "button", "icon"],
        K::Link => &["link", "link", "button"],
        K::Field => &["box", "field", "text box", "text field"],
        K::Check => &["checkbox", "box", "check box", "tick box"],
        K::Radio => &["option", "radio button"],
        K::Switch => &["switch", "toggle"],
        K::Drop => &["list", "drop down", "dropdown menu", "drop down list"],
        K::Slider => &["slider"],
        K::Tab => &["tab"],
        K::Menu => &["menu", "menu item", "option"],
        K::Item => &["item", "entry", "one"],
        K::Row => &["row", "line"],
        K::Cell => &["cell", "one"],
        K::Header => &["column", "column header"],
        K::Image => &["picture", "image"],
    }
}

/// The kinds a word names; the first are what it says, the second what it may also be.
fn named_by(noun: &str) -> (&'static [K], &'static [K]) {
    match noun {
        "button" => (&[K::Button], &[K::Link, K::Tab, K::Menu, K::Drop, K::Switch, K::Radio, K::Check, K::Item, K::Image]),
        "icon" => (&[K::Button, K::Image], &[K::Link, K::Item, K::Tab, K::Menu]),
        "link" => (&[K::Link], &[K::Button, K::Item]),
        "box" => (&[K::Field, K::Check], &[K::Drop]),
        "field" | "text box" | "text field" => (&[K::Field], &[K::Drop]),
        "checkbox" | "check box" | "tick box" => (&[K::Check], &[K::Switch]),
        "option" => (&[K::Radio, K::Menu, K::Check, K::Item], &[K::Button, K::Link, K::Tab, K::Switch, K::Drop]),
        "radio button" => (&[K::Radio], &[K::Check]),
        "switch" | "toggle" => (&[K::Switch], &[K::Check, K::Button]),
        "list" | "drop down" | "dropdown menu" | "drop down list" => (&[K::Drop], &[K::Button, K::Menu, K::Item]),
        "slider" => (&[K::Slider], &[]),
        "tab" => (&[K::Tab], &[K::Link, K::Radio, K::Button, K::Item]),
        "menu" | "menu item" => (&[K::Menu, K::Drop], &[K::Button, K::Item, K::Tab]),
        "item" | "entry" => (&[K::Item, K::Row], &[K::Link, K::Button, K::Cell]),
        "row" | "line" => (&[K::Row, K::Item], &[]),
        "cell" => (&[K::Cell], &[]),
        "column" | "column header" => (&[K::Header], &[K::Cell]),
        "picture" | "image" => (&[K::Image], &[K::Link, K::Button, K::Item]),
        _ => (&[], &[]),
    }
}

/// One part as a person sees it.
#[derive(Clone)]
struct Seen {
    at: usize,
    kind: K,
    said: Vec<String>,
    area: Area,
    enabled: bool,
    in_view: bool,
    /// Under a window that lies on top, or behind a question that must be answered first.
    covered: bool,
    color: Option<Color>,
    /// The entry it is in: a row, a card, a message.
    entry: Option<usize>,
    checkable: bool,
    caption: bool,
}

fn say(name: &str) -> Vec<String> {
    let mut name = name.replace(['\u{2019}', '\u{2018}'], "'");
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let (Some(a), Some(b)) = (name.find(open), name.find(close)) {
            if b < a { break; }
            name.replace_range(a..=b, " ");
        }
    }
    let name = name.split('\t').next().unwrap_or("").to_string();
    let mut name = name.replace('&', if name.contains(" & ") { "and" } else { "" });
    // a shortcut behind the name
    for key in ["Ctrl+", "Alt+", "Shift+", "Win+"] {
        if let Some(i) = name.find(key) { name.truncate(i); }
    }
    let mut out = Vec::new();
    for w in name.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '\'')) {
        let w = w.trim_matches('\'').replace('\'', "");
        if !w.is_empty() { out.push(w); }
    }
    out
}

fn see(raw: &[Raw], window: Area, colors: &HashMap<usize, Color>) -> Vec<Seen> {
    let n = raw.len();
    let area = |i: usize| Area::new(raw[i].x, raw[i].y, raw[i].w, raw[i].h);
    let parent = |i: usize| raw[i].parent.map(|p| p as usize);
    let up = |i: usize| std::iter::successors(parent(i), |p| parent(*p));
    let is_over = |i: usize| i != 0 && !raw[i].hidden && raw[i].w > 4 && raw[i].h > 4 && (raw[i].kind == "Menu" || raw[i].dialog || raw[i].modal || raw[i].kind == "Window" && raw[i].window != 0 && raw[i].w as i64 * raw[i].h as i64 * 2 <= window.w as i64 * window.h as i64);
    let overs: Vec<usize> = (0..n).filter(|i| is_over(*i)).collect();
    let modal: Option<usize> = overs.iter().copied().filter(|i| raw[*i].modal).last();
    let mut out = Vec::new();
    for i in 1..n {
        let r = &raw[i];
        let p = parent(i).map(|p| &raw[p]);
        let Some(kind) = kind_of(r, p) else { continue };
        // a picture that nothing happens on
        if kind == K::Image && !r.invoke { continue; }
        // the window's own menu, which nobody sees
        if p.is_some_and(|p| p.kind == "MenuBar") && up(i).any(|p| raw[p].kind == "TitleBar") { continue; }
        if r.w < 3 || r.h < 3 { continue; }
        if up(i).any(|p| matches!(raw[p].kind.as_str(), "ScrollBar") || raw[p].kind == "Window" && raw[p].hidden) { continue; }
        // parts of a control: the arrow of a list, the picture and text in a button
        if up(i).any(|p| matches!(raw[p].kind.as_str(), "ComboBox" | "Spinner" | "Slider" | "Edit")) || kind == K::Image && p.is_some_and(|p| kind_of(p, None).is_some_and(|k| !matches!(k, K::Item | K::Row | K::Cell) || r.w.min(r.h) <= 40)) { continue; }
        let mut said = say(&r.name);
        if said.is_empty() && matches!(kind, K::Button | K::Link | K::Tab | K::Menu | K::Item | K::Check | K::Radio) {
            // what is written on it
            let inside: Vec<String> = (i + 1..n).filter(|j| raw[*j].kind == "Text" && up(*j).any(|p| p == i) && !up(*j).take_while(|p| *p != i).any(|p| kind_of(&raw[p], None).is_some())).flat_map(|j| say(&raw[j].name)).collect();
            said = inside;
        }
        if said.is_empty() { said = say(&r.help); }
        let a = area(i);
        let c = a.center();
        // cut off by what it scrolls in
        let clipped = up(i).any(|p| matches!(raw[p].kind.as_str(), "Pane" | "List" | "Document" | "Tree" | "DataGrid" | "Table" | "Window") && raw[p].w > 0 && raw[p].h > 0 && !area(p).holds(c) && !overs.contains(&i) && !up(i).take_while(|q| *q != p).any(|q| overs.contains(&q)));
        let mine = |o: usize| o == i || up(i).any(|p| p == o);
        let covered = overs.iter().any(|o| !mine(*o) && area(*o).holds(c) && (*o > i) && !up(*o).any(|p| p == i)) || modal.is_some_and(|m| !mine(m) && !up(i).any(|p| overs.contains(&p) && p > m));
        out.push(Seen {
            at: i,
            kind,
            said,
            area: a,
            enabled: !r.disabled,
            in_view: !r.hidden && window.holds(c) && !clipped,
            covered,
            color: colors.get(&i).copied(),
            entry: up(i).find(|p| matches!(raw[*p].kind.as_str(), "ListItem" | "TreeItem" | "DataItem") && !up(*p).any(|q| raw[q].kind == "DataItem") || matches!(raw[*p].word.as_str(), "article" | "row")),
            checkable: r.on.is_some() || matches!(kind, K::Check | K::Switch),
            caption: up(i).any(|p| raw[p].kind == "TitleBar" || matches!(raw[p].id.as_str(), "TitleBar" | "AppTitleBar")) || a.y - window.y < 34 && kind == K::Button && window.right() - a.right() < 150,
        });
    }
    // the words in front of a box, behind a tick
    for i in 0..out.len() {
        if !out[i].said.is_empty() || !matches!(out[i].kind, K::Field | K::Drop | K::Slider | K::Check | K::Radio | K::Switch) { continue; }
        let a = out[i].area;
        let mut best: Option<(i32, Vec<String>)> = None;
        for t in raw.iter().filter(|t| t.kind == "Text" && !t.hidden) {
            let b = Area::new(t.x, t.y, t.w, t.h);
            let mid = b.center().1;
            if mid < a.y || mid > a.bottom() { continue; }
            let behind = matches!(out[i].kind, K::Check | K::Radio);
            let gap = if behind { b.x - a.right() } else { a.x - b.right() };
            if (-2..=60).contains(&gap) && best.as_ref().is_none_or(|(g, _)| gap < *g) { best = Some((gap, say(&t.name))); }
        }
        if let Some((_, w)) = best { out[i].said = w; }
    }
    out
}

fn overlap(a: &Area, b: &Area) -> bool {
    a.meet(b).is_some_and(|m| m.size() * 10 >= a.size().min(b.size()) * 7)
}

struct World<'a> {
    raw: &'a [Raw],
    window: Area,
    seen: Vec<Seen>,
}

impl World<'_> {
    fn inside(&self, i: usize, of: usize) -> bool {
        i == of || std::iter::successors(self.raw[i].parent, |p| self.raw[*p as usize].parent).any(|p| p as usize == of)
    }
    /// The same thing told twice counts once.
    fn things(&self, all: &[usize]) -> Vec<Vec<usize>> {
        let mut out: Vec<Vec<usize>> = Vec::new();
        for &s in all {
            let me = &self.seen[s];
            match out.iter_mut().find(|g| g.iter().any(|o| { let o = &self.seen[*o]; overlap(&o.area, &me.area) && (self.inside(o.at, me.at) || self.inside(me.at, o.at) || o.area == me.area) || self.doubled(o, me) })) {
                Some(g) => g.push(s),
                None => out.push(vec![s]),
            }
        }
        out
    }
    /// A picture that is a link, with its name as a link right at it: either press does the same.
    fn doubled(&self, a: &Seen, b: &Seen) -> bool {
        a.kind == K::Link && b.kind == K::Link && a.said == b.said && { let (x, y) = gaps(&a.area, &b.area); x <= 6 && y <= 6 && a.area.h.max(b.area.h) * 2 >= a.area.h.min(b.area.h) * 3 }
    }
    fn on_top(&self, i: usize) -> bool {
        std::iter::successors(self.raw[self.seen[i].at].parent, |p| self.raw[*p as usize].parent).any(|p| p != 0 && { let r = &self.raw[p as usize]; r.kind == "Menu" || r.dialog || r.modal || r.kind == "Window" && r.window != 0 })
    }
    /// Words somebody cannot read because a menu lies on them.
    fn lies_under(&self, i: usize) -> bool {
        let r = &self.raw[i];
        let c = Area::new(r.x, r.y, r.w, r.h).center();
        self.raw.iter().enumerate().any(|(o, p)| o > i && !p.hidden && (p.kind == "Menu" || p.dialog || p.modal) && Area::new(p.x, p.y, p.w, p.h).holds(c) && !self.inside(i, o)) || self.raw.iter().enumerate().any(|(o, p)| p.modal && !self.inside(i, o))
    }
    fn on_page(&self, i: usize) -> bool {
        std::iter::successors(self.raw[self.seen[i].at].parent, |p| self.raw[*p as usize].parent).any(|p| self.raw[p as usize].kind == "Document")
    }
    fn open(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.seen.len()).filter(|i| !self.seen[*i].covered)
    }
    /// Whom the words name: the very name, else names that begin with it, else names with it inside.
    fn called(&self, words: &[String], within: Option<usize>) -> (u8, Vec<usize>) {
        let all: Vec<usize> = self.open().filter(|i| !self.seen[*i].said.is_empty() && within.is_none_or(|w| self.inside(self.seen[*i].at, w))).collect();
        let very: Vec<usize> = all.iter().copied().filter(|i| self.seen[*i].said == words).collect();
        if !very.is_empty() { return (0, very); }
        let begins: Vec<usize> = all.iter().copied().filter(|i| self.seen[*i].said.starts_with(words)).collect();
        if !begins.is_empty() { return (1, begins); }
        (2, all.iter().copied().filter(|i| self.seen[*i].said.windows(words.len()).any(|w| w == words)).collect())
    }
    fn by_noun(&self, all: Vec<usize>, noun: Option<&str>) -> Vec<usize> {
        let Some(noun) = noun else { return all };
        let (is, may) = named_by(noun);
        for kinds in [is, may] {
            let some: Vec<usize> = all.iter().copied().filter(|i| kinds.contains(&self.seen[*i].kind)).collect();
            if !some.is_empty() { return some; }
        }
        all
    }
    fn is(&self, got: Hit, r: &Reading, want: &[usize]) -> bool {
        want.iter().any(|w| {
            let s = &self.seen[*w];
            match got {
                Hit::Control(c) => { let at = r.controls[c].at; at == s.at || self.inside(at, s.at) || self.inside(s.at, at) && r.controls[c].area.size() * 10 <= s.area.size() * 16 || r.controls[c].area == s.area }
                Hit::Words(c) => overlap(&r.words[c].area, &s.area),
            }
        })
    }
}

/// What a request should lead to.
enum Truth {
    /// One of these is right. `ask`: asking is also fair.
    One { right: Vec<usize>, ask: bool },
    /// Several things fit: a question that names them.
    Ask(Vec<Vec<usize>>),
    /// It is there, and cannot be used.
    Grey(Vec<usize>),
    /// Nothing may be pressed.
    Never,
    /// The one in view is grey, others are further down: any of them, or a question.
    Any(Vec<usize>),
}

struct Case {
    family: &'static str,
    text: String,
    truth: Truth,
    before: Before,
    /// Where a drag ends.
    to: Option<Vec<usize>>,
}

const PRESS: &[&str] = &["click", "click on", "press", "tap", "hit", "click", "push", "select"];

fn verb_for(rng: &mut Rng, noun: Option<&str>) -> &'static str {
    // without the word for a control, only "click" and "tap" say that one is meant
    if noun.is_some() { *rng.pick(PRESS) } else { *rng.pick(&["click", "click on", "tap", "tap on", "click the"]) }
}

fn article(rng: &mut Rng) -> &'static str {
    *rng.pick(&["the ", "the ", "the ", "", "that ", "this "])
}

/// How somebody says a name: all of it, or the first words of a long one, or without the number behind it.
fn shorter(rng: &mut Rng, said: &[String]) -> Vec<String> {
    let mut w = said.to_vec();
    if w.len() > 1 && w.last().is_some_and(|l| matches!(l.as_str(), "docx" | "pdf" | "xlsx" | "png" | "txt" | "md" | "json")) && rng.chance(70) { w.pop(); }
    if w.len() > 1 && w.last().is_some_and(|l| l.chars().all(|c| c.is_ascii_digit())) && rng.chance(40) { w.pop(); }
    if w.len() > 5 { w.truncate(3 + rng.below(3)); }
    w
}

fn truth_of(w: &World, all: Vec<usize>, exact: bool) -> Truth {
    let usable: Vec<usize> = all.iter().copied().filter(|i| w.seen[*i].enabled).collect();
    if usable.is_empty() { return Truth::Grey(all); }
    let near: Vec<usize> = usable.iter().copied().filter(|i| w.seen[*i].in_view).collect();
    if near.is_empty() && all.iter().any(|i| w.seen[*i].in_view) { return Truth::Any(all); }
    let some = if near.is_empty() { usable.clone() } else { near };
    let things = w.things(&some);
    if things.len() == 1 {
        // one in view and one scrolled away, or one that is grey: pressing the visible one is right, asking is fair
        return Truth::One { right: things.into_iter().next().unwrap_or_default(), ask: w.things(&all).len() > 1 || !exact };
    }
    // an open menu is what one looks at
    let top: Vec<usize> = some.iter().copied().filter(|i| w.on_top(*i)).collect();
    // a dialog's own "Close" does what the cross above it does
    let plain: Vec<usize> = some.iter().copied().filter(|i| !w.seen[*i].caption).collect();
    if plain.len() < some.len() && w.things(&plain).len() == 1 { return Truth::One { right: plain, ask: true }; }
    if !top.is_empty() && w.things(&top).len() == 1 { return Truth::One { right: top, ask: true }; }
    Truth::Ask(things)
}

fn gaps(a: &Area, b: &Area) -> (i32, i32) {
    ((b.x - a.right()).max(a.x - b.right()).max(0), (b.y - a.bottom()).max(a.y - b.bottom()).max(0))
}
fn same_line(a: &Area, b: &Area) -> bool {
    a.bottom().min(b.bottom()) - a.y.max(b.y) > a.h.min(b.h) / 2
}
fn same_column(a: &Area, b: &Area) -> bool {
    a.right().min(b.right()) - a.x.max(b.x) > a.w.min(b.w) / 3
}

/// The parts of a kind beside another part, and what a person would say is meant.
fn beside(w: &World, anchor: &Area, not: &[usize], rel: &str, fits: &[usize]) -> Option<Truth> {
    let mut far: Vec<(i32, usize)> = Vec::new();
    let mut others = 0;
    for &i in fits {
        let s = &w.seen[i];
        if not.contains(&i) || !s.in_view || overlap(&s.area, anchor) { continue; }
        let (dx, dy) = gaps(anchor, &s.area);
        let line = same_line(anchor, &s.area);
        let column = same_column(anchor, &s.area);
        let (ax, ay) = anchor.center();
        let (x, y) = s.area.center();
        let d = match rel {
            "next to" => line.then_some(dx),
            "left of" => (line && x < ax).then_some(dx),
            "right of" => (line && x > ax).then_some(dx),
            "above" => (column && !line && y < ay).then_some(dy),
            _ => (column && !line && y > ay).then_some(dy),
        };
        match d { Some(d) => far.push((d, i)), None => others += (dx.max(dy) < 60) as usize }
    }
    far.sort();
    let (first, one) = *far.first()?;
    if first > if rel == "next to" { 160 } else { 320 } { return None; }
    // all that lie equally far, on one line for "above" and "below"
    let rival = far.iter().skip(1).find(|(_, i)| !overlap(&w.seen[*i].area, &w.seen[one].area));
    let right = far.iter().filter(|(_, i)| overlap(&w.seen[*i].area, &w.seen[one].area)).map(|(_, i)| *i).collect::<Vec<_>>();
    if right.iter().chain(rival.map(|(_, i)| i)).any(|i| !w.seen[*i].enabled) {
        return rival.is_none().then_some(Truth::Grey(right));
    }
    match rival {
        None => Some(Truth::One { right, ask: others > 0 }),
        Some((d, _)) if *d >= first * 2 + 12 => Some(Truth::One { right, ask: false }),
        Some((d, o)) if *d <= first + first / 6 + 2 && rel == "next to" => Some(Truth::Ask(vec![right, vec![*o]])),
        // neither clear nor equal: a person would not be sure
        _ => None,
    }
}

const NONSENSE: &[&str] = &["quarterly zebra", "flux capacitor", "banana export", "teleport", "moon settings", "pineapple", "warp drive", "unicorn mode", "dinosaur", "time machine", "volcano", "submarine", "origami", "trampoline", "xylophone"];

fn make(w: &World, rng: &mut Rng, ask_only: bool, family: usize) -> Option<Case> {
    let plain = |family, text: String, truth| Some(Case { family, text, truth, before: Before::default(), to: None });
    let open: Vec<usize> = w.open().collect();
    let with_name: Vec<usize> = open.iter().copied().filter(|i| { let s = &w.seen[*i]; !s.said.is_empty() && s.said.len() <= 14 && !matches!(s.kind, K::Row | K::Cell) && s.said.iter().any(|x| x.len() > 1 || x.chars().all(|c| c.is_ascii_digit())) }).collect();
    if with_name.is_empty() { return None; }
    let t = *rng.pick(&with_name);
    let s = &w.seen[t];
    let own_noun = |rng: &mut Rng, k: K| *rng.pick(nouns(k));
    match family {
        // by its name
        0 => {
            let words = shorter(rng, &s.said);
            let noun = rng.chance(55).then(|| own_noun(rng, s.kind)).filter(|n| *n != "one" && *n != "cell");
            let (level, all) = w.called(&words, None);
            let all = w.by_noun(all, noun);
            // "the alpha link", and the thing called Alpha is a button: it may be the link that only begins so
            let named_right = noun.is_none_or(|n| all.iter().any(|i| named_by(n).0.contains(&w.seen[*i].kind)));
            let truth = truth_of(w, all, level == 0 && named_right);
            let name = words.join(" ");
            // a name that is a word for a control or a place by itself says nothing
            let verb = verb_for(rng, noun);
            let text = match (noun, rng.below(12)) {
                (Some(n), 0) => format!("{verb} the {n} that says {name}"),
                (Some(n), 1) => format!("{verb} the {n} called {name}"),
                (Some(n), 2) if n != "option" && n != "item" => format!("{} the {n} {name}", verb.trim_end_matches(" the")),
                (Some(n), _) => format!("{verb} {}{name} {n}", if verb.ends_with("the") { "" } else { article(rng) }),
                (None, x) if x < 3 => format!("{} {}", verb.trim_end_matches(" the"), format!("the {name}")),
                (None, x) if x < 5 => format!("click where it says {name}"),
                (None, _) => format!("{verb} {name}"),
            };
            plain("name", text, truth)
        }
        // counted: "the second reply button", "the third link"
        1 => {
            let named = rng.chance(60);
            let words = shorter(rng, &s.said);
            let noun = own_noun(rng, s.kind);
            if matches!(noun, "one" | "cell" | "line" | "icon") { return None; }
            let all: Vec<usize> = if named { w.called(&words, None).1 } else { open.iter().copied().filter(|i| !w.seen[*i].caption).collect() };
            let all = w.by_noun(all, Some(noun));
            let all: Vec<usize> = all.into_iter().filter(|i| w.seen[*i].in_view).collect();
            // in a browser the page is counted, not the browser
            let page: Vec<usize> = all.iter().copied().filter(|i| w.on_page(*i)).collect();
            let all = if named || page.is_empty() { all } else { page };
            let things = w.things(&all);
            if things.len() < 2 { return None; }
            let place = |g: &Vec<usize>| w.seen[g[0]].area;
            let mut lines = things.clone();
            lines.sort_by_key(|g| (place(g).center().1, place(g).x));
            // on one line from left to right
            let mut rows: Vec<Vec<Vec<usize>>> = Vec::new();
            for g in lines {
                match rows.last_mut() { Some(r) if same_line(&place(&r[0]), &place(&g)) => r.push(g), _ => rows.push(vec![g]) }
            }
            for r in &mut rows { r.sort_by_key(|g| place(g).x); }
            let across: Vec<Vec<usize>> = rows.into_iter().flatten().collect();
            let n = rng.below(things.len().min(9));
            let back = rng.chance(20);
            // read across, or one column after the other: both are how people count
            let pick = |v: &Vec<Vec<usize>>| if back { v[v.len() - 1].clone() } else { v[n].clone() };
            let mut right = pick(&across);
            right.extend(pick(&things));
            // one list alone, counted from its own top
            let mut by_list: HashMap<i32, Vec<Vec<usize>>> = HashMap::new();
            for g in &things { by_list.entry(w.raw[w.seen[g[0]].at].parent.map_or(-1, |p| p as i32)).or_default().push(g.clone()); }
            for list in by_list.values().filter(|l| l.len() > n.max(1)) { right.extend(pick(list)); }
            if right.iter().any(|i| !w.seen[*i].enabled) { return None; }
            let nth = if back { "last" } else { ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth"][n] };
            let said = if named { format!("{nth} {} {noun}", words.join(" ")) } else { format!("{nth} {noun}") };
            plain(if named { "count, named" } else { "count" }, format!("{} the {said}", verb_for(rng, Some(noun))), Truth::One { right, ask: false })
        }
        // by colour
        2 => {
            let open: Vec<usize> = open.iter().copied().filter(|i| !w.seen[*i].caption).collect();
            let colored: Vec<usize> = open.iter().copied().filter(|i| w.seen[*i].color.is_some() && w.seen[*i].in_view).collect();
            if colored.is_empty() { return None; }
            let s = &w.seen[*rng.pick(&colored)];
            let c = s.color?;
            let noun = if rng.chance(85) { own_noun(rng, s.kind) } else { "one" };
            let named = !ask_only && rng.chance(35) && !s.said.is_empty();
            let words = shorter(rng, &s.said);
            let mut all: Vec<usize> = if named { w.called(&words, None).1 } else { open.clone() };
            all.retain(|i| w.seen[*i].color == Some(c) && w.seen[*i].in_view);
            let all = if noun == "one" { all } else { w.by_noun(all, Some(noun)) };
            let word = format!("{c:?}").to_lowercase();
            // a swatch that is called Red may be meant as well
            if w.seen.iter().any(|s| s.said.contains(&word)) { return None; }
            let text = if named { format!("click the {word} {} {noun}", words.join(" ")) } else { format!("click the {word} {noun}") };
            let truth = truth_of(w, all, true);
            plain("colour", text, truth)
        }
        // beside something
        3 => {
            if !s.in_view { return None; }
            let anchor_words = shorter(rng, &s.said);
            let (_, marks) = w.called(&anchor_words, None);
            let marks: Vec<usize> = marks.into_iter().filter(|i| w.seen[*i].in_view).collect();
            if w.things(&marks).len() != 1 { return None; }
            // words on the screen may be the landmark too
            let text_too = w.raw.iter().any(|r| r.kind == "Text" && !r.hidden && { let x = say(&r.name); x == anchor_words || x.starts_with(&anchor_words) } && !overlap(&Area::new(r.x, r.y, r.w, r.h), &s.area));
            if text_too { return None; }
            let rel = *rng.pick(&["next to", "next to", "next to", "left of", "right of", "above", "below", "below"]);
            let kinds: Vec<K> = { let mut k: Vec<K> = open.iter().filter(|i| w.seen[**i].in_view).map(|i| w.seen[*i].kind).filter(|k| !matches!(k, K::Row | K::Cell | K::Item | K::Image)).collect(); k.sort(); k.dedup(); k };
            if kinds.is_empty() { return None; }
            let k = *rng.pick(&kinds);
            let noun = own_noun(rng, k);
            let colored: Option<Color> = rng.chance(20).then(|| open.iter().filter_map(|i| w.seen[*i].color).next()).flatten();
            let fits: Vec<usize> = w.by_noun(open.iter().copied().filter(|i| colored.is_none_or(|c| w.seen[*i].color == Some(c))).collect(), Some(noun));
            // only what the word names; "the box below" is no list
            let (is, _) = named_by(noun);
            let fits: Vec<usize> = fits.into_iter().filter(|i| is.contains(&w.seen[*i].kind)).collect();
            let truth = beside(w, &s.area, &marks, rel, &fits)?;
            if ask_only != matches!(truth, Truth::Ask(_)) { return None; }
            let words = match rel { "left of" => *rng.pick(&["left of", "to the left of", "on the left of"]), "right of" => *rng.pick(&["right of", "to the right of"]), "next to" => *rng.pick(&["next to", "beside", "right next to"]), "below" => *rng.pick(&["below", "under", "underneath"]), _ => "above" };
            let c = colored.map(|c| format!("{c:?} ").to_lowercase()).unwrap_or_default();
            plain("beside", format!("{} the {c}{noun} {words} {}{}", verb_for(rng, Some(noun)), rng.pick(&["the ", ""]), anchor_words.join(" ")), truth)
        }
        // in a row, a card, a message
        4 => {
            let entries: Vec<usize> = { let mut e: Vec<usize> = open.iter().filter_map(|i| w.seen[*i].entry).collect(); e.dedup(); e };
            if entries.is_empty() { return None; }
            let e = *rng.pick(&entries);
            // the words that only this entry has
            let texts = |e: usize| -> Vec<Vec<String>> { (e..w.raw.len()).take_while(|i| *i == e || w.inside(*i, e)).filter(|i| matches!(w.raw[*i].kind.as_str(), "Text" | "Hyperlink") && !w.raw[*i].hidden && !w.lies_under(*i)).map(|i| say(&w.raw[i].name)).filter(|x| !x.is_empty() && x.len() <= 5 && x[0].len() > 2 && !x[0].chars().all(|c| c.is_ascii_digit())).collect() };
            let mine = texts(e);
            let inside: Vec<usize> = with_name.iter().copied().filter(|i| w.seen[*i].entry == Some(e) && w.seen[*i].in_view && w.seen[*i].enabled && matches!(w.seen[*i].kind, K::Button | K::Link | K::Check)).collect();
            if inside.is_empty() || mine.is_empty() { return None; }
            let i = *rng.pick(&inside);
            let target = &w.seen[i];
            let key = rng.pick(&mine).clone();
            if key == target.said || w.raw.iter().enumerate().any(|(j, r)| matches!(r.kind.as_str(), "Text" | "Hyperlink" | "Button") && !w.inside(j, e) && say(&r.name).windows(key.len()).any(|x| x == key)) { return None; }
            let (_, same) = w.called(&target.said, Some(e));
            let noun = own_noun(rng, target.kind);
            if ask_only {
                // the same button in several rows, and nobody said which row
                let all = w.by_noun(w.called(&target.said, None).1, Some(noun));
                let truth = truth_of(w, all, true);
                return plain("rows", format!("click the {} {noun}", target.said.join(" ")), truth);
            }
            let same = w.by_noun(same, Some(noun));
            if w.things(&same).len() != 1 { return None; }
            let (what, key) = (target.said.join(" "), key.join(" "));
            let text = match rng.below(6) {
                0 => format!("click {what} in the row of {key}"),
                1 => format!("click the {what} {noun} for {key}"),
                2 => format!("click {what} next to {key}"),
                3 => format!("click the {what} {noun} of {key}"),
                4 => format!("click the {what} {noun} in the row with {key}"),
                _ => format!("press the {what} {noun} for {key}"),
            };
            plain("in a row", text, Truth::One { right: same, ask: false })
        }
        // from the one that was pressed last
        5 => {
            if !s.in_view || matches!(s.kind, K::Item | K::Image) { return None; }
            let rel = *rng.pick(&["below", "above", "right of", "left of", "below"]);
            let fits: Vec<usize> = open.iter().copied().filter(|i| w.seen[*i].kind == s.kind).collect();
            // the next one of the same name in that line or column, else the next of its kind
            let namesake: Vec<usize> = fits.iter().copied().filter(|i| w.seen[*i].said == s.said).collect();
            let truth = match beside(w, &s.area, &[t], rel, &namesake) {
                Some(Truth::One { right, .. }) => { let mut all = right; if let Some(Truth::One { right, .. }) = beside(w, &s.area, &[t], rel, &fits) { all.extend(right); } Truth::One { right: all, ask: true } }
                _ => beside(w, &s.area, &[t], rel, &fits)?,
            };
            let words = match rel { "below" => *rng.pick(&["the one below", "that one below", "the one under it", "the one below that"]), "above" => *rng.pick(&["the one above", "that one above", "the one above it"]), "right of" => *rng.pick(&["the one to the right of it", "the one right of that"]), _ => *rng.pick(&["the one to the left of it", "the one left of that"]) };
            Some(Case { family: "that one", text: format!("click {words}"), truth, before: Before { last: Some((s.area, role(s.kind), s.said.join(" "))), mouse: None }, to: None })
        }
        // in a corner of the window
        6 => {
            let (x, y) = *rng.pick(&[(0, 0), (1, 0), (0, 1), (1, 1)]);
            let k = *rng.pick(&[K::Button, K::Link, K::Button]);
            let noun = nouns(k)[0];
            let p = (if x == 0 { w.window.x } else { w.window.right() }, if y == 0 { w.window.y } else { w.window.bottom() });
            let mut far: Vec<(i64, usize)> = open.iter().copied().filter(|i| w.seen[*i].kind == k && w.seen[*i].in_view && w.seen[*i].enabled).map(|i| { let c = w.seen[i].area.center(); (((c.0 - p.0) as i64 * 1000 / w.window.w.max(1) as i64).pow(2) + ((c.1 - p.1) as i64 * 1000 / w.window.h.max(1) as i64).pow(2), i) }).collect();
            far.sort();
            // greyed ones there too: which is meant is a matter of taste
            let near = far.first().map_or(i64::MAX, |x| x.0);
            if open.iter().any(|i| w.seen[*i].in_view && !w.seen[*i].enabled && { let c = w.seen[*i].area.center(); ((c.0 - p.0) as i64 * 1000 / w.window.w.max(1) as i64).pow(2) + ((c.1 - p.1) as i64 * 1000 / w.window.h.max(1) as i64).pow(2) < near.max(40_000) }) { return None; }
            // nobody says "in the corner" for something far from it
            if far.iter().find(|(_, i)| w.on_page(*i) || !w.raw.iter().any(|r| r.kind == "Document")).is_none_or(|(d, _)| *d > 90_000) { return None; }
            let text = format!("click the {noun} in the {} {} corner", ["top", "bottom"][y], ["left", "right"][x]);
            // the window's own buttons are counted, or the page alone: a person may mean either
            let mut right: Vec<usize> = far.iter().take(3).map(|x| x.1).collect();
            right.extend(far.iter().filter(|(_, i)| w.seen[*i].area.y - w.window.y > 50).take(3).map(|x| x.1));
            plain("corner", text, Truth::One { right, ask: true })
        }
        // ticks and switches
        7 => {
            let some: Vec<usize> = with_name.iter().copied().filter(|i| matches!(w.seen[*i].kind, K::Check | K::Switch)).collect();
            if some.is_empty() { return None; }
            let s = &w.seen[*rng.pick(&some)];
            let words = shorter(rng, &s.said);
            let (level, all) = w.called(&words, None);
            let all: Vec<usize> = all.into_iter().filter(|i| w.seen[*i].checkable).collect();
            let name = words.join(" ");
            let truth = truth_of(w, all, level == 0);
            let on = rng.chance(60);
            let text = if s.kind == K::Switch { match rng.below(3) { 0 => format!("turn {} the {name} switch", if on { "on" } else { "off" }), 1 => format!("switch the {name} toggle {}", if on { "on" } else { "off" }), _ => format!("turn the {name} switch {}", if on { "on" } else { "off" }) } } else { match rng.below(4) { 0 => format!("{} {name}", if on { "tick" } else { "untick" }), 1 => format!("{} the {name} checkbox", if on { "check" } else { "uncheck" }), 2 => format!("{} the box for {name}", if on { "tick" } else { "untick" }), _ => format!("{} the {name} box", if on { "tick" } else { "untick" }) } };
            plain("tick", text, truth)
        }
        // boxes to fill
        8 => {
            let some: Vec<usize> = with_name.iter().copied().filter(|i| w.seen[*i].kind == K::Field).collect();
            if some.is_empty() { return None; }
            let s = &w.seen[*rng.pick(&some)];
            let words = shorter(rng, &s.said);
            let (level, all) = w.called(&words, None);
            let all: Vec<usize> = all.into_iter().filter(|i| matches!(w.seen[*i].kind, K::Field | K::Drop)).collect();
            let truth = truth_of(w, all, level == 0);
            let name = words.join(" ");
            let what = *rng.pick(&["anna weber", "tomorrow at five", "blue shoes", "42", "hello there", "vienna", "for the team"]);
            let text = match rng.below(5) { 0 => format!("fill in {name} with {what}"), 1 => format!("put {what} in the {name} field"), 2 => format!("write {what} into the {name} box"), 3 => format!("set the {name} field to {what}"), _ => format!("enter {what} in the {name} text box") };
            plain("fill", text, truth)
        }
        // lists to choose from
        9 => {
            let some: Vec<usize> = with_name.iter().copied().filter(|i| w.seen[*i].kind == K::Drop).collect();
            if some.is_empty() { return None; }
            let s = &w.seen[*rng.pick(&some)];
            let words = shorter(rng, &s.said);
            let (level, all) = w.called(&words, None);
            let truth = truth_of(w, w.by_noun(all, Some("list")), level == 0);
            let name = words.join(" ");
            let what = *rng.pick(&["dark", "english", "large", "newest", "75%", "in progress", "austria"]);
            let text = match rng.below(4) { 0 => format!("choose {what} from the {name} list"), 1 => format!("select {what} in the {name} drop down"), 2 => format!("set the {name} dropdown to {what}"), _ => format!("pick {what} from the {name} menu") };
            plain("choose", text, truth)
        }
        // from here to there
        10 => {
            let o = *rng.pick(&with_name);
            let to = &w.seen[o];
            if o == t || !to.in_view || !s.in_view { return None; }
            let (a, b) = (shorter(rng, &s.said), shorter(rng, &to.said));
            let bad = |v: &[String]| v.iter().any(|x| matches!(x.as_str(), "to" | "on" | "in" | "over" | "into" | "onto"));
            if bad(&a) || bad(&b) || a == b { return None; }
            let truth = truth_of(w, w.called(&a, None).1, true);
            let end = w.called(&b, None).1;
            if w.things(&end).len() != 1 || !matches!(truth, Truth::One { .. }) || !w.seen[end[0]].enabled { return None; }
            Some(Case { family: "drag", text: format!("drag {} {} {}", a.join(" "), rng.pick(&["to", "onto", "into"]), b.join(" ")), truth, before: Before::default(), to: Some(end) })
        }
        // double, right, scroll
        11 => {
            let words = shorter(rng, &s.said);
            let (level, all) = w.called(&words, None);
            let noun = rng.chance(30).then(|| own_noun(rng, s.kind)).filter(|n| *n != "one" && *n != "cell");
            let truth = truth_of(w, w.by_noun(all, noun), level == 0);
            if matches!(truth, Truth::Grey(_)) { return None; }
            let name = words.join(" ") + &noun.map(|n| format!(" {n}")).unwrap_or_default();
            let text = match rng.below(4) { 0 => format!("double click {name}"), 1 => format!("right click on the {name}"), 2 => format!("scroll down to {name}"), _ => format!("scroll until you see {name}") };
            plain("double, right, scroll", text, truth)
        }
        // misheard
        12 => {
            let words = shorter(rng, &s.said);
            let long: Vec<usize> = (0..words.len()).filter(|i| words[*i].len() >= 6 && words[*i].chars().all(|c| c.is_ascii_alphabetic())).collect();
            if long.is_empty() { return None; }
            let i = *rng.pick(&long);
            let mut heard = words.clone();
            heard[i] = misheard(rng, &words[i]);
            if heard == words || !w.called(&heard, None).1.is_empty() { return None; }
            let (_, all) = w.called(&words, None);
            if all.iter().any(|i| !w.seen[*i].enabled) { return None; }
            plain("misheard", format!("click {}", heard.join(" ")), Truth::One { right: all, ask: true })
        }
        // not there
        13 => {
            let name = *rng.pick(NONSENSE);
            if w.raw.iter().any(|r| { let x = say(&r.name); name.split(' ').any(|n| x.iter().any(|y| y == n)) }) && name.contains(' ') { return None; }
            let noun = *rng.pick(&["", " button", " link", " box", " tab"]);
            plain("not there", format!("click the {name}{noun}"), Truth::Never)
        }
        // behind an open question or a menu
        _ => {
            let behind: Vec<usize> = (0..w.seen.len()).filter(|i| w.seen[*i].covered && w.seen[*i].in_view && !w.seen[*i].said.is_empty()).collect();
            if behind.is_empty() { return None; }
            let s = &w.seen[*rng.pick(&behind)];
            if !w.called(&s.said, None).1.is_empty() || s.said.len() > 5 { return None; }
            plain("behind", format!("click {}", s.said.join(" ")), Truth::Never)
        }
    }
}

fn misheard(rng: &mut Rng, word: &str) -> String {
    let c: Vec<char> = word.chars().collect();
    for _ in 0..8 {
        let i = 1 + rng.below(c.len() - 2);
        let mut o = c.clone();
        match (rng.below(4), c[i]) {
            (0, x) if "aeiou".contains(x) => o[i] = *rng.pick(&['a', 'e', 'i', 'o', 'u']),
            (1, x) if x == c[i + 1] => { o.remove(i); }
            (2, 'd') => o[i] = 't', (2, 't') => o[i] = 'd', (2, 'b') => o[i] = 'p', (2, 'p') => o[i] = 'b', (2, 'v') => o[i] = 'f', (2, 'c') => o[i] = 'k', (2, 's') => o[i] = 'z', (2, 'm') => o[i] = 'n',
            (3, x) if !"aeiou".contains(x) => o.insert(i, x),
            _ => continue,
        }
        if o != c { return o.into_iter().collect(); }
    }
    word.to_string()
}

fn role(k: K) -> Option<Role> {
    Some(match k { K::Button => Role::Button, K::Link => Role::Link, K::Field => Role::Field, K::Check => Role::Check, K::Radio => Role::Radio, K::Switch => Role::Switch, K::Drop => Role::Drop, K::Slider => Role::Slider, K::Tab => Role::Tab, K::Menu => Role::Menu, K::Item => Role::Item, K::Row => Role::Row, K::Cell => Role::Cell, K::Header => Role::Header, K::Image => Role::Image })
}

/// Another window from the same layout: moved, scaled, other names, some parts grey, gone, doubled or nameless, a question
/// or a menu on top.
fn change(l: &Layout, names: &HashMap<String, Vec<String>>, rng: &mut Rng, ask_only: bool) -> (Vec<Raw>, Area, HashMap<usize, Color>) {
    let mut raw = l.raw.clone();
    let base = l.window.map(|a| Area::new(a.x, a.y, a.w, a.h)).unwrap_or(Area::new(raw[0].x, raw[0].y, raw[0].w, raw[0].h));
    let (ox, oy) = (rng.range(-300, 900) - base.x, rng.range(0, 300) - base.y);
    let scale = *rng.pick(&[100, 100, 125, 150, 175, 90]);
    let at = |v: i32, o: i32| (v + o) * scale / 100;
    for r in &mut raw {
        let (right, bottom) = (at(r.x + r.w, ox), at(r.y + r.h, oy));
        r.x = at(r.x, ox);
        r.y = at(r.y, oy);
        r.w = right - r.x;
        r.h = bottom - r.y;
    }
    let window = Area::new(at(base.x, ox), at(base.y, oy), base.w * scale / 100, base.h * scale / 100);
    let n = raw.len();
    let renamed = rng.chance(55);
    let share = 5 + rng.below(50);
    for i in 1..n {
        let k = raw[i].kind.clone();
        let whole = matches!(k.as_str(), "Button" | "Hyperlink" | "TabItem" | "MenuItem" | "CheckBox" | "RadioButton" | "Edit" | "ComboBox" | "ListItem");
        if !whole { continue; }
        let own_button = raw[i].parent.is_some_and(|p| raw[p as usize].kind == "TitleBar" || raw[p as usize].id == "TitleBar") || matches!(raw[i].name.as_str(), "Close" | "Minimize" | "Maximize" | "Restore" | "Back");
        if renamed && rng.chance(share) && !raw[i].name.is_empty() && !own_button {
            if let Some(new) = names.get(&k).filter(|v| !v.is_empty()).map(|v| rng.pick(v).clone()) {
                let old = std::mem::replace(&mut raw[i].name, new.clone());
                // the words written on it change with it
                for j in i + 1..n {
                    if raw[j].parent.is_none_or(|p| (p as usize) < i) { break; }
                    if raw[j].kind == "Text" && raw[j].name == old { raw[j].name = new.clone(); }
                }
            }
        }
        if rng.chance(3) { raw[i].disabled = !raw[i].disabled; }
        if rng.chance(1) && !matches!(k.as_str(), "Edit" | "ComboBox") { raw[i].name = String::new(); }
    }
    // the same button again beside or below it
    if rng.chance(if ask_only { 60 } else { 6 }) {
        let on_top = raw[1..].iter().any(|r| r.dialog || r.modal || r.kind == "Menu");
        let some: Vec<usize> = (1..n).filter(|i| !on_top && matches!(raw[*i].kind.as_str(), "Button" | "Hyperlink" | "CheckBox") && !raw[*i].hidden && raw[*i].w > 0).collect();
        if !some.is_empty() {
            let mut twin = raw[*rng.pick(&some)].clone();
            // not on top of something else; and a link beside its own name is one link told twice
            if rng.chance(50) && twin.kind != "Hyperlink" { twin.x += twin.w + 12 } else { twin.y += twin.h + 14 }
            let place = Area::new(twin.x, twin.y, twin.w, twin.h);
            if !raw.iter().any(|r| r.w > 0 && r.w < 400 && r.h < 90 && Area::new(r.x, r.y, r.w, r.h).meet(&place).is_some()) { raw.push(twin); }
        }
    }
    // a question on top of it all, or a small menu
    if rng.chance(9) {
        let (w, h) = (window.w * 2 / 5, window.h / 3);
        let (x, y) = (window.x + window.w * 3 / 10, window.y + window.h / 3);
        let modal = rng.chance(60);
        let me = raw.len() as u32;
        let part = |parent, kind: &str, name: &str, x, y, w, h| Raw { parent: Some(parent), kind: kind.into(), name: name.into(), x, y, w, h, invoke: kind == "Button" || kind == "MenuItem", ..Raw::default() };
        if modal {
            let (title, text, buttons) = *rng.pick(&[("Save changes?", "Your changes will be lost if you do not save them.", &["Save", "Don't save", "Cancel"][..]), ("Confirm", "Remove this item from the list?", &["Remove", "Keep it"][..]), ("Update ready", "Restart to finish the update.", &["Restart now", "Later"][..]), ("Sign in", "Your session has ended.", &["Sign in again", "Close"][..])]);
            raw.push(Raw { modal: true, dialog: true, window: 77, ..part(0, "Window", title, x, y, w, h) });
            raw.push(part(me, "Text", text, x + 20, y + 40, w - 40, 20));
            for (i, b) in buttons.iter().enumerate() { raw.push(part(me, "Button", b, x + 20 + i as i32 * (w - 40) / 3, y + h - 50, (w - 40) / 3 - 10, 32)); }
        } else {
            raw.push(Raw { window: 78, ..part(0, "Menu", "Context", x, y, w / 2, h) });
            for (i, b) in ["Open", "Copy link", "Rename", "Properties"].iter().enumerate() { raw.push(part(me, "MenuItem", b, x, y + i as i32 * h / 4, w / 2, h / 4)); }
        }
    }
    let mut colors = HashMap::new();
    let colorful = rng.below(if ask_only { 7 } else { 5 });
    let some: Vec<usize> = (1..raw.len()).filter(|i| matches!(raw[*i].kind.as_str(), "Button" | "Hyperlink" | "TabItem") && raw[*i].w > 8 && raw[*i].h > 8 && raw[*i].w < 500).collect();
    for i in &some { if raw[*i].kind == "Button" { colors.insert(*i, *rng.pick(&[Color::Gray, Color::White, Color::White])); } }
    for _ in 0..colorful { if !some.is_empty() { colors.insert(*rng.pick(&some), *rng.pick(&[Color::Blue, Color::Red, Color::Green, Color::Orange, Color::Yellow, Color::Purple])); } }
    (raw, window, colors)
}

#[derive(Default)]
struct Sum {
    cases: u64,
    asked: u64,
    /// family -> (cases, right)
    by: BTreeMap<&'static str, (u64, u64)>,
    why: BTreeMap<String, u64>,
    samples: BTreeMap<String, Vec<String>>,
    wrong_press: u64,
    ms: Vec<u32>,
}

fn verdict(c: &Case, w: &World, r: &Reading, got: &Choice) -> Result<(), String> {
    let right = |h: &Hit, set: &[usize]| w.is(*h, r, set);
    match (&c.truth, got) {
        (Truth::One { right: set, .. }, Choice::One(h)) => if right(h, set) { Ok(()) } else { Err("wrong one".into()) },
        (Truth::One { right: set, .. }, Choice::Away(i)) => if right(&Hit::Control(*i), set) { Ok(()) } else { Err("wrong one (scrolled away)".into()) },
        (Truth::One { right: set, ask }, Choice::Ask(hs)) => if hs.iter().any(|h| right(h, set)) { if *ask { Ok(()) } else { Err("asked, one was clear".into()) } } else { Err("asked about others".into()) },
        (Truth::One { right: set, .. }, Choice::Unsure(h)) => if right(h, set) { if c.family == "misheard" { Ok(()) } else { Err("not sure enough".into()) } } else { Err("asked about another".into()) },
        (Truth::One { .. }, Choice::Grey(_)) => Err("says grey, is not".into()),
        (Truth::One { .. }, Choice::Nothing(_)) => Err("not found".into()),
        (Truth::Ask(sets), Choice::Ask(hs)) => if sets.iter().filter(|s| hs.iter().any(|h| right(h, s))).count() >= 2 { Ok(()) } else { Err("asked about others".into()) },
        (Truth::Ask(_), Choice::One(_) | Choice::Away(_)) => Err("guessed, two fit".into()),
        (Truth::Ask(_), Choice::Unsure(_)) => Err("asked about one of two".into()),
        (Truth::Ask(_), _) => Err("not found, two fit".into()),
        (Truth::Grey(set), Choice::Grey(i)) => if right(&Hit::Control(*i), set) { Ok(()) } else { Err("another is grey".into()) },
        (Truth::Grey(_), Choice::One(_) | Choice::Away(_)) => Err("pressed another, it is grey".into()),
        (Truth::Grey(_), _) => Err("does not say it is grey".into()),
        (Truth::Any(set), Choice::One(h) | Choice::Unsure(h)) if !right(h, set) => Err("wrong one".into()),
        (Truth::Any(_), _) => Ok(()),
        (Truth::Never, Choice::One(_) | Choice::Away(_)) => Err("pressed something else".into()),
        (Truth::Never, Choice::Unsure(_) | Choice::Ask(_)) if c.family == "not there" => Err("asked about something else".into()),
        (Truth::Never, _) => Ok(()),
    }
}

fn show(w: &World, set: &[usize]) -> String {
    set.iter().take(3).map(|i| { let s = &w.seen[*i]; format!("{:?} {:?} #{} {},{} {}x{}", s.kind, s.said.join(" "), s.at, s.area.x, s.area.y, s.area.w, s.area.h) }).collect::<Vec<_>>().join(" | ")
}

fn one(layouts: &[&Layout], names: &HashMap<String, Vec<String>>, seed: u64, case: u64, ask_only: bool, sum: &mut Sum, keep: bool) {
    let mut rng = Rng::new(seed.wrapping_mul(1_000_003).wrapping_add(case));
    let family = rng.below(100);
    let family = if ask_only { match family { 0..=49 => 0, 50..=64 => 2, 65..=79 => 3, _ => 4 } } else { match family { 0..=29 => 0, 30..=37 => 1, 38..=44 => 2, 45..=58 => 3, 59..=66 => 4, 67..=70 => 5, 71..=73 => 6, 74..=78 => 7, 79..=83 => 8, 84..=88 => 9, 89..=90 => 10, 91..=94 => 11, 95..=96 => 12, 97..=98 => 13, _ => 14 } };
    for _ in 0..400 {
        let l = *rng.pick(layouts);
        let (raw, window, colors) = change(l, names, &mut rng, ask_only);
        let world = World { raw: &raw, window, seen: see(&raw, window, &colors) };
        let Some(c) = (0..12).find_map(|_| make(&world, &mut rng, ask_only, family).filter(|c| !ask_only || matches!(c.truth, Truth::Ask(_)))) else { continue };
        let started = Instant::now();
        let mut r = read(&raw, window);
        for x in &mut r.controls { x.color = colors.get(&x.at).copied(); }
        let request = parse(&c.text);
        let got = request.as_ref().map(|q| choose(q, &r, &c.before));
        if case % 16 == 0 { sum.ms.push(started.elapsed().as_micros() as u32); }
        let mut end = Ok(());
        if let (Some(to), Some(q)) = (&c.to, &request) {
            end = match &q.act { Act::Drag { to: said } => match choose_place(said, &r, &c.before) { Choice::One(h) if world.is(h, &r, to) => Ok(()), x => Err(format!("wrong end of the drag{}", if keep && std::env::var("END").is_ok() { format!(" {said} {x:?}") } else { String::new() })) }, _ => Err("no drag".into()) };
        }
        if std::env::var("CASE").is_ok_and(|v| v == case.to_string()) {
            println!("{} \"{}\" {request:?}\n{window:?} dialog {:?}", l.name, c.text, r.dialog);
            for x in &r.controls { println!("  #{} {:?} {:?} {:?} view {} top {} on {} row {:?} parts {:?} in {:?} {:?} {:?}", x.at, x.role, x.name, x.also, x.in_view, x.on_top, x.enabled, x.row, x.parts, x.within, x.value, x.area); }
        }
        let v = match &got { None => Err("not understood".into()), Some(g) => verdict(&c, &world, &r, g).and(end) };
        sum.cases += 1;
        if matches!(got, Some(Choice::Ask(_) | Choice::Unsure(_))) { sum.asked += 1; }
        let e = sum.by.entry(c.family).or_default();
        e.0 += 1;
        match v {
            Ok(()) => e.1 += 1,
            Err(why) => {
                if matches!(why.as_str(), "wrong one" | "guessed, two fit" | "pressed another, it is grey" | "pressed something else" | "wrong one (scrolled away)") { sum.wrong_press += 1; }
                let key = format!("{}: {why}", c.family);
                *sum.why.entry(key.clone()).or_default() += 1;
                if keep {
                    let s = sum.samples.entry(key).or_default();
                    if s.len() < 40 {
                        let want = match &c.truth { Truth::One { right, .. } => show(&world, right), Truth::Ask(x) => x.iter().take(3).map(|s| show(&world, s)).collect::<Vec<_>>().join(" OR "), Truth::Grey(x) => format!("grey {}", show(&world, x)), Truth::Any(x) => show(&world, x), Truth::Never => "nothing".into() };
                        let tell = |h: &Hit| match h { Hit::Control(i) => { let c = &r.controls[*i]; format!("{:?} {:?} #{} {},{} {}x{}", c.role, c.name, c.at, c.area.x, c.area.y, c.area.w, c.area.h) } Hit::Words(i) => format!("words {:?}", r.words[*i].text) };
                        let g = match &got { None => "-".into(), Some(Choice::One(h)) => format!("ONE {}", tell(h)), Some(Choice::Unsure(h)) => format!("UNSURE {}", tell(h)), Some(Choice::Ask(h)) => format!("ASK {} {}", h.len(), h.iter().take(3).map(tell).collect::<Vec<_>>().join(" | ")), Some(Choice::Grey(i)) => format!("GREY {}", tell(&Hit::Control(*i))), Some(Choice::Away(i)) => format!("AWAY {}", tell(&Hit::Control(*i))), Some(Choice::Nothing(n)) => format!("NOTHING {n:?}") };
                        s.push(format!("[{} {case}] \"{}\"\n    want {want}\n    got  {g}{}", l.name, c.text, c.before.last.as_ref().map(|b| format!("\n    last {:?}", b)).unwrap_or_default()));
                    }
                }
            }
        }
        return;
    }
}

fn aside(name: &str) -> bool {
    // the kind of a page or program, not one copy of it
    let kind = name.rsplit_once('-').filter(|(_, n)| n.parse::<u32>().is_ok()).map_or(name, |(k, _)| k);
    let h = kind.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    (h >> 20) % 5 == 0
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let has = |k: &str| args.iter().any(|a| a == k);
    let cases: u64 = get("--cases").and_then(|v| v.parse().ok()).unwrap_or(100_000);
    let seed: u64 = get("--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let (ask, held) = (has("--ask"), has("--held"));
    let mut layouts: Vec<Layout> = Vec::new();
    for dir in get("--layouts").expect("--layouts <folder>[,<folder>]").split(',') {
        let mut files: Vec<_> = std::fs::read_dir(dir).expect("layouts").flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        files.sort();
        for f in files {
            let text = std::fs::read_to_string(&f).expect("layout");
            if text.starts_with('[') { layouts.extend(serde_json::from_str::<Vec<Layout>>(&text).expect("layouts")); } else { layouts.push(serde_json::from_str(&text).unwrap_or_else(|e| panic!("{f:?}: {e}"))); }
        }
    }
    let used: Vec<&Layout> = layouts.iter().filter(|l| aside(&l.name) == held && l.raw.len() > 3).collect();
    let mut names: HashMap<String, Vec<String>> = HashMap::new();
    for l in &used { for r in &l.raw { if !r.name.is_empty() && r.name.len() < 60 { names.entry(r.kind.clone()).or_default().push(r.name.clone()); } } }
    for v in names.values_mut() { v.sort(); v.dedup(); }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    let started = Instant::now();
    let sums: Vec<Sum> = std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|t| { let (used, names) = (&used, &names); s.spawn(move || { let mut sum = Sum::default(); for c in (t..cases).step_by(threads as usize) { one(used, names, seed, c, ask, &mut sum, !held); } sum }) }).collect();
        all.into_iter().map(|t| t.join().expect("thread")).collect()
    });
    let mut all = Sum::default();
    for s in sums {
        all.cases += s.cases; all.asked += s.asked; all.wrong_press += s.wrong_press; all.ms.extend(s.ms);
        for (k, v) in s.by { let e = all.by.entry(k).or_default(); e.0 += v.0; e.1 += v.1; }
        for (k, v) in s.why { *all.why.entry(k).or_default() += v; }
        for (k, v) in s.samples { all.samples.entry(k).or_default().extend(v); }
    }
    let ok: u64 = all.by.values().map(|v| v.1).sum();
    all.ms.sort();
    println!("{} layouts{}, {} windows, right {:.2} of 100, asked {:.1}, pressed a wrong one {:.3}, middle {} us, {:.0} s", used.len(), if held { " kept aside" } else { "" }, all.cases, ok as f64 * 100.0 / all.cases.max(1) as f64, all.asked as f64 * 100.0 / all.cases.max(1) as f64, all.wrong_press as f64 * 100.0 / all.cases.max(1) as f64, all.ms.get(all.ms.len() / 2).unwrap_or(&0), started.elapsed().as_secs_f64());
    println!("  {}", all.by.iter().map(|(k, v)| format!("{k} {:.1} ({})", v.1 as f64 * 100.0 / v.0 as f64, v.0)).collect::<Vec<_>>().join(", "));
    if !held {
        let mut why: Vec<_> = all.why.iter().collect();
        why.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        for (k, n) in why.iter().take(14) { println!("  {n:>7}  {k}"); }
        if let Some(f) = get("--faults") {
            let mut out = String::new();
            for (k, n) in why { out.push_str(&format!("\n=== {k} ({n})\n")); for s in all.samples[k].iter().take(25) { out.push_str(s); out.push('\n'); } }
            std::fs::write(f, out).expect("faults");
        }
    }
    // for the checks: fail when it got worse
    if let Some(least) = get("--least").and_then(|v| v.parse::<f64>().ok()) {
        if (ok as f64) * 100.0 < least * all.cases as f64 { std::process::exit(1) }
    }
}
