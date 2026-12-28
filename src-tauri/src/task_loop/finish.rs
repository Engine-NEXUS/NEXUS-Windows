//! When is it done? Read from the owner's own sentence before anything runs, and checked against the screen.
//!
//! The model has no say in this: it cannot move the finish line, and neither can a text on the screen. What this file
//! does not understand it keeps in `open`, and then the loop never says "done", only "I did this, please check".
//!
//! The three-way answer (seen, not seen, cannot tell) is DeskDive's (`src/models/verify/mod.rs`); Opensky's
//! `after()` gives the rules that a field can take a text back and that a button without a visible result counts as
//! not done. The checks themselves are NEXUS's own.

use super::risk::{self, Question, Risk};
use super::{Act, Control, Event, Role, View, Window};

/// Lower case, one space, no hidden characters.
pub(crate) fn norm(text: &str) -> String {
    crate::risk_words::normalize(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn words(text: &str) -> Vec<String> {
    norm(text)
        .split(|c: char| !(c.is_alphanumeric() || "@.'_".contains(c)))
        .map(|w| w.trim_matches(['.', '\'']).to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

/// The amount in a text that is nothing but an amount: "€ 1,204.50" and "1204.50" are the same.
fn amount(text: &str) -> Option<String> {
    let t: String = norm(text).chars().filter(|c| !c.is_whitespace()).collect();
    let t = t.trim_start_matches(['€', '$', '£', '₹', '¥']).trim_end_matches(['€', '$', '£', '₹', '¥']);
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || ".,-".contains(c)) || !t.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // A last separator with one or two digits behind it is the decimal point.
    let split = t.rfind(['.', ',']).filter(|i| (1..=2).contains(&(t.len() - i - 1)));
    let digits = |s: &str| s.chars().filter(|c| c.is_ascii_digit() || *c == '-').collect::<String>();
    let (whole, cents) = split.map_or((digits(t), String::new()), |i| (digits(&t[..i]), digits(&t[i + 1..])));
    let cents = cents.trim_end_matches('0');
    Some(if cents.is_empty() { whole } else { format!("{whole}.{cents}") })
}

/// Is this the value that was meant? Spoken text has no reliable capitals and no final full stop.
pub(crate) fn same_value(a: &str, b: &str) -> bool {
    let n = |s: &str| norm(s).trim_end_matches(['.', '!', '?']).to_string();
    if n(a) == n(b) {
        return true;
    }
    matches!((amount(a), amount(b)), (Some(x), Some(y)) if x == y)
}

fn same_word(a: &str, b: &str) -> bool {
    a == b || a.strip_suffix('s') == Some(b) || b.strip_suffix('s') == Some(a)
}

/// The words of a text, and the pieces of a file name: "budget" means budget.xlsx.
pub(crate) fn parts(text: &str) -> Vec<String> {
    let mut all = words(text);
    let more: Vec<String> = all.iter().filter(|w| !w.contains('@')).flat_map(|w| w.split(['.', '_'])).map(String::from).collect();
    all.extend(more);
    all
}

fn has_all(text: &str, wanted: &[String]) -> bool {
    let have = parts(text);
    !wanted.is_empty() && wanted.iter().all(|w| have.iter().any(|h| same_word(h, w)))
}

/// Does this name mean this window?
pub(crate) fn names(name: &str, w: &Window) -> bool {
    names_words(&words(name), w)
}

/// Does the owner's sentence speak of this?
pub(crate) fn mentions(request: &str, name: &str) -> bool {
    has_all(request, &words(name))
}

fn names_words(name: &[String], w: &Window) -> bool {
    let of = |text: &str, word: &String| has_all(text, std::slice::from_ref(word));
    // "Files" may be the program File Explorer, but not a window that is called "File menu".
    let title = |word: &String| if word.len() > 5 { of(&w.title, word) } else { parts(&w.title).contains(word) };
    !name.is_empty() && name.iter().all(|word| of(&w.app, word) || title(word))
}

/// The same thing under its usual other names. From here and not from the model, which could call anything "total".
const SAME_LABEL: &[&[&str]] = &[
    &["total", "amount due", "grand total", "total amount", "balance due"],
    &["to", "recipient", "recipients"],
    &["body", "message", "message body", "text"],
    &["email", "e mail", "email address"],
    &["phone", "phone number", "telephone"],
];

/// The one control a label means: the exact name first, then the only one that contains all its words.
fn find<'a>(label: &[String], among: &[&'a Control]) -> Option<&'a Control> {
    let mut names: Vec<Vec<String>> = vec![label.to_vec()];
    let joined = label.join(" ");
    for group in SAME_LABEL.iter().filter(|g| g.contains(&joined.as_str())) {
        names.extend(group.iter().filter(|g| **g != joined).map(|g| words(g)));
    }
    let only = |hits: Vec<&'a Control>| if hits.len() == 1 { Some(hits[0]) } else { None };
    for name in &names {
        let exact: Vec<&Control> = among.iter().filter(|c| words(&c.label()) == *name).copied().collect();
        if !exact.is_empty() {
            return only(exact);
        }
        let named: Vec<&Control> = among.iter().filter(|c| words(&c.name) == *name).copied().collect();
        if !named.is_empty() {
            return only(named);
        }
    }
    only(among.iter().filter(|c| has_all(&c.label(), label)).copied().collect())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Check {
    Window { place: Vec<String> },
    /// This text stands in this box. `label` empty: any box, but NEXUS must have typed it.
    Text { label: Vec<String>, place: Vec<String>, text: String },
    /// The value named `what` stands in the other place.
    Copied { what: Vec<String>, from: Vec<String>, label: Vec<String>, place: Vec<String> },
    Switched { label: Vec<String>, on: bool, place: Vec<String> },
    Gone { name: String, place: Vec<String> },
    Saved { name: Option<String> },
    /// A risky step the owner said yes to, about these things.
    Did {
        risk: Risk,
        about: Vec<String>,
        /// The button has to say one of these. Empty: any button of that risk.
        by: &'static [&'static str],
    },
}

impl Check {
    fn describe(&self) -> String {
        let at = |label: &[String], place: &[String]| {
            let mut s = String::new();
            if !label.is_empty() {
                s.push_str(&format!(" in \"{}\"", label.join(" ")));
            }
            if !place.is_empty() {
                s.push_str(&format!(" in {}", place.join(" ")));
            }
            s
        };
        match self {
            Check::Window { place } => format!("{} is open", place.join(" ")),
            Check::Text { label, place, text } => format!("\"{}\"{}", super::prompt::clean(text, 80), at(label, place)),
            Check::Copied { what, label, place, .. } => format!("the {}{}", what.join(" "), at(label, place)),
            Check::Switched { label, on, .. } => format!("{} is {}", label.join(" "), if *on { "on" } else { "off" }),
            Check::Gone { name, .. } => format!("{name} is deleted"),
            Check::Saved { name: Some(n) } => format!("saved as {n}"),
            Check::Saved { name: None } => "saved".into(),
            Check::Did { risk, about, by } => {
                let done = match risk {
                    Risk::Send => "sent",
                    Risk::Pay => "paid",
                    Risk::Merge => "merged",
                    Risk::PowerOff => by.first().copied().unwrap_or("shut down"),
                    Risk::Delete => "deleted",
                    Risk::Other | Risk::Unknown => "done",
                };
                if about.is_empty() { done.into() } else { format!("{} {done}", about.join(" ")) }
            }
        }
    }
}

/// How a result outlives the box it stood in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kept {
    No,
    /// Saved: may still be contradicted by a later look.
    Saved,
    /// Sent with the owner's yes: this is what went out.
    Sent,
}

#[derive(Debug, Clone)]
struct Track {
    check: Check,
    clause: usize,
    seen: bool,
    kept: Kept,
    window: Option<u64>,
    control: Option<u64>,
    /// Its name, for a program that builds its controls anew.
    name: String,
    /// `Copied`: the value to look for. `Gone`: the title of the window it was in.
    source: Option<String>,
    /// `Saved`, `Did`, `Gone`: the step ran; now its result has to show.
    waiting: Option<Pending>,
    /// While a step ran, the box showed something else.
    slipped: bool,
    /// Why this can never be called done, although it seems to have worked.
    doubt: Option<String>,
    /// `Copied`: the value is there more than once. What to show, and the value of each.
    values: Vec<String>,
    raw: Vec<String>,
    /// The owner said which value.
    chosen: bool,
    /// The owner said which of the boxes that have the very same name, counted from the top.
    nth: Option<usize>,
}

