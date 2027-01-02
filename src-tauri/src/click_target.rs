//! "Click the blue button next to search", "tick the second box", "that one below": which control is meant.
//!
//! Two steps. `parse` says whether a sentence asks for a control at all, and what to do with it. `choose` reads the rest
//! against what is really in the window (`control_tree`), because only the window can say whether "next" is a button
//! called Next or a direction. When two controls fit equally well the answer is both, and NEXUS asks. It never takes the
//! first of two.
//!
//! The ladder of names (the very name, one that begins with it, one that has it inside) and "nearest to what was named,
//! the same row first" are translated from Benson (`kenveroworks/benson` at `164366f`,
//! `windows/src/Benson.Core/Brain/TargetResolver.cs`, MIT, Copyright (c) 2026 Kenvero; see THIRD_PARTY_NOTICES.md). The
//! grammar, places, counting, colours and "that one" are NEXUS's own.

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::control_tree::{Area, Color, Control, NameFrom, Reading, Role};

/// The intent label; the slots are a `Request`.
pub const LABEL: &str = "system_click_target";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Act {
    Press,
    Double,
    Right,
    /// Bring it into view, press nothing.
    Show,
    Tick { on: bool },
    /// Take `option` from the list that is the target; without a target, wherever such an option is.
    Choose { option: String },
    Fill { text: String },
    Drag { to: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    #[serde(flatten)]
    pub act: Act,
    /// What was said about the control, in the owner's words.
    pub target: String,
}

// ── words ───────────────────────────────────────────────────────────────────

/// A name as it is compared: lower case words, without the shortcut and the "&" programs put into it.
pub fn words_of(name: &str) -> Vec<String> {
    static SHORTCUT: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\s*\(?\b(?:ctrl|alt|shift|win|windows)\s*\+\s*[^)\s]+\)?|\s*\((?:f\d{1,2}|esc|del|enter)\)|\s+-\s+\d+ running windows?.*$|\s+pinned$").expect("shortcut")
    });
    const DIGITS: &[&str] = &["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    let lower = name.to_lowercase();
    let plain = if lower.contains('+') || lower.contains('(') || lower.contains(" pinned") || lower.contains(" running window") {
        SHORTCUT.replace_all(&lower, "").into_owned()
    } else {
        lower
    };
    plain
        .replace(" & ", " and ")
        .replace('&', "")
        .replace(['\'', '\u{2019}'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| DIGITS.iter().position(|d| *d == w).map_or_else(|| one_spelling(w), |n| n.to_string()))
        .collect()
}

/// British and American spelling made the same: Windows says "Colours" in India and Britain, speech to text writes
/// "colors". Only for comparing, so the result need not be a word ("rise" becomes "rize" on both sides). Pure.
pub(crate) fn one_spelling(word: &str) -> String {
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
pub const SAME: &[&[&str]] = &[
    &["settings", "options", "preferences", "gear", "settings and more"],
    &["sign in", "log in"],
    &["sign out", "log out"],
    &["close", "x", "cross"],
    &["menu", "main menu", "application menu", "three dots", "3 dots", "hamburger", "hamburger menu", "more options", "more", "settings and more"],
    &["address bar", "url bar", "address and search bar", "search or enter web address", "address field", "url"],
    &["search", "search box", "search field", "find"],
    &["refresh", "reload"],
    &["profile", "account", "my account", "profile picture"],
    &["maximize", "restore"],
    &["trash", "bin", "recycle bin", "delete"],
    &["wifi", "network", "internet"],
    &["sound", "volume", "speaker", "speakers"],
    &["start", "start menu", "windows"],
    &["back", "go back"],
    &["plus", "add", "new"],
    &["mic", "microphone"],
];

// ── the grammar of a target ─────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rel {
    NextTo,
    LeftOf,
    RightOf,
    Above,
    Below,
    /// Belongs to it: in its row, on its card, or it stands in the name.
    For,
    /// In a part of the window that has this name.
    In,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nth {
    From(usize),
    /// 1 is the last one.
    Back(usize),
}

/// Which part of the window: left/right and top/bottom, -1, 0 (not said) or 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Corner {
    x: i8,
    y: i8,
    middle: bool,
}

#[derive(Debug, Clone, Default)]
struct Want {
    label: Vec<String>,
    noun: Option<&'static str>,
    color: Option<Color>,
    nth: Option<Nth>,
    rel: Vec<(Rel, String)>,
    corner: Option<Corner>,
    /// "That one": something like what was pressed last.
    like_last: bool,
    /// The label is all that was said, with the word for a kind in it ("search products").
    whole: bool,
    /// How much was left out to read it this way.
    lost: i32,
}

/// The words for kinds of controls: what is meant, then what people also call so.
const NOUNS: &[(&str, &[Role], &[Role])] = &[
    ("button", &[Role::Button], &[Role::Link, Role::Tab, Role::Menu, Role::Drop, Role::Switch, Role::Check, Role::Image, Role::Radio, Role::Item]),
    ("icon", &[Role::Button, Role::Image], &[Role::Link, Role::Item, Role::Tab, Role::Menu]),
    ("link", &[Role::Link], &[Role::Button, Role::Item, Role::Text]),
    ("tab", &[Role::Tab], &[Role::Link, Role::Radio, Role::Button, Role::Item]),
    ("checkbox", &[Role::Check], &[Role::Switch]),
    ("switch", &[Role::Switch], &[Role::Check, Role::Button]),
    ("radio", &[Role::Radio], &[Role::Check]),
    ("option", &[Role::Radio, Role::Menu, Role::Item, Role::Check], &[Role::Button, Role::Link, Role::Tab, Role::Switch, Role::Drop]),
    ("menu", &[Role::Menu, Role::Drop], &[Role::Button, Role::Item, Role::Tab]),
    ("list", &[Role::Drop], &[Role::Button, Role::Menu, Role::Item]),
    ("field", &[Role::Field], &[Role::Drop, Role::Date]),
    ("box", &[Role::Field, Role::Check], &[Role::Drop, Role::Date]),
    ("slider", &[Role::Slider], &[]),
    ("date", &[Role::Date], &[Role::Field, Role::Button]),
    ("row", &[Role::Row, Role::Item], &[]),
    ("column", &[Role::Header], &[Role::Cell]),
    ("picture", &[Role::Image], &[Role::Link, Role::Button, Role::Item]),
    // what stands in a list
    ("entry", &[Role::Item, Role::Row], &[Role::Link, Role::Button, Role::Cell]),
    ("text", &[Role::Text], &[Role::Link, Role::Button]),
    ("thing", &[], &[]),
];

/// The spoken words for them, the longest first.
const SPOKEN: &[(&str, &str)] = &[
    ("drop down menu", "list"), ("dropdown menu", "list"), ("drop down list", "list"), ("dropdown list", "list"), ("drop down", "list"), ("dropdown", "list"), ("combo box", "list"), ("list box", "list"), ("list", "list"),
    ("toggle switch", "switch"), ("toggle button", "switch"), ("toggle", "switch"), ("switch", "switch"), ("slider", "slider"),
    ("radio button", "radio"), ("push button", "button"), ("menu item", "menu"), ("menu entry", "menu"), ("menu option", "menu"), ("menu", "menu"),
    ("check box", "checkbox"), ("checkbox", "checkbox"), ("tick box", "checkbox"), ("tickbox", "checkbox"),
    ("text field", "field"), ("text box", "field"), ("textbox", "field"), ("input field", "field"), ("input box", "field"), ("entry field", "field"), ("search bar", "field"), ("field", "field"), ("input", "field"), ("bar", "field"),
    ("date picker", "date"), ("date field", "date"),
    ("button", "button"), ("btn", "button"), ("key", "button"), ("icon", "icon"), ("symbol", "icon"), ("logo", "icon"),
    ("hyperlink", "link"), ("link", "link"), ("tab", "tab"), ("option", "option"), ("choice", "option"),
    ("table row", "row"), ("row", "row"), ("line", "row"), ("column header", "column"), ("column", "column"),
    ("picture", "picture"), ("image", "picture"), ("photo", "picture"), ("thumbnail", "picture"),
    ("search result", "entry"), ("result", "entry"), ("list item", "entry"), ("item", "entry"), ("entry", "entry"), ("email", "entry"), ("mail", "entry"), ("message", "entry"), ("chat", "entry"),
    ("conversation", "entry"), ("contact", "entry"), ("video", "entry"), ("song", "entry"), ("track", "entry"), ("product", "entry"), ("file", "entry"), ("folder", "entry"), ("post", "entry"), ("comment", "entry"),
    ("notification", "entry"), ("article", "entry"), ("event", "entry"), ("meeting", "entry"),
    ("box", "box"), ("text", "text"), ("word", "text"), ("words", "text"), ("heading", "text"),
    ("control", "thing"), ("thing", "thing"), ("one", "thing"), ("element", "thing"),
];

fn roles(noun: &str) -> (&'static [Role], &'static [Role]) {
    NOUNS.iter().find(|(n, _, _)| *n == noun).map_or((&[], &[]), |(_, a, b)| (a, b))
}

/// The kind of control a phrase ends with, and the phrase without it.
fn noun_at_end(phrase: &str) -> Option<(&'static str, &str)> {
    nouns_at_end(phrase).next()
}

/// Every way to split it: "holiday list box" is a list box, and a box for the holiday list.
fn nouns_at_end(phrase: &str) -> impl Iterator<Item = (&'static str, &str)> {
    SPOKEN.iter().filter_map(move |(said, noun)| {
        for with in [*said, &format!("{said}s"), &format!("{said}es")] {
            if let Some(rest) = phrase.strip_suffix(with) {
                if rest.is_empty() || rest.ends_with(' ') {
                    return Some((*noun, rest.trim_end()));
                }
            }
        }
        None
    })
}

/// "the button save", "tab settings": the kind in front.
fn noun_in_front(phrase: &str) -> Option<(&'static str, &str)> {
    SPOKEN.iter().filter(|(s, n)| matches!(*s, "entry" | "item" | "column header" | "column" | "row") || !matches!(*n, "entry" | "thing" | "picture" | "row" | "column")).find_map(|(said, noun)| {
        let rest = phrase.strip_prefix(said)?.strip_prefix(' ')?;
        (!rest.is_empty()).then_some((*noun, rest))
    })
}

const COLORS: &[(&str, Color)] = &[
    ("red", Color::Red), ("orange", Color::Orange), ("yellow", Color::Yellow), ("golden", Color::Yellow), ("green", Color::Green), ("blue", Color::Blue), ("purple", Color::Purple), ("violet", Color::Purple),
    ("pink", Color::Pink), ("brown", Color::Brown), ("black", Color::Black), ("gray", Color::Gray), ("grey", Color::Gray), ("white", Color::White),
];

fn color_word(w: &str) -> Option<Color> {
    COLORS.iter().find(|(n, _)| *n == w).map(|(_, c)| *c)
}

/// Does the request name a colour? Only then is a picture of the window taken.
pub fn names_a_color(target: &str) -> bool {
    target.split(' ').any(|w| color_word(w).is_some())
}

const ORDINALS: &[&str] = &["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth"];

/// The number a phrase begins with ("second reply", "3rd", "last but one", "very first"), and the rest.
fn nth_in_front(phrase: &str) -> Option<(Nth, &str)> {
    let p = phrase.strip_prefix("very ").unwrap_or(phrase);
    for (said, n) in [("second to last", 2), ("second last", 2), ("last but one", 2), ("third last", 3), ("third to last", 3), ("last", 1), ("final", 1), ("bottom most", 1)] {
        if let Some(rest) = p.strip_prefix(said).filter(|r| r.is_empty() || r.starts_with(' ')) {
            return Some((Nth::Back(n), rest.trim_start()));
        }
    }
    let (first, rest) = p.split_once(' ').unwrap_or((p, ""));
    if let Some(n) = ORDINALS.iter().position(|o| *o == first) {
        return Some((Nth::From(n + 1), rest));
    }
    let n = ["st", "nd", "rd", "th"].iter().find_map(|e| first.strip_suffix(e))?.parse::<usize>().ok()?;
    (1..=60).contains(&n).then_some((Nth::From(n), rest))
}

/// "option 3", "link number two": the number behind the kind.
fn nth_behind(phrase: &str) -> Option<(Nth, &str)> {
    let (rest, last) = phrase.rsplit_once(' ')?;
    let n = last.parse::<usize>().ok().or_else(|| ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"].iter().position(|w| *w == last).map(|n| n + 1))?;
    let rest = rest.strip_suffix(" number").or_else(|| rest.strip_suffix(" no")).unwrap_or(rest);
    let (_, before) = noun_at_end(rest)?;
    (before.is_empty() && (1..=60).contains(&n)).then_some((Nth::From(n), rest))
}

fn article(s: &str) -> &str {
    let mut t = s.trim();
    while let Some(r) = ["the ", "a ", "an ", "this ", "that ", "these ", "those ", "just ", "on "].iter().find_map(|p| t.strip_prefix(p)) {
        t = r.trim_start();
    }
    t
}

/// The words that say where, the longest first.
const RELATIONS: &[(&str, Rel)] = &[
    ("on the left hand side of", Rel::LeftOf), ("on the right hand side of", Rel::RightOf), ("on the left side of", Rel::LeftOf), ("on the right side of", Rel::RightOf),
    ("to the left of", Rel::LeftOf), ("to the right of", Rel::RightOf), ("on the left of", Rel::LeftOf), ("on the right of", Rel::RightOf), ("left of", Rel::LeftOf), ("right of", Rel::RightOf),
    ("in the same row as", Rel::For), ("in the same line as", Rel::For), ("in the row of", Rel::For), ("in the row with", Rel::For), ("in the row for", Rel::For), ("in the line of", Rel::For), ("in the line with", Rel::For),
    ("right next to", Rel::NextTo), ("just next to", Rel::NextTo), ("next to", Rel::NextTo), ("right beside", Rel::NextTo), ("beside", Rel::NextTo), ("besides", Rel::NextTo), ("close to", Rel::NextTo), ("near to", Rel::NextTo), ("near", Rel::NextTo),
    ("adjacent to", Rel::NextTo), ("alongside", Rel::NextTo), ("by the side of", Rel::NextTo),
    ("on top of", Rel::Above), ("right above", Rel::Above), ("just above", Rel::Above), ("directly above", Rel::Above), ("above", Rel::Above), ("over", Rel::Above),
    ("right below", Rel::Below), ("just below", Rel::Below), ("directly below", Rel::Below), ("below", Rel::Below), ("right under", Rel::Below), ("just under", Rel::Below), ("underneath", Rel::Below), ("under", Rel::Below), ("beneath", Rel::Below),
    ("belonging to", Rel::For), ("that belongs to", Rel::For), ("for", Rel::For), ("of", Rel::For), ("from", Rel::For), ("by", Rel::For), ("to", Rel::For), ("with", Rel::For), ("about", Rel::For),
    ("inside", Rel::In), ("within", Rel::In), ("in", Rel::In), ("on", Rel::In), ("at", Rel::In),
];

/// "on the left", "in the top right corner", "at the bottom of the page".
fn corner(phrase: &str) -> Option<(Corner, &str)> {
    static CORNER: Lazy<Regex> = Lazy::new(|| {
        Regex::new(concat!(
            r"(?:^| )(?:on|in|at|to|near) the (?:very )?(?:(upper|top|lower|bottom)(?: |-)?(left|right)?|(left|right)(?: |-)?(top|bottom)?|(middle|center))",
            r"(?: hand)?(?: (?:side|corner|edge|part|half))?(?: (?:of|on|in) (?:the |this |my )?(?:screen|page|window|app|site|dialog|form))?$"
        ))
        .expect("corner")
    });
    let c = CORNER.captures(phrase)?;
    let g = |n: usize| c.get(n).map(|m| m.as_str());
    let y = match g(1).or(g(4)) {
        Some("upper" | "top") => -1,
        Some(_) => 1,
        None => 0,
    };
    let x = match g(2).or(g(3)) {
        Some("left") => -1,
        Some(_) => 1,
        None => 0,
    };
    Some((Corner { x, y, middle: g(5).is_some() }, phrase[..c.get(0)?.start()].trim_end()))
}

/// The other order: "the top right button", "the bottom link".
fn corner_in_front(phrase: &str) -> Option<(Corner, &str)> {
    static FRONT: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(upper|top|lower|bottom)(?: |-)?(left|right)?(?: |-)?(?:most |corner )?\b|^(left|right)(?: |-)?(?:most|hand)? ?\b").expect("front"));
    let c = FRONT.captures(phrase)?;
    let g = |n: usize| c.get(n).map(|m| m.as_str());
    let y = g(1).map_or(0, |v| if matches!(v, "upper" | "top") { -1 } else { 1 });
    let x = g(2).or(g(3)).map_or(0, |v| if v == "left" { -1 } else { 1 });
    let rest = phrase[c.get(0)?.end()..].trim_start();
    (!rest.is_empty()).then_some((Corner { x, y, middle: false }, rest))
}

/// Every way to read a phrase, the plainest first. The window decides which one is meant.
fn ways(phrase: &str) -> Vec<Want> {
    let p = article(phrase);
    let mut out = vec![Want { label: words_of(p), ..Want::default() }];
    head(p, &mut out, &Want::default());
    // "the button that says save", "the tab called history"
    static SAYS: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"^(.*?)\b(?:where it says|where it reads|where you see|it says|that says|which says|that is called|which is called|saying|called|named|labeled|labelled|with the text|with the name|with the words?|with the label|that reads|marked|titled) (.+)$").expect("says")
    });
    if let Some(c) = SAYS.captures(p) {
        let mut inner = Vec::new();
        head(c[1].trim(), &mut inner, &Want::default());
        let label = words_of(article(&c[2]));
        for mut w in inner {
            if w.label.is_empty() {
                w.label = label.clone();
                out.push(w);
            }
        }
        out.push(Want { label, ..Want::default() });
    }
    // where it is
    if let Some((at, rest)) = corner(p) {
        head(rest, &mut out, &Want { corner: Some(at), ..Want::default() });
        placed(rest, &mut out, &Want { corner: Some(at), ..Want::default() });
    }
    if let Some((at, rest)) = corner_in_front(p) {
        head(rest, &mut out, &Want { corner: Some(at), ..Want::default() });
    }
    placed(p, &mut out, &Want::default());
    // "anna's reply button"
    if let Some((who, rest)) = p.split_once("'s ").filter(|(who, _)| who.split(' ').count() <= 4) {
        head(rest, &mut out, &Want { rel: vec![(Rel::For, who.to_string())], ..Want::default() });
    }
    out
}

