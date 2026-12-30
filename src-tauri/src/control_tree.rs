//! A window as a person reads it: every control with the name a person would use, its state, and what it stands in.
//!
//! A program tells its parts as a tree (`Raw`, read by `desktop_hands`). Many parts have no name, stand twice in the
//! tree, lie under an open menu or behind a dialog. `read` turns that into a flat list. It knows nothing about Windows,
//! so it is tested with trees read from real programs (`scripts/clicking-harness`).
//!
//! Translated from Benson (`kenveroworks/benson` at `164366f`, `windows/src/Benson.Core/Accessibility/ControlTree.cs`,
//! `LabelBeside.cs`; MIT, Copyright (c) 2026 Kenvero; see THIRD_PARTY_NOTICES.md): what is left out, that an open menu
//! covers what is under it and a dialog what is behind it, that a control told twice is one, and that a field without a
//! name is called by the words beside it. Changed by NEXUS: controls out of view stay in the list, marked, so NEXUS can
//! scroll to them; rows and headings are kept as "what it stands in"; colours.

use serde::{Deserialize, Serialize};

fn no(b: &bool) -> bool {
    !*b
}
fn zero(n: &isize) -> bool {
    *n == 0
}
fn level0(n: &u8) -> bool {
    *n == 0
}

/// One part of a window as its program tells it. `kind` is UI Automation's own word ("Button", "DataItem").
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Raw {
    /// Always smaller than the own index; `None` for the window itself.
    pub parent: Option<u32>,
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub help: String,
    /// The program's own word for a part that is of no usual kind ("article", "switch").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub word: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(skip_serializing_if = "no")]
    pub disabled: bool,
    #[serde(skip_serializing_if = "no")]
    pub hidden: bool,
    #[serde(skip_serializing_if = "no")]
    pub password: bool,
    #[serde(skip_serializing_if = "no")]
    pub focused: bool,
    #[serde(skip_serializing_if = "no")]
    pub focusable: bool,
    #[serde(skip_serializing_if = "no")]
    pub invoke: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
    /// A window of its own inside this one: a menu, a list, a dialog.
    #[serde(skip_serializing_if = "zero")]
    pub window: isize,
    #[serde(skip_serializing_if = "no")]
    pub modal: bool,
    #[serde(skip_serializing_if = "no")]
    pub dialog: bool,
    /// 1 to 9 for a heading.
    #[serde(skip_serializing_if = "level0")]
    pub heading: u8,
}

/// A rectangle on the screen, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
    pub fn holds(&self, (x, y): (i32, i32)) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn size(&self) -> i64 {
        i64::from(self.w.max(0)) * i64::from(self.h.max(0))
    }
    pub fn meet(&self, o: &Area) -> Option<Area> {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (r, b) = (self.right().min(o.right()), self.bottom().min(o.bottom()));
        (r > x && b > y).then(|| Area::new(x, y, r - x, b - y))
    }
    fn large_enough(&self) -> bool {
        self.w >= 2 && self.h >= 2
    }
}

/// What a person calls a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    Button,
    Link,
    Field,
    Check,
    Radio,
    Switch,
    /// A closed list that opens: a drop-down.
    Drop,
    Slider,
    Tab,
    Menu,
    /// An entry of a list or a tree.
    Item,
    /// A line of a table.
    Row,
    Cell,
    Header,
    Date,
    Image,
    /// Words that cannot be pressed; only a landmark, or something to click with the mouse.
    Text,
}

impl Role {
    pub fn word(self) -> &'static str {
        match self {
            Role::Button => "button",
            Role::Link => "link",
            Role::Field => "field",
            Role::Check => "checkbox",
            Role::Radio => "option",
            Role::Switch => "switch",
            Role::Drop => "list",
            Role::Slider => "slider",
            Role::Tab => "tab",
            Role::Menu => "menu entry",
            Role::Item => "entry",
            Role::Row => "row",
            Role::Cell => "cell",
            Role::Header => "column",
            Role::Date => "date",
            Role::Image => "picture",
            Role::Text => "text",
        }
    }
    /// Does it hold something the owner can set?
    pub fn holds_a_choice(self) -> bool {
        matches!(self, Role::Field | Role::Check | Role::Radio | Role::Switch | Role::Drop | Role::Slider | Role::Date)
    }
}