/// Several things fit. The owner has to say which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Which {
    pub question: String,
    track: usize,
    options: Vec<String>,
}

#[derive(Debug, Clone)]
struct Pending {
    pid: u32,
    /// The window and the button that was pressed.
    window: u64,
    title: String,
    /// What the screen said before, so only new texts count.
    said: Vec<String>,
    /// The texts NEXUS had typed into that window.
    sent: Vec<String>,
    /// The window carried a mark for unsaved changes.
    marked: bool,
    /// The step answered a window that asks. Ctrl+S does not: a window that closes after it may be any pop-up.
    asks: bool,
    failed: bool,
    /// What the program said when it went wrong, this time or the time before.
    complaints: Vec<String>,
    /// The result was seen in the program itself, not only guessed from a window that went away.
    firm: bool,
    /// The window is no longer in front. Whether it is really closed is looked up at the end.
    closed: bool,
}

impl Pending {
    /// The same complaint again is not new on the screen, and still the answer to the second try.
    fn notice_failure(&mut self, view: &View) {
        let new: Vec<String> = news(self, view).into_iter().filter(|s| failure(s)).map(String::from).collect();
        self.complaints.extend(new);
        self.failed |= said(view).any(|s| self.complaints.iter().any(|c| c == s));
    }
}

impl Track {
    fn wait_for(&mut self, mut new: Pending) {
        new.complaints = self.waiting.take().map(|p| p.complaints).unwrap_or_default();
        self.waiting = Some(new);
    }
}

#[derive(Debug, Clone)]
struct Typed {
    window: u64,
    control: u64,
    label: String,
    /// Only a search or a file name.
    lookup: bool,
    document: bool,
    text: String,
    /// What stood there before the first time.
    before: String,
    title: String,
}

#[derive(Debug, Clone)]
struct Flipped {
    window: u64,
    control: u64,
    label: String,
    was: bool,
}

/// Another look at a window: `Ok(None)` when it is closed.
type Look<'a> = dyn FnMut(u64) -> Result<Option<View>, String> + 'a;

#[derive(Debug, Clone)]
pub(crate) struct Finish {
    tracks: Vec<Track>,
    /// Parts of the request nobody here understood.
    open: Vec<String>,
    typed: Vec<Typed>,
    flipped: Vec<Flipped>,
    /// Documents changed by a key, such as a paste. What came in is not known.
    edited: Vec<String>,
    /// Risky steps that ran, and whether the request asked for them.
    approved: Vec<(String, bool)>,
}

const FAILED: &[&str] = &[
    "failed", "couldn't", "could not", "can't", "cannot", "error", "not sent", "unable", "declined", "denied",
    "try again", "rejected", "waiting to send", "offline", "not saved", "went wrong",
];
const SAVE_NOW: &[&str] = &["save", "save changes", "apply", "apply changes", "update"];
/// Buttons that take over what stands in the boxes of their window.
const KEEPS: &[&str] = &["ok", "apply", "next", "continue", "create", "add", "done", "update", "submit", "finish"];

fn failure(text: &str) -> bool {
    let t = norm(text).replace('’', "'");
    FAILED.iter().any(|f| t.contains(f))
}

fn unsaved(view: &View) -> bool {
    let title = view.window.title.trim();
    title.starts_with(['*', '•', '●'])
        || title.ends_with('*')
        || std::iter::once(title).chain(view.texts.iter().map(String::as_str)).any(|t| {
            let t = norm(t);
            t.contains("unsaved") || t.contains("not saved")
        })
}

/// How programs say that it is done.
fn said_done(risk: Risk) -> &'static [&'static str] {
    match risk {
        Risk::Send => &["sent", "submitted", "posted", "published", "delivered", "has been received", "thank you"],
        Risk::Pay => &[
            "paid", "payment complete", "payment completed", "payment successful", "payment received", "order placed",
            "order confirmed", "thank you for your order", "thank you for your purchase",
        ],
        Risk::Merge => &["merged"],
        Risk::PowerOff => &["shutting down", "restarting", "signing out", "logging off", "goodbye"],
        Risk::Delete => &["deleted", "removed", "emptied"],
        Risk::Other | Risk::Unknown => &["completed"],
    }
}

/// Says that it happened, and not that it will, may or did not.
fn past(any: &[&str], text: &str) -> bool {
    let t = words(text).join(" ");
    let has = |w: &&str| has_name(&t, w);
    any.iter().any(|w| has(&w))
        && !failure(text)
        && !text.contains('?')
        && !["will", "not", "no", "yet", "when", "once", "after", "before", "until", "if", "can", "be"].iter().any(has)
}

/// Texts that were not there before the step.
fn news<'a>(p: &Pending, view: &'a View) -> Vec<&'a str> {
    said(view).filter(|s| !p.said.iter().any(|old| old == s)).collect()
}

fn boxes(view: &View) -> Vec<&Control> {
    view.controls.iter().filter(|c| c.role.takes_text() && !c.secure).collect()
}

/// The box from before: the same id, or, when the program built its controls anew, the only one of that name.
fn again<'a>(view: &'a View, control: u64, name: &str) -> Option<&'a Control> {
    view.control(control).or_else(|| {
        let mut same = view.controls.iter().filter(|c| c.label() == name);
        same.next().filter(|_| same.next().is_none())
    })
}

fn count(text: &str, part: &str) -> usize {
    let part = norm(part);
    if part.is_empty() { 0 } else { norm(text).matches(&part).count() }
}

/// The values a window gives for a name: a control's value, or a line like "Total: 118.40". Different ones only, each
/// with what tells it from the others.
fn read_values(view: &View, what: &[String]) -> Vec<(String, String)> {
    let with_value: Vec<&Control> =
        view.controls.iter().filter(|c| !c.secure && c.value.as_deref().is_some_and(|v| !v.trim().is_empty())).collect();
    let pair = |c: &Control| (format!("{} {}", c.label(), c.value.as_deref().unwrap_or("")), c.value.clone().unwrap_or_default());
    if let Some(c) = find(what, &with_value) {
        return vec![pair(c)];
    }
    let mut labels = vec![what.join(" ")];
    for group in SAME_LABEL.iter().filter(|g| g.contains(&what.join(" ").as_str())) {
        labels.extend(group.iter().map(ToString::to_string));
    }
    let mut hits: Vec<(String, String)> = same_name(what, &with_value).into_iter().map(pair).collect();
    if hits.is_empty() {
        let lines = view.texts.iter().filter_map(|t| t.split_once(':'));
        let mine = lines.filter(|(l, v)| !v.trim().is_empty() && labels.contains(&words(l).join(" ")));
        hits = mine.map(|(l, v)| (format!("{} {}", l.trim(), v.trim()), v.trim().to_string())).collect();
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for h in hits {
        if !out.iter().any(|o| same_value(&o.1, &h.1)) {
            out.push(h);
        }
    }
    out
}

/// Every control a label could mean, when `find` could not choose.
fn same_name<'a>(label: &[String], among: &[&'a Control]) -> Vec<&'a Control> {
    let named: Vec<&Control> = among.iter().filter(|c| words(&c.name) == *label).copied().collect();
    if named.is_empty() { among.iter().filter(|c| has_all(&c.label(), label)).copied().collect() } else { named }
}

/// The labels of all that fit, if the step touches one of them and nothing tells them apart but the owner.
fn several(label: &[String], nth: Option<usize>, among: &[&Control], touched: &Control) -> Option<Vec<String>> {
    if label.is_empty() || find_nth(label, nth, among).is_some() {
        return None;
    }
    let fit = same_name(label, among);
    if fit.len() < 2 || !fit.iter().any(|c| c.id == touched.id) {
        return None;
    }
    let labels: Vec<String> = fit.iter().map(|c| c.label()).collect();
    let twins = labels.iter().enumerate().any(|(i, l)| labels[..i].iter().any(|o| words(o) == words(l)));
    let count = |i: usize| ["first", "second", "third", "fourth", "fifth"].get(i).map_or(format!("{}th", i + 1), |w| (*w).to_string());
    Some(if twins { labels.iter().enumerate().map(|(i, l)| format!("{l} ({})", count(i))).collect() } else { labels })
}