/// Splits at each word that says where.
fn placed(p: &str, out: &mut Vec<Want>, with: &Want) {
    let padded = format!("{p} ");
    let mut taken: Vec<(usize, usize)> = Vec::new();
    for (said, rel) in RELATIONS {
        let mut from = 0;
        while let Some(at) = padded[from..].find(said).map(|i| i + from) {
            let end = at + said.len();
            from = end;
            let whole = (at == 0 || padded.as_bytes()[at - 1] == b' ') && padded.as_bytes().get(end) == Some(&b' ');
            if !whole || taken.iter().any(|(a, b)| at < *b && end > *a) {
                continue;
            }
            taken.push((at, end));
            let (front, anchor) = (padded[..at].trim(), padded[end..].trim());
            let mut w = with.clone();
            w.rel.push((*rel, anchor.to_string()));
            // "the one below": below what was pressed last
            let one = matches!(front, "" | "one" | "it" | "that" | "this" | "that one" | "this one");
            if one && (anchor.is_empty() || !with.rel.is_empty()) || one && matches!(rel, Rel::NextTo | Rel::LeftOf | Rel::RightOf | Rel::Above | Rel::Below | Rel::For | Rel::In) {
                w.like_last = true;
                out.push(w);
                continue;
            }
            if anchor.is_empty() && matches!(rel, Rel::For | Rel::In) {
                continue;
            }
            head(front, out, &w);
        }
    }
}