/// Where a control's name comes from, the surest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum NameFrom {
    Own,
    /// The words or the picture inside it.
    Inside,
    /// Its hint.
    Help,
    /// The words beside it.
    Beside,
    /// Only the programmer's own word for it ("send_button").
    Id,
    /// Read from the picture.
    Seen,
    Nobody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Color {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
    Brown,
    Black,
    Gray,
    White,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    /// Its place in the list of `Raw`.
    pub at: usize,
    pub role: Role,
    pub name: String,
    pub from: NameFrom,
    /// Its other names: the hint, the programmer's word, what a field shows while it is empty.
    pub also: Vec<String>,
    pub value: Option<String>,
    pub on: Option<bool>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    pub enabled: bool,
    pub focused: bool,
    pub area: Area,
    /// False: scrolled away or folded in.
    pub in_view: bool,
    /// Named things around it, from the outside in, and the heading above it.
    pub within: Vec<String>,
    /// The row, entry or card it stands in (an index into `Raw`).
    pub row: Option<usize>,
    /// The kinds of bar or list around it ("ToolBar", "Menu", "TitleBar").
    pub parts: Vec<String>,
    /// A password or another secret: never pressed, never filled, never read out.
    pub secret: bool,
    /// In a menu, a list or a dialog that lies over the rest.
    pub on_top: bool,
    pub color: Option<Color>,
    /// The head of a column that is a button, the entry that is a link: what else it is.
    pub twin: Option<Role>,
}

impl Control {
    pub fn in_title_bar(&self) -> bool {
        self.parts.iter().any(|p| p == "TitleBar")
    }
}

/// Words on the screen that are no control.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    pub text: String,
    pub area: Area,
    pub row: Option<usize>,
    pub heading: u8,
    pub in_view: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub window: Area,
    pub title: String,
    pub controls: Vec<Control>,
    pub words: Vec<Words>,
    /// The dialog that has to be closed first.
    pub dialog: Option<String>,
}

// ── what a part is ──────────────────────────────────────────────────────────

/// Never told, with everything in it.
// not the progress bar: Explorer has its address bar in one
const NEVER: &[&str] = &["ScrollBar", "Thumb", "Separator", "ToolTip"];
/// What holds others and says little about each.
const HOLDERS: &[&str] = &["Pane", "Group", "Custom", "ToolBar", "List", "Tree", "Table", "DataGrid", "Tab", "Menu", "MenuBar", "Window", "StatusBar", "Header", "Document", "TitleBar"];

/// The role of a part, or nothing for one that only holds others.
fn role_of(r: &Raw, parent: Option<&Raw>) -> Option<Role> {
    let word = r.word.to_lowercase();
    Some(match r.kind.as_str() {
        "Button" if word.contains("switch") => Role::Switch,
        "Button" if r.on.is_some() && word.contains("toggle switch") => Role::Switch,
        "Button" | "SplitButton" => Role::Button,
        "Hyperlink" => Role::Link,
        "Edit" => Role::Field,
        "Spinner" => Role::Field,
        "CheckBox" if word.contains("switch") => Role::Switch,
        "CheckBox" => Role::Check,
        "RadioButton" => Role::Radio,
        "ComboBox" => Role::Drop,
        "Slider" => Role::Slider,
        "TabItem" => Role::Tab,
        "MenuItem" => Role::Menu,
        "ListItem" | "TreeItem" => Role::Item,
        "DataItem" if parent.is_some_and(|p| p.kind == "DataItem") => Role::Cell,
        "DataItem" => Role::Row,
        "HeaderItem" => Role::Header,
        "Calendar" => Role::Date,
        "Image" => Role::Image,
        "Text" => Role::Text,
        // an editor's page is a field; a web page is not
        "Document" if r.read_only == Some(false) => Role::Field,
        "Custom" | "Group" | "Pane" if word.contains("date") => Role::Date,
        "Custom" | "Group" if word == "row" => Role::Row,
        "Custom" | "Group" if matches!(word.as_str(), "cell" | "gridcell" | "item") && r.selected.is_some() => Role::Cell,
        // a part of its own making that can be switched, chosen or pressed
        "Custom" | "Group" | "Pane" if r.on.is_some() => Role::Check,
        "Custom" | "Group" if r.selected.is_some() => Role::Item,
        "Custom" | "Group" if r.invoke || r.expanded.is_some() && r.focusable => Role::Button,
        _ => return None,
    })
}