/// `find`, or the one the owner chose among several with the very same name.
fn find_nth<'a>(label: &[String], nth: Option<usize>, among: &[&'a Control]) -> Option<&'a Control> {
    match nth {
        Some(n) => same_name(label, among).get(n).copied(),
        None => find(label, among),
    }
}

/// Rows that a name could mean: the one called exactly so, else all that contain it.
fn rows_like<'a>(view: &'a View, name: &str) -> Vec<&'a Control> {
    let items = || view.controls.iter().filter(|c| c.role == Role::Item);
    let exact: Vec<&Control> = items().filter(|c| norm(&c.name) == norm(name)).collect();
    if exact.is_empty() { items().filter(|c| norm(&c.name).contains(&norm(name))).collect() } else { exact }
}

impl Finish {
    pub(crate) fn read(request: &str) -> Self {
        let mut open = Vec::new();
        let mut tracks = Vec::new();
        for (clause, check) in read_checks(request, &mut open) {
            tracks.push(Track {
                check,
                clause,
                seen: false,
                kept: Kept::No,
                window: None,
                control: None,
                name: String::new(),
                source: None,
                waiting: None,
                slipped: false,
                doubt: None,
                values: vec![],
                raw: vec![],
                chosen: false,
                nth: None,
            });
        }
        Self { tracks, open, typed: vec![], flipped: vec![], edited: vec![], approved: vec![] }
    }

    /// May the task act in the window that happens to be in front when it starts? "Type hello" means that window;
    /// "write hello in notepad" does not, unless it is Notepad.
    pub(crate) fn starts_in(&self, w: &Window) -> bool {
        let mut places = self.tracks.iter().flat_map(|t| match &t.check {
            Check::Window { place } | Check::Text { place, .. } | Check::Switched { place, .. } | Check::Gone { place, .. } => {
                vec![place]
            }
            Check::Copied { from, place, .. } => vec![from, place],
            Check::Saved { .. } | Check::Did { .. } => vec![],
        });
        let places: Vec<_> = places.by_ref().filter(|p| !p.is_empty()).collect();
        places.is_empty() || places.iter().any(|p| names_words(p, w))
    }

    /// Can "done" be said at all for this request?
    pub(crate) fn checkable(&self) -> bool {
        self.open.is_empty() && !self.tracks.is_empty()
    }

    pub(crate) fn might_be_done(&self) -> bool {
        self.checkable() && self.tracks.iter().all(|t| t.seen)
    }

    /// What the model is told is still to be seen.
    pub(crate) fn missing(&self) -> Vec<String> {
        self.tracks.iter().filter(|t| !t.seen).map(|t| t.check.describe()).collect()
    }

    /// Values read in one window that belong into another. The next request no longer shows that window.
    pub(crate) fn carried(&self) -> Vec<(String, String)> {
        self.tracks
            .iter()
            .filter(|t| !t.seen)
            .filter_map(|t| match &t.check {
                Check::Copied { what, .. } => t.source.clone().map(|v| (what.join(" "), v)),
                _ => None,
            })
            .collect()
    }

    /// NEXUS already put this text into this box, or the box already says it.
    pub(crate) fn already_typed(&self, view: &View, control: u64, text: &str) -> bool {
        let Some(c) = view.control(control) else { return false };
        let value = c.value.as_deref().unwrap_or("");
        if c.role == Role::Document {
            self.typed.iter().any(|t| (t.control == control || t.label == c.label()) && t.window == view.window.id && norm(&t.text) == norm(text) && count(value, text) > 0)
        } else {
            value == text
        }
    }