/// What stands before the "where": a number, a colour, the name and the kind.
fn head(p: &str, out: &mut Vec<Want>, with: &Want) {
    let mut w = with.clone();
    let mut p = article(p);
    // "the button 7" of a calculator is called so
    if nth_in_front(p).is_none() && nth_behind(p).is_some() {
        named(p, out, &w);
    }
    if let Some((n, rest)) = nth_in_front(p).or_else(|| nth_behind(p)) {
        w.nth = Some(n);
        p = article(rest);
    }
    let plain = p;
    let first = p.split(' ').next().unwrap_or("");
    let light = matches!(first, "light" | "dark" | "bright");
    let colored = if light { p.split_once(' ').map_or("", |(_, r)| r) } else { p };
    if let Some(c) = colored.split(' ').next().and_then(color_word) {
        let mut c_way = w.clone();
        c_way.color = Some(c);
        let rest = article(colored.split_once(' ').map_or("", |(_, r)| r));
        named(rest, out, &c_way);
    }
    named(plain, out, &w);
}

fn named(p: &str, out: &mut Vec<Want>, with: &Want) {
    // "my files" may be a name, "my inbox" is Inbox; "the small arrow" is an arrow
    if let Some(rest) = ["my ", "your ", "small ", "little ", "big ", "large ", "tiny "].iter().find_map(|w| p.strip_prefix(w)) {
        named(rest, out, &Want { lost: with.lost + 4, ..with.clone() });
    }
    let mut push = |noun: Option<&'static str>, label: &str| {
        let w = Want { noun, label: words_of(label), whole: noun.is_none() && (noun_at_end(label).is_some() || noun_in_front(label).is_some()), ..with.clone() };
        let says_something = !w.label.is_empty() || w.noun.is_some() || w.nth.is_some() || w.color.is_some();
        if says_something {
            out.push(w);
        }
    };
    if let Some((noun, rest)) = noun_at_end(p) {
        // "the close button" and also something called "Close button"
        push(Some(noun), rest);
        if rest.is_empty() {
            return;
        }
        for (other, more) in nouns_at_end(p).filter(|(n, r)| *n != noun && !r.is_empty()) {
            push(Some(other), more);
        }
    }
    if let Some((noun, rest)) = noun_in_front(p) {
        push(Some(noun), rest);
    }
    push(None, p);
}

// ── how well a name fits ────────────────────────────────────────────────────

const SAME_NAME: i32 = 100;
/// Below `BEGINS`: a link that is called Bin comes before a button that means the same.
const OTHER_NAME: i32 = 78;
const BEGINS: i32 = 80;
const INSIDE: i32 = 72;
const ALL_WORDS: i32 = 64;
/// Below this NEXUS asks first, even when only one fits.
const SURE: i32 = 60;
const PART_OF_ASKED: i32 = 50;

/// Words a program adds to a name that change nothing about which one it is.
fn is_state(w: &str) -> bool {
    w.chars().all(|c| c.is_ascii_digit())
        || matches!(w, "unread" | "new" | "selected" | "pinned" | "tab" | "button" | "link" | "checked" | "unchecked" | "expanded" | "collapsed" | "active" | "current" | "required" | "submenu" | "menu" | "item" | "items" | "message" | "messages" | "notification" | "notifications" | "edited" | "optional" | "of" | "has" | "popup")
}

fn plural_of(a: &str, b: &str) -> bool {
    a.len() > 2 && b.strip_prefix(a).is_some_and(|r| r == "s" || r == "es")
}

fn holds(name: &[String], part: &[String]) -> bool {
    !part.is_empty() && name.len() >= part.len() && name.windows(part.len()).any(|w| w == part)
}

fn begins(name: &[String], part: &[String]) -> bool {
    !part.is_empty() && name.len() > part.len() && name[..part.len()] == *part
}

/// How well a name answers to the words asked for; 0 is not at all.
fn fit(name: &[String], label: &[String]) -> i32 {
    if name.is_empty() || label.is_empty() {
        return 0;
    }
    if name == label || name.concat() == label.concat() {
        return SAME_NAME;
    }
    // "7" is not the 7 in "10:07" or in "7 of 12"
    if label.len() == 1 && label[0].chars().all(|c| c.is_ascii_digit()) {
        return if name.len() <= 4 && holds(name, label) { INSIDE } else { 0 };
    }
    if name.len() == label.len() && name.iter().zip(label).all(|(a, b)| a == b || plural_of(a, b) || plural_of(b, a)) {
        return SAME_NAME - 3;
    }
    if begins(name, label) {
        let rest = &name[label.len()..];
        if rest.len() <= 3 && rest.iter().all(|w| is_state(w)) {
            return SAME_NAME - 2;
        }
        return if name.len() <= label.len() + 8 { BEGINS } else { INSIDE };
    }
    if name.len() > label.len() && name[name.len() - label.len()..] == *label && name[..name.len() - label.len()].iter().all(|w| is_state(w)) {
        return SAME_NAME - 2;
    }
    if name.len() <= 40 && holds(name, label) {
        return INSIDE;
    }
    if label.len() >= 2 && label.iter().all(|w| name.contains(w)) {
        return ALL_WORDS;
    }
    0
}

/// The other names of the same button.
fn other_names(label: &[String]) -> Vec<Vec<String>> {
    let said = label.concat();
    SAME.iter()
        .filter(|g| g.iter().any(|n| words_of(n).concat() == said))
        .flat_map(|g| g.iter().map(|n| words_of(n)))
        .filter(|w| w.concat() != said)
        .collect()
}

struct Label {
    words: Vec<String>,
    other: Vec<Vec<String>>,
}

impl Label {
    fn new(words: &[String]) -> Self {
        Self { words: words.to_vec(), other: other_names(words) }
    }
    fn fits(&self, name: &str) -> i32 {
        let n = words_of(name);
        let own = fit(&n, &self.words);
        if own >= BEGINS || self.other.is_empty() {
            return own;
        }
        let whole = n.concat();
        if self.other.iter().any(|o| o.concat() == whole) {
            return OTHER_NAME;
        }
        own
    }
    fn control(&self, c: &Control) -> i32 {
        let mut best = match self.fits(&c.name) {
            0 => 0,
            f if c.from >= NameFrom::Id => f - 6,
            f => f,
        };
        for a in &c.also {
            let f = self.fits(a);
            if f >= INSIDE {
                best = best.max(f - 5);
            }
        }
        // a field is known by what it shows while it is empty, a drop-down by what is chosen
        if let (Role::Field | Role::Drop, Some(v)) = (c.role, &c.value) {
            let f = self.fits(v);
            if f >= SAME_NAME - 3 {
                best = best.max(f - 8);
            }
        }
        best
    }
}

// ── choosing ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hit {
    Control(usize),
    Words(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    One(Hit),
    /// Two or more fit equally well.
    Ask(Vec<Hit>),
    /// One fits, but not well enough to press without asking.
    Unsure(Hit),
    /// It is there and greyed out.
    Grey(usize),
    /// It is there and out of view: scroll to it first.
    Away(usize),
    /// Nothing fits; names that share a word with what was asked for.
    Nothing(Vec<String>),
}

/// What NEXUS knows besides the window.
#[derive(Debug, Clone, Default)]
pub struct Before {
    /// Where the control is that was pressed or shown last.
    pub last: Option<(Area, Option<Role>, String)>,
    pub mouse: Option<(i32, i32)>,
}

impl Reading {
    pub fn area_of(&self, h: Hit) -> Area {
        match h {
            Hit::Control(i) => self.controls[i].area,
            Hit::Words(i) => self.words[i].area,
        }
    }
    pub fn name_of(&self, h: Hit) -> &str {
        match h {
            Hit::Control(i) => &self.controls[i].name,
            Hit::Words(i) => &self.words[i].text,
        }
    }
    fn row_of(&self, h: Hit) -> Option<usize> {
        match h {
            Hit::Control(i) => self.controls[i].row.or_else(|| matches!(self.controls[i].role, Role::Item | Role::Row).then_some(self.controls[i].at)),
            Hit::Words(i) => self.words[i].row,
        }
    }
}

/// Does a request like this ever mean a control of this role?
fn may_be(act: &Act, c: &Control) -> bool {
    match act {
        Act::Fill { .. } => matches!(c.role, Role::Field | Role::Drop | Role::Date),
        Act::Tick { .. } => matches!(c.role, Role::Check | Role::Switch | Role::Radio | Role::Menu | Role::Button) && (c.on.is_some() || c.role != Role::Button),
        _ => c.role != Role::Text,
    }
}

/// The control the words mean.
pub fn choose(request: &Request, r: &Reading, before: &Before) -> Choice {
    pick(&request.target, &request.act, r, before)
}

/// The same for the place where a drag ends.
pub fn choose_place(target: &str, r: &Reading, before: &Before) -> Choice {
    pick(target, &Act::Drag { to: String::new() }, r, before)
}

