//! "Where is the save button?", "circle the total", "draw an arrow to print": NEXUS finds it in the window in front and
//! marks it on the screen. It never clicks.
//!
//! Translated from Opensky (https://github.com/saadkamal/opensky, MIT, Copyright (c) 2026 Saad Kamal and Opensky
//! contributors): `pointTarget`, `findLabel` / `only` (app/pointing.js), `matchLabel` (app/label.js) and the order of
//! looking: the app's own controls, then the text on the screen, then a picture model, whose answer is only a guess and is
//! called one. Added here: other wordings, other names of the same button, the taskbar, several marks at once, and marks
//! that go away when the window changes. See docs/changes/299.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::ghost_locate::{Rect, Word};
use crate::screen::UiElement;

pub(crate) const LABEL: &str = "system_screen_point";
/// An answer to "where is" stays this long (Opensky's time); something drawn on request stays longer.
const POINT_FOR: Duration = Duration::from_secs(7);
const DRAWN_FOR: Duration = Duration::from_secs(20);
const MOST: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Style {
    Ring,
    Circle,
    Underline,
    Highlight,
    Arrow,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub(crate) enum Cmd {
    Mark {
        /// What to look for, without "the" and without the kind of control.
        target: String,
        /// "button", "menu", "text" ... if it was said.
        noun: Option<String>,
        style: Style,
        /// "... in chrome": the app it was asked about.
        app: Option<String>,
    },
    Clear,
}

// ---- What was asked ----

const NOUNS: &[&str] = &[
    "button", "buttons", "icon", "icons", "link", "links", "tab", "menu", "checkbox", "check box", "field", "box", "bar", "option", "dropdown",
    "drop down", "slider", "toggle", "switch", "key",
];
/// What programs call their buttons: "where is save" means the button, and no place on a map.
const PLAIN: &[&str] = &[
    "save", "save as", "print", "export", "import", "share", "upload", "undo", "redo", "copy", "paste", "send", "reply", "reply all", "forward",
    "settings", "options", "preferences", "search", "sign in", "sign out", "sign up", "log in", "log out", "login", "logout", "submit", "cancel",
    "add to cart", "cart", "checkout", "compose", "new tab", "new file", "new folder", "close", "minimize", "maximize", "refresh", "reload", "bold",
    "italic", "insert", "filter", "sort", "subscribe", "comment", "comments", "profile", "notifications", "help", "address bar", "search bar",
    "taskbar",
];
/// A bar, box or field in the world and not on the screen.
const REAL_BARS: &[&str] = &["search", "address", "url", "menu", "title", "tool", "status", "scroll", "side", "bookmarks", "bookmark", "progress", "navigation", "tab", "task", "chat", "formula", "message", "text", "find"];
const REAL_PLACES: &[&str] = &["football", "cricket", "corn", "battle", "sports", "soccer", "playing", "post", "letter", "phone", "lunch", "dinner"];

static ON_SCREEN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r" (?:(?:on|in|at) (?:the |my |this |that )?(?:screen|page|window|app|site|website|web page|webpage|form|display|program|dialog|toolbar|ribbon)|here)$").expect("on screen")
});
static IN_APP: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(.+?) (?:in|on|of) (?:the )?([a-z0-9][a-z0-9 ]{1,24})$").expect("in app"));
static WHERE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(?:where (?:is|are)|where (?:can|do|could) i (?:find|see)|where will i find|(?:do you know |tell me |i cannot find )?where (?:is|are)|i cannot find|i cannot see|i do not see) (.+)$").expect("where")
});
static WHERE_IT_IS: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:(?:show|tell) me|point out|do you know|do you see|find out) where (.+) (?:is|are)$").expect("where it is"));
static TO_DO: Lazy<Regex> = Lazy::new(|| Regex::new(r"^where (?:do|should|must|can) i (?:click|press|tap) to (.+)$").expect("to do"));
static DO_I: Lazy<Regex> = Lazy::new(|| Regex::new(r"^where (?:do|can|should) i (.+)$").expect("do i"));
static SAYS: Lazy<Regex> = Lazy::new(|| Regex::new(r"^where does (?:it|this|the page|the screen) say (.+)$").expect("says"));
static FIND: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:find|find me|locate|spot|show me|point out|mark) (.+)$").expect("find"));
static POINT: Lazy<Regex> = Lazy::new(|| Regex::new(r"^point (?:to|at|towards|toward) (.+)$").expect("point"));
static STROKE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(highlight|circle|encircle|underline) (.+)$").expect("stroke"));
static DRAW: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"^(?:draw|put|make|add|place|show)(?: me)?(?: an?| the)?(?: (?:big|red|small|little|quick))* ",
        r"(circle|box|rectangle|square|ring|frame|arrow|pointer|line|underline|highlight)",
        r" (?:around|round|over|under|underneath|below|beneath|to|at|towards|toward|on|pointing (?:to|at|towards)|that points (?:to|at)) (.+)$",
    ))
    .expect("draw")
});
/// More than a mark was asked for: "point at save and click it".
static MORE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\b(?:and|then) (?:then )?(?:click|press|tap|open|type|select|choose|copy|delete|send|close|read|tell|explain|drag|scroll)\b").expect("more")
});
static FILE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\.[a-z0-9]{2,5}$").expect("file"));
static CLEAR: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(?:clear|remove|hide|erase|delete|take away|take off|get rid of) (?:the |that |those |all |all the |your |these )?(?:marks?|markers?|markings?|arrows?|circles?|rings?|boxes|box|highlights?|underlines?|pointers?)(?: (?:on|from) (?:the|my) screen)?$").expect("clear")
});

fn article(s: &str) -> &str {
    let mut t = s.trim();
    while let Some(r) = ["the ", "a ", "an ", "that ", "this ", "my "].iter().find_map(|p| t.strip_prefix(p)) {
        t = r.trim_start();
    }
    t
}

/// How sure the wording itself is that something on the screen is meant.
#[derive(Clone, Copy, PartialEq)]
enum Sure {
    /// "Point at ...", "circle ...": whatever follows.
    Any,
    /// "Where is ...": only with "button", "on the screen", or the name of an everyday button.
    IfNamed,
    /// "Find ...", "show me ...": only with a kind of control.
    IfControl,
}