fn is_entry(r: &Raw) -> bool {
    matches!(r.kind.as_str(), "ListItem" | "TreeItem" | "DataItem") || matches!(r.word.to_lowercase().as_str(), "row" | "article" | "list item" | "listitem")
}

/// The name without what programs add to it: "&" for a key, a shortcut, line breaks, invisible signs.
pub fn clean(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '&' if chars.peek() == Some(&'&') => {
                out.push('&');
                chars.next();
            }
            // "&File" is File; "Terms & conditions" keeps its sign
            '&' if chars.peek().is_some_and(|n| n.is_alphanumeric()) => {}
            '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{fffc}' => {}
            // the private signs of icon fonts
            '\u{e000}'..='\u{f8ff}' => out.push(' '),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "searchBoxTextField" and "send_button" as words. Nothing for a number, a long key or a single letter.
fn words_of_id(id: &str) -> Option<String> {
    let id = id.rsplit(['.', '/', ':']).next().unwrap_or(id);
    if id.len() < 3 || id.len() > 40 || id.chars().filter(char::is_ascii_digit).count() > 2 || id.contains('{') {
        return None;
    }
    let mut out = String::new();
    let mut before = ' ';
    for c in id.chars() {
        if c.is_ascii_uppercase() && before.is_ascii_lowercase() {
            out.push(' ');
        }
        out.push(if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' });
        before = c;
    }
    const EMPTY: &[&str] = &["button", "btn", "text", "textbox", "box", "edit", "image", "icon", "root", "container", "element", "control", "item", "part", "ui", "view", "id", "the", "field", "input", "combo", "combobox", "checkbox", "toggle", "link", "label", "list", "menu", "div", "span", "react", "radix"];
    let words: Vec<&str> = out.split_whitespace().filter(|w| !EMPTY.contains(w)).collect();
    (!words.is_empty() && words.iter().any(|w| w.len() > 2)).then(|| words.join(" "))
}

const LONGEST: usize = 200;

fn shorten(s: String) -> String {
    if s.chars().count() <= LONGEST {
        return s;
    }
    s.chars().take(LONGEST).collect()
}

fn sounds_secret(r: &Raw) -> bool {
    if r.password {
        return true;
    }
    if !matches!(r.kind.as_str(), "Edit" | "ComboBox" | "Spinner") {
        return false;
    }
    let all = format!("{} {} {}", r.name, r.id, r.help).to_lowercase();
    ["password", "passcode", "passphrase", "one-time code", "security code", "cvv", "cvc", "card number", "secret key", "api key", "private key"].iter().any(|w| all.contains(w))
        || all.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "pin" | "otp" | "ssn"))
}

// ── reading ─────────────────────────────────────────────────────────────────

/// Something that lies over the rest: a menu, an open list, a dialog.
struct Over {
    area: Area,
    around: Option<usize>,
    order: usize,
    modal: bool,
    has_controls: bool,
    name: String,
}

#[derive(Clone, Default)]
struct Place {
    over: Option<usize>,
    row: Option<usize>,
    within: Vec<String>,
    parts: Vec<String>,
    /// In a drop-down that is closed: what it holds is not on the screen.
    in_drop: Option<usize>,
    /// The window it belongs to is out of view.
    hidden: bool,
}

struct Reader<'a> {
    raw: &'a [Raw],
    children: Vec<Vec<u32>>,
    over: Vec<Over>,
    controls: Vec<(Control, Option<usize>)>,
    words: Vec<(Words, Option<usize>)>,
    heading: String,
}