fn pick(target: &str, act: &Act, r: &Reading, before: &Before) -> Choice {
    let mut best: Option<(i32, Choice)> = None;
    for want in ways(target) {
        let Some((score, choice)) = follow(&want, act, r, before) else { continue };
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, choice));
        }
    }
    match best {
        Some((score, Choice::One(h))) if score < SURE => Choice::Unsure(h),
        Some((_, c)) => c,
        None => by_sound(target, act, r).or_else(|| by_letters(target, act, r)).unwrap_or_else(|| Choice::Nothing(similar(target, r))),
    }
}

/// Names that share a word with what was asked for, for "I see Save as and Save all".
fn similar(target: &str, r: &Reading) -> Vec<String> {
    let asked = words_of(target);
    let mut out: Vec<(usize, &str)> = r
        .controls
        .iter()
        .filter(|c| c.in_view && c.role != Role::Text)
        .map(|c| (words_of(&c.name).iter().filter(|w| w.len() > 2 && asked.contains(w)).count(), c.name.as_str()))
        .filter(|(n, _)| *n > 0)
        .collect();
    out.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let mut names: Vec<String> = Vec::new();
    for (_, n) in out {
        if !names.iter().any(|m| m == n) && names.len() < 4 {
            names.push(n.to_string());
        }
    }
    names
}

/// A control whose name only sounds like what was heard. Speech to text writes "replay" for Reply. Never pressed without a
/// question unless nothing else is near and the sounds are almost the same.
fn by_sound(target: &str, act: &Act, r: &Reading) -> Option<Choice> {
    let mut ways = ways(target);
    ways.retain(|w| w.rel.is_empty() && w.corner.is_none() && w.nth.is_none() && !w.label.is_empty());
    let names: Vec<(usize, String)> =
        r.controls.iter().enumerate().filter(|(_, c)| c.in_view && c.enabled && !c.secret && may_be(act, c)).map(|(i, c)| (i, words_of(&c.name).join(" "))).filter(|(_, n)| !n.is_empty() && n.len() < 60).collect();
    let mut known: Vec<String> = names.iter().map(|(_, n)| n.clone()).collect();
    known.sort_unstable();
    known.dedup();
    let index = crate::sound_match::PhoneticIndex::new(known.iter().map(|n| (n.clone(), n.clone())));
    for w in ways.iter().rev() {
        let said = w.label.join(" ");
        let long = crate::sound_match::phrase_phones(&said).len();
        if long < 3 {
            continue;
        }
        let Some(hit) = index.nearest_with(&said, if long >= 6 { 0.24 } else { 0.2 }, 0.08) else { continue };
        let mut hits: Vec<Hit> = names.iter().filter(|(_, n)| *n == hit.group).map(|(i, _)| Hit::Control(*i)).collect();
        if let Some((want, _)) = w.noun.map(roles) {
            if hits.iter().any(|h| matches!(h, Hit::Control(i) if want.contains(&r.controls[*i].role))) {
                hits.retain(|h| matches!(h, Hit::Control(i) if want.contains(&r.controls[*i].role)));
            }
        }
        return Some(match hits.as_slice() {
            [one] if long >= 5 && hit.dist <= 0.1 => Choice::One(*one),
            [one] => Choice::Unsure(*one),
            _ => Choice::Ask(hits),
        });
    }
    None
}

/// How many letters have to change to make one word from the other.
fn letters_apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut before = i;
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let change = before + usize::from(x != *y);
            before = row[j + 1];
            row[j + 1] = change.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// The same words with a letter or two written differently ("shiping", "bill gate's"). Always asked about first.
fn by_letters(target: &str, act: &Act, r: &Reading) -> Option<Choice> {
    let near = |said: &[String], name: &[String]| {
        name.len() >= said.len()
            && name.len() <= said.len() + 2
            && said.iter().zip(name).all(|(a, b)| a == b || a.len() >= 5 && letters_apart(a, b) <= 1 + a.len() / 9)
    };
    for w in ways(target).iter().filter(|w| w.rel.is_empty() && w.corner.is_none() && w.nth.is_none() && !w.label.is_empty()).rev() {
        let mut hits: Vec<Hit> = Vec::new();
        for (i, c) in r.controls.iter().enumerate().filter(|(_, c)| c.enabled && !c.secret && may_be(act, c)) {
            if near(&w.label, &words_of(&c.name)) {
                hits.push(Hit::Control(i));
            }
        }
        match without_doubles(r, hits).as_slice() {
            [] => {}
            [one] => return Some(Choice::Unsure(*one)),
            more => return Some(Choice::Ask(more.to_vec())),
        }
    }
    None
}

fn gap(a: &Area, b: &Area) -> (i32, i32) {
    let dx = (b.x - a.right()).max(a.x - b.right()).max(0);
    let dy = (b.y - a.bottom()).max(a.y - b.bottom()).max(0);
    (dx, dy)
}

fn one_line(a: &Area, b: &Area) -> bool {
    let shared = a.bottom().min(b.bottom()) - a.y.max(b.y);
    shared * 2 >= a.h.min(b.h)
}

fn one_column(a: &Area, b: &Area) -> bool {
    (a.right().min(b.right()) - a.x.max(b.x)) * 3 > a.w.min(b.w)
}

/// How far something is in the direction asked for; `None` when it is not there at all.
fn away(rel: Rel, anchor: &Area, c: &Area, same_row: bool) -> Option<f64> {
    let (dx, dy) = gap(anchor, c);
    let (ax, ay) = anchor.center();
    let (cx, cy) = c.center();
    let (dx, dy) = (f64::from(dx), f64::from(dy));
    Some(match rel {
        Rel::NextTo => {
            let far = if one_line(anchor, c) { dx } else if one_column(anchor, c) { 30.0 + dy * 2.5 } else { 24.0 + 1.8 * dx.hypot(dy) };
            if same_row { far * 0.3 } else { far }
        }
        Rel::LeftOf if cx < ax && c.right() <= anchor.x + anchor.w / 2 => if one_line(anchor, c) { dx } else { 200.0 + 3.0 * dx.hypot(dy) },
        Rel::RightOf if cx > ax && c.x >= anchor.x + anchor.w / 2 => if one_line(anchor, c) { dx } else { 200.0 + 3.0 * dx.hypot(dy) },
        Rel::Above if cy < ay && c.bottom() <= anchor.y + anchor.h / 2 => if one_column(anchor, c) { dy } else { 120.0 + 2.0 * dx.hypot(dy) },
        Rel::Below if cy > ay && c.y >= anchor.y + anchor.h / 2 => if one_column(anchor, c) { dy } else { 120.0 + 2.0 * dx.hypot(dy) },
        _ => return None,
    })
}

/// Two that are about equally far away are both meant.
fn equally_far(nearest: f64, other: f64) -> bool {
    other <= nearest * 1.2 + 5.0
}

fn nearest(mut all: Vec<(f64, Hit)>) -> Vec<Hit> {
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(first) = all.first().map(|(d, _)| *d) else { return Vec::new() };
    all.into_iter().take_while(|(d, _)| equally_far(first, *d)).map(|(_, h)| h).collect()
}