fn mark(raw: &str, style: Style, sure: Sure) -> Option<Cmd> {
    if MORE.is_match(raw) {
        return None;
    }
    let owned = raw.trim();
    let shown = ON_SCREEN.replace(owned, "");
    let on_screen = shown.len() != owned.len();
    if sure != Sure::Any && !on_screen {
        let theirs = ["my ", "your ", "his ", "her ", "our ", "their "].iter().any(|p| owned.starts_with(p));
        if theirs || FILE.is_match(owned) || owned.split(' ').any(|w| ["nearest", "closest", "near", "nearby", "best"].contains(&w)) {
            return None;
        }
    }
    // "Where is the problem on my screen": to be understood, not to be looked up as a word.
    const MEANING: &[&str] = &["problem", "error", "mistake", "bug", "issue", "wrong", "fault", "difference"];
    if sure != Sure::Any && shown.split(' ').any(|w| MEANING.contains(&w)) && !shown.ends_with("button") {
        return None;
    }
    let mut t = article(&shown).to_string();
    let mut noun = None;
    let named = |t: &str| PLAIN.contains(&t);
    let of = |t: &str| NOUNS.iter().find(|n| t == **n || t.strip_suffix(**n).is_some_and(|r| r.ends_with(' '))).copied();
    // "the settings button in chrome"
    let mut app = None;
    if of(&t).is_none() && !named(&t) {
        if let Some(c) = IN_APP.captures(&t) {
            let head = article(&c[1]).to_string();
            if of(&head).is_some() || named(&head) {
                app = Some(c[2].to_string());
                t = head;
            }
        }
    }
    if let Some(r) = ["word ", "words ", "text ", "phrase ", "heading ", "title ", "label ", "name "].iter().find_map(|p| t.strip_prefix(p)) {
        noun = Some("text".to_string());
        t = article(r).to_string();
    } else if let Some(n) = of(&t) {
        let head = t[..t.len() - n.len()].trim().to_string();
        let last = head.rsplit(' ').next().unwrap_or("");
        let real = match n {
            "bar" => REAL_BARS.contains(&last),
            "box" | "field" | "menu" => !REAL_PLACES.contains(&last),
            _ => true,
        };
        if !real && !on_screen && sure != Sure::Any {
            return None;
        }
        // "where is the menu": the kind is the name; "the first link" has no name to look for.
        if !head.is_empty() {
            t = head;
        }
        noun = Some(n.trim_end_matches('s').to_string());
    }
    let control = noun.as_deref().is_some_and(|n| n != "text");
    let fits = match sure {
        Sure::Any => true,
        Sure::IfNamed => noun.is_some() || on_screen || named(&t),
        Sure::IfControl => {
            (control && !matches!(noun.as_deref(), Some("tab" | "menu" | "option" | "bar" | "key"))) || (on_screen && owned.ends_with("screen"))
        }
    };
    if !fits {
        return None;
    }
    // "underline this", "highlight the selected text", "highlight line 3": the editor's own command, or nothing to look for.
    const NO_NAME: &[&str] = &["it", "this", "that", "them", "these", "those", "me", "you", "us", "him", "all", "everything", "something", "text", "screen", "back", "here", "there", "one", "page", "window"];
    const EDITOR: &[&str] = &["line", "lines", "paragraph", "sentence", "row", "column", "cell", "selected", "selection"];
    let words: Vec<&str> = t.split(' ').filter(|w| !w.is_empty()).collect();
    if words.is_empty() || words.len() > 8 || t.len() > 70 || (noun.is_none() && words.len() == 1 && NO_NAME.contains(&words[0])) {
        return None;
    }
    if words[0] == "back" && words.get(1) == Some(&"to") || (!control && words.iter().any(|w| EDITOR.contains(w))) || (style == Style::Ring && t.contains(" as ") && sure == Sure::IfControl) {
        return None;
    }
    Some(Cmd::Mark { target: t, noun, style, app })
}

/// What the sentence asks for, or nothing.
pub(crate) fn parse(text: &str) -> Option<Cmd> {
    let t = crate::rephrase::bare(text);
    let t = t.as_str();
    if CLEAR.is_match(t) {
        return Some(Cmd::Clear);
    }
    if let Some(c) = DRAW.captures(t) {
        let style = match &c[1] {
            "circle" | "ring" => Style::Circle,
            "arrow" | "pointer" => Style::Arrow,
            "line" | "underline" => Style::Underline,
            "highlight" => Style::Highlight,
            _ => Style::Ring,
        };
        return mark(&c[2], style, Sure::Any);
    }
    if let Some(c) = STROKE.captures(t) {
        let style = match &c[1] {
            "highlight" => Style::Highlight,
            "underline" => Style::Underline,
            _ => Style::Circle,
        };
        return mark(&c[2], style, Sure::Any);
    }
    if let Some(c) = POINT.captures(t) {
        return mark(&c[1], Style::Arrow, Sure::Any);
    }
    if let Some(c) = SAYS.captures(t) {
        return match mark(&c[1], Style::Ring, Sure::Any)? {
            Cmd::Mark { target, style, app, .. } => Some(Cmd::Mark { target, noun: Some("text".into()), style, app }),
            other => Some(other),
        };
    }
    if let Some(c) = TO_DO.captures(t) {
        return mark(&c[1], Style::Ring, Sure::Any);
    }
    if let Some(c) = WHERE_IT_IS.captures(t).or_else(|| WHERE.captures(t)) {
        return mark(&c[1], Style::Ring, Sure::IfNamed);
    }
    if let Some(c) = DO_I.captures(t).filter(|c| PLAIN.contains(&ON_SCREEN.replace(&c[1], "").as_ref())) {
        return mark(&c[1], Style::Ring, Sure::IfNamed);
    }
    FIND.captures(t).and_then(|c| mark(&c[1], Style::Ring, Sure::IfControl))
}

// ---- Finding it ----

/// A name as it is compared: lower case words, without the shortcut and the "&" programs put into it.
fn words_of(name: &str) -> Vec<String> {
    static SHORTCUT: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\s*\(?\b(?:ctrl|alt|shift|win|windows)\s*\+\s*[^)\s]+\)?|\s*\((?:f\d{1,2}|esc|del|enter)\)|\s+-\s+\d+ running windows?.*$|\s+pinned$").expect("shortcut")
    });
    const DIGITS: &[&str] = &["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    let plain = SHORTCUT.replace_all(name, "").replace('&', "").to_lowercase();
    plain
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| DIGITS.iter().position(|d| *d == w).map_or_else(|| one_spelling(w), |n| n.to_string()))
        .collect()
}

/// British and American spelling made the same: Windows says "Colours" in India and Britain, speech to text writes
/// "colors". Only for comparing, so the result need not be a word ("rise" becomes "rize" on both sides). Pure.
fn one_spelling(word: &str) -> String {
    const PAIRS: &[(&str, &str)] = &[
        ("colour", "color"), ("favour", "favor"), ("behaviour", "behavior"), ("neighbour", "neighbor"), ("flavour", "flavor"), ("honour", "honor"), ("labour", "labor"),
        ("centre", "center"), ("theatre", "theater"), ("grey", "gray"), ("catalogue", "catalog"), ("dialogue", "dialog"), ("licence", "license"), ("programme", "program"),
        ("cancelled", "canceled"), ("labelled", "labeled"), ("analyse", "analyze"),
    ];
    const ENDS: &[(&str, &str)] = &[("ise", "ize"), ("ised", "ized"), ("ises", "izes"), ("ising", "izing"), ("isation", "ization")];
    if let Some((from, to)) = PAIRS.iter().find(|(from, _)| word.contains(from)) {
        return word.replace(from, to);
    }
    ENDS.iter().find_map(|(from, to)| word.strip_suffix(from).map(|stem| format!("{stem}{to}"))).unwrap_or_else(|| word.to_string())
}