/// Everything in the window. `window` is where it is on the screen; what lies outside it cannot be pressed.
pub fn read(raw: &[Raw], window: Area) -> Reading {
    let mut children = vec![Vec::new(); raw.len()];
    for (i, r) in raw.iter().enumerate() {
        if let Some(p) = r.parent.map(|p| p as usize).filter(|p| *p < i) {
            children[p].push(i as u32);
        }
    }
    let title = raw.first().map(|r| clean(&r.name)).unwrap_or_default();
    let mut reader = Reader { raw, children, over: Vec::new(), controls: Vec::new(), words: Vec::new(), heading: String::new() };
    if !raw.is_empty() {
        reader.walk(0, &Place::default(), 0);
    }
    reader.finish(window, title)
}

impl Reader<'_> {
    fn area(&self, i: usize) -> Area {
        let r = &self.raw[i];
        Area::new(r.x, r.y, r.w, r.h)
    }

    fn below(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let mut open: Vec<usize> = self.children[i].iter().rev().map(|c| *c as usize).collect();
        std::iter::from_fn(move || {
            let next = open.pop()?;
            open.extend(self.children[next].iter().rev().map(|c| *c as usize));
            Some(next)
        })
    }

    /// The words and pictures inside a control, in order, without those of other controls in it.
    fn inside(&self, i: usize) -> String {
        let mut said: Vec<String> = Vec::new();
        let mut open: Vec<usize> = self.children[i].iter().rev().map(|c| *c as usize).collect();
        while let Some(n) = open.pop() {
            let r = &self.raw[n];
            if r.password || said.len() >= 8 {
                continue;
            }
            let text = clean(&r.name);
            if matches!(r.kind.as_str(), "Text" | "Image") {
                if !text.is_empty() && !said.contains(&text) {
                    said.push(text);
                }
                continue;
            }
            if role_of(r, Some(&self.raw[i])).is_none() {
                open.extend(self.children[n].iter().rev().map(|c| *c as usize));
            }
        }
        shorten(said.join(" "))
    }

    fn walk(&mut self, i: usize, at: &Place, depth: usize) {
        let r = &self.raw[i];
        if depth > 120 || NEVER.contains(&r.kind.as_str()) {
            return;
        }
        let mut at = at.clone();
        let area = self.area(i);
        // a title bar's own menu ("move", "size")
        if r.kind == "MenuBar" && at.parts.iter().any(|p| p == "TitleBar") {
            return;
        }
        if i != 0 {
            // a document's own window fills most of the program (Device Manager, Notepad++): it covers nothing
            let whole = r.kind == "Window" && !r.modal && !r.dialog && area.size() * 2 > self.area(0).size();
            let floats = !whole && (r.kind == "Menu" || r.dialog || r.kind == "Window" && (r.modal || r.window != 0));
            if floats && area.large_enough() && !r.hidden {
                self.over.push(Over { area, around: at.over, order: self.over.len(), modal: r.modal, has_controls: false, name: clean(&r.name) });
                at.over = Some(self.over.len() - 1);
            }
            if r.kind == "Window" && r.hidden {
                at.hidden = true;
            }
        }
        let parent = r.parent.map(|p| &self.raw[p as usize]);
        let role = role_of(r, parent);
        let name = clean(&r.name);

        if r.heading > 0 || r.word.to_lowercase().contains("heading") {
            let said = if name.is_empty() { self.inside(i) } else { name.clone() };
            if !said.is_empty() {
                self.heading = said.clone();
                if role.is_none_or(|r| r == Role::Text) {
                    self.words.push((
                        Words { text: said, area, row: at.row, heading: r.heading.max(1), in_view: !r.hidden && !at.hidden && area.large_enough() },
                        at.over,
                    ));
                    // its words are the heading; what can be pressed in it is told on its own
                    if role.is_some() {
                        for c in self.children[i].clone() {
                            if self.raw[c as usize].kind != "Text" {
                                self.walk(c as usize, &at, depth + 1);
                            }
                        }
                        return;
                    }
                }
            }
        }

        // the parts of a drop-down: its arrow is called "Open", its text is what it shows
        if let Some(drop) = at.in_drop {
            let shown = self.raw[drop].expanded == Some(true);
            let own_field = r.kind == "Edit";
            if own_field || (!shown && !self.always_shown(i, drop)) || matches!(r.kind.as_str(), "Button" | "SplitButton") {
                return;
            }
        }

        if i != 0 {
            self.tell(i, role, name.clone(), &at);
        }
        // nothing inside these is a thing of its own
        if matches!(role, Some(Role::Slider | Role::Date)) || (r.kind == "Spinner") {
            return;
        }
        if r.kind == "ComboBox" {
            at.in_drop = Some(i);
            if r.expanded == Some(true) {
                let shown: Vec<Area> = self.below(i).filter(|c| matches!(self.raw[*c].kind.as_str(), "ListItem" | "List") && !self.raw[*c].hidden).map(|c| self.area(c)).filter(Area::large_enough).collect();
                if let Some(whole) = around(&shown) {
                    self.over.push(Over { area: whole, around: at.over, order: self.over.len(), modal: false, has_controls: false, name: String::new() });
                    at.over = Some(self.over.len() - 1);
                }
            }
        } else if at.in_drop.is_some() && r.kind == "List" {
            at.in_drop = None;
        }
        if is_entry(r) && i != 0 && role != Some(Role::Cell) {
            at.row = Some(i);
        }
        if HOLDERS.contains(&r.kind.as_str()) && i != 0 {
            // Settings and Store apps draw their own title bar and say so in its id
            at.parts.push(if matches!(r.id.as_str(), "TitleBar" | "AppTitleBar") { "TitleBar".into() } else { r.kind.clone() });
            if !name.is_empty() && name.chars().count() <= 60 && at.within.last() != Some(&name) && r.kind != "Document" {
                at.within.push(name);
            }
        } else if r.kind == "MenuItem" && r.expanded == Some(true) && !name.is_empty() {
            at.within.push(name);
        }
        let keep = self.heading.clone();
        for c in self.children[i].clone() {
            self.walk(c as usize, &at, depth + 1);
        }
        // a heading counts for what follows it in the same part, not for the next part of the window
        if matches!(r.kind.as_str(), "Pane" | "Window" | "Document" | "Tab" | "List") || is_entry(r) {
            self.heading = keep;
        }
    }

    /// The list of fonts in an old dialog stands under its field without being opened.
    fn always_shown(&self, i: usize, drop: usize) -> bool {
        let (a, whole) = (self.area(i), self.area(drop));
        self.raw[i].kind == "List" && !self.raw[i].hidden && a.h > 30 && whole.holds(a.center()) && whole.h > a.h
    }

    fn tell(&mut self, i: usize, role: Option<Role>, name: String, at: &Place) {
        let Some(role) = role else { return };
        let r = &self.raw[i];
        let area = self.area(i);
        let hidden = r.hidden || at.hidden || !area.large_enough();
        if matches!(role, Role::Text | Role::Image) {
            // a picture that can be pressed is a control
            if !(role == Role::Image && r.invoke) {
                if (1..=LONGEST * 2).contains(&name.chars().count()) {
                    self.words.push((Words { text: name, area, row: at.row, heading: 0, in_view: !hidden }, at.over));
                }
                return;
            }
        }
        let secret = sounds_secret(r);
        // what a field holds is no name of it
        let holds_text = matches!(role, Role::Field | Role::Drop);
        let (mut said, mut from) = (shorten(name), NameFrom::Own);
        if said.is_empty() && !holds_text {
            said = self.inside(i);
            from = NameFrom::Inside;
        }
        let help = clean(&r.help);
        if said.is_empty() && !help.is_empty() {
            said = shorten(help.clone());
            from = NameFrom::Help;
        }
        let id = words_of_id(&r.id);
        let mut also: Vec<String> = Vec::new();
        for other in [Some(help), id].into_iter().flatten() {
            if !other.is_empty() && other != said && other.chars().count() <= 80 {
                also.push(other);
            }
        }
        // a row's own words, when its name is only a number or a file path
        if matches!(role, Role::Row | Role::Item) && from == NameFrom::Own {
            let inner = self.inside(i);
            if !inner.is_empty() && inner != said {
                also.push(inner);
            }
        }
        if said.is_empty() {
            from = NameFrom::Nobody;
        }
        let mut within = at.within.clone();
        if !self.heading.is_empty() && within.last() != Some(&self.heading) {
            within.push(self.heading.clone());
        }
        let control = Control {
            at: i,
            role,
            name: said,
            from,
            also,
            value: if secret { None } else { r.value.as_ref().map(|v| shorten(clean(v))) },
            on: r.on,
            selected: r.selected,
            expanded: r.expanded,
            enabled: !r.disabled,
            focused: r.focused,
            area,
            in_view: !hidden,
            within,
            row: at.row,
            parts: at.parts.clone(),
            secret,
            on_top: at.over.is_some(),
            color: None,
            twin: None,
        };
        let mut over = at.over;
        while let Some(o) = over {
            self.over[o].has_controls = true;
            over = self.over[o].around;
        }
        self.controls.push((control, at.over));
    }

    fn is_in(&self, own: Option<usize>, other: usize) -> bool {
        let mut up = own;
        while let Some(o) = up {
            if o == other {
                return true;
            }
            up = self.over[o].around;
        }
        false
    }

    /// Does something lie over this place?
    fn covered(&self, area: &Area, own: Option<usize>) -> bool {
        self.over.iter().enumerate().any(|(n, o)| {
            o.has_controls && o.area.holds(area.center()) && !self.is_in(own, n) && own.is_none_or(|mine| o.order > self.over[mine].order)
        })
    }

    fn finish(mut self, window: Area, title: String) -> Reading {
        // the dialog on top that blocks the rest
        let blocking = self.over.iter().enumerate().rev().find(|(_, o)| o.modal && o.has_controls).map(|(n, _)| n);
        let dialog = blocking.map(|n| self.over[n].name.clone());
        let controls = std::mem::take(&mut self.controls);
        let words = std::mem::take(&mut self.words);
        let behind = |r: &Self, own: Option<usize>| {
            blocking.is_some_and(|b| !r.is_in(own, b) && own.is_none_or(|mine| r.over[b].order > r.over[mine].order))
        };
        let mut kept: Vec<Control> = Vec::with_capacity(controls.len());
        for (mut c, own) in controls {
            if c.in_view && (self.covered(&c.area, own) || behind(&self, own)) {
                continue;
            }
            // the part of it that can be seen is the part that can be pressed; a menu may hang outside its window
            if c.in_view && !c.on_top {
                match c.area.meet(&window) {
                    Some(seen) if seen.w >= 4 && seen.h >= 4 => c.area = seen,
                    _ => c.in_view = false,
                }
            }
            kept.push(c);
        }
        let words: Vec<Words> = words
            .into_iter()
            .filter(|(w, own)| !w.in_view || !(self.covered(&w.area, *own) || behind(&self, *own)))
            .map(|(w, _)| w)
            .collect();
        name_by_the_words_beside(&mut kept, &words);
        for c in &mut kept {
            if c.name.is_empty() {
                // nothing better than the programmer's word
                if let Some(id) = words_of_id(&self.raw[c.at].id) {
                    c.also.retain(|a| *a != id);
                    c.name = id;
                    c.from = NameFrom::Id;
                }
            }
        }
        let controls = without_twins(kept, self.raw);
        Reading { window, title, controls, words, dialog }
    }
}