/// Everything a phrase can stand for as a landmark, controls and plain words, only the best fitting.
fn landmarks(said: &str, r: &Reading, before: &Before) -> (i32, Vec<Hit>) {
    let said = article(said);
    let mut forms: Vec<(Option<&'static str>, Label)> = vec![(None, Label::new(&words_of(said)))];
    if let Some((noun, rest)) = noun_at_end(said) {
        if !rest.is_empty() {
            forms.push((Some(noun), Label::new(&words_of(rest))));
        }
    } else if let Some((noun, rest)) = noun_in_front(said) {
        forms.push((Some(noun), Label::new(&words_of(rest))));
    }
    let _ = before;
    let mut found: Vec<(i32, Hit)> = Vec::new();
    for (n, (noun, label)) in forms.iter().enumerate() {
        let (want, _) = noun.map_or((&[][..], &[][..]), roles);
        for (i, c) in r.controls.iter().enumerate().filter(|(_, c)| c.in_view) {
            let f = label.control(c);
            if f > 0 {
                let bonus = if want.contains(&c.role) { 6 } else { 0 };
                found.push((f + bonus - n as i32, Hit::Control(i)));
            }
        }
        for (i, w) in r.words.iter().enumerate().filter(|(_, w)| w.in_view) {
            let f = label.fits(&w.text);
            if f > 0 {
                found.push((f - n as i32 - if w.heading > 0 { 0 } else { 1 }, Hit::Words(i)));
            }
        }
    }
    let best = found.iter().map(|(f, _)| *f).max().unwrap_or(0);
    // words and the control they stand on count as one place
    (best, found.into_iter().filter(|(f, _)| *f >= best - 3).map(|(_, h)| h).collect())
}

fn is_last(said: &str) -> bool {
    matches!(said, "" | "it" | "that" | "this" | "that one" | "this one" | "them" | "the one" | "the last one" | "the mouse" | "the cursor" | "the pointer" | "my mouse" | "my cursor" | "here" | "there")
}

/// Names for parts of a window that no program writes on them.
fn in_part(said: &str, c: &Control, r: &Reading) -> Option<bool> {
    let has = |k: &[&str]| c.parts.iter().any(|p| k.contains(&p.as_str()));
    Some(match article(said).trim_end_matches(" area") {
        "toolbar" | "tool bar" | "ribbon" => has(&["ToolBar"]),
        "menu" | "context menu" | "popup" | "pop up" => has(&["Menu"]) || c.on_top && c.role == Role::Menu,
        "menu bar" | "menubar" => has(&["MenuBar"]),
        "title bar" => has(&["TitleBar"]),
        "status bar" => has(&["StatusBar"]),
        "list" => has(&["List", "Tree", "Table", "DataGrid"]),
        "table" => has(&["Table", "DataGrid"]) || matches!(c.role, Role::Row | Role::Cell),
        "dialog" | "dialog box" | "popup window" | "window" if r.dialog.is_some() => true,
        "sidebar" | "side bar" | "left sidebar" | "left menu" | "navigation" => c.area.center().0 < r.window.x + r.window.w * 3 / 10,
        "right sidebar" => c.area.center().0 > r.window.x + r.window.w * 7 / 10,
        "header" => c.area.center().1 < r.window.y + r.window.h / 6,
        "footer" => c.area.center().1 > r.window.y + r.window.h * 5 / 6,
        "screen" | "page" | "window" | "app" | "site" | "website" | "form" => true,
        _ => return None,
    })
}

/// Reading order: lines from the top, each from the left.
fn in_order(r: &Reading, hits: &mut [Hit]) {
    hits.sort_by_key(|h| r.area_of(*h).y);
    // lines are made one after another, or three things of slightly different height could each come "before" the next
    let mut start = 0;
    while start < hits.len() {
        let first = r.area_of(hits[start]);
        let mut end = start + 1;
        while end < hits.len() && one_line(&first, &r.area_of(hits[end])) {
            end += 1;
        }
        hits[start..end].sort_by_key(|h| r.area_of(*h).x);
        start = end;
    }
}

/// One way to read the request, held against the window: how well it fits, and what it gives.
fn follow(w: &Want, act: &Act, r: &Reading, before: &Before) -> Option<(i32, Choice)> {
    let (want, okay) = w.noun.map_or((&[][..], &[][..]), roles);
    let label = Label::new(&w.label);
    let bare = w.label.is_empty();
    if bare && w.noun.is_none() && w.nth.is_none() && w.color.is_none() && !w.like_last {
        return None;
    }
    // without a name something else has to say which one
    if bare && w.rel.is_empty() && w.nth.is_none() && w.color.is_none() && w.corner.is_none() && matches!(w.noun, None | Some("thing" | "entry" | "text")) {
        return None;
    }
    let mut fits: Vec<(i32, Hit)> = Vec::new();
    for (i, c) in r.controls.iter().enumerate() {
        if c.secret || !may_be(act, c) {
            continue;
        }
        let name = if bare { SAME_NAME - 10 } else { label.control(c) };
        if name == 0 {
            continue;
        }
        let kind = if w.noun.is_none() || w.noun == Some("thing") {
            // a box called "Search products" before a button called "Search"
            if w.whole && name >= SAME_NAME - 3 { 15 } else { 0 }
        } else if want.contains(&c.role) || c.twin.is_some_and(|t| want.contains(&t)) {
            30
        } else if okay.contains(&c.role) && !bare {
            10
        } else if bare && !(okay.contains(&c.role) && w.color.is_some()) || name < SAME_NAME - 10 {
            continue;
        } else {
            0
        };
        // a nameless kind ("the second button") never means the buttons of the title bar
        if bare && (c.in_title_bar() && w.rel.is_empty() || !c.in_view) {
            continue;
        }
        // a frame round half the window that its program calls a button
        if bare && c.name.is_empty() && c.area.size() * 8 > r.window.size() {
            continue;
        }
        fits.push((name + kind, Hit::Control(i)));
    }
    if !bare && !matches!(act, Act::Fill { .. } | Act::Tick { .. }) && matches!(w.noun, None | Some("text" | "link" | "button" | "option" | "entry" | "icon" | "menu" | "tab" | "picture")) {
        for (i, words) in r.words.iter().enumerate().filter(|(_, x)| x.in_view) {
            let f = label.fits(&words.text);
            // only words that are that name; a sentence that has them in it is no target
            if f >= SAME_NAME - 3 {
                fits.push((f - 26 + if w.noun == Some("text") { 50 } else { 0 }, Hit::Words(i)));
            }
        }
    }
    // the name was heard in part only: "subscribe channel" for Subscribe
    if fits.is_empty() && w.label.len() >= 2 && w.rel.is_empty() && w.corner.is_none() && w.nth.is_none() && w.color.is_none() {
        for (i, c) in r.controls.iter().enumerate().filter(|(_, c)| c.in_view && c.enabled && !c.secret && may_be(act, c)) {
            let n = words_of(&c.name);
            if !n.is_empty() && n.concat().len() >= 4 && n.len() < w.label.len() && n.len() * 2 >= w.label.len() && holds(&w.label, &n) {
                fits.push((PART_OF_ASKED, Hit::Control(i)));
            }
        }
    }
    // nothing else there: "the button in the top right corner" is the one that closes the window
    if bare && fits.is_empty() && w.corner.is_some() && w.rel.is_empty() {
        fits = title_buttons(r);
    }
    // "the third button" of a web page counts the page, not the browser around it
    if bare && (w.nth.is_some() || w.corner.is_some()) && w.rel.is_empty() {
        let on_page = |h: &Hit| control(r, *h).is_some_and(|c| c.parts.iter().any(|p| p == "Document"));
        if fits.iter().any(|(_, h)| on_page(h)) {
            fits.retain(|(_, h)| on_page(h));
        }
    }
    narrow(w, act, r, before, fits)
}

fn control(r: &Reading, h: Hit) -> Option<&Control> {
    match h {
        Hit::Control(i) => r.controls.get(i),
        Hit::Words(_) => None,
    }
}

fn narrow(w: &Want, act: &Act, r: &Reading, before: &Before, mut fits: Vec<(i32, Hit)>) -> Option<(i32, Choice)> {
    // colour first: it is seen at once
    if let Some(color) = w.color {
        fits.retain(|(_, h)| control(r, *h).is_some_and(|c| c.color == Some(color)));
    }
    let seen = |h: Hit| control(r, h).is_none_or(|c| c.in_view);
    let mut lost = w.lost;
    let places: Vec<&(Rel, String)> = w.rel.iter().collect();
    for (rel, said) in &places {
        fits.retain(|(_, h)| seen(*h));
        let last = is_last(said);
        if last && (*rel == Rel::In || *rel == Rel::For) {
            return None;
        }
        // the parts of a window nobody writes a name on
        if *rel == Rel::In && fits.iter().any(|(_, h)| control(r, *h).is_some_and(|c| in_part(said, c, r).is_some())) {
            fits.retain(|(_, h)| control(r, *h).is_some_and(|c| in_part(said, c, r) == Some(true)));
            continue;
        }
        let (sure, marks): (i32, Vec<(Area, Option<Hit>)>) = if last {
            let at = before.last.as_ref().map(|(a, _, _)| *a).or_else(|| before.mouse.map(|(x, y)| Area::new(x, y, 1, 1)))?;
            (SAME_NAME, vec![(at, None)])
        } else {
            let (sure, hits) = landmarks(said, r, before);
            (sure, hits.into_iter().map(|h| (r.area_of(h), Some(h))).collect())
        };
        if marks.is_empty() || sure < SURE {
            return None;
        }
        lost += (SAME_NAME - sure).max(0) / 4 + 2;
        // "that one below" after a Reply is the next Reply, after a tick box the next tick box
        if let (true, None, Some((area, Some(role), name))) = (w.like_last && last, w.noun, &before.last) {
            fits.retain(|(_, h)| r.area_of(*h) != *area);
            let there: Vec<(i32, Hit)> = fits.iter().copied().filter(|(_, h)| away(*rel, area, &r.area_of(*h), false).is_some() && (one_column(area, &r.area_of(*h)) || !matches!(rel, Rel::Above | Rel::Below))).collect();
            let alike: Vec<(i32, Hit)> = there.iter().copied().filter(|(_, h)| control(r, *h).is_some_and(|c| c.role == *role)).collect();
            let namesake: Vec<(i32, Hit)> = alike.iter().copied().filter(|(_, h)| !name.is_empty() && words_of(r.name_of(*h)) == words_of(name)).collect();
            if !namesake.is_empty() {
                fits = namesake;
            } else if !alike.is_empty() {
                fits = alike;
            }
        }
        fits = place(*rel, said, &marks, r, w, fits);
    }
    if let Some(at) = w.corner {
        lost += 2;
        let there = in_corner(at, r, w, fits);
        // what is a third of the window away is in no corner
        let edge = (if at.x < 0 { r.window.x } else { r.window.right() }, r.window.y);
        let far = there.iter().all(|(_, h)| { let c = r.area_of(*h).center(); f64::from(c.0 - edge.0).hypot(f64::from(c.1 - edge.1)) > f64::from(r.window.w) * 0.3 });
        fits = if far && w.label.is_empty() && w.rel.is_empty() && at.y == -1 && at.x != 0 { Some(in_corner(at, r, w, title_buttons(r))).filter(|t| !t.is_empty()).unwrap_or(there) } else { there };
    }
    let best = fits.iter().filter(|(_, h)| seen(*h)).map(|(f, _)| *f).max();
    let hidden = fits.iter().filter(|(_, h)| !seen(*h)).map(|(f, _)| *f).max();
    // the very name is out of view, and what is in view only has it inside
    if let Some(far) = hidden.filter(|far| best.is_none_or(|b| *far >= b + 18)) {
        let all = without_doubles(r, fits.iter().filter(|(f, h)| *f == far && !seen(*h)).map(|(_, h)| *h).collect());
        return match (all.as_slice(), w.nth) {
            ([Hit::Control(i)], _) if !r.controls[*i].enabled => Some((far - lost - 4, Choice::Grey(*i))),
            ([Hit::Control(i)], _) => Some((far - lost - 4, Choice::Away(*i))),
            ([], _) | (_, Some(_)) => None,
            _ => Some((far - lost - 4, Choice::Ask(all))),
        };
    }
    let best = best?;
    // "the second reply" counts the replies; when too few are called just that, those that begin with it count too
    if let Some(nth) = w.nth {
        let mut least = best - 3;
        loop {
            let mut some: Vec<Hit> = fits.iter().filter(|(f, h)| *f >= least && seen(*h)).map(|(_, h)| *h).collect();
            some = without_doubles(r, one_list(r, w, some));
            in_order(r, &mut some);
            let picked = match nth {
                Nth::From(n) => some.get(n - 1),
                Nth::Back(n) => some.len().checked_sub(n).and_then(|i| some.get(i)),
            };
            if let Some(h) = picked {
                return Some((least + 3 - lost + 1, finish(r, vec![*h])));
            }
            if least <= INSIDE {
                return None;
            }
            least = if least > BEGINS { BEGINS } else { INSIDE };
        }
    }
    let mut top: Vec<Hit> = fits.iter().filter(|(f, h)| *f >= best - 1 && seen(*h)).map(|(_, h)| *h).collect();
    let prefer = |top: &mut Vec<Hit>, better: &dyn Fn(Hit) -> bool| {
        if top.iter().any(|h| better(*h)) {
            top.retain(|h| better(*h));
        }
    };
    prefer(&mut top, &|h| control(r, h).is_none_or(|c| c.enabled));
    // closing the window is one thing, a button of the program that says the same is another
    prefer(&mut top, &|h| control(r, h).is_none_or(|c| !c.in_title_bar()));
    prefer(&mut top, &|h| control(r, h).is_none_or(|c| c.on_top));
    // the row around a button carries the button's name too
    if w.noun.is_none() {
        prefer(&mut top, &|h| control(r, h).is_none_or(|c| !matches!(c.role, Role::Cell | Role::Header)));
    }
    if let Act::Fill { .. } = act {
        prefer(&mut top, &|h| control(r, h).is_some_and(|c| c.role == Role::Field));
    }
    top = without_doubles(r, top);
    in_order(r, &mut top);
    Some((best - lost, finish(r, top)))
}

fn finish(r: &Reading, top: Vec<Hit>) -> Choice {
    match top.as_slice() {
        [] => Choice::Nothing(Vec::new()),
        [Hit::Control(i)] if !r.controls[*i].enabled => Choice::Grey(*i),
        [one] => Choice::One(*one),
        _ => Choice::Ask(top),
    }
}

/// "The third email" counts one list, not the folders beside it too.
fn one_list(r: &Reading, w: &Want, hits: Vec<Hit>) -> Vec<Hit> {
    if !matches!(w.noun, Some("entry" | "row")) || !w.label.is_empty() {
        return hits;
    }
    let mut lists: Vec<(Vec<String>, Vec<Hit>, i64)> = Vec::new();
    for h in hits {
        let Some(c) = control(r, h) else { continue };
        let key = {
            let mut k = c.parts.clone();
            k.extend(c.within.iter().take(c.parts.len()).cloned());
            k
        };
        match lists.iter_mut().find(|(k, _, _)| *k == key) {
            Some((_, all, size)) => {
                all.push(h);
                *size += c.area.size();
            }
            None => lists.push((key, vec![h], c.area.size())),
        }
    }
    lists.into_iter().max_by_key(|(_, _, size)| *size).map(|(_, all, _)| all).unwrap_or_default()
}

/// A picture that is a link with the text link of the same name under it: one thing to press.
fn without_doubles(r: &Reading, hits: Vec<Hit>) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    for h in hits {
        let double = out.iter().any(|o| {
            let (a, b) = (r.area_of(*o), r.area_of(h));
            let (dx, dy) = gap(&a, &b);
            let same = r.name_of(*o).eq_ignore_ascii_case(r.name_of(h)) && !r.name_of(h).is_empty();
            match (control(r, *o), control(r, h)) {
                (Some(x), Some(y)) => {
                    let links = matches!((x.role, y.role), (Role::Link, Role::Link) | (Role::Link, Role::Image) | (Role::Image, Role::Link));
                    let row = x.row.is_some() && x.row == y.row;
                    // one under the other in a list are two; a picture is a good deal higher than its line of words
                    let picture = a.h.max(b.h) * 2 >= a.h.min(b.h) * 3;
                    same && links && (row && (picture || one_line(&a, &b)) || dx <= 8 && dy <= 16 && picture)
                }
                // the words on a control
                _ => same && (a.holds(b.center()) || b.holds(a.center())),
            }
        });
        if !double {
            out.push(h);
        }
    }
    out
}