/// The same button under other names.
const SAME: &[&[&str]] = &[
    &["settings", "options", "preferences", "gear", "settings and more"],
    &["sign in", "log in"],
    &["sign out", "log out"],
    &["close", "x", "cross"],
    &["menu", "main menu", "application menu", "three dots", "3 dots", "hamburger", "hamburger menu", "more options", "more", "settings and more"],
    &["address bar", "url bar", "address and search bar", "search or enter web address", "address field", "url"],
    &["search", "search box", "search field", "find"],
    &["refresh", "reload"],
    &["profile", "account", "my account", "profile picture"],
    &["maximize", "restore", "full screen"],
    &["trash", "bin", "recycle bin", "delete"],
    &["wifi", "network", "internet"],
    &["sound", "volume", "speaker", "speakers"],
    &["start", "start menu", "windows"],
    &["back", "go back"],
    &["plus", "add", "new"],
    &["mic", "microphone"],
];

struct Want {
    /// The words asked for; the second form carries the kind ("search", "search bar").
    forms: Vec<Vec<String>>,
    other: Vec<Vec<String>>,
    noun: Option<String>,
}

impl Want {
    fn new(target: &str, noun: Option<&str>) -> Self {
        let mut forms = vec![words_of(target)];
        if let Some(n) = noun.filter(|n| *n != "text") {
            forms.push(words_of(&format!("{target} {n}")));
        }
        let said: Vec<String> = forms.iter().map(|f| f.concat()).collect();
        let other = match noun {
            Some("text") => Vec::new(),
            _ => SAME
                .iter()
                .filter(|group| group.iter().any(|g| said.contains(&words_of(g).concat())))
                .flat_map(|group| group.iter().map(|g| words_of(g)))
                .filter(|w| !said.contains(&w.concat()))
                .collect(),
        };
        Want { forms, other, noun: noun.map(str::to_string) }
    }

    fn fits_kind(&self, kind: &str) -> bool {
        match self.noun.as_deref() {
            Some("button" | "icon" | "key" | "toggle" | "switch") => matches!(kind, "Button" | "SplitButton" | "CheckBox"),
            Some("link") => kind == "Hyperlink",
            Some("tab") => kind == "TabItem",
            Some("menu" | "option") => matches!(kind, "MenuItem" | "ListItem" | "RadioButton"),
            Some("checkbox" | "check box") => kind == "CheckBox",
            Some("dropdown" | "drop down") => kind == "ComboBox",
            Some("field" | "box" | "bar") => matches!(kind, "Edit" | "ComboBox"),
            _ => false,
        }
    }
}

const EXACT: u8 = 4;
const CLOSE: u8 = 3;
const INSIDE: u8 = 2;

fn holds(name: &[String], part: &[String]) -> bool {
    !part.is_empty() && name.len() >= part.len() && name.windows(part.len()).any(|w| w == part)
}

/// How well a control's name fits: the whole name, its start, somewhere inside, or not at all.
fn rank(name: &str, want: &Want) -> Option<u8> {
    let n = words_of(name);
    if n.is_empty() || n.len() > 25 {
        return None;
    }
    let whole = n.concat();
    if want.forms.iter().any(|f| f.concat() == whole) {
        return Some(EXACT);
    }
    if want.other.iter().any(|f| f.concat() == whole) || want.forms.iter().any(|f| n.starts_with(f) && n.len() <= f.len() + 6) {
        return Some(CLOSE);
    }
    let other = want.other.iter().any(|f| n.starts_with(f) && n.len() <= f.len() + 6);
    (other || (n.len() <= 12 && want.forms.iter().any(|f| holds(&n, f)))).then_some(INSIDE)
}

/// Does the name fit the words themselves, not only another name of the same button? Pure.
fn by_own_words(name: &str, want: &Want) -> bool {
    let n = words_of(name);
    want.forms.iter().any(|f| n.starts_with(f))
}

/// The controls that fit best, each once. Opensky's `only`, but several equal ones are all shown. Pure.
fn pick(items: &[UiElement], want: &Want, least: u8) -> (u8, Vec<UiElement>) {
    let ranked: Vec<(u8, &UiElement)> = items.iter().filter_map(|e| rank(&e.name, want).filter(|r| *r >= least).map(|r| (r, e))).collect();
    let Some(best) = ranked.iter().map(|(r, _)| *r).max() else { return (0, Vec::new()) };
    let mut hits: Vec<&UiElement> = ranked.into_iter().filter(|(r, _)| *r == best).map(|(_, e)| e).collect();
    let keep = |hits: &mut Vec<&UiElement>, test: &dyn Fn(&UiElement) -> bool| {
        if hits.iter().any(|e| test(e)) {
            hits.retain(|e| test(e));
        }
    };
    keep(&mut hits, &|e| want.fits_kind(&e.kind));
    // the row around a button carries the button's name too
    keep(&mut hits, &|e| e.kind != "ListItem");
    if best < EXACT {
        let shortest = hits.iter().map(|e| words_of(&e.name).len()).min().unwrap_or(0);
        hits.retain(|e| words_of(&e.name).len() == shortest);
    }
    let mut out: Vec<UiElement> = Vec::new();
    hits.sort_by_key(|e| e.w as i64 * e.h as i64);
    for e in hits {
        let taken = out.iter().any(|o| {
            let c = Rect { x: o.x, y: o.y, w: o.w, h: o.h }.center();
            Rect { x: e.x, y: e.y, w: e.w, h: e.h }.near(c, 0)
        });
        if !taken {
            out.push(e.clone());
        }
    }
    (best, crate::screen::sort_reading_order(out))
}

/// A control whose name only sounds like what was heard; the bounds are the ones measured for project names (298).
fn sounds_like(items: &[UiElement], want: &Want) -> Option<UiElement> {
    let said = want.forms[0].join(" ");
    if crate::sound_match::phrase_phones(&said).len() < 6 {
        return None;
    }
    let mut names: Vec<String> = items.iter().map(|e| words_of(&e.name).join(" ")).filter(|n| !n.is_empty() && n.len() < 60).collect();
    names.sort_unstable();
    names.dedup();
    let index = crate::sound_match::PhoneticIndex::new(names.iter().map(|n| (n.clone(), n.clone())));
    let hit = index.nearest_with(&said, 0.18, 0.1)?;
    items.iter().find(|e| words_of(&e.name).join(" ") == hit.group).cloned()
}

type Piece<'a> = (&'a Word, String);