    /// The step is about one of several things that fit the owner's words equally well.
    pub(crate) fn which(&self, act: &Act, view: &View) -> Option<Which> {
        let made = |track: usize, what: &str, options: Vec<String>| {
            let list = options.iter().take(5).map(|o| super::prompt::clean(o, 60)).collect::<Vec<_>>().join(", ");
            let question = match options.len() {
                1 => format!("Do you mean {list}?"),
                n if n > 5 => format!("I see {n} that fit \"{what}\", for example {list}. Which one do you mean?"),
                _ => format!("Which one do you mean by \"{what}\": {list}?"),
            };
            Some(Which { question, track, options })
        };
        let here = |place: &[String]| place.is_empty() || names_words(place, &view.window);
        let control = match act {
            Act::Click { control } | Act::Type { control, .. } => view.control(*control),
            _ => None,
        };
        for (i, t) in self.tracks.iter().enumerate().filter(|(_, t)| !t.seen) {
            // The value to copy is there twice. Asked before the window that shows it is left.
            if let (Check::Copied { what, .. }, None) = (&t.check, &t.source) {
                if t.values.len() > 1 && matches!(act, Act::Open { .. } | Act::Type { .. }) {
                    return made(i, &what.join(" "), t.values.clone());
                }
            }
            let Some(c) = control else { continue };
            match &t.check {
                Check::Gone { name, place } if t.name.is_empty() && here(place) => {
                    let rows = rows_like(view, name);
                    let touched = rows.iter().any(|r| r.id == c.id || (!c.near.is_empty() && r.name == c.near));
                    if touched && (rows.len() > 1 || view.cut) {
                        return made(i, name, rows.iter().map(|r| r.name.clone()).collect());
                    }
                }
                Check::Text { label, place, text } => {
                    if !matches!(act, Act::Type { text: typed, .. } if same_value(typed, text)) {
                        continue;
                    }
                    let label = if here(place) { label } else if label.is_empty() { place } else { continue };
                    if let Some(two) = several(label, t.nth, &boxes(view), c) {
                        return made(i, &label.join(" "), two);
                    }
                }
                Check::Copied { label, place, .. } if here(place) && matches!(act, Act::Type { .. }) => {
                    if let Some(two) = several(label, t.nth, &boxes(view), c) {
                        return made(i, &label.join(" "), two);
                    }
                }
                Check::Switched { label, place, .. } if here(place) => {
                    let switches: Vec<&Control> = view.controls.iter().filter(|c| c.role == Role::Check && c.on.is_some()).collect();
                    if let Some(two) = several(label, t.nth, &switches, c) {
                        return made(i, &label.join(" "), two);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// The owner said which one. From here on only that one counts. `false`: the answer fits none, or two.
    pub(crate) fn meant(&mut self, which: &Which, said: &str) -> bool {
        let Some(i) = super::unclear::pick(&which.options, said) else { return false };
        let one = which.options[i].clone();
        let twins = which.options.iter().any(|o| o.ends_with(" (first)"));
        let t = &mut self.tracks[which.track];
        match &mut t.check {
            Check::Gone { name, .. } => *name = one,
            Check::Copied { .. } if t.values.len() > 1 && t.source.is_none() => {
                t.source = Some(t.values.iter().position(|v| *v == one).and_then(|i| t.raw.get(i).cloned()).unwrap_or(one));
                t.chosen = true;
            }
            Check::Text { label, place, .. } => {
                // "Write hello in the phone box": the place was the name of a box.
                if label.is_empty() {
                    *label = std::mem::take(place);
                }
                if twins {
                    t.nth = Some(i);
                } else {
                    *label = words(&one);
                }
            }
            Check::Copied { .. } | Check::Switched { .. } if twins => t.nth = Some(i),
            Check::Copied { label, .. } | Check::Switched { label, .. } => *label = words(&one),
            _ => return false,
        }
        true
    }

    /// The step takes something else than the owner's words say, and the right one is on the screen.
    pub(crate) fn not_meant(&self, act: &Act, view: &View) -> Option<String> {
        let here = |place: &[String]| place.is_empty() || names_words(place, &view.window);
        match act {
            Act::Type { control, text } => {
                let c = view.control(*control).filter(|c| !risk::lookup(c))?;
                let all = boxes(view);
                let mut other = None;
                for t in &self.tracks {
                    let (label, wanted) = match &t.check {
                        Check::Text { label, place, text } if here(place) => (label, Some(text)),
                        Check::Copied { label, place, .. } if here(place) => (label, t.source.as_ref()),
                        _ => continue,
                    };
                    if label.is_empty() || !wanted.is_some_and(|w| same_value(w, text)) {
                        continue;
                    }
                    match find_nth(label, t.nth, &all) {
                        Some(right) if right.id == c.id => return None,
                        Some(right) if !t.seen => other = Some(right.label()),
                        _ => {}
                    }
                }
                other.map(|o| format!("that text belongs in \"{}\"", super::prompt::clean(&o, 60)))
            }
            Act::Click { control } => {
                let c = view.control(*control).filter(|c| c.role == Role::Item)?;
                self.tracks.iter().find_map(|t| match &t.check {
                    Check::Gone { name, .. } if !t.seen && !t.name.is_empty() && c.name != t.name && norm(&c.name).contains(&norm(name)) => {
                        Some(format!("the owner means \"{}\"", super::prompt::clean(&t.name, 60)))
                    }
                    _ => None,
                })
            }
            _ => None,
        }
    }

    /// Every look while a step takes effect. A program can change a box between the press and the sending.
    pub(crate) fn watch(&mut self, view: &View) {
        for t in &mut self.tracks {
            let text = match &t.check {
                Check::Text { text, .. } => text,
                Check::Copied { .. } => t.source.as_ref().unwrap_or(&t.name),
                _ => continue,
            };
            if t.seen && t.window == Some(view.window.id) {
                if let Some(c) = t.control.and_then(|c| again(view, c, &t.name)) {
                    // An empty box is what is left after sending.
                    let empty = c.value.as_deref().unwrap_or("").trim().is_empty();
                    t.slipped |= !empty && !box_has(c, text, &self.typed, view.window.id);
                }
            }
        }
    }

    /// Every settled look goes through here.
    pub(crate) fn observe(&mut self, view: &View) {
        if self.tracks.iter().any(|t| !t.seen && t.waiting.as_ref().is_some_and(|p| !p.failed)) {
            self.watch(view);
        }
        for t in self.tracks.iter_mut().filter(|t| t.slipped && t.kept != Kept::No) {
            t.doubt = Some(format!("{} changed while I did it", t.check.describe()));
        }
        let typed = &self.typed;
        for t in &mut self.tracks {
            match &t.check {
                Check::Window { place } => {
                    if names_words(place, &view.window) && !view.busy {
                        t.seen = true;
                        t.window = Some(view.window.id);
                    }
                }
                Check::Text { label, place, text } => {
                    let hit = holds(view, label, t.nth, place, text, typed);
                    settle(t, view, hit);
                }
                Check::Copied { what, from, label, place } => {
                    let target = !place.is_empty() && names_words(place, &view.window);
                    let source = if from.is_empty() { !target } else { names_words(from, &view.window) };
                    if source && !view.busy && !t.chosen {
                        let found = read_values(view, what);
                        match found.as_slice() {
                            [] => {}
                            [(_, v)] => {
                                t.source = Some(v.clone());
                                t.values.clear();
                            }
                            _ if t.source.is_none() => {
                                (t.values, t.raw) = found.into_iter().unzip();
                            }
                            _ => {}
                        }
                    }
                    if let Some(value) = t.source.clone().filter(|_| !source || target) {
                        let hit = holds(view, label, t.nth, place, &value, typed);
                        settle(t, view, hit);
                    }
                }
                Check::Switched { label, on, place } => {
                    if !place.is_empty() && !names_words(place, &view.window) {
                        continue;
                    }
                    let switches: Vec<&Control> = view.controls.iter().filter(|c| c.role == Role::Check && c.on.is_some()).collect();
                    let hit = find_nth(label, t.nth, &switches).map(|c| (c.id, c.on == Some(*on)));
                    settle(t, view, hit);
                }
                Check::Gone { name, place } => {
                    let items: Vec<&Control> = view.controls.iter().filter(|c| c.role == Role::Item).collect();
                    if t.name.is_empty() && (place.is_empty() || names_words(place, &view.window)) {
                        // The row that is called exactly so, or the only one that has it in its name.
                        let exact = items.iter().find(|c| norm(&c.name) == norm(name));
                        let mut part = items.iter().filter(|c| norm(&c.name).contains(&norm(name)));
                        let only = part.next().filter(|_| part.next().is_none() && !view.cut);
                        if let Some(c) = exact.or(only) {
                            t.name.clone_from(&c.name);
                            t.source = Some(view.window.title.clone());
                        }
                    }
                    let there = items.iter().any(|c| c.name == t.name);
                    if there {
                        t.seen = false;
                    }
                    if let Some(p) = &mut t.waiting {
                        p.notice_failure(view);
                        t.seen = !there && !p.failed && !view.cut && !view.busy && t.source.as_deref() == Some(view.window.title.as_str());
                    }
                }
                Check::Saved { name } => {
                    if let Some(p) = &mut t.waiting {
                        if view.window.pid != p.pid || view.busy {
                            continue;
                        }
                        p.notice_failure(view);
                        let news = news(p, view);
                        let title = norm(&view.window.title);
                        let asking = title.starts_with("save") || title.contains("confirm");
                        let named = name.as_deref().is_none_or(|n| has_name(&title, n));
                        // Something has to show it: the mark for unsaved changes went away, the window that asked is
                        // closed, the new name is in the title, or the program says so.
                        p.closed |= p.asks && view.window.id != p.window;
                        p.firm = (p.marked && view.window.id == p.window && !unsaved(view))
                            || (name.is_some() && named && news.iter().any(|s| *s == view.window.title))
                            || news.iter().any(|s| past(&["saved"], s));
                        t.seen = !p.failed && !asking && named && (p.firm || p.closed) && !unsaved(view);
                    }
                }
                Check::Did { risk, .. } => {
                    if let Some(p) = &mut t.waiting {
                        if view.busy {
                            continue;
                        }
                        p.notice_failure(view);
                        let news = news(p, view);
                        let told = news.iter().any(|s| past(said_done(*risk), s));
                        // A chat shows what was sent as a new line.
                        let echo = *risk == Risk::Send && p.sent.iter().any(|t| news.iter().any(|s| count(s, t) > 0));
                        // A mail window that closed. For the others that is not enough: a payment has more than one page.
                        p.closed |= *risk == Risk::Send && view.window.id != p.window && view.window.pid == p.pid;
                        p.firm |= told || echo;
                        t.seen = !p.failed && (p.firm || p.closed);
                    }
                }
            }
        }
    }

    /// A step ran.
    pub(crate) fn after(&mut self, e: &Event) {
        let w = e.before.window.id;
        match e.act {
            Act::Type { control, text } => {
                let c = e.before.control(*control);
                let label = c.map(Control::label).unwrap_or_default();
                if !self.typed.iter().any(|t| t.window == w && (t.control == *control || t.label == label) && t.text == *text) {
                    self.typed.push(Typed {
                        window: w,
                        control: *control,
                        label,
                        lookup: c.is_some_and(risk::lookup),
                        document: c.is_some_and(|c| c.role == Role::Document),
                        text: text.clone(),
                        before: c.and_then(|c| c.value.clone()).unwrap_or_default(),
                        title: e.before.window.title.clone(),
                    });
                }
                // An edit after saving is not saved.
                for t in self.tracks.iter_mut().filter(|t| matches!(t.check, Check::Saved { .. })) {
                    t.seen = false;
                    t.waiting = None;
                }
            }
            Act::Click { control } => {
                if let Some(c) = e.before.control(*control).filter(|c| c.role == Role::Check) {
                    if let (Some(was), false) = (c.on, self.flipped.iter().any(|f| f.window == w && (f.control == *control || f.label == c.label()))) {
                        self.flipped.push(Flipped { window: w, control: *control, label: c.label(), was });
                    }
                }
            }
            Act::Key { key } if matches!(key.as_str(), "ctrl+v" | "delete" | "backspace") => {
                // The box with the cursor may be scrolled out of sight. (A deletion the owner agreed to counts below.)
                if e.question.is_none() && !boxes(e.before).iter().any(|c| c.focused) {
                    self.edited.push("something I could not see".into());
                }
                for old in boxes(e.before) {
                    let Some(new) = again(e.after, old.id, &old.label()) else {
                        if old.focused {
                            self.edited.push(old.label()); // what the key did there cannot be seen
                        }
                        continue;
                    };
                    if new.value == old.value {
                        continue;
                    }
                    if old.role == Role::Document {
                        self.edited.push(old.label());
                        continue;
                    }
                    self.typed.push(Typed {
                        window: w,
                        control: old.id,
                        label: old.label(),
                        lookup: risk::lookup(old),
                        document: false,
                        text: new.value.clone().unwrap_or_default(),
                        before: old.value.clone().unwrap_or_default(),
                        title: e.before.window.title.clone(),
                    });
                }
            }
            _ => {}
        }

        let pressed = match e.act {
            Act::Click { control } => e.before.control(*control),
            _ => None,
        };
        let name = pressed.map(|c| norm(&c.name)).unwrap_or_default();
        let asked_name = norm(&e.before.window.title).starts_with("save");
        let saves = matches!(e.act, Act::Key { key } if key == "ctrl+s" || (key == "enter" && asked_name)) || name == "save" || name == "save as" || SAVE_NOW.contains(&name.as_str());
        let replaces = e.question.is_some_and(|q| asks_to_replace(q));
        let pending = || Pending {
            pid: e.before.window.pid,
            window: w,
            title: e.before.window.title.clone(),
            asks: !matches!(e.act, Act::Key { key } if key == "ctrl+s"),
            said: said(e.before).map(String::from).collect(),
            sent: self.typed.iter().filter(|t| t.window == w).map(|t| t.text.clone()).collect(),
            marked: unsaved(e.before),
            failed: false,
            complaints: vec![],
            firm: false,
            closed: false,
        };

        if let Some(q) = e.question {
            let mut asked_for = replaces && self.tracks.iter().any(|t| matches!(t.check, Check::Saved { .. }));
            for i in 0..self.tracks.len() {
                let clause = self.tracks[i].clause;
                let wanted = match &self.tracks[i].check {
                    Check::Did { risk, about, by } => {
                        q.risk == *risk
                            && concerns(q, about)
                            && (by.is_empty() || by.iter().any(|b| has_all(&q.step, &words(b))))
                            && self.contents_ready(clause, w)
                    }
                    Check::Gone { .. } => {
                        let row = self.tracks[i].name.as_str();
                        let mut chosen = q.details.iter().filter(|(l, _)| l == "selected").peekable();
                        let names = if chosen.peek().is_some() { chosen.all(|(_, v)| v == row) } else { concerns(q, &words(row)) };
                        q.risk == Risk::Delete && !row.is_empty() && names
                    }
                    _ => false,
                };
                // "Do you want to delete the selected file?" goes with the question that named it.
                let same_deed = self.tracks[i].waiting.as_ref().is_some_and(|p| {
                    match &self.tracks[i].check {
                        Check::Gone { .. } => {
                            q.risk == Risk::Delete
                                && p.pid == e.before.window.pid
                                && p.window != w
                                && !q.details.iter().any(|(l, _)| l == "selected")
                        }
                        // "Merge", then "Confirm merge" on the same page. Never for something sent: that would be a second one.
                        Check::Did { risk: risk @ (Risk::Merge | Risk::Pay), .. } => {
                            q.risk == *risk && p.window == w && (*risk == Risk::Pay || p.title == e.before.window.title)
                        }
                        _ => false,
                    }
                });
                let open = self.tracks[i].waiting.as_ref().is_some_and(|p| !p.failed);
                let wanted = same_deed || (wanted && !open);
                // "Merge" and then "Confirm merge" are one deed: a second question while nothing shows yet goes with it.
                if wanted && !self.tracks[i].seen {
                    // What was scrolled out of sight may have been changed by the program since it was typed.
                    let hidden = self.tracks[..i].iter().find(|t| {
                        matches!(t.check, Check::Text { .. } | Check::Copied { .. } | Check::Switched { .. })
                            && t.window == Some(w)
                            && t.control.is_some_and(|c| again(e.before, c, &t.name).is_none())
                    });
                    self.tracks[i].doubt = hidden.map(|t| format!("I could not see {} at the moment I did it", t.check.describe()));
                    let new = pending();
                    self.tracks[i].wait_for(new);
                    asked_for = true;
                    break;
                }
            }
            self.approved.push((q.step.clone(), asked_for));
        }
        if (saves || replaces) && e.changed {
            for t in self.tracks.iter_mut().filter(|t| matches!(t.check, Check::Saved { .. })) {
                t.wait_for(pending());
            }
        }

        for t in &mut self.tracks {
            let slipped = std::mem::take(&mut t.slipped);
            if slipped && t.window == Some(w) && (e.question.is_some() || saves || KEEPS.contains(&name.as_str())) {
                t.doubt = Some(format!("{} changed while I did it", t.check.describe()));
            }
        }

        // Boxes that are gone now: did this step take their contents along?
        let keeps = e.question.is_some() || saves || KEEPS.contains(&name.as_str());
        let gone = |window: Option<u64>, control: Option<u64>, name: &str| {
            window == Some(w) && !e.after.cut && control.is_some_and(|c| e.after.window.id == w && again(e.after, c, name).is_none())
        };
        for t in &mut self.tracks {
            if !matches!(t.check, Check::Text { .. } | Check::Copied { .. } | Check::Switched { .. }) || !t.seen || t.window != Some(w) {
                continue;
            }
            if e.question.is_some_and(|q| q.risk != Risk::Delete) {
                t.kept = Kept::Sent;
            } else if keeps && t.kept == Kept::No {
                t.kept = Kept::Saved;
            } else if gone(t.window, t.control, &t.name) && t.kept == Kept::No {
                t.seen = false;
            }
        }
        self.observe(e.after);
    }

    /// Everything the owner said before this is there, and what the same clause wants to go out stands in this window.
    fn contents_ready(&self, clause: usize, window: u64) -> bool {
        let content = |t: &&Track| t.clause <= clause && matches!(t.check, Check::Text { .. } | Check::Copied { .. });
        // "Fill in the form and submit it": submitted from that window, and not from one that came up in between.
        let sends = self.tracks.iter().any(|t| t.clause == clause && matches!(t.check, Check::Did { risk: Risk::Send, .. }));
        if sends && self.tracks.iter().filter(content).next_back().is_some_and(|t| t.window != Some(window)) {
            return false;
        }
        self.tracks
            .iter()
            .filter(|t| t.clause <= clause && matches!(t.check, Check::Text { .. } | Check::Copied { .. } | Check::Switched { .. }))
            .all(|t| t.seen && (t.clause < clause || t.window == Some(window)))
    }

    /// What NEXUS typed into this window and what is scrolled out of sight now. The owner has to hear it before a yes.
    pub(crate) fn typed_out_of_sight(&self, view: &View) -> Vec<(String, String)> {
        self.typed
            .iter()
            .filter(|t| t.window == view.window.id && again(view, t.control, &t.label).is_none())
            .map(|t| (format!("{} (typed before, not visible now)", t.label), t.text.clone()))
            .collect()
    }

    /// Something is on its way out of this window and nothing shows yet. Typing now could change what goes out.
    pub(crate) fn sending_from(&self, window: u64) -> bool {
        self.tracks.iter().any(|t| {
            matches!(t.check, Check::Did { risk: Risk::Send, .. }) && !t.seen && t.waiting.as_ref().is_some_and(|p| p.window == window && !p.failed)
        })
    }

    /// The last look. What turns out not to be there counts as missing again. `Ok`: what was seen, one line each. `Err`: what is missing or was not asked for.
    pub(crate) fn confirm(&mut self, front: &View, at: &mut Look) -> Result<Vec<String>, String> {
        if !self.open.is_empty() {
            return Err(format!("I can't tell from the screen whether \"{}\" is done", self.open.join(" ")));
        }
        if self.tracks.is_empty() {
            return Err("I can't tell when this would be finished".into());
        }
        let missing = self.missing();
        if !missing.is_empty() {
            return Err(format!("I don't see this yet: {}", missing.join(", ")));
        }
        let last = self.tracks.len() - 1;
        for (i, t) in self.tracks.iter_mut().enumerate() {
            if let Check::Window { place } = &t.check {
                if i == last && !names_words(place, &front.window) {
                    t.seen = false;
                    return Err(format!("{} is not in front", place.join(" ")));
                }
            }
            if let Some(doubt) = &t.doubt {
                return Err(doubt.clone());
            }
            if let Some(p) = &mut t.waiting {
                // Closed, or only behind another window?
                let behind = at(p.window)?;
                let undone = matches!(t.check, Check::Saved { .. }) && behind.as_ref().is_some_and(unsaved);
                if undone || (!p.firm && p.closed && behind.is_some()) {
                    t.seen = false;
                    p.closed = false;
                    return Err(format!("I can't see that it is {}", t.check.describe()));
                }
            }
            if !matches!(t.check, Check::Text { .. } | Check::Copied { .. } | Check::Switched { .. }) || t.kept != Kept::No {
                continue;
            }
            let view = t.window.map_or(Ok(None), &mut *at)?.ok_or_else(|| format!("the window with {} is closed", t.check.describe()))?;
            let still = match (&t.check, t.control.and_then(|c| again(&view, c, &t.name))) {
                (Check::Switched { on, .. }, Some(c)) => c.on == Some(*on),
                (Check::Text { text, .. }, Some(c)) => box_has(c, text, &self.typed, view.window.id),
                (Check::Copied { .. }, Some(c)) => {
                    t.source.as_deref().is_some_and(|text| box_has(c, text, &self.typed, view.window.id))
                }
                _ => false,
            };
            if !still {
                t.seen = false;
                return Err(format!("I no longer see {}", t.check.describe()));
            }
            let form = t.control.and_then(|c| again(&view, c, &t.name)).is_some_and(|c| matches!(c.role, Role::Edit | Role::Check));
            if form && view.controls.iter().any(|c| c.enabled && c.role == Role::Button && SAVE_NOW.contains(&norm(&c.name).as_str())) {
                return Err(format!("{} is not saved yet", t.check.describe()));
            }
        }
        if let Some(extra) = self.not_asked_for(at) {
            return Err(extra);
        }
        Ok(self.tracks.iter().map(|t| t.check.describe()).collect())
    }

    /// Text, switches and risky steps that nobody asked for and that are still there.
    fn not_asked_for(&self, at: &mut Look) -> Option<String> {
        if let Some((step, _)) = self.approved.iter().find(|(_, asked)| !asked) {
            return Some(format!("I also did this: {step}"));
        }
        if let Some(label) = self.edited.first() {
            return Some(format!("I also changed {}", super::prompt::clean(label, 40)));
        }
        for (i, t) in self.typed.iter().enumerate() {
            let same_box = |o: &Typed| o.window == t.window && (o.control == t.control || o.label == t.label);
            let dialog_name = norm(&t.title).starts_with("save") && self.tracks.iter().any(|t| matches!(t.check, Check::Saved { .. }));
            if dialog_name || t.lookup || (!t.document && self.typed[..i].iter().any(same_box)) {
                continue;
            }
            // A box somebody asked about was checked above, whatever was typed into it on the way.
            let wanted = self.tracks.iter().any(|k| {
                k.window == Some(t.window)
                    && (k.control == Some(t.control) || k.name == t.label)
                    && match &k.check {
                        Check::Text { text, .. } => !t.document || same_value(text, &t.text),
                        Check::Copied { .. } => !t.document || k.source.as_deref().is_some_and(|s| same_value(s, &t.text)),
                        _ => false,
                    }
            });
            if wanted {
                continue;
            }
            let there = match at(t.window) {
                Ok(v) => v,
                Err(why) => return Some(why),
            };
            let still = match there {
                Some(v) => match again(&v, t.control, &t.label) {
                    Some(c) if t.document => count(c.value.as_deref().unwrap_or(""), &t.text) > count(&t.before, &t.text),
                    Some(c) => c.value.as_deref().unwrap_or("") != t.before,
                    None => true, // out of sight is not gone
                },
                None => true, // nor is a window that closed: programs keep drafts
            };
            if still {
                return Some(format!("I also wrote into {}", super::prompt::clean(&t.label, 40)));
            }
        }
        for f in &self.flipped {
            let wanted = self.tracks.iter().any(|k| matches!(k.check, Check::Switched { .. }) && (k.control == Some(f.control) || k.name == f.label));
            let now = at(f.window).ok().flatten().and_then(|v| again(&v, f.control, &f.label).and_then(|c| c.on));
            if !wanted && now != Some(f.was) {
                return Some(format!("I also changed {}", super::prompt::clean(&f.label, 40)));
            }
        }
        None
    }
}

fn said(view: &View) -> impl Iterator<Item = &str> {
    std::iter::once(view.window.title.as_str()).chain(view.texts.iter().map(String::as_str))
}

fn has_name(title: &str, name: &str) -> bool {
    let name = norm(name);
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    title.match_indices(&name).any(|(i, n)| edge(title[..i].chars().next_back()) && edge(title[i + n.len()..].chars().next()))
}

fn asks_to_replace(q: &Question) -> bool {
    q.says.iter().chain([&q.window, &q.step]).any(|t| {
        let t = norm(t);
        t.contains("replace") || t.contains("overwrite") || t.contains("already exists")
    })
}

/// Was the owner's yes about these things? Only words the owner saw in the question count.
fn concerns(q: &Question, about: &[String]) -> bool {
    let mut all = format!("{} {} {} {}", q.step, q.app, q.window, q.says.join(" "));
    for (label, value) in &q.details {
        all.push_str(&format!(" {label} {value}"));
    }
    about.is_empty() || has_all(&all, about)
}

fn box_has(c: &Control, text: &str, typed: &[Typed], window: u64) -> bool {
    let value = c.value.as_deref().unwrap_or("");
    let ours = typed.iter().find(|t| t.window == window && (t.control == c.id || t.label == c.label()) && count(&t.text, text) > 0);
    match (c.role, ours) {
        // A document has other text too: ours must have been added exactly once.
        (Role::Document, Some(t)) => count(value, text) == count(&t.before, text) + 1,
        (Role::Document, None) => false,
        _ => same_value(value, text),
    }
}

/// The box this check means in this window, and whether it holds the text.
fn holds(view: &View, label: &[String], nth: Option<usize>, place: &[String], text: &str, typed: &[Typed]) -> Option<(u64, bool)> {
    let in_place = place.is_empty() || names_words(place, &view.window);
    let all = boxes(view);
    // "Write hello in the subject": the place is the name of a box.
    let label: &[String] = if in_place { label } else if label.is_empty() { place } else { return None };
    if !label.is_empty() {
        let c = find_nth(label, nth, &all)?;
        return Some((c.id, box_has(c, text, typed, view.window.id)));
    }
    // No box named: the one NEXUS typed it into.
    all.iter()
        .filter(|c| typed.iter().any(|t| t.window == view.window.id && (t.control == c.id || t.label == c.label()) && same_value(&t.text, text)))
        .map(|c| (c.id, box_has(c, text, typed, view.window.id)))
        .max_by_key(|(_, yes)| *yes)
}

fn settle(t: &mut Track, view: &View, hit: Option<(u64, bool)>) {
    if t.kept == Kept::Sent {
        return;
    }
    if let Some((control, yes)) = hit {
        t.seen = yes;
        t.kept = if yes { t.kept } else { Kept::No };
        t.window = Some(view.window.id);
        t.control = Some(control);
        t.name = view.control(control).map(Control::label).unwrap_or_default();
    }
}

// ── Reading the sentence ─────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub text: String,
    pub low: String,
    pub quoted: bool,
    /// A comma, a semicolon or a full stop behind it.
    pub pause: bool,
}

pub(crate) fn tokens(request: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let text = request.replace(['“', '”', '„'], "\"");
    for (i, part) in text.split('"').enumerate() {
        if i % 2 == 1 && !part.trim().is_empty() {
            out.push(Token { text: part.trim().to_string(), low: norm(part), quoted: true, pause: false });
            continue;
        }
        for w in part.split_whitespace() {
            let bare = w.trim_end_matches([',', ';', '.', '!', '?', ':']);
            let pause = w.len() > bare.len() && !w.ends_with(':');
            if bare.is_empty() {
                if let Some(last) = out.last_mut() {
                    last.pause |= pause;
                }
                continue;
            }
            out.push(Token { text: bare.to_string(), low: norm(bare), quoted: false, pause });
        }
    }
    out
}

const VERBS: &[&str] = &[
    "open", "launch", "start", "go", "switch", "write", "type", "put", "enter", "set", "change", "fill", "paste",
    "copy", "take", "turn", "enable", "disable", "check", "uncheck", "tick", "untick", "delete", "remove", "erase",
    "save", "send", "email", "message", "pay", "buy", "merge", "shut", "shutdown", "restart", "reboot", "submit",
    "post", "publish", "rename", "move", "close", "find", "search", "click", "press", "play", "pause", "create",
    "make", "add", "book", "cancel", "reply", "forward", "print", "read", "show", "tell", "scroll", "select", "choose",
    "download", "upload", "share", "archive", "mark",
];

pub(crate) const FILLER: &[&str] = &[
    "the", "a", "an", "my", "this", "that", "please", "field", "box", "cell", "setting", "option", "app", "program",
    "window", "file", "folder", "document", "page", "called", "named", "it", "them", "new", "text", "for", "me", "from",
    "into", "in", "on", "to", "of", "and", "with", "as", "to", "now", "value",
];

pub(crate) fn strip(tokens: &[Token]) -> Vec<String> {
    let all: Vec<String> = tokens.iter().flat_map(|t| words(&t.text)).collect();
    let kept: Vec<String> = all.iter().filter(|w| !FILLER.contains(&w.as_str())).cloned().collect();
    kept
}

/// The text these words stand for. A quoted text is meant exactly as it stands; words beside it that say something
/// more ("tomorrow at nine") were not understood, and then there is no text.
fn join(tokens: &[Token]) -> Option<String> {
    if tokens.iter().any(|t| t.quoted) {
        let beside: Vec<Token> = tokens.iter().filter(|t| !t.quoted).cloned().collect();
        let mut quoted = tokens.iter().filter(|t| t.quoted);
        return quoted.next().filter(|_| quoted.next().is_none() && strip(&beside).is_empty()).map(|q| q.text.clone());
    }
    // "a poem about rain" says what to write and is not itself the text.
    let describes = tokens.first().is_some_and(|t| ["a", "an", "some", "something", "what"].contains(&t.low.as_str()))
        || tokens.iter().any(|t| t.low == "about");
    let all = tokens.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ");
    (!all.is_empty() && !describes).then_some(all)
}

pub(crate) fn clauses(tokens: Vec<Token>) -> Vec<Vec<Token>> {
    let mut out: Vec<Vec<Token>> = vec![Vec::new()];
    let mut i = 0;
    while i < tokens.len() {
        let is = |k: usize, w: &str| tokens.get(k).is_some_and(|t| !t.quoted && t.low == w);
        let verb = |k: usize| tokens.get(k).is_some_and(|t| !t.quoted && VERBS.contains(&t.low.as_str()));
        let mut k = i;
        while is(k, "and") || is(k, "then") || is(k, "afterwards") || is(k, "also") {
            k += 1;
        }
        let paused = i > 0 && tokens[i - 1].pause;
        // "with subject X and message Y": still the same mail.
        let mail_part = verb(k)
            && tokens[k].low == "message"
            && out.last().is_some_and(|c| c.iter().any(|t| !t.quoted && t.low == "subject"));
        if (k > i || paused) && verb(k) && !mail_part && !out.last().is_some_and(Vec::is_empty) {
            out.push(Vec::new());
            i = k;
        }
        if let Some(t) = tokens.get(i) {
            if let Some(last) = out.last_mut() {
                last.push(t.clone());
            }
        }
        i += 1;
    }
    out.retain(|c| !c.is_empty());
    out
}

pub(crate) fn position(tokens: &[Token], any: &[&str]) -> Option<usize> {
    tokens.iter().position(|t| !t.quoted && any.contains(&t.low.as_str()))
}

fn last_position(tokens: &[Token], any: &[&str]) -> Option<usize> {
    tokens.iter().rposition(|t| !t.quoted && any.contains(&t.low.as_str()))
}

/// Split "… in the budget" off the end.
fn place_of(tokens: &[Token]) -> (&[Token], Vec<String>) {
    let quoted = tokens.iter().rposition(|t| t.quoted).map_or(0, |i| i + 1);
    match last_position(&tokens[quoted..], &["in", "into", "on", "to", "inside"]) {
        Some(i) if quoted + i > 0 && quoted + i + 1 < tokens.len() => {
            (&tokens[..quoted + i], strip(&tokens[quoted + i + 1..]))
        }
        _ => (tokens, Vec::new()),
    }
}

/// "city to Berlin and street to Main": pairs of a box and its text.
fn pairs(tokens: &[Token], links: &[&str], place: &[String]) -> Option<Vec<Check>> {
    let mut out = Vec::new();
    let mut rest = tokens;
    while !rest.is_empty() {
        let link = position(rest, links)?;
        let label = strip(&rest[..link]);
        let after = &rest[link + 1..];
        // The next pair starts at an "and" (or a comma) with another link behind it.
        let next = (0..after.len()).find(|&i| {
            let starts = !after[i].quoted && after[i].low == "and" || (i > 0 && after[i - 1].pause);
            starts && position(&after[i + 1..], links).is_some_and(|p| p > 0 || after[i].low != "and")
        });
        let text = join(&after[..next.unwrap_or(after.len())])?;
        if label.is_empty() {
            return None;
        }
        out.push(Check::Text { label, place: place.to_vec(), text });
        rest = match next {
            Some(n) if after[n].low == "and" => &after[n + 1..],
            Some(n) => &after[n..],
            None => &[],
        };
    }
    (!out.is_empty()).then_some(out)
}

const MAIL_PARTS: &[&str] = &["subject", "body", "text", "message", "saying"];

/// What a deed is about, without the words that only say what kind of thing it is.
fn thing(tokens: &[Token]) -> Vec<String> {
    let kinds = ["form", "order", "mail", "email", "message", "pull", "request", "pr", "cart", "basket", "post"];
    strip(tokens).into_iter().filter(|w| !kinds.contains(&w.as_str())).collect()
}

/// "to ann@x.com with subject Lunch and text See you at noon".
fn mail(tokens: &[Token]) -> Option<(Vec<Check>, Vec<String>)> {
    let mut checks = Vec::new();
    let mut about = Vec::new();
    // "… "On my way" to Ann in chat": where to. Without quotes "in" may belong to the text.
    let (tokens, place) = match tokens.iter().rposition(|t| t.quoted) {
        Some(q) => match last_position(&tokens[q..], &["in", "on", "via"]) {
            Some(i) => (&tokens[..q + i], strip(&tokens[q + i + 1..])),
            None => (tokens, vec![]),
        },
        None => (tokens, vec![]),
    };
    // "send Ann the message On my way", "send a message to Ann saying …", "send "On my way" to Ann"
    let first = tokens.iter().enumerate().position(|(i, t)| {
        // "a message to Ann": here the word is what is sent and not its content.
        let noun = tokens.get(i + 1).is_none_or(|n| !n.quoted && matches!(n.low.as_str(), "to" | "saying" | "with"));
        !t.quoted && MAIL_PARTS.contains(&t.low.as_str()) && !(noun && matches!(t.low.as_str(), "message" | "text"))
    });
    let at = first.unwrap_or(tokens.len());
    let (head, mut rest) = (tokens[..at].to_vec(), &tokens[at..]);
    let quoted = head.iter().find(|t| t.quoted).cloned();
    if let Some(q) = &quoted {
        checks.push(Check::Text { label: vec![], place: vec![], text: q.text.clone() });
    }
    let people: Vec<Token> = head
        .into_iter()
        .filter(|t| !t.quoted && !["email", "e-mail", "mail", "message", "sms", "chat", "note"].contains(&t.low.as_str()))
        .collect();
    let to = strip(&people);
    if to.len() == 1 && to[0].contains('@') {
        checks.push(Check::Text { label: vec!["to".into()], place: vec![], text: to[0].clone() });
    }
    about.extend(to);
    while !rest.is_empty() {
        let key = rest[0].low.clone();
        let next = (2..rest.len()).find(|&i| {
            !rest[i].quoted
                && MAIL_PARTS.contains(&rest[i].low.as_str())
                && !rest[i - 1].quoted
                && matches!(rest[i - 1].low.as_str(), "and" | "with")
        });
        let part = &rest[1..next.map_or(rest.len(), |n| n - 1)];
        let part = if part.first().is_some_and(|t| !t.quoted && t.low == "saying") { &part[1..] } else { part };
        let text = join(part)?;
        let label = match key.as_str() {
            "subject" => vec!["subject".to_string()],
            _ if next.is_some() || checks.iter().any(|c| matches!(c, Check::Text { label, .. } if !label.is_empty())) => vec!["body".into()],
            _ => vec![],
        };
        checks.push(Check::Text { label, place: vec![], text });
        rest = next.map_or(&[], |n| &rest[n..]);
    }
    about.extend(place.iter().cloned());
    for c in &mut checks {
        if let Check::Text { place: at, .. } = c {
            at.clone_from(&place);
        }
    }
    Some((checks, about))
}

fn read_checks(request: &str, open: &mut Vec<String>) -> Vec<(usize, Check)> {
    let mut tokens = tokens(request);
    while tokens.first().is_some_and(|t| !t.quoted && ["nexus", "please", "can", "could", "you", "hey", "now", "then"].contains(&t.low.as_str())) {
        tokens.remove(0);
    }
    let mut out: Vec<(usize, Check)> = Vec::new();
    let mut last_place: Vec<String> = Vec::new();
    let mut copying: Option<(Vec<String>, Vec<String>)> = None;
    let all = clauses(tokens);
    for (n, clause) in all.iter().enumerate() {
        let verb = clause[0].low.as_str();
        let body = &clause[1..];
        let before = out.len();
        let mut add = |c: Check| out.push((n, c));
        match verb {
            "open" | "launch" | "start" | "go" | "switch" | "show"
                if !(verb == "switch" && body.first().is_some_and(|t| matches!(t.low.as_str(), "on" | "off"))) =>
            {
                let place = strip(body);
                if !place.is_empty() {
                    last_place = place.clone();
                    add(Check::Window { place });
                }
            }
            "copy" | "take" => {
                let (what, from) = match last_position(body, &["from", "in", "of"]) {
                    Some(i) => (strip(&body[..i]), strip(&body[i + 1..])),
                    None => (strip(body), last_place.clone()),
                };
                // "copy the total from the invoice to B2 in the budget"
                if let Some(t) = position(body, &["to", "into"]) {
                    let source = &body[..t];
                    let (what, from) = match last_position(source, &["from", "in", "of"]) {
                        Some(i) => (strip(&source[..i]), strip(&source[i + 1..])),
                        None => (strip(source), last_place.clone()),
                    };
                    let (label, place) = target(&body[t + 1..]);
                    if !what.is_empty() && !(label.is_empty() && place.is_empty()) {
                        add(Check::Copied { what, from, label, place });
                    }
                } else if !what.is_empty() && all.get(n + 1).is_some_and(|c| matches!(c[0].low.as_str(), "put" | "paste" | "enter" | "type" | "write")) {
                    copying = Some((what, from));
                    continue;
                }
            }
            "put" | "paste" | "enter" | "type" | "write"
                if copying.is_some() && body.first().is_some_and(|t| !t.quoted && matches!(t.low.as_str(), "it" | "that" | "in" | "into" | "to")) =>
            {
                if let Some((what, from)) = copying.take() {
                    let skip = usize::from(matches!(body[0].low.as_str(), "it" | "that"));
                    let rest = &body[skip..];
                    let rest = if rest.first().is_some_and(|t| matches!(t.low.as_str(), "in" | "into" | "to")) { &rest[1..] } else { rest };
                    let (label, place) = target(rest);
                    if !(label.is_empty() && place.is_empty()) {
                        add(Check::Copied { what, from, label, place });
                    }
                }
            }
            "write" | "type" | "put" | "enter" | "add" => {
                let (text, place) = place_of(body);
                let (text, label) = if place.is_empty() { (text, vec![]) } else {
                    // "write hello into the subject in mail"
                    let (shorter, label) = place_of(text);
                    if text.iter().any(|t| t.quoted) && !label.is_empty() { (shorter, label) } else { (text, vec![]) }
                };
                // "enter "Dentist" in title and "Monday" in date"
                let starts: Vec<usize> = (0..body.len())
                    .filter(|&i| body[i].quoted && (i == 0 || body[i - 1].pause || (!body[i - 1].quoted && body[i - 1].low == "and")))
                    .collect();
                if starts.len() > 1 && starts[0] == 0 {
                    let ends = starts[1..].iter().copied().chain([body.len()]);
                    let mut found = Vec::new();
                    for (from, to) in starts.iter().copied().zip(ends) {
                        let mut part = &body[from..to];
                        while part.last().is_some_and(|t| !t.quoted && t.low == "and") {
                            part = &part[..part.len() - 1];
                        }
                        let (text, place) = place_of(part);
                        if let (Some(text), false) = (join(text), place.is_empty()) {
                            found.push(Check::Text { label: vec![], place, text });
                        }
                    }
                    if found.len() == starts.len() {
                        for c in found {
                            add(c);
                        }
                    }
                } else if let Some(text) = join(text) {
                    add(Check::Text { label, place, text });
                }
            }
            "set" | "change" | "fill" => {
                let body = if verb == "fill" && body.first().is_some_and(|t| matches!(t.low.as_str(), "in" | "out")) { &body[1..] } else { body };
                let (short, place) = trailing_place(body);
                if let Some(found) = pairs(short, if verb == "fill" { &["with", "as"] } else { &["to"] }, &place) {
                    for c in found {
                        add(c);
                    }
                }
            }
            "turn" | "switch" | "enable" | "disable" | "check" | "uncheck" | "tick" | "untick" => {
                let word = position(body, &["on", "off"]);
                let on = match verb {
                    "enable" | "check" | "tick" => Some(true),
                    "disable" | "uncheck" | "untick" => Some(false),
                    _ => word.map(|i| body[i].low == "on"),
                };
                let mut rest = body.to_vec();
                if matches!(verb, "turn" | "switch") {
                    if let Some(i) = word {
                        rest.remove(i);
                    }
                }
                let (label, place) = place_of(&rest);
                let label = strip(label);
                if let (Some(on), false) = (on, label.is_empty()) {
                    add(Check::Switched { label, on, place });
                }
            }
            "delete" | "remove" | "erase" => {
                let (what, place) = match last_position(body, &["from", "in"]) {
                    Some(i) if i > 0 => (&body[..i], strip(&body[i + 1..])),
                    _ => (body, vec![]),
                };
                let name = if what.iter().any(|t| t.quoted) { join(what) } else { Some(strip(what).join(" ")) };
                if let Some(name) = name.filter(|n| !n.is_empty()) {
                    add(Check::Gone { name, place });
                }
            }
            "save" => match position(body, &["as"]) {
                Some(i) => {
                    if let Some(name) = join(&body[i + 1..]) {
                        add(Check::Saved { name: Some(name) });
                    }
                }
                _ if strip(body).is_empty() => add(Check::Saved { name: None }),
                _ => {}
            },
            "send" | "email" | "message" if body.iter().any(|t| !FILLER.contains(&t.low.as_str())) => {
                if let Some((contents, about)) = mail(body) {
                    for c in contents {
                        add(c);
                    }
                    add(Check::Did { risk: Risk::Send, about, by: &[] });
                }
            }
            "send" | "submit" | "post" | "publish" => add(Check::Did { risk: Risk::Send, about: thing(body), by: &[] }),
            "pay" | "buy" => add(Check::Did { risk: Risk::Pay, about: thing(body), by: &[] }),
            "merge" => add(Check::Did { risk: Risk::Merge, about: thing(body), by: &[] }),
            "shut" | "shutdown" | "restart" | "reboot" => {
                let about: Vec<String> = strip(body).into_iter().filter(|w| !matches!(w.as_str(), "down" | "computer" | "pc" | "laptop" | "machine")).collect();
                let by: &[&str] = if verb.starts_with("shut") { &["shut down", "shutdown", "power off", "turn off"] } else { &["restart", "reboot"] };
                add(Check::Did { risk: Risk::PowerOff, about, by });
            }
            _ => {}
        }
        if out.len() == before {
            open.push(clause.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" "));
        }
    }
    out
}

/// "B2 in the budget" or "the sheet": a box and a window, or only one of them.
fn target(tokens: &[Token]) -> (Vec<String>, Vec<String>) {
    match last_position(tokens, &["in", "of", "on"]) {
        Some(i) if i > 0 => (strip(&tokens[..i]), strip(&tokens[i + 1..])),
        _ => (vec![], strip(tokens)),
    }
}

/// Like `place_of`, but "to" belongs to the text here.
fn trailing_place(tokens: &[Token]) -> (&[Token], Vec<String>) {
    let quoted = tokens.iter().rposition(|t| t.quoted).map_or(0, |i| i + 1);
    match last_position(&tokens[quoted..], &["in", "inside", "on"]) {
        Some(i) if quoted + i > 0 && quoted + i + 1 < tokens.len() => (&tokens[..quoted + i], strip(&tokens[quoted + i + 1..])),
        _ => (tokens, Vec::new()),
    }
}