fn around(all: &[Area]) -> Option<Area> {
    let first = all.first()?;
    let (mut x, mut y, mut r, mut b) = (first.x, first.y, first.right(), first.bottom());
    for a in all {
        x = x.min(a.x);
        y = y.min(a.y);
        r = r.max(a.right());
        b = b.max(a.bottom());
    }
    Some(Area::new(x, y, r - x, b - y))
}

/// The words a person takes for the name of a nameless box: right after a tick box, else on its left in the same line,
/// else right above it.
fn name_by_the_words_beside(controls: &mut [Control], words: &[Words]) {
    let near = |c: &Control| -> Option<String> {
        let a = &c.area;
        let line = |w: &Area| (w.center().1 - a.center().1).abs() <= (a.h.min(60) / 2).max(6);
        let score = |w: &Words| -> Option<i32> {
            let t = &w.area;
            if !w.in_view || w.text.chars().count() > 80 || !w.text.chars().any(char::is_alphanumeric) {
                return None;
            }
            let after = matches!(c.role, Role::Check | Role::Radio | Role::Switch);
            if line(t) && t.x >= a.right() - 4 && t.x - a.right() <= 40 && after {
                return Some(t.x - a.right());
            }
            if line(t) && t.right() <= a.x + 4 && a.x - t.right() <= if after { 600 } else { 160 } {
                return Some(40 + a.x - t.right());
            }
            // above it, beginning at the same edge
            let gap = a.y - t.bottom();
            if !after && (-2..=24).contains(&gap) && (t.x - a.x).abs() <= 24 {
                return Some(60 + gap);
            }
            None
        };
        let mut best: Option<(i32, &Words)> = None;
        for w in words {
            if let Some(s) = score(w) {
                if best.is_none_or(|(b, _)| s < b) {
                    best = Some((s, w));
                }
            }
        }
        best.map(|(_, w)| w.text.trim_end_matches([':', '*', ' ']).to_string())
    };
    for c in controls.iter_mut() {
        if c.name.is_empty() && c.in_view && matches!(c.role, Role::Field | Role::Drop | Role::Slider | Role::Check | Role::Radio | Role::Switch | Role::Date) {
            if let Some(said) = near(c).filter(|s| !s.is_empty()) {
                c.name = said;
                c.from = NameFrom::Beside;
                let lower = c.name.to_lowercase();
                if c.role == Role::Field && ["password", "passcode", "security code", "cvv", "card number", "api key"].iter().any(|w| lower.contains(w)) {
                    c.secret = true;
                    c.value = None;
                }
            }
        }
    }
}