fn around(parts: &[Piece]) -> Rect {
    let left = parts.iter().map(|(w, _)| w.x).fold(f32::MAX, f32::min);
    let top = parts.iter().map(|(w, _)| w.y).fold(f32::MAX, f32::min);
    let right = parts.iter().map(|(w, _)| w.x + w.w).fold(0.0, f32::max);
    let bottom = parts.iter().map(|(w, _)| w.y + w.h).fold(0.0, f32::max);
    Rect { x: left as i32, y: top as i32, w: (right - left).ceil() as i32, h: (bottom - top).ceil() as i32 }
}

/// Is `b` the next line of the same text as `a`: right below, as large, with the same left edge or the same middle? Pure.
fn goes_on(a: &[Piece], b: &[Piece]) -> bool {
    let (a, b) = (around(a), around(b));
    let (small, large) = (a.h.min(b.h), a.h.max(b.h));
    b.y > a.y + a.h / 2 && b.y - (a.y + a.h) < large && large * 2 <= small * 3 && ((a.x - b.x).abs() < large || (a.center().0 - b.center().0).abs() < large)
}

/// Where the words are written: (whole label or part of a longer line, box in image pixels). Opensky's `matchLabel`; a
/// heading that is broken over two or three lines is found too.
fn written(lines: &[Vec<Word>], want: &Want) -> Vec<(u8, Rect)> {
    let forms: Vec<String> = want.forms.iter().map(|f| f.concat()).filter(|f| f.chars().count() >= 2).collect();
    let mut labels: Vec<Vec<Piece>> = Vec::new();
    for line in lines {
        // one OCR line can run across several buttons: a wide gap starts a new label
        labels.push(Vec::new());
        let mut end = f32::MAX;
        for w in line {
            if w.x - end > w.h * 1.2 {
                labels.push(Vec::new());
            }
            end = w.x + w.w;
            let text = words_of(&w.text).concat();
            if !text.is_empty() {
                if let Some(l) = labels.last_mut() {
                    l.push((w, text));
                }
            }
        }
    }
    labels.retain(|l| !l.is_empty());
    let mut out: Vec<(u8, Rect)> = Vec::new();
    for (at, label) in labels.iter().enumerate() {
        let mut from = 0;
        while from < label.len() {
            let mut text = String::new();
            let mut to = None;
            let mut open = true;
            for (i, (_, t)) in label.iter().enumerate().skip(from) {
                text.push_str(t);
                if forms.contains(&text) {
                    to = Some(i);
                }
                if !forms.iter().any(|f| f.starts_with(&text)) {
                    open = false;
                    break;
                }
            }
            let Some(to) = to else {
                if open {
                    out.extend(next_lines(&labels, at, from, text, &forms));
                }
                from += 1;
                continue;
            };
            let part = &label[from..=to];
            // an icon in front of a label is read as a stray letter or two
            let rest = label.len() - part.len();
            let whole = rest == 0 || (rest == 1 && from == 1 && label[0].1.chars().count() <= 2);
            out.push((if whole { EXACT } else { INSIDE }, around(part)));
            from = to + 1;
        }
    }
    let best = out.iter().map(|(r, _)| *r).max().unwrap_or(0);
    out.retain(|(r, _)| *r == best);
    out
}

/// The words went on to the end of label `at`: are the missing ones at the start of the next one or two lines? Pure.
fn next_lines(labels: &[Vec<Piece>], at: usize, from: usize, mut text: String, forms: &[String]) -> Option<(u8, Rect)> {
    let mut parts: Vec<Piece> = labels[at][from..].to_vec();
    let mut last = &labels[at];
    for _ in 0..2 {
        let next = labels.iter().find(|l| !std::ptr::eq(*l, last) && goes_on(last, l))?;
        for (i, piece) in next.iter().enumerate() {
            text.push_str(&piece.1);
            parts.push(piece.clone());
            if forms.contains(&text) {
                return Some((if from == 0 && i + 1 == next.len() { EXACT } else { INSIDE }, around(&parts)));
            }
            if !forms.iter().any(|f| f.starts_with(&text)) {
                return None;
            }
        }
        last = next;
    }
    None
}

/// Something that was found, and how.
struct Found {
    rects: Vec<Rect>,
    /// What it is called there, if that differs from what was asked.
    name: Option<String>,
    /// A picture model's answer.
    guess: bool,
    taskbar: bool,
    control: bool,
    grey: bool,
    how: &'static str,
}

fn from_controls(hits: Vec<UiElement>, want: &Want, taskbar: bool, how: &'static str) -> Found {
    let first = hits.first().map(|e| words_of(&e.name));
    let same = first.as_ref().is_none_or(|n| want.forms.iter().any(|f| f.concat() == n.concat()));
    let names: Vec<String> = hits.iter().map(|e| e.name.trim().to_string()).collect();
    let one_name = names.windows(2).all(|w| w[0] == w[1]);
    let name = (!same && one_name).then(|| names.first().map(|n| spoken(n))).flatten();
    Found { rects: hits.iter().map(|e| Rect { x: e.x, y: e.y, w: e.w, h: e.h }).collect(), name, guess: false, taskbar, control: true, grey: false, how }
}

/// A control's name as it is said: without the shortcut, and not a whole paragraph.
fn spoken(name: &str) -> String {
    let line = name.lines().next().unwrap_or("").split(['(', '\t']).next().unwrap_or("").trim();
    line.split(" - ").next().unwrap_or(line).chars().take(50).collect::<String>().trim().to_string()
}

struct Look<'a, R: tauri::Runtime> {
    app: &'a tauri::AppHandle<R>,
    region: Rect,
    screen: (i32, i32),
    /// Usable and greyed-out controls; the greyed-out ones again on their own; those that are out of view.
    items: Vec<UiElement>,
    grey: Vec<UiElement>,
    hidden: Vec<UiElement>,
    /// Which window this is, asked only when its text or picture is needed: a browser takes long to tell its address.
    context: Option<crate::screen_context::ScreenContext>,
    bar: Option<Vec<UiElement>>,
    lines: Option<(Vec<u8>, Vec<Vec<Word>>)>,
}