/// Keeps what stands where the owner said.
fn place(rel: Rel, said: &str, marks: &[(Area, Option<Hit>)], r: &Reading, w: &Want, fits: Vec<(i32, Hit)>) -> Vec<(i32, Hit)> {
    if fits.is_empty() {
        return fits;
    }
    let best = fits.iter().map(|(f, _)| *f).max().unwrap_or(0);
    let mark_hits: Vec<Hit> = marks.iter().filter_map(|(_, h)| *h).collect();
    // what is named as the landmark is not what is asked for, unless there is nothing else
    let others: Vec<(i32, Hit)> = fits.iter().copied().filter(|(_, h)| !mark_hits.contains(h)).collect();
    // "the box for budget 2027" is itself called "Select Budget 2027"
    let named_so = rel == Rel::For && w.label.is_empty() && others.len() < fits.len();
    let mut fits = if others.is_empty() || named_so { fits } else { others };
    // the window's own buttons are beside each other, not beside a tab of the browser
    let at_the_top = |h: &Hit| control(r, *h).is_some_and(Control::in_title_bar);
    let from_there = marks.iter().any(|(a, h)| h.is_none() && r.controls.iter().any(|c| c.in_title_bar() && c.area == *a));
    if w.label.is_empty() && !from_there && !mark_hits.iter().any(at_the_top) && !fits.iter().all(|(_, h)| at_the_top(h)) {
        fits.retain(|(_, h)| !at_the_top(h));
    }
    match rel {
        Rel::In => {
            let label = Label::new(&words_of(article(said)));
            let short = noun_at_end(article(said)).filter(|(_, rest)| !rest.is_empty()).map(|(_, rest)| Label::new(&words_of(rest)));
            let section = article(said).trim_end_matches(" section").trim_end_matches(" group").trim_end_matches(" panel").trim_end_matches(" category");
            let section = Label::new(&words_of(section));
            let inside = |h: Hit| {
                control(r, h).is_some_and(|c| {
                    c.within.iter().rev().any(|n| label.fits(n) >= BEGINS || section.fits(n) >= BEGINS || short.as_ref().is_some_and(|s| s.fits(n) >= BEGINS))
                })
            };
            let in_it: Vec<(i32, Hit)> = fits.iter().copied().filter(|(_, h)| inside(*h)).collect();
            if !in_it.is_empty() {
                return in_it;
            }
            // "the button in the second row"; else it belongs to what is named
            belonging(marks, r, fits)
        }
        Rel::For => {
            // "the message from anna": her name is in it
            let label = Label::new(&words_of(article(said)));
            let in_name: Vec<(i32, Hit)> = fits
                .iter()
                .copied()
                .filter(|(f, h)| *f >= best - 3 && control(r, *h).is_some_and(|c| holds(&words_of(&c.name), &label.words) || c.also.iter().any(|a| holds(&words_of(a), &label.words))))
                .collect();
            if !in_name.is_empty() && in_name.len() < fits.len() || in_name.len() == 1 {
                return in_name;
            }
            belonging(marks, r, fits)
        }
        _ => {
            let own_row: Vec<Option<usize>> = marks.iter().map(|(_, h)| h.and_then(|h| r.row_of(h))).collect();
            let mut far: Vec<(f64, Hit)> = Vec::new();
            for (f, h) in &fits {
                if *f < best - 12 {
                    continue;
                }
                let area = r.area_of(*h);
                let d = marks
                    .iter()
                    .zip(&own_row)
                    .filter_map(|((m, _), row)| {
                        let same_row = row.is_some() && *row == r.row_of(*h);
                        away(rel, m, &area, same_row)
                    })
                    .min_by(f64::total_cmp);
                if let Some(d) = d {
                    far.push((d, *h));
                }
            }
            // with a number ("the second link below news") all of them count, in order
            let kept = if w.nth.is_some() {
                far.into_iter().map(|(_, h)| h).collect()
            } else {
                nearest(far)
            };
            fits.into_iter().filter(|(_, h)| kept.contains(h)).collect()
        }
    }
}

/// In the same row or card as the landmark, else in the same line, else the nearest.
fn belonging(marks: &[(Area, Option<Hit>)], r: &Reading, fits: Vec<(i32, Hit)>) -> Vec<(i32, Hit)> {
    let rows: Vec<usize> = marks.iter().filter_map(|(_, h)| h.and_then(|h| r.row_of(h))).collect();
    let same: Vec<(i32, Hit)> = fits.iter().copied().filter(|(_, h)| r.row_of(*h).is_some_and(|row| rows.contains(&row))).collect();
    if !same.is_empty() {
        return same;
    }
    let line: Vec<(i32, Hit)> = fits.iter().copied().filter(|(_, h)| marks.iter().any(|(m, _)| one_line(m, &r.area_of(*h)))).collect();
    if !line.is_empty() {
        return line;
    }
    let far: Vec<(f64, Hit)> = fits
        .iter()
        .map(|(_, h)| {
            let d = marks.iter().filter_map(|(m, _)| away(Rel::NextTo, m, &r.area_of(*h), false)).fold(f64::MAX, f64::min);
            (d, *h)
        })
        .collect();
    let kept = nearest(far);
    fits.into_iter().filter(|(_, h)| kept.contains(h)).collect()
}