/// How gladly a control is the one to press when several are told for one thing.
fn worth(c: &Control) -> u8 {
    match c.role {
        Role::Check | Role::Switch | Role::Radio | Role::Field | Role::Drop | Role::Slider | Role::Date => 5,
        Role::Tab | Role::Menu => 4,
        Role::Button | Role::Link => 3,
        Role::Item | Role::Row => 2,
        Role::Header | Role::Cell => 1,
        Role::Image | Role::Text => 0,
    }
}

/// A row, its cell and the link in it often carry the same name in the same place. They are one thing to press.
fn without_twins(mut controls: Vec<Control>, raw: &[Raw]) -> Vec<Control> {
    let is_above = |up: usize, low: usize| {
        let mut n = raw[low].parent;
        while let Some(p) = n {
            if p as usize == up {
                return true;
            }
            n = raw[p as usize].parent;
        }
        false
    };
    let mut gone = vec![false; controls.len()];
    let mut by_name: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
    for (i, c) in controls.iter().enumerate() {
        by_name.entry(c.name.to_lowercase()).or_default().push(i);
    }
    for (name, group) in &by_name {
        if name.is_empty() || group.len() < 2 || group.len() > 400 {
            continue;
        }
        for (n, &a) in group.iter().enumerate() {
            for &b in &group[n + 1..] {
                if gone[a] || gone[b] || controls[a].in_view != controls[b].in_view {
                    continue;
                }
                let (x, y) = (&controls[a], &controls[b]);
                let nested = is_above(x.at, y.at) || is_above(y.at, x.at);
                let same_place = x.area == y.area && x.in_view;
                if !(nested || same_place) {
                    continue;
                }
                // a dialog called "Font" and a list called "Font" in it are two things
                if nested && x.role.holds_a_choice() != y.role.holds_a_choice() && x.area.size().max(y.area.size()) > 8 * x.area.size().min(y.area.size()).max(1) {
                    continue;
                }
                let first = (x.enabled, worth(x), y.area.size()) >= (y.enabled, worth(y), x.area.size());
                let (stays, goes) = if first { (a, b) } else { (b, a) };
                gone[goes] = true;
                controls[stays].twin = Some(controls[goes].role);
            }
        }
    }
    let mut gone = gone.into_iter();
    controls.into_iter().filter(|_| !gone.next().unwrap_or(false)).collect()
}