impl<R: tauri::Runtime> Look<'_, R> {
    fn taskbar(&mut self) -> &[UiElement] {
        self.bar.get_or_insert_with(crate::screen::list_taskbar)
    }

    fn context(&mut self) -> &crate::screen_context::ScreenContext {
        let (w, h) = self.screen;
        self.context.get_or_insert_with(|| crate::screen_context::collect_window_blocking(w, h))
    }

    /// Text and pictures of this window may be read (not a bank, not a password manager).
    fn readable(&mut self) -> bool {
        self.region.w > 0 && self.region.h > 0 && !self.context().sensitive
    }

    /// One picture of the window, without NEXUS's own windows, and its text.
    fn text(&mut self) -> &(Vec<u8>, Vec<Vec<Word>>) {
        let (app, r) = (self.app, self.region);
        self.lines.get_or_insert_with(|| {
            let bgra = crate::ghost_vision::capture_without_nexus(app, r).unwrap_or_default();
            let lines = recognize(&bgra, r.w as u32, r.h as u32);
            (bgra, lines)
        })
    }

    fn read(&mut self, want: &Want, least: u8) -> Option<Found> {
        if !self.readable() {
            return None;
        }
        let r = self.region;
        let rects: Vec<Rect> = written(&self.text().1, want).into_iter().filter(|(k, _)| *k >= least).map(|(_, b)| b.offset(r.x, r.y)).collect();
        (!rects.is_empty()).then_some(Found { rects, name: None, guess: false, taskbar: false, control: false, grey: false, how: "text" })
    }

    fn control(&self, mut hits: Vec<UiElement>, want: &Want, how: &'static str) -> Found {
        if hits.iter().any(|e| !self.grey.contains(e)) {
            hits.retain(|e| !self.grey.contains(e));
        }
        let grey = hits.iter().any(|e| self.grey.contains(e));
        Found { grey, ..from_controls(hits, want, false, how) }
    }

    fn find(&mut self, want: &Want, on_taskbar: bool) -> Option<Found> {
        let text_first = want.noun.as_deref() == Some("text");
        if text_first {
            if let Some(f) = self.read(want, INSIDE) {
                return Some(f);
            }
        }
        if !on_taskbar {
            let (_, hits) = pick(&self.items, want, CLOSE);
            // "the start button" is the one on the taskbar, not a list called "Windows"
            let named = hits.iter().any(|e| by_own_words(&e.name, want));
            if !hits.is_empty() && (named || pick(self.taskbar(), want, EXACT).1.is_empty()) {
                return Some(self.control(hits, want, "control"));
            }
        }
        let (_, hits) = pick(self.taskbar(), want, CLOSE);
        if !hits.is_empty() {
            return Some(from_controls(hits, want, true, "taskbar"));
        }
        if on_taskbar {
            return None;
        }
        if let Some(f) = self.read(want, EXACT) {
            return Some(f);
        }
        let (_, hits) = pick(&self.items, want, INSIDE);
        if !hits.is_empty() {
            return Some(self.control(hits, want, "part of a name"));
        }
        self.read(want, INSIDE)
    }

    fn by_sound(&self, want: &Want) -> Option<Found> {
        sounds_like(&self.items, want).map(|e| self.control(vec![e], want, "sound"))
    }

    /// The picture models, for what has neither a name nor text. Their answer is a guess.
    fn guess(&mut self, said: &str) -> Option<Found> {
        if !self.readable() {
            return None;
        }
        let cloud = crate::screen_context::capture_block_reason(self.context()).is_none() && !crate::commands::read_local_stt_only(self.app);
        let r = self.region;
        let bgra = std::mem::take(&mut self.lines.as_mut()?.0);
        let p = crate::ghost_vision::point_by_picture(said, r, bgra, cloud)?;
        let half = 28;
        let rect = Rect { x: p.0 - half, y: p.1 - half, w: 2 * half, h: 2 * half };
        Some(Found { rects: vec![rect], name: None, guess: true, taskbar: false, control: false, grey: false, how: "picture" })
    }
}

/// Where something that is out of view can be found. Pure.
fn out_of_view(e: &UiElement, window: &Rect) -> &'static str {
    match e.y {
        _ if e.w <= 0 || e.h <= 0 => "is in this window, but it is folded away right now",
        y if y >= window.y + window.h - e.h => "is further down. Scroll down and ask me again",
        y if y < window.y => "is further up. Scroll up and ask me again",
        _ => "is in this window, but it is folded away right now",
    }
}

/// "at the top right", from the middle of the box. Pure.
fn place(r: &Rect, width: i32, height: i32) -> &'static str {
    let (x, y) = r.center();
    let third = |v: i32, of: i32| (v * 3 / of.max(1)).clamp(0, 2);
    match (third(y, height), third(x, width)) {
        (0, 0) => "at the top left",
        (0, 1) => "at the top",
        (0, _) => "at the top right",
        (1, 0) => "on the left",
        (1, 1) => "in the middle",
        (1, _) => "on the right",
        (_, 0) => "at the bottom left",
        (_, 1) => "at the bottom",
        _ => "at the bottom right",
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// What is said about a mark that is on the screen. Pure.
fn answer(found: &Found, more: usize, width: i32, height: i32) -> String {
    let n = found.rects.len() + more;
    if n > 1 {
        let shown = if more > 0 { format!(" I marked the first {}.", found.rects.len()) } else { " I marked them all.".into() };
        return format!("I see {n} of them, sir.{shown}");
    }
    let at = if found.taskbar { "on the taskbar" } else { found.rects.first().map_or("there", |r| place(r, width, height)) };
    let at = if found.grey { format!("{at}, greyed out right now") } else { at.to_string() };
    match (&found.name, found.guess) {
        (_, true) => format!("I think it is {at}, sir. I'm not certain."),
        (Some(name), _) if !name.is_empty() => format!("{}, {at}, sir.", capital(name)),
        _ => format!("{}, sir.", capital(&at)),
    }
}

// ---- On the screen ----

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Mark {
    id: u64,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    style: Style,
    label: String,
}

struct Shown {
    window: isize,
    marks: Vec<Mark>,
    drawn: bool,
    id: u64,
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn shown() -> std::sync::MutexGuard<'static, Option<Shown>> {
    SHOWN.lock().unwrap_or_else(|e| e.into_inner())
}

fn draw<R: tauri::Runtime>(app: &tauri::AppHandle<R>, marks: &[Mark]) {
    crate::commands::emit_logged(app, "stage:marks", serde_json::json!({ "marks": marks }));
}

/// Take the marks off the screen; any other request does this first.
pub(crate) fn clear<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> bool {
    let had = shown().take().is_some();
    if had {
        draw(app, &[]);
    }
    had
}

fn front_rect() -> Option<(i32, i32, i32, i32)> {
    #[cfg(target_os = "windows")]
    {
        crate::browser_url::foreground_window_rect()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

fn recognize(bgra: &[u8], w: u32, h: u32) -> Vec<Vec<Word>> {
    #[cfg(target_os = "windows")]
    {
        crate::ocr::recognize_bgra(bgra, w, h).unwrap_or_default()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (bgra, w, h);
        Vec::new()
    }
}

fn names_at(x: i32, y: i32) -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        crate::desktop_native::names_at(x, y)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (x, y);
        Vec::new()
    }
}

/// Takes the marks away when their time is over, or when the window under them changed, moved or was scrolled: a mark that
/// points at the wrong thing is worse than none. Blocking.
fn watch<R: tauri::Runtime>(app: &tauri::AppHandle<R>, id: u64, window: isize, control: Option<(i32, i32)>, lasts: Duration) {
    let until = Instant::now() + lasts;
    let rect = front_rect();
    let there = control.map(|p| (p, names_at(p.0, p.1))).filter(|(_, n)| !n.is_empty());
    let mut round = 0u32;
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(250));
        if !shown().as_ref().is_some_and(|s| s.id == id) {
            return;
        }
        round += 1;
        let moved = crate::screen_numbers::front() != window || front_rect() != rect;
        if moved || (round % 4 == 0 && there.as_ref().is_some_and(|(p, n)| names_at(p.0, p.1).first() != n.first())) {
            tracing::info!("[POINT] the window changed; the marks are gone");
            break;
        }
    }
    if shown().as_ref().is_some_and(|s| s.id == id) {
        clear(app);
    }
}