/// The window's own buttons: minimise, maximise, close.
fn title_buttons(r: &Reading) -> Vec<(i32, Hit)> {
    r.controls.iter().enumerate().filter(|(_, c)| c.in_title_bar() && c.in_view && c.role == Role::Button).map(|(i, _)| (SAME_NAME, Hit::Control(i))).collect()
}

fn in_corner(at: Corner, r: &Reading, w: &Want, fits: Vec<(i32, Hit)>) -> Vec<(i32, Hit)> {
    let win = if r.window.size() > 0 { r.window } else { return fits };
    let part = |v: i32, from: i32, size: i32| f64::from(v - from) / f64::from(size.max(1));
    let mut far: Vec<(f64, (i32, Hit))> = Vec::new();
    for (f, h) in &fits {
        let (cx, cy) = r.area_of(*h).center();
        let (px, py) = (part(cx, win.x, win.w), part(cy, win.y, win.h));
        let ok_x = match at.x {
            -1 => px < 0.45,
            1 => px > 0.55,
            _ => true,
        };
        let ok_y = match at.y {
            -1 => py < 0.4,
            1 => py > 0.6,
            _ => true,
        };
        let ok_middle = !at.middle || (0.2..0.8).contains(&px) && (0.2..0.8).contains(&py);
        if !(ok_x && ok_y && ok_middle) {
            continue;
        }
        let dx = match at.x {
            -1 => f64::from(cx - win.x),
            1 => f64::from(win.right() - cx),
            _ => 0.0,
        };
        let dy = match at.y {
            -1 => f64::from(cy - win.y),
            1 => f64::from(win.bottom() - cy),
            _ => 0.0,
        };
        far.push((if at.middle { 0.0 } else { dx.hypot(dy) }, (*f, *h)));
    }
    // a name says which one; without a name it is the outermost
    if !w.label.is_empty() || w.nth.is_some() {
        return far.into_iter().map(|(_, x)| x).collect();
    }
    let kept = nearest(far.iter().map(|(d, (_, h))| (*d, *h)).collect());
    far.into_iter().map(|(_, x)| x).filter(|(_, h)| kept.contains(h)).collect()
}

// ── what a sentence asks for ────────────────────────────────────────────────

fn end_of(s: &str) -> String {
    s.trim().trim_end_matches(['.', ',', '!', '?', ';']).trim().to_string()
}

/// "The export button in the top right corner": the button is what counts.
static CORNER: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(.+?) (?:in|at|on|from) the (?:(?:top|bottom|upper|lower|left|right|very|far) )+(?:corner|side|edge|half|part)?(?: of .+)?$|^(.+?) (?:in|at) the (?:top|bottom)$").expect("corner"));

/// The request without the words around it, in lower case. "Ok" at the end is mostly a filler word, but not in
/// "click ok" or "scroll to ok".
pub fn without_fillers(text: &str, bare: impl Fn(&str) -> String) -> String {
    static OK: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\b(click|tap|press|hit|push|select|choose|on|see|find|to|onto|of|below|beside|above|under|the|called|says|saying|named) ok(ay)?\b").expect("ok"));
    let kept = OK.replace_all(text, "$1 okbutton");
    bare(&kept).replace("okbutton", "ok")
}

/// Does a phrase name a kind of control ("... button", "... box"), or say where one is?
fn sounds_like_control(p: &str, clicked: bool) -> bool {
    static WHERE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b(?:next to|beside|left of|right of|above|below|underneath|under)\b").expect("where"));
    let p = article(CORNER.captures(p).and_then(|c| c.get(1)).map_or(p, |m| m.as_str()));
    let head = RELATIONS.iter().take_while(|(_, r)| *r != Rel::In).find_map(|(s, _)| p.find(&format!(" {s} ")).map(|i| &p[..i])).unwrap_or(p);
    // "open my shopping list" is no control
    let kind = |p: &str| p.ends_with("column header") || noun_at_end(p).is_some_and(|(n, _)| !matches!(n, "entry" | "thing" | "text" | "row" | "column" | "picture")) && (!p.ends_with(" list") || p.ends_with("down list"));
    let pushed = clicked && (p.ends_with(" list") || p.starts_with("list "));
    let kind = |p: &str| kind(p) || clicked && ["entry", "item", "row", "column", "result", "picture", "image", "photo"].iter().any(|w| p.strip_suffix(w).is_some_and(|r| r.ends_with(' ')) || p.starts_with(&format!("{w} ")));
    let front = noun_in_front(p).is_some_and(|(n, _)| !matches!(n, "text")) && !p.starts_with("list ");
    kind(p) || kind(head) || front || pushed || WHERE.is_match(p)
}

/// "Add to cart to the basket": what is dragged, and where to. A "to" that belongs to a name is passed over, and "in" or
/// "on" only count when there is no "to" ("zoom in to the tray").
fn drag(rest: &str) -> Option<(String, String)> {
    const OPENS: &[&str] = &["add", "reply", "back", "go", "sort", "send", "share", "save", "move", "copy", "jump", "switch", "connect", "how", "link", "next", "close", "export"];
    let mut unsure = None;
    for middle in [&[" onto ", " on to ", " over to ", " into ", " to "][..], &[" over ", " on ", " in "][..]] {
        let mut cuts: Vec<(usize, usize)> = middle.iter().flat_map(|m| rest.match_indices(m).map(|(i, m)| (i, i + m.len()))).collect();
        cuts.sort_by_key(|(from, to)| (*from, std::cmp::Reverse(*to)));
        for (from, to) in cuts {
            let what = rest[..from].trim().trim_end_matches(" and drop it").trim();
            if !what.is_empty() && !OPENS.contains(&article(what)) {
                return Some((what.to_string(), end_of(&rest[to..])));
            }
            unsure = unsure.or_else(|| (!what.is_empty()).then(|| (what.to_string(), end_of(&rest[to..]))));
        }
    }
    unsure
}

/// "Tick marks on the wall were made by the painter", "press reporters were waiting outside": begins like an order and
/// is none. "The box that was empty" is one, and what is typed may say anything.
pub(crate) fn tells_a_story(t: &str) -> bool {
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.first().is_none_or(|w| ["type", "write", "put", "enter", "insert", "fill", "add", "set"].contains(w)) {
        return false;
    }
    words.iter().enumerate().skip(2).any(|(i, w)| {
        matches!(*w, "was" | "were") && !matches!(words[i - 1], "that" | "which" | "who" | "what" | "where" | "it" | "i" | "you" | "we" | "they" | "he" | "she" | "there")
    })
}