// ── colour ──────────────────────────────────────────────────────────────────

/// The colour a person would name for one pixel.
pub fn color_of(r: u8, g: u8, b: u8) -> Color {
    let (r, g, b) = (f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (light, spread) = ((max + min) / 2.0, max - min);
    let full = if spread == 0.0 { 0.0 } else { spread / (1.0 - (2.0 * light - 1.0).abs()).max(0.001) };
    if spread < 0.09 || full < 0.14 || max < 0.13 {
        return match light {
            l if l < 0.2 => Color::Black,
            l if l > 0.9 => Color::White,
            _ => Color::Gray,
        };
    }
    let hue = 60.0
        * if max == r {
            ((g - b) / spread).rem_euclid(6.0)
        } else if max == g {
            (b - r) / spread + 2.0
        } else {
            (r - g) / spread + 4.0
        };
    // the pale blue Windows lays over the button under the mouse is on every program's buttons
    if light > 0.84 && spread < 0.26 && (195.0..215.0).contains(&hue) {
        return Color::White;
    }
    match hue {
        h if !(15.0..340.0).contains(&h) => if light > 0.72 { Color::Pink } else { Color::Red },
        h if h < 42.0 => if light < 0.36 { Color::Brown } else { Color::Orange },
        h if h < 68.0 => Color::Yellow,
        h if h < 168.0 => Color::Green,
        h if h < 255.0 => Color::Blue,
        h if h < 292.0 => Color::Purple,
        _ => if light < 0.35 { Color::Purple } else { Color::Pink },
    }
}

/// The colour of a control in a picture (`bgra`, `width` pixels a line): the filled face of a button, or, when that is
/// white, gray or black like the page, the colour of what is drawn on it. Nothing when no colour stands out.
pub fn color_in(bgra: &[u8], width: usize, area: Area) -> Option<Color> {
    const ALL: [Color; 11] =
        [Color::Red, Color::Orange, Color::Yellow, Color::Green, Color::Blue, Color::Purple, Color::Pink, Color::Brown, Color::Black, Color::Gray, Color::White];
    let height = bgra.len() / 4 / width.max(1);
    // the line around the button that has the keyboard is blue in every program
    let edge = if area.w.min(area.h) >= 18 { 3.max(area.h.min(60) / 10) } else { 0 };
    let area = Area::new(area.x + edge, area.y + edge, area.w - 2 * edge, area.h - 2 * edge);
    let (x0, y0) = (area.x.max(0) as usize, area.y.max(0) as usize);
    let (x1, y1) = ((area.right().max(0) as usize).min(width), (area.bottom().max(0) as usize).min(height));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let step = (((x1 - x0) * (y1 - y0)) as f64 / 3000.0).sqrt().ceil().max(1.0) as usize;
    let mut count = [0usize; 11];
    let mut all = 0usize;
    for y in (y0..y1).step_by(step) {
        for x in (x0..x1).step_by(step) {
            let p = (y * width + x) * 4;
            let c = color_of(bgra[p + 2], bgra[p + 1], bgra[p]);
            count[ALL.iter().position(|a| *a == c).unwrap_or(10)] += 1;
            all += 1;
        }
    }
    let (best, n) = count[..8].iter().enumerate().max_by_key(|(_, n)| **n)?;
    // Windows smooths black letters with a warm edge on one side and a cold one on the other: as much of both is text
    let (warm, cold) = (count[0] + count[1] + count[2] + count[7], count[4] + count[5]);
    let letters = *n * 100 < all * 30 && warm.min(cold) * 3 > warm.max(cold);
    // a colour is a colour even as a thin sign on a white button
    if *n * 100 >= all * 6 && !letters {
        return Some(ALL[best]);
    }
    let (plain, n) = count[8..].iter().enumerate().max_by_key(|(_, n)| **n)?;
    (*n * 100 >= all * 40).then(|| ALL[8 + plain])
}