fn squash(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Is this the app the question was about? By its window title or its program name. Pure.
fn is_app(asked: &str, exe: &str, title: &str) -> bool {
    let a = squash(asked);
    let exe = squash(exe.trim_end_matches(".exe"));
    squash(title).contains(&a) || (!exe.is_empty() && (exe.contains(&a) || a.contains(&exe)))
}

enum Outcome {
    Found(isize, Found),
    Say(String),
}

fn look<R: tauri::Runtime>(app: &tauri::AppHandle<R>, target: &str, noun: Option<&str>, within: Option<&str>) -> Outcome {
    // between two windows nothing is in front for a moment
    let mut window = crate::screen_numbers::front();
    for _ in 0..8 {
        if window != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        window = crate::screen_numbers::front();
    }
    let on_taskbar = within == Some("taskbar");
    if window == 0 && !on_taskbar {
        return Outcome::Say("I don't see an app window in front, sir.".into());
    }
    let program = crate::browser_url::foreground_process_name().unwrap_or_default();
    if let Some(asked) = within.filter(|_| !on_taskbar) {
        if !is_app(asked, &program, &crate::browser_url::foreground_window_title().unwrap_or_default()) {
            return Outcome::Say(format!("{} is not in front, sir. Open it and ask me again.", capital(asked)));
        }
    }
    let (mw, mh) = crate::screen::primary_monitor_size().unwrap_or((1920, 1080));
    // the whole window, cut to the screen the marks can be drawn on
    let (x, y, w, h) = front_rect().unwrap_or((0, 0, mw, mh));
    let (left, top) = (x.max(0), y.max(0));
    let region = Rect { x: left, y: top, w: (x + w).min(mw) - left, h: (y + h).min(mh) - top };
    let seen = if on_taskbar { Default::default() } else { crate::screen::list_window() };
    let items = seen.usable.iter().chain(&seen.grey).cloned().collect();
    let mut look = Look { app, region, screen: (mw, mh), items, grey: seen.grey, hidden: seen.hidden, context: None, bar: None, lines: None };
    let mut found = look.find(&Want::new(target, noun), on_taskbar);
    if found.is_none() {
        // "the save button and the print button"
        let parts: Vec<&str> = target.split(" and ").map(article).filter(|p| !p.is_empty()).collect();
        if parts.len() > 1 {
            let each: Vec<Option<Found>> = parts
                .iter()
                .map(|p| {
                    let kind = NOUNS.iter().find(|n| p.strip_suffix(**n).is_some_and(|r| r.ends_with(' '))).copied();
                    let name = kind.map_or(*p, |k| p[..p.len() - k.len()].trim());
                    look.find(&Want::new(name, kind.or(noun)), on_taskbar)
                })
                .collect();
            if each.iter().all(Option::is_some) {
                let all: Vec<Found> = each.into_iter().flatten().collect();
                found = Some(Found {
                    rects: all.iter().flat_map(|f| f.rects.clone()).collect(),
                    name: None,
                    guess: false,
                    taskbar: false,
                    control: all.iter().all(|f| f.control),
                    grey: false,
                    how: "several",
                });
            }
        }
    }
    let said = noun.filter(|n| *n != "text" && *n != target).map_or_else(|| target.to_string(), |n| format!("{target} {n}"));
    if found.is_none() && !on_taskbar {
        let want = Want::new(target, noun);
        if let Some(e) = pick(&look.hidden, &want, CLOSE).1.first() {
            tracing::info!("[POINT] out of view in {program}");
            return Outcome::Say(format!("{} {}, sir.", capital(&spoken(&e.name)), out_of_view(e, &look.region)));
        }
        found = look.by_sound(&want).or_else(|| look.guess(&said));
    }
    if window != crate::screen_numbers::front() {
        return Outcome::Say("The window in front changed, sir. Please ask again.".into());
    }
    let Some(mut found) = found else {
        let lines = look.lines.as_ref().map_or(0, |l| l.1.len());
        tracing::info!("[POINT] not found in {program}: {} controls, {lines} lines of text", look.items.len());
        return Outcome::Say(if !on_taskbar && look.context().sensitive {
            format!("I find no button called {said}, sir, and I don't read the text of this window.")
        } else {
            format!("I don't see {said} {}, sir.", if on_taskbar { "on the taskbar" } else { "in this window" })
        });
    };
    let screen = Rect { x: 0, y: 0, w: mw, h: mh };
    found.rects.retain(|r| screen.near(r.center(), 0));
    if found.rects.is_empty() {
        return Outcome::Say("It is on your other screen, sir. I can only draw on the main one.".into());
    }
    Outcome::Found(window, found)
}

pub(crate) async fn run<R: tauri::Runtime>(app: &tauri::AppHandle<R>, cmd: Cmd) -> String {
    let Cmd::Mark { target, noun, style, app: within } = cmd else {
        return if clear(app) { "Gone, sir.".into() } else { "There are no marks on the screen, sir.".into() };
    };
    let started = Instant::now();
    let drawn = style != Style::Ring && style != Style::Arrow;
    let (a, t) = (app.clone(), target.clone());
    let outcome = tokio::task::spawn_blocking(move || look(&a, &t, noun.as_deref(), within.as_deref())).await;
    let (window, mut found) = match outcome {
        Ok(Outcome::Found(window, found)) => (window, found),
        Ok(Outcome::Say(line)) => {
            clear(app);
            return line;
        }
        Err(_) => return "I couldn't read the window, sir.".into(),
    };
    if let Err(e) = crate::stage::stage_show(app.clone()).await {
        tracing::warn!("point: the stage did not open: {e}");
        return "I couldn't draw on the screen, sir.".into();
    }
    let more = found.rects.len().saturating_sub(MOST);
    found.rects.truncate(MOST);
    let id = NEXT_ID.fetch_add(MOST as u64 + 1, Ordering::Relaxed);
    let label = match (&found.name, found.rects.len()) {
        (Some(n), _) if !n.is_empty() => n.clone(),
        _ => capital(&target),
    };
    let fresh = found.rects.iter().enumerate().map(|(i, r)| Mark { id: id + i as u64, x: r.x, y: r.y, w: r.w, h: r.h, style, label: label.clone() });
    let marks = {
        let mut now = shown();
        // what was drawn on request stays when more is drawn: "circle save", "circle print"
        let mut marks: Vec<Mark> = match now.take() {
            Some(s) if drawn && s.drawn && s.window == window => s.marks,
            _ => Vec::new(),
        };
        marks.extend(fresh);
        let extra = marks.len().saturating_sub(MOST);
        marks.drain(..extra);
        *now = Some(Shown { window, marks: marks.clone(), drawn, id });
        marks
    };
    draw(app, &marks);
    let control = (found.control && found.rects.len() == 1).then(|| found.rects[0].center());
    let later = app.clone();
    tokio::task::spawn_blocking(move || watch(&later, id, window, control, if drawn { DRAWN_FOR } else { POINT_FOR }));
    let r = found.rects[0];
    tracing::info!("[POINT] found by {}: {} mark(s), first {},{} {}x{} in {} ms", found.how, found.rects.len(), r.x, r.y, r.w, r.h, started.elapsed().as_millis());
    let (mw, mh) = crate::screen::primary_monitor_size().unwrap_or((1920, 1080));
    answer(&found, more, mw, mh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(text: &str) -> Option<(String, Option<String>, Style, Option<String>)> {
        match parse(text)? {
            Cmd::Mark { target, noun, style, app } => Some((target, noun, style, app)),
            Cmd::Clear => Some(("CLEAR".into(), None, Style::Ring, None)),
        }
    }

    #[test]
    fn questions_and_drawing_orders_are_understood() {
        use Style::*;
        for (said, target, noun, style, app) in [
            ("Where is the save button?", "save", Some("button"), Ring, None),
            ("where's the search bar", "search", Some("bar"), Ring, None),
            ("nexus, where is save", "save", None, Ring, None),
            ("can you show me where the settings icon is", "settings", Some("icon"), Ring, None),
            ("show me where the export button is please", "export", Some("button"), Ring, None),
            ("where is the total on the screen", "total", None, Ring, None),
            ("where is the settings button in chrome", "settings", Some("button"), Ring, Some("chrome")),
            ("where is the start button on the taskbar", "start", Some("button"), Ring, Some("taskbar")),
            ("where can I find the print option", "print", Some("option"), Ring, None),
            ("where do I click to change the password", "change the password", None, Ring, None),
            ("where do i sign in", "sign in", None, Ring, None),
            ("where does it say total amount", "total amount", Some("text"), Ring, None),
            ("I can't find the submit button", "submit", Some("button"), Ring, None),
            ("find the login button", "login", Some("button"), Ring, None),
            ("show me the reply button", "reply", Some("button"), Ring, None),
            ("point at the send button", "send", Some("button"), Arrow, None),
            ("point to file", "file", None, Arrow, None),
            ("circle the total", "total", None, Circle, None),
            ("highlight the word budget", "budget", Some("text"), Highlight, None),
            ("underline the title Quarterly Report", "quarterly report", Some("text"), Underline, None),
            ("draw a circle around the save button", "save", Some("button"), Circle, None),
            ("draw an arrow to print", "print", None, Arrow, None),
            ("draw an arrow pointing at the search box", "search", Some("box"), Arrow, None),
            ("put a box around the price", "price", None, Ring, None),
            ("draw a red box around the save button on the screen", "save", Some("button"), Ring, None),
            ("circle the save button and the print button", "save button and the print", Some("button"), Circle, None),
            ("where is the menu", "menu", Some("menu"), Ring, None),
        ] {
            let want = Some((target.to_string(), noun.map(str::to_string), style, app.map(str::to_string)));
            assert_eq!(m(said), want, "{said}");
        }
        for t in ["clear the marks", "remove the circle", "hide the arrow", "remove the arrows from the screen"] {
            assert_eq!(parse(t), Some(Cmd::Clear), "{t}");
        }
    }

    #[test]
    fn british_and_american_names_are_the_same_button() {
        // From the live run of 2026-12-28 on a laptop with English (India): Paint's "Colours", a shop's "Add to favourites".
        for (asked, name) in [
            ("colors", "Colours"), ("colours", "Colors"), ("add to favorites", "Add to favourites"), ("help center", "Help centre"),
            ("customize toolbar", "Customise toolbar"), ("organise", "Organize"), ("synchronization", "Synchronisation"), ("grayscale", "Greyscale"),
        ] {
            assert_eq!(rank(name, &Want::new(asked, Some("button"))), Some(EXACT), "{asked} / {name}");
        }
        for (asked, name) in [("rows", "Rise"), ("color", "Collar"), ("sizes", "Sides")] {
            assert_eq!(rank(name, &Want::new(asked, None)), None, "{asked} / {name}");
        }
    }

    #[test]
    fn other_requests_keep_their_own_feature() {
        for t in [
            "where is paris", "where is the charminar", "where is the nearest atm", "where is the nearest post box", "where is report.pdf", "where is my phone",
            "where is my resume", "where is pr 7", "where is mom", "where is room 204", "where is the coffee bar", "where is the football field", "where did i leave off",
            "where can i get coffee", "where can i buy medicine", "where was i", "find budget.xlsx", "find pr 7", "find my resume", "find me a restaurant",
            "show me my latest emails", "show me the pr list", "show me the history tab", "show numbers", "underline this", "highlight that", "highlight the selected text",
            "highlight line 3", "circle back to this tomorrow", "mark it as read", "mark the email as done", "point at the save button and click it", "draw on the screen",
            "draw an arrow on the screen", "add an arrow to the screen", "draw a circle on my screen", "what is a save button", "open the file menu", "click the save button",
            "clear the notifications", "remove the file", "delete the box folder", "where is the problem", "where is the money",
        ] {
            assert_eq!(parse(t), None, "{t}");
        }
    }

    fn el(name: &str, kind: &str, x: i32, y: i32) -> UiElement {
        UiElement { name: name.into(), kind: kind.into(), x, y, w: 80, h: 24 }
    }
    fn names(items: &[UiElement], target: &str, noun: Option<&str>) -> Vec<String> {
        pick(items, &Want::new(target, noun), INSIDE).1.into_iter().map(|e| e.name).collect()
    }

    #[test]
    fn the_right_control_wins() {
        let items = [
            el("Save As...", "MenuItem", 0, 0),
            el("&Save (Ctrl+S)", "Button", 100, 0),
            el("How to save money on groceries", "Hyperlink", 0, 100),
            el("Settings and more (Alt+F)", "Button", 900, 0),
            el("Address and search bar", "Edit", 200, 0),
            el("Search", "ComboBox", 300, 100),
            el("Log in", "Hyperlink", 500, 0),
            el("Five", "Button", 0, 300),
            el("Reload this page", "Button", 40, 0),
            el("Close", "Button", 1000, 0),
            el("Close tab", "Button", 700, 0),
        ];
        for (target, noun, want) in [
            ("save", Some("button"), "&Save (Ctrl+S)"),
            ("save as", None, "Save As..."),
            ("settings", Some("button"), "Settings and more (Alt+F)"),
            ("address", Some("bar"), "Address and search bar"),
            ("search", Some("bar"), "Search"),
            ("login", Some("button"), "Log in"),
            ("sign in", None, "Log in"),
            ("5", Some("button"), "Five"),
            ("refresh", Some("button"), "Reload this page"),
            ("x", Some("button"), "Close"),
            ("groceries", Some("link"), "How to save money on groceries"),
        ] {
            assert_eq!(names(&items, target, noun), [want], "{target} {noun:?}");
        }
        assert!(names(&items, "print", Some("button")).is_empty());
        assert!(names(&items, "sav", None).is_empty(), "half a word is no match");
    }

    #[test]
    fn equal_controls_are_all_shown_and_a_row_counts_once() {
        let mut row = el("Reply", "ListItem", 0, 100);
        row.w = 900;
        let items = [el("Reply", "Button", 10, 100), row, el("Reply", "Button", 10, 200), el("Reply", "Button", 12, 201)];
        assert_eq!(pick(&items, &Want::new("reply", None), INSIDE).1.len(), 2);
    }

    #[test]
    fn a_misheard_name_is_found_by_its_sound_and_short_ones_are_not_guessed() {
        let items = [el("Compose", "Button", 0, 0), el("Conditional formatting", "Button", 0, 50), el("Bold", "Button", 0, 90)];
        assert_eq!(sounds_like(&items, &Want::new("conditional for matting", None)).map(|e| e.name).as_deref(), Some("Conditional formatting"));
        assert_eq!(sounds_like(&items, &Want::new("ball", None)), None);
        assert_eq!(sounds_like(&items, &Want::new("purple banana", None)), None);
    }

    fn w(text: &str, x: f32) -> Word {
        Word { text: text.into(), x, y: 10.0, w: text.len() as f32 * 8.0, h: 16.0 }
    }

    #[test]
    fn text_is_found_as_a_label_before_a_part_of_a_line() {
        let lines = vec![
            vec![w("Total", 0.0), w("amount:", 48.0), w("$40", 110.0)],
            vec![w("Total", 0.0), w("Export", 200.0)],
            vec![w("The", 0.0), w("export", 30.0), w("failed", 84.0)],
        ];
        let find = |t: &str| written(&lines, &Want::new(t, Some("text")));
        assert_eq!(find("export"), [(EXACT, Rect { x: 200, y: 10, w: 48, h: 16 })]);
        assert_eq!(find("total amount"), [(INSIDE, Rect { x: 0, y: 10, w: 104, h: 16 })]);
        assert_eq!(find("total").len(), 1);
        assert!(find("port").is_empty());
        // an icon read as "ii" before the label
        assert_eq!(written(&[vec![w("ii", 0.0), w("Share", 20.0)]], &Want::new("share", None))[0].0, EXACT);
    }

    #[test]
    fn the_answer_says_where_and_admits_a_guess() {
        let at = |x, y| Rect { x, y, w: 20, h: 20 };
        let mut f = Found { rects: vec![at(1800, 5)], name: None, guess: false, taskbar: false, control: true, grey: true, how: "control" };
        assert_eq!(answer(&f, 0, 1920, 1080), "At the top right, greyed out right now, sir.");
        f.grey = false;
        assert_eq!(answer(&f, 0, 1920, 1080), "At the top right, sir.");
        f.name = Some("Settings and more".into());
        assert_eq!(answer(&f, 0, 1920, 1080), "Settings and more, at the top right, sir.");
        f.taskbar = true;
        assert_eq!(answer(&f, 0, 1920, 1080), "Settings and more, on the taskbar, sir.");
        f.guess = true;
        assert!(answer(&f, 0, 1920, 1080).contains("not certain"));
        f.rects = vec![at(0, 0), at(50, 0)];
        assert_eq!(answer(&f, 0, 1920, 1080), "I see 2 of them, sir. I marked them all.");
        assert_eq!(answer(&f, 3, 1920, 1080), "I see 5 of them, sir. I marked the first 2.");
        assert_eq!(place(&at(950, 530), 1920, 1080), "in the middle");
    }

    #[test]
    fn a_heading_over_two_lines_is_one_label() {
        let big = |text: &str, x: f32, y: f32| Word { text: text.into(), x, y, w: 200.0, h: 60.0 };
        let small = |text: &str, x: f32, y: f32| Word { text: text.into(), x, y, w: 60.0, h: 20.0 };
        let lines = vec![vec![big("Winter", 80.0, 290.0), small("Search", 460.0, 340.0)], vec![big("jacket", 78.0, 388.0)], vec![small("jacket", 80.0, 560.0)]];
        let find = |t: &str| written(&lines, &Want::new(t, Some("text")));
        assert_eq!(find("winter jacket"), [(EXACT, Rect { x: 78, y: 290, w: 202, h: 158 })]);
        assert!(find("search jacket").is_empty(), "small text beside a large heading does not go on in it");
        assert!(find("winter coat").is_empty());
        // three lines in the middle of a card
        let card = vec![vec![small("Terms", 100.0, 0.0)], vec![small("and", 98.0, 24.0)], vec![small("conditions", 102.0, 48.0), small("apply", 166.0, 48.0)]];
        assert_eq!(written(&card, &Want::new("terms and conditions", None)), [(INSIDE, Rect { x: 98, y: 0, w: 64, h: 68 })]);
    }

    #[test]
    fn the_own_name_beats_another_name_and_what_is_out_of_view_is_said() {
        let want = Want::new("start", Some("button"));
        assert!(!by_own_words("WINDOWS", &want));
        assert!(by_own_words("Start", &want));
        assert!(by_own_words("Search products", &Want::new("search", Some("bar"))));
        let page = Rect { x: 0, y: 0, w: 1300, h: 860 };
        assert!(out_of_view(&el("Terms", "Hyperlink", 200, 1404), &page).contains("further down"));
        assert!(out_of_view(&el("Terms", "Hyperlink", 200, -90), &page).contains("further up"));
        assert!(out_of_view(&el("Bold", "Button", 200, 100), &page).contains("folded away"));
    }

    #[test]
    fn the_app_asked_about_is_recognised() {
        assert!(is_app("chrome", "chrome.exe", "Inbox - Google Chrome"));
        assert!(is_app("vs code", "Code.exe", "main.rs - Visual Studio Code"));
        assert!(is_app("youtube", "msedge.exe", "Music - YouTube - Microsoft Edge"));
        assert!(!is_app("excel", "notepad.exe", "Untitled - Notepad"));
    }
}