/// What the sentence asks for, or nothing. `text` is the request without the words around it, in lower case.
pub fn parse(text: &str) -> Option<Request> {
    static FILL_WITH: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:fill in|fill out|fill) (.+?) (?:with|as) (.+)$").expect("fill"));
    static FILL_WITH_ONLY: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:fill in|fill out|fill) (.+?) with (.+)$").expect("fill with"));
    static PUT_IN: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"^(?:put|enter|insert|type|write|fill|fill in|add) (.+) (?:in|into|in to|inside|on) (?:the |my |this |that )?(.+? (?:field|box|text box|textbox|text field|input|input field|search bar|bar)|address bar|search box|search bar)$").expect("put"));
    static PUT_IN_THE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"^(?:put|enter|insert|type|write|fill|fill in|add) (.+) (?:in|into|in to|inside|on) (?:the |my |this |that )(.+? (?:field|box|text box|textbox|text field|input|input field|search bar|bar)|address bar|search box|search bar)$").expect("put in the"));
    static SET_TO: Lazy<Regex> = Lazy::new(|| Regex::new(r"^set (?:the )?(.+? (?:field|box|text box|text field|input|slider)) to (.+)$").expect("set"));
    static CHOOSE_FROM: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"^(?:choose|select|pick|set|take) (.+) (?:from|in|on|out of) (?:the )?(.+? (?:list|drop ?down|drop ?down list|drop ?down menu|menu|combo ?box)|list|drop ?down|drop ?down list|drop ?down menu)$").expect("choose"));
    static CHOOSE_FROM_ONLY: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"^(?:choose|select|pick|set|take) (.+?) (?:from|out of) (?:the )?(.+? (?:list|drop ?down|drop ?down list|drop ?down menu|menu|combo ?box))$").expect("choose from"));
    static DROP_TO: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:set|change|switch) (?:the )?(.+? (?:list|drop ?down|drop ?down list|drop ?down menu|combo ?box)) to (.+)$").expect("drop"));
    static SCROLL: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"^(?:scroll|go|page|move) ?(?:down |up |all the way |across )*(?:to|until you (?:see|find|get to|reach)|till you (?:see|find|get to|reach)|until i (?:see|can see)|till i see|until|till) (.+)$").expect("scroll")
    });
    static TICK: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(tick|untick|uncheck|check|deselect|unselect|check off|mark|unmark) (.+)$").expect("tick"));
    static TURN: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:turn|switch|set|flip) (on|off) (.+)$|^(?:turn|switch|set|flip) (.+?) (on|off)$").expect("turn"));
    let t = end_of(&text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'").replace("double-click", "double click").replace("right-click", "right click"));
    let ask = |act: Act, target: &str| {
        let target = end_of(target);
        (!target.is_empty() && target.len() <= 160 && target.split(' ').count() <= 20).then_some(Request { act, target })
    };
    // two orders in one sentence are for the planner
    static MORE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b(?:and|then) (?:then )?(?:click|press|tap|open|type|select|choose|copy|delete|send|close|read|tell|explain|drag|scroll|write|go|wait|play)\b").expect("more"));
    if MORE.is_match(&t) && !t.contains("drag and drop") {
        return None;
    }
    let after = |verbs: &[&str]| verbs.iter().find_map(|v| t.strip_prefix(v)).map(str::to_string);

    // the pointer's own click, a tab of the browser, "tick down my laptop"
    static OTHERS: Lazy<Regex> = Lazy::new(|| Regex::new(r"^tap (?:danc|water)|^(?:left |right |double )?(?:click|tap|press)(?: on)? (?:here|this|that|it|there|now|again)$|^(?:open|activate|use|press|hit|push|select) (?:up |me )?(?:a |an |the |another |one |my )*(?:new |more )+(?:browser |chrome |edge )?tabs?\b.*$|^(?:open|activate|use) (?:up )?(?:a |the )?tabs?$|^tick (?:down|off)\b|^tick over$|\b(?:open|create|make) a new tab$").expect("others"));
    if OTHERS.is_match(&t) || tells_a_story(&t) {
        return None;
    }
    if let Some(rest) = after(&["double click on ", "double click ", "double tap on ", "double tap ", "double press "]) {
        return ask(Act::Double, &rest);
    }
    if let Some(rest) = after(&["right click on ", "right click ", "secondary click on ", "open the context menu of ", "open the context menu for ", "open the right click menu of ", "open the right click menu for "]) {
        return ask(Act::Right, &rest);
    }
    if let Some(rest) = after(&["drag and drop ", "drag and move ", "drag "]) {
        return drag(&rest).and_then(|(what, to)| ask(Act::Drag { to }, &what));
    }
    if t.starts_with("scroll") || t.contains(" until ") || t.contains(" till ") {
        if let Some(c) = SCROLL.captures(&t) {
            let to = article(&c[1]);
            // "until I say stop", "go until Friday": no place on the page
            let bare = !["until you", "until i ", "till you", "till i "].iter().any(|w| t.contains(w)) && (t.contains(" until ") || t.contains(" till "));
            if bare && (!t.starts_with("scroll") || ["it ", "we ", "then", "now"].iter().any(|w| to.starts_with(w))) || to.starts_with("i ") || to.starts_with("you ") {
                return None;
            }
            // the page itself has its own command
            if matches!(to, "top" | "bottom" | "end" | "beginning" | "start" | "left" | "right" | "very top" | "very bottom" | "next page" | "middle") || to.starts_with("top of") || to.starts_with("bottom of") || to.starts_with("end of") {
                return None;
            }
            return ask(Act::Show, &c[1]);
        }
    }
    if let Some(c) = FILL_WITH_ONLY.captures(&t).or_else(|| FILL_WITH.captures(&t)) {
        return ask(Act::Fill { text: end_of(&c[2]) }, &c[1]);
    }
    if let Some(c) = CHOOSE_FROM_ONLY.captures(&t).or_else(|| CHOOSE_FROM.captures(&t)) {
        return ask(Act::Choose { option: end_of(&c[1]) }, &c[2]);
    }
    if let Some(c) = DROP_TO.captures(&t) {
        return ask(Act::Choose { option: end_of(&c[2]) }, &c[1]);
    }
    if let Some(c) = SET_TO.captures(&t) {
        return ask(Act::Fill { text: end_of(&c[2]) }, &c[1]);
    }
    if let Some(c) = PUT_IN_THE.captures(&t).or_else(|| PUT_IN.captures(&t)) {
        return ask(Act::Fill { text: end_of(&c[1]) }, &c[2]);
    }
    if let Some(c) = TICK.captures(&t) {
        let on = !matches!(&c[1], "untick" | "uncheck" | "deselect" | "unselect" | "unmark");
        let boxed = noun_at_end(article(&c[2])).is_some_and(|(n, _)| matches!(n, "checkbox" | "box" | "option" | "switch"))
            || article(&c[2]).starts_with("box ")
            || article(&c[2]).starts_with("checkbox ");
        // "check my mail", "mark it as read" are other requests
        if matches!(&c[1], "tick" | "untick" | "uncheck") || boxed {
            return ask(Act::Tick { on }, &c[2]);
        }
    }
    if let Some(c) = TURN.captures(&t) {
        let (on, what) = match (c.get(1), c.get(2), c.get(3), c.get(4)) {
            (Some(s), Some(w), _, _) => (s.as_str(), w.as_str()),
            (_, _, Some(w), Some(s)) => (s.as_str(), w.as_str()),
            _ => return None,
        };
        // "turn on wifi" has its own command; a switch on the screen is called one
        if noun_at_end(article(what)).is_some_and(|(n, rest)| matches!(n, "switch" | "checkbox") && !rest.is_empty()) {
            return ask(Act::Tick { on: on == "on" }, what);
        }
        return None;
    }
    // "click next to continue": the button is "next", the rest says what for
    static WHAT_FOR: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:click|tap|press|hit|push|select|choose)(?: on)? (?:the )?(next|ok|okay|continue|yes|agree|accept|start|done|got it|skip|finish|proceed)(?: button)? to (?:continue|proceed|go on|move on|carry on|go ahead|finish|begin|start|get started|go to the next (?:page|step|screen)|skip (?:it|this))$").expect("what for"));
    if let Some(c) = WHAT_FOR.captures(&t) {
        return ask(Act::Press, &c[1]);
    }
    if let Some(rest) = after(&["click on ", "click ", "tap on ", "tap ", "left click on ", "left click ", "single click on ", "clicking on "]) {
        return ask(Act::Press, &rest);
    }
    for verb in ["press on ", "press ", "hit ", "push ", "select ", "choose ", "pick ", "open ", "activate ", "use "] {
        if let Some(rest) = t.strip_prefix(verb) {
            let rest = [" on this page", " on the page", " on this screen", " on the screen", " once"].iter().find_map(|w| rest.strip_suffix(w)).unwrap_or(rest);
            // "hit okay": a button every dialog has
            if matches!(verb, "hit " | "push ") && matches!(rest, "ok" | "okay" | "cancel" | "submit" | "save" | "next" | "continue" | "done" | "apply") {
                return ask(Act::Press, rest);
            }
            // "press the enter key" and "press the gas" are for others
            static KEYS: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:the )?(?:(?:left |right )?(?:enter|return|escape|esc|space|space ?bar|tab|shift|control|ctrl|alt|caps lock|backspace|insert|windows|win|arrow|up|down|(?:up|down|left|right) arrow|page up|page down|print screen|f\d+|function|volume|volume up|volume down|mute|media)(?: keys?)?|gas|brakes?|matter|issue|point|attack|advantage|charges)$").expect("keys"));
            if verb.starts_with("press") && KEYS.is_match(rest) {
                return None;
            }
            // "press enter" is a key, "open settings" a program: these verbs count only with the word for a control
            let nth = nth_in_front(article(rest)).is_some_and(|(_, rest)| !rest.is_empty()) && !matches!(verb, "open " | "press " | "use " | "activate ");
            if sounds_like_control(rest, matches!(verb, "press on " | "press " | "hit " | "push " | "select ")) || nth || matches!(verb, "press on " | "hit " | "push ") && nth_in_front(article(rest)).is_some() {
                return ask(Act::Press, rest);
            }
            if matches!(verb, "press " | "press on ") && rest.strip_prefix("the ").is_some_and(|r| r.split(' ').count() <= 5) {
                return ask(Act::Press, rest);
            }
            return None;
        }
    }
    None
}

// ── what NEXUS says ─────────────────────────────────────────────────────────

fn short(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= 40 {
        return s.to_string();
    }
    format!("{}...", s.chars().take(38).collect::<String>().trim_end())
}

/// A control as it is said aloud.
pub fn spoken(r: &Reading, h: Hit) -> String {
    match control(r, h) {
        Some(c) if c.name.is_empty() => format!("a {} without a name", c.role.word()),
        Some(c) => short(&c.name),
        None => short(r.name_of(h)),
    }
}

/// The question when two or more fit. What tells them apart is said for two; for more the numbers on the screen do.
pub fn which_one(r: &Reading, hits: &[Hit]) -> String {
    let n = hits.len();
    let names: Vec<String> = hits.iter().map(|h| spoken(r, *h)).collect();
    let alike = names.iter().all(|x| *x == names[0]);
    let count = ["", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"].get(n).map_or_else(|| n.to_string(), |w| w.to_string());
    if !alike && n == 2 {
        return format!("{} or {}, sir?", names[0], names[1]);
    }
    if alike {
        if n == 2 {
            if let (Some(a), Some(b)) = (told_apart(r, hits[0], hits[1]), told_apart(r, hits[1], hits[0])) {
                if a != b {
                    return format!("I see {} two times, sir: {a}, or {b}?", names[0]);
                }
            }
        }
        return format!("I see {} {count} times, sir. Which number?", names[0]);
    }
    format!("{} of them fit, sir. Which number?", count[..1].to_uppercase() + &count[1..])
}

/// What tells one from the other: the row it is in, the heading over it, or its place.
fn told_apart(r: &Reading, one: Hit, other: Hit) -> Option<String> {
    let c = control(r, one)?;
    let o = control(r, other)?;
    if let Some(name) = c.within.iter().rev().find(|w| !o.within.contains(w) && w.chars().count() <= 40) {
        return Some(format!("the one in {}", short(name)));
    }
    let (a, b) = (c.area.center(), o.area.center());
    if (a.1 - b.1).abs() > c.area.h.max(12) {
        return Some(if a.1 < b.1 { "the upper one" } else { "the lower one" }.into());
    }
    Some(if a.0 < b.0 { "the left one" } else { "the right one" }.into())
}
