//! When is it done? Read from the owner's own sentence before anything runs, and checked against the screen.
//!
//! The model has no say in this: it cannot move the finish line, and neither can a text on the screen. What this file
//! does not understand it keeps in `open`, and then the loop never says "done", only "I did this, please check".
//!
//! The three-way answer (seen, not seen, cannot tell) is DeskDive's (`src/models/verify/mod.rs`); Opensky's
//! `after()` gives the rules that a field can take a text back and that a button without a visible result counts as
//! not done. The checks themselves are NEXUS's own.

use super::risk::{self, Question, Risk};
use super::sentence::{self, FILLER};
use super::sums::Sum;
use super::files::{self, Deed, FileJob, Moved};
use super::{Act, Control, Event, Role, View, Window};

mod hand;
pub(crate) use hand::Hand;

/// Lower case, one space, no hidden characters.
pub(crate) fn norm(text: &str) -> String {
    crate::risk_words::normalize(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn words(text: &str) -> Vec<String> {
    norm(text)
        .replace('’', "'")
        .split(|c: char| !(c.is_alphanumeric() || "@.'_+".contains(c)))
        // "Notepad++" is another program than Notepad.
        .map(|w| if w.ends_with("++") { w.to_string() } else { w.trim_matches(['.', '\'', '+']).to_string() })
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
    let more: Vec<String> = all.iter().filter(|w| !w.contains('@')).flat_map(|w| w.split(['.', '_']).chain(w.strip_suffix("'s"))).map(String::from).collect();
    all.extend(more);
    all
}

fn has_all(text: &str, wanted: &[String]) -> bool {
    let have = parts(text);
    !wanted.is_empty() && wanted.iter().all(|w| have.iter().any(|h| same_word(h, w)))
}

/// Where people search.
pub(crate) const SITES: &[&str] = &["google", "youtube", "wikipedia", "amazon", "bing", "ebay", "github", "reddit", "netflix", "spotify", "chrome", "edge", "firefox", "opera", "brave", "vivaldi", "duckduckgo"];

/// Does this name mean this window?
pub(crate) fn names(name: &str, w: &Window) -> bool {
    names_words(&words(files::bare(name)), w)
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
    &["total", "amount due", "grand total", "total amount", "balance due", "total due", "invoice total", "order total", "amount payable", "total to pay", "total price"],
    &["to", "recipient", "recipients", "to recipients", "send to", "add recipients", "recipient email"],
    &["subject", "subject line", "topic"],
    &[
        "body", "message", "message body", "text", "mail text", "message text", "email body", "write a message", "type a message", "content", "email content",
        "message content", "compose email", "your message", "write your message", "type your message", "write something", "comments", "comment",
    ],
    &["email", "e mail", "email address", "your email", "mail address"],
    &["phone", "phone number", "telephone", "mobile", "mobile number", "mobile phone", "telephone number"],
    &["first name", "given name", "forename"],
    &["last name", "surname", "family name"],
    &["city", "town", "town city", "city town"],
    &["street", "street address", "address line 1"],
    &["zip", "zip code", "postal code", "postcode"],
    &["company", "company name", "organization", "organisation", "business name", "employer"],
    &["result", "display", "answer", "number"],
    &["title", "event name", "event title", "add a title", "name of the event", "event"],
    &["location", "place", "venue", "where", "add a location", "add location"],
    &["due date", "date due", "payment due", "due on", "due by", "payable by"],
    &["invoice number", "invoice no", "invoice id", "invoice nr"],
    &["order number", "order no", "order id", "order nr"],
    &["tax", "vat", "sales tax", "tax amount"],
];

/// The same label under its other names, the name itself first.
fn spellings(label: &[String]) -> Vec<Vec<String>> {
    let joined = label.join(" ");
    let mut all = vec![label.to_vec()];
    for group in SAME_LABEL {
        for own in group.iter().filter(|g| has_name(&joined, g)) {
            // "ann lee phone number" is "ann lee phone". A single "to" or "number" inside a longer name is not.
            if joined != **own && (joined.starts_with(own) || own.len() < 4) {
                continue;
            }
            all.extend(group.iter().filter(|g| *g != own).map(|g| words(&joined.replacen(own, g, 1))));
        }
    }
    all
}

/// A name without what it explains: "Message Body, press Alt+F10 to exit".
fn short(name: &str) -> &str {
    name.split([',', '(', ':']).next().unwrap_or(name)
}

/// All controls a label could mean: the best kind of match that there is, exact names before those that only contain
/// its words.
fn fitting<'a>(label: &[String], among: &[&'a Control]) -> Vec<&'a Control> {
    let named = |f: &dyn Fn(&Control) -> bool| among.iter().filter(|c| f(c)).copied().collect::<Vec<&'a Control>>();
    let names = spellings(label);
    for name in &names {
        let hits = [
            named(&|c| words(&c.label()) == *name),
            named(&|c| words(&c.name) == *name),
            named(&|c| words(short(&c.name)) == *name),
        ];
        if let Some(hits) = hits.into_iter().find(|h| !h.is_empty()) {
            return hits;
        }
    }
    // "To" is in half of all names.
    if label.len() == 1 && FILLER.contains(&label[0].as_str()) {
        return named(&|c| words(&c.name).first() == Some(&label[0]));
    }
    let short_names = |n: &Vec<String>| named(&|c| has_all(&format!("{} {}", c.near, short(&c.name)), n));
    let some = names.iter().map(short_names).find(|h| !h.is_empty());
    some.or_else(|| names.iter().map(|n| named(&|c| has_all(&c.label(), n))).find(|h| !h.is_empty())).unwrap_or_default()
}

/// The one control a label means.
fn find<'a>(label: &[String], among: &[&'a Control]) -> Option<&'a Control> {
    let hits = fitting(label, among);
    if hits.len() == 1 { Some(hits[0]) } else { None }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Check {
    Window { place: Vec<String> },
    /// This text stands in this box. `label` empty: any box, but NEXUS must have typed it.
    /// `whole`: "write three boxes left in the garage" when no garage is in sight: the place belonged to the text.
    Text { label: Vec<String>, place: Vec<String>, text: String, whole: Option<String> },
    /// A new row in a list, or a line in a document.
    Added { text: String, place: Vec<String> },
    /// Looked up, and the results show it.
    Searched { text: String, place: Vec<String>, whole: Option<String> },
    /// This window is gone.
    Closed { place: Vec<String> },
    /// The value named `what` stands in the other place.
    Copied { what: Vec<String>, from: Vec<String>, label: Vec<String>, place: Vec<String> },
    Switched { label: Vec<String>, on: bool, place: Vec<String> },
    Gone { name: String, place: Vec<String> },
    /// `folder`: "on the desktop". `Finish::find_folders` must know where that is, or it was not understood.
    Saved { name: Option<String>, folder: Option<String> },
    /// The calculator shows the result of it.
    Worked { sum: Sum },
    /// A file or a folder itself. Proven on the disk, by `Run::file`.
    Filed { job: FileJob },
    /// "The second tab" is the one in front. 0: the last one.
    Tab { nth: usize, place: Vec<String> },
    /// "Press enter": the key was pressed there, and something changed.
    Pressed { key: String },
    /// A risky step the owner said yes to, about these things.
    Did {
        risk: Risk,
        about: Vec<String>,
        /// The program the owner named for it.
        place: Vec<String>,
        /// The program that was named last, only to tell two of them apart in words.
        home: Vec<String>,
        /// The button has to say one of these. Empty: any button of that risk.
        by: &'static [&'static str],
    },
}

impl Check {
    pub(crate) fn text(label: Vec<String>, place: Vec<String>, text: String) -> Self {
        Check::Text { label, place, text, whole: None }
    }

    /// Where the owner said it belongs.
    pub(crate) fn place(&self) -> &[String] {
        match self {
            Check::Text { whole: Some(_), .. } | Check::Searched { whole: Some(_), .. } | Check::Saved { .. } | Check::Worked { .. } | Check::Pressed { .. } | Check::Filed { .. } => &[],
            Check::Window { place } | Check::Closed { place } | Check::Tab { place, .. } | Check::Text { place, .. } | Check::Added { place, .. } | Check::Searched { place, .. }
            | Check::Copied { place, .. } | Check::Switched { place, .. } | Check::Gone { place, .. } | Check::Did { place, .. } => place,
        }
    }

    pub(crate) fn describe(&self) -> String {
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
            Check::Text { whole: Some(whole), .. } => format!("\"{}\"", super::prompt::clean(whole, 80)),
            Check::Added { text, place } => format!("\"{}\" added{}", super::prompt::clean(text, 80), at(&[], place)),
            Check::Searched { whole: Some(whole), .. } => format!("results for \"{}\"", super::prompt::clean(whole, 80)),
            Check::Searched { text, place, .. } => format!("results for \"{}\"{}", super::prompt::clean(text, 80), at(&[], place)),
            Check::Closed { place } => format!("{} is closed", place.join(" ")),
            Check::Text { label, place, text, .. } => format!("\"{}\"{}", super::prompt::clean(text, 80), at(label, place)),
            Check::Copied { what, label, place, .. } => format!("the {}{}", what.join(" "), at(label, place)),
            Check::Switched { label, on, .. } => format!("{} is {}", label.join(" "), if *on { "on" } else { "off" }),
            Check::Gone { name, .. } => format!("{name} is deleted"),
            Check::Saved { name: Some(n), folder: Some(f) } => format!("saved as {n} in {f}"),
            Check::Saved { name: Some(n), .. } => format!("saved as {n}"),
            Check::Saved { name: None, .. } => "saved".into(),
            Check::Worked { sum } => sum.describe(),
            Check::Filed { job } => job.describe(),
            Check::Tab { nth, .. } => format!("the {} tab is open", if *nth == 0 { "last".to_string() } else { ordinal(nth - 1) }),
            Check::Pressed { key } => format!("{key} is pressed"),
            Check::Did { risk, about, place, home, by } => {
                let done = match risk {
                    Risk::Send => "sent",
                    Risk::Pay => "paid",
                    Risk::Merge => "merged",
                    Risk::PowerOff => by.first().copied().unwrap_or("shut down"),
                    Risk::Delete => "deleted",
                    Risk::Other | Risk::Unknown => "done",
                };
                let home = if place.is_empty() { home.as_slice() } else { &[] };
                let about: Vec<String> = about.iter().chain(home.iter().filter(|h| !about.contains(h))).cloned().collect();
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
    /// The program it was seen in. What the next errand says without a place belongs there too.
    pid: Option<u32>,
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
    /// `Added`: how many rows of that name there were before.
    before: Option<usize>,
    /// `Gone`: the rows above and below it, while it was still there.
    beside: (Option<String>, Option<String>),
    /// `Gone`: the pages of the list seen in one go, from one end on: downwards?, the last page.
    sweep: Option<(bool, Vec<String>)>,
    /// NEXUS changed it, and the window has a button that saves.
    unsaved: bool,
    /// `Closed`: every window of that name that was seen.
    windows: Vec<u64>,
    /// The whole path a file is to be saved under, or the file that is to be opened.
    path: Option<String>,
    /// `Filed`: what it came to on the disk.
    files: Vec<Moved>,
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
    /// NEXUS went back into it already.
    back: bool,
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
    /// What the owner said must not happen.
    never: Vec<(usize, Risk)>,
    /// "Apply" was pressed, and nothing showed yet that it was taken over.
    applied: Vec<Applied>,
}

#[derive(Debug, Clone)]
struct Applied {
    button: String,
    before: Pending,
}

impl Applied {
    /// The button is grey or gone, the window is another page, or the program says so.
    fn shown(&self, view: &View) -> bool {
        let still = view.controls.iter().any(|c| c.enabled && c.role == Role::Button && c.label() == self.button);
        !still || norm(&view.window.title) != norm(&self.before.title) || news(&self.before, view).iter().any(|s| past(&["saved", "applied", "updated", "changed", "created", "added"], s))
    }
}

const FAILED: &[&str] = &[
    "failed", "couldn't", "could not", "can't", "cannot", "error", "not sent", "unable", "declined", "denied",
    "try again", "rejected", "waiting to send", "offline", "not saved", "went wrong", "undelivered", "undeliverable", "no connection", "timed out", "unsuccessful",
    "didn't work", "did not work", "invalid",
];
const SAVE_NOW: &[&str] = &["save", "save changes", "apply", "apply changes", "update", "keep changes", "store", "update event"];
const TAKES_BACK: &[&str] = &["cancel", "discard", "discard changes", "don't save", "undo", "revert"];
/// Buttons that take over what stands in the boxes of their window.
const KEEPS: &[&str] = &["ok", "apply", "next", "continue", "create", "add", "done", "update", "finish"];

fn failure(text: &str) -> bool {
    let t = norm(text).replace('’', "'");
    FAILED.iter().any(|f| t.contains(f))
}

/// A button that saves: "Save", "Save changes", "Save & close", "Apply". Not "Save as", which only asks.
fn saving(name: &str) -> bool {
    SAVE_NOW.contains(&name) || (name.starts_with("save ") && !has_name(name, "as"))
}

/// What stands in a box, a switch or a list, and not a deed.
fn content(check: &Check) -> bool {
    matches!(check, Check::Text { .. } | Check::Added { .. } | Check::Copied { .. } | Check::Switched { .. })
}

/// Rows that are called exactly so.
fn rows_named(view: &View, text: &str) -> usize {
    view.controls.iter().filter(|c| matches!(c.role, Role::Item | Role::Link) && same_value(&c.name, text)).count()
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
    // Another box of that name says nothing yet: it may hold the one that is meant.
    let silent = |c: &&Control| c.role.takes_text() && !c.secure && c.value.is_none() && words(&c.name) == what;
    if view.controls.iter().any(|c| silent(&c)) {
        return vec![];
    }
    let pair = |c: &Control| (format!("{} {}", c.label(), c.value.as_deref().unwrap_or("")), c.value.clone().unwrap_or_default());
    if let Some(c) = find(what, &with_value) {
        return vec![pair(c)];
    }
    let labels: Vec<String> = spellings(what).iter().map(|w| w.join(" ")).collect();
    let mut hits: Vec<(String, String)> = fitting(what, &with_value).into_iter().map(pair).collect();
    if hits.is_empty() {
        let mine = |l: &str| labels.contains(&words(l).join(" "));
        let digit = |v: &str| v.contains(|c: char| c.is_ascii_digit());
        // "Total: 118.40", "Display is 42", or the name and its value as two texts.
        for (i, t) in view.texts.iter().enumerate() {
            let next = view.texts.get(i + 1).filter(|v| mine(t) && digit(v)).map(|v| (t.as_str(), v.as_str()));
            for (l, v) in [t.split_once(':'), t.split_once(" is ").filter(|(_, v)| digit(v)), next].into_iter().flatten() {
                if mine(l) && !v.trim().is_empty() {
                    hits.push((format!("{} {}", l.trim(), v.trim()), v.trim().to_string()));
                }
            }
        }
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for h in hits {
        if !out.iter().any(|o| same_value(&o.1, &h.1)) {
            out.push(h);
        }
    }
    out
}

fn ordinal(i: usize) -> String {
    ["first", "second", "third", "fourth", "fifth"].get(i).map_or(format!("{}th", i + 1), |w| (*w).to_string())
}

/// The tabs of the strip that comes first in the window. A page may have tabs of its own further down.
fn strip_of_tabs(view: &View) -> Vec<&Control> {
    view.controls.iter().skip_while(|c| c.role != Role::Tab).take_while(|c| matches!(c.role, Role::Tab | Role::Button)).filter(|c| c.role == Role::Tab).collect()
}

fn nth_tab(view: &View, nth: usize) -> Option<&Control> {
    let all = strip_of_tabs(view);
    if nth == 0 { all.last().copied().filter(|_| !view.cut) } else { all.get(nth - 1).copied() }
}

/// The labels of all that fit, if the step touches one of them and nothing tells them apart but the owner.
fn several(label: &[String], nth: Option<usize>, among: &[&Control], touched: &Control) -> Option<Vec<String>> {
    if label.is_empty() || find_nth(label, nth, among).is_some() {
        return None;
    }
    let fit = fitting(label, among);
    if fit.len() < 2 || !fit.iter().any(|c| c.id == touched.id) {
        return None;
    }
    let labels: Vec<String> = fit.iter().map(|c| c.label()).collect();
    let twins = labels.iter().enumerate().any(|(i, l)| labels[..i].iter().any(|o| words(o) == words(l)));
    Some(if twins { labels.iter().enumerate().map(|(i, l)| format!("{l} ({})", ordinal(i))).collect() } else { labels })
}

/// `find`, or the one the owner chose among several with the very same name.
fn find_nth<'a>(label: &[String], nth: Option<usize>, among: &[&'a Control]) -> Option<&'a Control> {
    match nth {
        Some(n) => fitting(label, among).get(n).copied(),
        None => find(label, among),
    }
}

/// Rows that a name could mean: the one called exactly so, else all that contain it.
/// "old" for old.txt: Windows hides the ending unless somebody changed that.
fn without_ending(name: &str) -> Option<String> {
    sentence::extension(name).then(|| norm(name.rsplit_once('.').map_or(name, |(stem, _)| stem)))
}

fn rows_like<'a>(view: &'a View, name: &str) -> Vec<&'a Control> {
    let items = || view.controls.iter().filter(|c| c.role == Role::Item);
    let called = |name: &str| items().filter(|c| norm(&c.name) == name).collect::<Vec<&Control>>();
    let mut exact = called(&norm(name));
    if exact.is_empty() {
        exact = without_ending(name).map(|n| called(&n)).unwrap_or_default();
    }
    if exact.is_empty() { items().filter(|c| norm(&c.name).contains(&norm(name))).collect() } else { exact }
}

impl Finish {
    pub(crate) fn read(request: &str) -> Self {
        let sentence::Reading { checks, open, never } = sentence::read(request);
        let track = |(clause, check)| Track {
            check,
            clause,
            seen: false,
            kept: Kept::No,
            window: None,
            pid: None,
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
            before: None,
            beside: (None, None),
            sweep: None,
            unsaved: false,
            windows: vec![],
            path: None,
            files: vec![],
        };
        Self { tracks: checks.into_iter().map(track).collect(), open, typed: vec![], flipped: vec![], edited: vec![], approved: vec![], never, applied: vec![] }
    }

    /// Where "the desktop" is. Without that, "save it on the desktop" is not understood.
    pub(crate) fn find_folders(&mut self, find: &dyn Fn(&str) -> Option<String>) {
        for t in &mut self.tracks {
            if let Check::Saved { name: Some(name), folder } = &t.check {
                // A save window offers the folder it was in last, whoever chose that. Without a word from the owner it
                // goes where their documents are, and the report says so.
                t.path = find(folder.as_deref().unwrap_or("documents")).map(|f| format!("{}\\{name}", f.trim_end_matches('\\')));
                if t.path.is_none() && folder.is_some() {
                    self.open.push(t.check.describe());
                }
            }
        }
    }

    /// The path a file was saved under, if the whole path was typed.
    fn saved_at<'a>(&self, t: &'a Track) -> Option<&'a str> {
        let path = t.path.as_deref().filter(|_| matches!(t.check, Check::Saved { .. }))?;
        self.typed.iter().any(|x| same_value(&x.text, path)).then_some(path)
    }

    /// What is done, as the report says it.
    fn told(&self, t: &Track) -> String {
        match &t.check {
            // There was one of that name already, so this one got another.
            Check::Filed { job } if matches!(job.deed, Deed::Move | Deed::Copy) => match t.files.as_slice() {
                [Moved { from: Some(from), to: Some(to) }] if files::last(from) != files::last(to) => format!("{} as {}", t.check.describe(), files::last(to)),
                _ => t.check.describe(),
            },
            Check::Saved { folder: None, .. } if self.saved_at(t).is_some() => format!("{} in documents", t.check.describe()),
            check => check.describe(),
        }
    }

    /// Is this window the one errand `i` is about? Without a place of its own it goes on where the one before it was.
    fn here(&self, i: usize, w: &Window) -> bool {
        let place = self.tracks[i].check.place();
        if matches!(self.tracks[i].check, Check::Did { .. }) {
            // "Pay the bill in full" names no program.
            return names_words(place, w) || self.goes_on(i, w);
        }
        if !place.is_empty() { names_words(place, w) && !self.only_a_page(place, w) } else { self.goes_on(i, w) }
    }

    /// "… in HubSpot, and … in People": the page "People" of HubSpot is not the program People.
    fn only_a_page(&self, place: &[String], w: &Window) -> bool {
        const BOTH: &[&str] = &["people", "contacts", "calendar", "mail", "tasks", "notes", "files", "photos", "messages"];
        let app = words(&w.app);
        let named = |p: &[String]| !p.is_empty() && p.iter().all(|x| app.contains(x));
        matches!(place, [one] if BOTH.contains(&one.as_str())) && !named(place) && self.tracks.iter().any(|t| t.check.place() != place && named(t.check.place()))
    }

    fn goes_on(&self, i: usize, w: &Window) -> bool {
        let Some(before) = i.checked_sub(1).and_then(|i| self.tracks.get(i)) else { return true };
        match before.pid {
            Some(pid) => pid == w.pid,
            None => self.here(i - 1, w),
        }
    }

    /// The owner said that this must not happen.
    pub(crate) fn forbids(&self, risk: Risk, w: &Window) -> bool {
        // "… but don't send it" is about the errand before it, not about the mail to somebody else after that.
        let about = |i: usize| i == 0 || self.here(i - 1, w);
        let wanted = |(i, t): (usize, &Track)| matches!(&t.check, Check::Did { risk: r, .. } if *r == risk) && !t.seen && self.here(i, w) && self.contents_ready(t.clause, w.id);
        self.never.iter().any(|(i, r)| *r == risk && about(*i)) && !self.tracks.iter().enumerate().any(wanted)
    }

    /// May the task act in the window that happens to be in front when it starts? "Type hello" means that window;
    /// "write hello in notepad" does not, unless it is Notepad.
    pub(crate) fn starts_in(&self, w: &Window) -> bool {
        let mut places = self.tracks.iter().flat_map(|t| match &t.check {
            Check::Copied { from, place, .. } => vec![from.as_slice(), place.as_slice()],
            Check::Text { place, .. } | Check::Searched { place, .. } => vec![place.as_slice()],
            c => vec![c.place()],
        });
        let places: Vec<_> = places.by_ref().filter(|p| !p.is_empty()).collect();
        if places.iter().any(|p| names_words(p, w)) {
            return true;
        }
        // "open the folder Trips in File Explorer", and some folder is open there.
        let program = words(&w.app).pop();
        if self.tracks.iter().any(|t| matches!(&t.check, Check::Window { place } if place.len() > 1 && place.last() == program.as_ref())) {
            return true;
        }
        // "Open the newest pdf": that is done on the disk, and not in whatever window is in front.
        if !self.tracks.is_empty() && self.tracks.iter().all(|t| matches!(t.check, Check::Filed { .. })) {
            return false;
        }
        // "In that program, do something" that was not understood: some window is meant, and nobody knows which.
        let elsewhere = self.open.iter().any(|o| words(o).iter().any(|w| ["in", "on", "from", "into"].contains(&w.as_str())) && !mentions(o, &w.app));
        places.is_empty() && !elsewhere
    }

    /// Can "done" be said at all for this request?
    pub(crate) fn checkable(&self) -> bool {
        self.open.is_empty() && !self.tracks.is_empty()
    }

    /// How many parts of the sentence have something to be seen. `opens`: with those that only open a program.
    pub(crate) fn errands(&self, opens: bool) -> usize {
        self.tracks.iter().filter(|t| opens || !matches!(t.check, Check::Window { .. })).map(|t| t.clause).collect::<std::collections::BTreeSet<_>>().len()
    }

    /// More than opening, closing and looking something up.
    pub(crate) fn works_inside(&self) -> bool {
        self.tracks.iter().any(|t| !matches!(t.check, Check::Window { .. } | Check::Closed { .. } | Check::Searched { .. }))
    }

    pub(crate) fn names_a_place(&self) -> bool {
        self.tracks.iter().any(|t| !t.check.place().is_empty() || matches!(t.check, Check::Filed { .. }))
    }

    /// The next errand is about a file, and everything before it is there.
    pub(crate) fn file_due(&self) -> Option<usize> {
        let i = self.tracks.iter().position(|t| !t.seen)?;
        (self.open.is_empty() && matches!(self.tracks[i].check, Check::Filed { .. })).then_some(i)
    }

    /// That errand, with what "it" and "into it" turned out to be. `None`: nobody knows.
    pub(crate) fn file_job(&self, i: usize) -> Option<FileJob> {
        let Check::Filed { job } = &self.tracks[i].check else { return None };
        let mut job = job.clone();
        let made: Vec<String> = self.tracks[..i].iter().rev().find(|t| !t.files.is_empty()).map(|t| t.files.iter().filter_map(|m| m.to.clone()).collect()).unwrap_or_default();
        let folder = self.tracks[..i].iter().rev().find(|t| matches!(&t.check, Check::Filed { job } if job.deed == Deed::NewFolder || job.what.is_folder)).and_then(|t| t.files.first()).and_then(|m| m.to.clone());
        for t in std::iter::once(&mut job.what).chain(&mut job.to).filter(|t| t.name.is_empty() && t.paths.is_empty()) {
            t.paths = if t.is_folder { folder.iter().cloned().collect() } else { made.clone() };
        }
        let lost = |t: &files::Thing| t.name.is_empty() && t.paths.is_empty();
        (!(job.deed != Deed::NewFolder && lost(&job.what) || job.to.as_ref().is_some_and(lost))).then_some(job)
    }

    /// It ran and was seen on the disk. A file that was only looked up is opened now, and then its window counts.
    pub(crate) fn filed(&mut self, i: usize, job: FileJob, moved: Vec<Moved>) {
        let t = &mut self.tracks[i];
        if let (Deed::Open, [Moved { to: Some(path), .. }]) = (job.deed, moved.as_slice()) {
            t.check = Check::Window { place: words(files::bare(path)) };
            t.path = Some(path.clone());
            return;
        }
        t.seen = true;
        t.check = Check::Filed { job };
        t.files = moved;
    }

    /// What was done to a file and is no longer so. A later errand may have moved on what an earlier one made.
    pub(crate) fn files_differ(&self, there: &dyn Fn(&str) -> Option<bool>) -> Option<String> {
        let later = |i: usize, p: &str| self.tracks[i + 1..].iter().flat_map(|t| &t.files).filter_map(|m| m.from.as_deref()).any(|f| p == f || p.strip_prefix(f).is_some_and(|r| r.starts_with(['\\', '/'])));
        // A title can say a name before the file is there. Without an ending the program adds one.
        let unsaved = self.tracks.iter().enumerate().find(|(i, t)| {
            t.seen && self.saved_at(t).is_some_and(|p| files::last(p).contains('.') && !later(*i, p) && there(p) == Some(false))
        });
        if let Some((_, t)) = unsaved {
            return Some(t.check.describe());
        }
        self.tracks.iter().enumerate().find(|(i, t)| t.seen && t.files.iter().filter_map(|m| m.to.as_deref()).any(|p| !later(*i, p) && there(p) != Some(true))).map(|(_, t)| t.check.describe())
    }

    pub(crate) fn might_be_done(&self) -> bool {
        self.checkable() && self.tracks.iter().all(|t| t.seen)
    }

    /// What the model is told is still to be seen.
    pub(crate) fn missing(&self) -> Vec<String> {
        let what = |t: &Track| t.path.as_ref().filter(|_| matches!(t.check, Check::Saved { .. })).map_or_else(|| t.check.describe(), |p| format!("saved as {p}"));
        let open: Vec<String> = self.tracks.iter().filter(|t| !t.seen).map(what).collect();
        if !open.is_empty() {
            return open;
        }
        // Only at the end: until then it would look as if the text itself was missing.
        self.tracks.iter().filter(|t| t.unsaved && t.kept == Kept::No).map(|t| format!("not saved yet: {}", t.check.describe())).collect()
    }

    /// Values read in one window that belong into another. The next request no longer shows that window.
    pub(crate) fn carried(&self) -> Vec<(String, String)> {
        self.tracks
            .iter()
            .filter(|t| !t.seen)
            .filter_map(|t| match &t.check {
                Check::Copied { what, from, .. } => {
                    let of = if from.is_empty() { String::new() } else { format!(" from the {}", from.join(" ")) };
                    t.source.clone().map(|v| (format!("{}{of}", what.join(" ")), v))
                }
                _ => None,
            })
            .collect()
    }

    /// "Apply" may need a moment.
    pub(crate) fn awaits(&self) -> bool {
        !self.applied.is_empty()
    }

    /// What was to go out with a key still stands in its box: it never left.
    pub(crate) fn never_left(&self, view: &View) -> bool {
        self.tracks.iter().any(|t| {
            let here = |p: &&Pending| p.window == view.window.id && !p.failed && !p.sent.is_empty();
            let there = |s: &str| boxes(view).iter().any(|c| c.value.as_deref().is_some_and(|v| same_value(v, s)));
            if let Check::Searched { text, .. } = &t.check {
                return !t.seen && self.typed.iter().any(|x| x.window == view.window.id && same_value(&x.text, text)) && there(text);
            }
            matches!(t.check, Check::Did { risk: Risk::Send, .. })
                && !t.seen
                && t.waiting.as_ref().filter(here).is_some_and(|p| p.sent.iter().all(|s| there(s)))
        })
    }

    /// NEXUS wrote into this box last, and now nothing here has the cursor. Once for each text: some programs never
    /// say where it is.
    pub(crate) fn cursor_lost(&self, view: &View) -> Option<u64> {
        let last = self.typed.iter().rfind(|t| t.window == view.window.id).filter(|t| !t.back)?;
        let c = again(view, last.control, &last.label)?;
        let lost = !view.busy && c.enabled && c.value.as_deref().is_some_and(|v| !v.trim().is_empty()) && !view.controls.iter().any(|c| c.focused);
        lost.then_some(c.id)
    }

    pub(crate) fn went_back(&mut self, window: u64) {
        if let Some(t) = self.typed.iter_mut().rfind(|t| t.window == window) {
            t.back = true;
        }
    }

    /// NEXUS already put this text into this box, or the box already says it.
    pub(crate) fn already_typed(&self, view: &View, control: u64, text: &str) -> bool {
        let Some(c) = view.control(control) else { return false };
        let value = c.value.as_deref().unwrap_or("");
        if c.role == Role::Document {
            // Two windows of one program can show the same draft.
            let here = |t: &Typed| t.window == view.window.id || (t.title == view.window.title && count(&t.before, text) < count(value, text));
            self.typed.iter().any(|t| (t.control == control || t.label == c.label()) && here(t) && norm(&t.text) == norm(text) && count(value, text) > 0)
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
        let control = match act {
            Act::Click { control } | Act::Type { control, .. } => view.control(*control),
            _ => None,
        };
        for (i, t) in self.tracks.iter().enumerate().filter(|(_, t)| !t.seen) {
            // The value to copy is there twice. Asked before the window that shows it is left.
            if let (Check::Copied { what, .. }, None) = (&t.check, &t.source) {
                if t.values.len() > 1 && matches!(act, Act::Open { .. } | Act::Type { .. } | Act::Wait { .. }) {
                    return made(i, &what.join(" "), t.values.clone());
                }
            }
            let Some(c) = control else { continue };
            let (here, on) = (self.here(i, &view.window), self.goes_on(i, &view.window));
            match &t.check {
                Check::Gone { name, .. } if t.name.is_empty() && here => {
                    let rows = rows_like(view, name);
                    let touched = rows.iter().any(|r| r.id == c.id || (!c.near.is_empty() && r.name == c.near));
                    // "invoice" for invoice.pdf is that very file, and not one that only has the word in its name.
                    let exact = rows.iter().all(|r| norm(&r.name) == norm(name) || without_ending(name).is_some_and(|n| n == norm(&r.name)));
                    if touched && (rows.len() > 1 || (view.cut && !exact)) {
                        return made(i, name, rows.iter().map(|r| r.name.clone()).collect());
                    }
                }
                Check::Text { label, place, text, whole: None } => {
                    if !matches!(act, Act::Type { text: typed, .. } if same_value(typed, text)) {
                        continue;
                    }
                    let label = if here { label } else if label.is_empty() && on { place } else { continue };
                    if let Some(two) = several(label, t.nth, &boxes(view), c) {
                        return made(i, &label.join(" "), two);
                    }
                }
                Check::Copied { label, place, .. } if (here || place.is_empty()) && matches!(act, Act::Type { .. }) => {
                    if let Some(two) = several(label, t.nth, &boxes(view), c) {
                        return made(i, &label.join(" "), two);
                    }
                }
                Check::Switched { label, .. } if here => {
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
        let Some(i) = super::unclear::pick(&which.options, said) else {
            // "Do you mean report.docx?" "I mean report.pdf": one that is further down.
            let other = super::unclear::bare(said);
            if let Check::Gone { name, .. } = &mut self.tracks[which.track].check {
                if norm(&other).contains(&norm(name)) && norm(&other) != norm(name) {
                    *name = other;
                    return true;
                }
            }
            // "Ann Lee Phone, Ben Ode Phone, …?" "Kim Park": a row that is not loaded yet.
            if let Check::Text { label, place, .. } = &mut self.tracks[which.track].check {
                let who: Vec<String> = words(&other.replace("'s", "")).into_iter().skip_while(|w| ["of", "for", "the", "that", "from"].contains(&w.as_str())).collect();
                let (who, what) = (who, if label.is_empty() { &*place } else { &*label });
                let rows = !what.is_empty() && which.options.iter().all(|o| { let o = words(o); o.len() > what.len() && o.ends_with(what) });
                if rows && (1..=3).contains(&who.len()) && !who.iter().any(|w| which.options.iter().any(|o| words(o).contains(w))) {
                    *label = who.into_iter().chain(what.iter().cloned()).collect();
                    return true;
                }
            }
            return false;
        };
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
        match act {
            Act::Type { control, text } => {
                let c = view.control(*control).filter(|c| !risk::lookup(c))?;
                let all = boxes(view);
                let mut other = None;
                for (i, t) in self.tracks.iter().enumerate() {
                    let here = self.here(i, &view.window);
                    let (label, wanted) = match &t.check {
                        Check::Text { label, text, .. } if here => (label, Some(text)),
                        Check::Copied { label, place, .. } if here || place.is_empty() => (label, t.source.as_ref()),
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
                    t.slipped |= !empty && !box_has(c, text, &self.typed, &view.window);
                }
            }
        }
    }

    /// Every settled look goes through here.
    pub(crate) fn observe(&mut self, view: &View) {
        if self.tracks.iter().any(|t| !t.seen && t.waiting.as_ref().is_some_and(|p| !p.failed)) {
            self.watch(view);
        }
        self.applied.retain(|a| a.before.window != view.window.id || view.busy || !a.shown(view));
        for t in self.tracks.iter_mut().filter(|t| t.slipped && t.kept != Kept::No) {
            t.doubt = Some(format!("{} changed while I did it", t.check.describe()));
        }
        for i in 0..self.tracks.len() {
            let (here, on) = (self.here(i, &view.window), self.goes_on(i, &view.window));
            let only_a_page = self.only_a_page(self.tracks[i].check.place(), &view.window);
            let typed = &self.typed;
            let t = &mut self.tracks[i];
            if let Check::Text { place, text, whole, .. } | Check::Searched { place, text, whole } = &mut t.check {
                if let Some(all) = whole.clone() {
                    // "… left in the garage": a window, a box, or only words?
                    if names_words(place, &view.window) || (on && !fitting(place, &boxes(view)).is_empty()) {
                        *whole = None;
                    } else if on && typed.iter().any(|t| t.window == view.window.id && same_value(&t.text, &all)) {
                        *text = all;
                        place.clear();
                        *whole = None;
                    }
                }
            }
            match &t.check {
                Check::Window { place } => {
                    if names_words(place, &view.window) && !view.busy && !only_a_page {
                        t.seen = true;
                        t.window = Some(view.window.id);
                        t.pid = Some(view.window.pid);
                    }
                }
                Check::Text { whole: Some(_), .. } | Check::Pressed { .. } | Check::Filed { .. } => {}
                Check::Tab { nth, .. } => {
                    if here && !view.busy {
                        if let Some(c) = nth_tab(view, *nth) {
                            (t.seen, t.window, t.pid) = (c.on == Some(true), Some(view.window.id), Some(view.window.pid));
                        }
                    }
                }
                Check::Worked { sum } => t.seen |= here && !view.busy && view.strings().any(|s| sum.stands_in(s)),
                Check::Text { label, place, text, .. } => {
                    let label = if here { Some(label) } else if label.is_empty() && on { Some(place) } else { None };
                    let hit = label.and_then(|l| holds(view, l, t.nth, text, typed));
                    settle(t, view, hit);
                }
                Check::Added { text, place } => {
                    let named = names_words(place, &view.window) || (place.is_empty() && here);
                    if !named || view.busy {
                        // "Add it to the notes": a box of the window the owner spoke of.
                        if !named && on && !place.is_empty() {
                            let hit = holds(view, place, t.nth, text, typed);
                            settle(t, view, hit);
                        }
                        continue;
                    }
                    if let Some(p) = &mut t.waiting {
                        p.notice_failure(view);
                    }
                    let rows = rows_named(view, text);
                    let before = *t.before.get_or_insert(rows);
                    let line = boxes(view).into_iter().filter(|c| c.role != Role::Edit);
                    let line = line.filter(|c| typed.iter().any(|t| t.window == view.window.id && (t.control == c.id || t.label == c.label()) && same_value(&t.text, text)));
                    let hit = line.map(|c| (c.id, box_has(c, text, typed, &view.window))).max_by_key(|(_, yes)| *yes);
                    if hit.is_some() {
                        settle(t, view, hit);
                    } else if rows > before {
                        if rows > before + 1 {
                            t.doubt = Some(format!("\"{}\" is there more than once now", super::prompt::clean(text, 60)));
                        }
                        (t.seen, t.window, t.pid, t.control) = (true, Some(view.window.id), Some(view.window.pid), None);
                    } else if t.window == Some(view.window.id) && !view.cut && t.kept != Kept::Sent {
                        t.seen = false;
                    }
                }
                Check::Searched { whole: Some(_), .. } => {}
                Check::Searched { text, .. } => {
                    let Some(p) = &mut t.waiting else { continue };
                    if view.window.pid != p.pid || view.busy {
                        continue;
                    }
                    p.notice_failure(view);
                    let names = view.controls.iter().filter(|c| !c.role.takes_text()).map(|c| c.name.as_str());
                    let shows = said(view).chain(names).any(|s| count(s, text) > 0 && !p.said.iter().any(|old| old == s));
                    t.seen = !p.failed && (shows || t.seen);
                    (t.window, t.pid) = (Some(view.window.id), Some(view.window.pid));
                }
                Check::Closed { place } => {
                    // Closing its advertisement does not close the program.
                    if names_words(place, &view.window) && !view.dialog {
                        (t.window, t.pid, t.seen, t.waiting) = (Some(view.window.id), Some(view.window.pid), false, None);
                        if !t.windows.contains(&view.window.id) {
                            t.windows.push(view.window.id);
                        }
                    } else if let Some(p) = &mut t.waiting {
                        p.closed = true;
                        t.seen = true;
                    }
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
                        let label = if place.is_empty() || target { Some(label) } else if label.is_empty() && on { Some(place) } else { None };
                        let hit = label.and_then(|l| holds(view, l, t.nth, &value, typed));
                        settle(t, view, hit);
                    }
                }
                Check::Switched { label, on, .. } => {
                    if !here {
                        continue;
                    }
                    let switches: Vec<&Control> = view.controls.iter().filter(|c| c.role == Role::Check && c.on.is_some()).collect();
                    let hit = find_nth(label, t.nth, &switches).map(|c| (c.id, c.on == Some(*on)));
                    settle(t, view, hit);
                }
                Check::Gone { name, .. } => {
                    // Another window came to the front: what was seen there stays seen.
                    let mine = t.source.as_deref().is_none_or(|s| s == view.window.title);
                    let items: Vec<&Control> = view.controls.iter().filter(|c| mine && c.role == Role::Item).collect();
                    if t.name.is_empty() && here {
                        // The row that is called exactly so, or the only one that has it in its name.
                        let exact = items.iter().find(|c| norm(&c.name) == norm(name)).copied();
                        let like = rows_like(view, name);
                        let called = |c: &Control| without_ending(name).is_some_and(|n| n == norm(&c.name));
                        let only = like.first().copied().filter(|c| like.len() == 1 && (!view.cut || called(c)) && mine);
                        if let Some(c) = exact.or(only) {
                            t.name.clone_from(&c.name);
                            t.source = Some(view.window.title.clone());
                            t.pid = Some(view.window.pid);
                        }
                    }
                    let there = items.iter().any(|c| c.name == t.name);
                    // The buttons of the row itself go with it.
                    let around: Vec<&Control> = view.controls.iter().filter(|c| mine && c.near != t.name).collect();
                    let all: Vec<String> = around.iter().map(|c| c.label()).collect();
                    if let Some(i) = around.iter().position(|c| c.role == Role::Item && c.name == t.name) {
                        t.seen = false;
                        let name = |i: Option<usize>| i.and_then(|i| all.get(i)).cloned();
                        t.beside = (name(i.checked_sub(1)).or(t.beside.0.take()), name(Some(i + 1)).or(t.beside.1.take()));
                    }
                    // A long list is never there as a whole: the rows around it stand together now.
                    let at = |label: &Option<String>| label.as_ref().and_then(|l| all.iter().position(|x| x == l));
                    let row = |i: Option<usize>| i.and_then(|i| around.get(i)).is_some_and(|c| c.role == Role::Item);
                    let closed_up = match (at(&t.beside.0), at(&t.beside.1)) {
                        (Some(a), Some(b)) => a + 1 == b,
                        // The other one is out of sight: another row stands right where this one was.
                        (Some(a), None) => row(Some(a)) && row(Some(a + 1)),
                        (None, Some(b)) => row(Some(b)) && row(b.checked_sub(1)),
                        (None, None) => false,
                    };
                    if let Some(p) = &mut t.waiting {
                        p.notice_failure(view);
                        let gone = !there && (!view.cut || closed_up || t.seen) && !view.busy && t.source.is_some();
                        t.seen = !p.failed && if mine { gone } else { t.seen };
                    }
                }
                Check::Saved { name, folder } => {
                    // Into that folder only when its whole path was typed.
                    let put = folder.is_none() || t.path.as_ref().is_some_and(|f| self.typed.iter().any(|x| same_value(&x.text, f)));
                    if let Some(p) = &mut t.waiting {
                        if view.window.pid != p.pid || view.busy {
                            continue;
                        }
                        t.pid = Some(p.pid);
                        p.notice_failure(view);
                        let news = news(p, view);
                        let title = norm(&view.window.title);
                        let asking = title.starts_with("save") || title.contains("confirm");
                        let named = name.as_deref().is_none_or(|n| {
                            // "plan - Notepad" is plan.txt, "plan.docx - Word" is not.
                            has_name(&title, n) || without_ending(n).is_some_and(|n| has_name(&title, &n) && !title.contains(&format!("{n}.")))
                        });
                        // Something has to show it: the mark for unsaved changes went away, the window that asked is
                        // closed, the new name is in the title, or the program says so.
                        p.closed |= p.asks && view.window.id != p.window;
                        p.firm = (p.marked && view.window.id == p.window && !unsaved(view))
                            || (name.is_some() && named && news.iter().any(|s| *s == view.window.title))
                            || news.iter().any(|s| past(&["saved"], s));
                        t.seen = !p.failed && !asking && named && put && (p.firm || p.closed) && !unsaved(view);
                    }
                }
                Check::Did { risk, .. } => {
                    if let Some(p) = &mut t.waiting {
                        // "Message sent" in another program is about another message.
                        if view.busy || view.window.pid != p.pid {
                            continue;
                        }
                        t.pid = Some(p.pid);
                        p.notice_failure(view);
                        let news = news(p, view);
                        let told = news.iter().any(|s| past(said_done(*risk), s));
                        // A chat shows what was sent as a new line.
                        // An advertisement ("29.00") says nothing about a message ("0").
                        let echo = *risk == Risk::Send && !view.dialog && p.sent.iter().any(|t| news.iter().any(|s| spells(&norm(s), &norm(t))));
                        // A mail window that closed. For the others that is not enough: a payment has more than one page.
                        p.closed |= *risk == Risk::Send && view.window.id != p.window && view.window.pid == p.pid;
                        p.firm |= told || echo;
                        t.seen = !p.failed && (p.firm || p.closed);
                    }
                }
            }
        }
        for t in self.tracks.iter_mut().filter(|t| t.window == Some(view.window.id) && content(&t.check)) {
            t.unsaved = to_save(t, view, &self.typed, &self.flipped);
        }
    }

    /// A step ran.
    pub(crate) fn after(&mut self, e: &Event) {
        let w = e.before.window.id;
        if let (Act::Key { key: pressed }, true) = (e.act, e.changed) {
            // Only the next one that is due: "press enter, type b and press enter".
            if let Some(i) = self.tracks.iter().position(|t| !t.seen) {
                if matches!(&self.tracks[i].check, Check::Pressed { key } if key == pressed) && self.goes_on(i, &e.before.window) {
                    self.tracks[i].seen = true;
                }
            }
        }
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
                        back: false,
                        text: text.clone(),
                        before: c.and_then(|c| c.value.clone()).unwrap_or_default(),
                        title: e.before.window.title.clone(),
                    });
                }
                // An edit after saving is not saved.
                let pid = e.before.window.pid;
                for t in self.tracks.iter_mut().filter(|t| matches!(t.check, Check::Saved { .. }) && t.waiting.as_ref().is_some_and(|p| p.pid == pid)) {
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
                        back: false,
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
        // "Done" and "Next" take over what the owner asked for, if it stands in this window.
        let ours = self.tracks.iter().any(|t| content(&t.check) && t.seen && t.window == Some(w));
        let takes = ours && KEEPS.contains(&name.as_str());
        let saves = matches!(e.act, Act::Key { key } if key == "ctrl+s" || (key == "enter" && asked_name)) || name == "save as" || saving(&name) || (takes && name != "next" && name != "continue");
        let replaces = e.question.is_some_and(|q| asks_to_replace(q));
        // What was typed over again did not go out.
        let went = |(i, t): (usize, &Typed)| {
            let over = |o: &Typed| o.window == w && !t.document && (o.control == t.control || (!t.label.is_empty() && o.label == t.label));
            (t.window == w && !self.typed[i + 1..].iter().any(over)).then(|| t.text.clone())
        };
        let pending = || Pending {
            pid: e.before.window.pid,
            window: w,
            title: e.before.window.title.clone(),
            asks: !matches!(e.act, Act::Key { key } if key == "ctrl+s"),
            said: said(e.before).map(String::from).collect(),
            sent: self.typed.iter().enumerate().filter_map(went).collect(),
            marked: unsaved(e.before),
            failed: false,
            complaints: vec![],
            firm: false,
            closed: false,
        };

        if let Some(q) = e.question {
            let mut asked_for = takes && name != "ok"
                || (ours && (takes || saves) && matches!(q.risk, Risk::Unknown | Risk::Other))
                || (replaces && self.tracks.iter().any(|t| matches!(t.check, Check::Saved { .. })));
            let looks_up = matches!(e.act, Act::Key { key } if key == "enter") || ["search", "find", "go"].iter().any(|w| has_name(&name, w));
            for i in 0..self.tracks.len() {
                let clause = self.tracks[i].clause;
                let wanted = match &self.tracks[i].check {
                    Check::Did { risk, about, by, .. } => {
                        q.risk == *risk
                            && concerns(q, about)
                            && self.here(i, &e.before.window)
                            && (by.is_empty() || by.iter().any(|b| has_all(&q.step, &words(b))))
                            && self.contents_ready(clause, w)
                    }
                    Check::Gone { .. } => {
                        let row = self.tracks[i].name.as_str();
                        let mut chosen = q.details.iter().filter(|(l, _)| l == "selected").peekable();
                        let names = if chosen.peek().is_some() { chosen.all(|(_, v)| v == row) } else { concerns(q, &words(row)) };
                        // A file of the same name in another program is another file.
                        q.risk == Risk::Delete && !row.is_empty() && names && self.tracks[i].pid.is_none_or(|p| p == e.before.window.pid)
                    }
                    Check::Searched { text, .. } if looks_up && self.here(i, &e.before.window) => {
                        asked_for |= boxes(e.before).iter().any(|c| c.value.as_deref().is_some_and(|v| same_value(v, text)));
                        false
                    }
                    _ => false,
                };
                // "Do you want to delete the selected file?" goes with the question that named it.
                let same_deed = self.tracks[i].waiting.as_ref().is_some_and(|p| {
                    match &self.tracks[i].check {
                        Check::Gone { .. } => {
                            let row = self.tracks[i].name.trim();
                            // "Old backups can be deleted" is no question about this file. In the same window (a web
                            // page asks there) the question has to name it.
                            let asks = if p.window == w {
                                q.says.iter().any(|s| s.contains('?') && spells(s, row))
                            } else {
                                q.says.iter().chain([&q.window]).any(|s| s.contains('?') || spells(s, row))
                            };
                            q.risk == Risk::Delete && p.pid == e.before.window.pid && !q.details.iter().any(|(l, _)| l == "selected") && asks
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
                        // What "Next" took over on an earlier page was seen when it was pressed.
                        content(&t.check)
                            && t.kept == Kept::No
                            && t.window == Some(w)
                            && t.control.is_some_and(|c| again(e.before, c, &t.name).is_none())
                    });
                    self.tracks[i].doubt = hidden.map(|t| format!("I could not see {} at the moment I did it", t.check.describe())).or_else(|| self.stray(e.before));
                    let new = pending();
                    self.tracks[i].wait_for(new);
                    asked_for = true;
                    break;
                }
            }
            self.approved.push((q.step.clone(), asked_for));
        }
        if (saves || replaces) && e.changed {
            for i in 0..self.tracks.len() {
                // Saved before the text was there is another saving.
                let ready = i == 0 || self.tracks[i - 1].seen;
                if matches!(self.tracks[i].check, Check::Saved { .. }) && ready && self.goes_on(i, &e.before.window) {
                    let new = pending();
                    self.tracks[i].wait_for(new);
                }
            }
        }
        for i in 0..self.tracks.len() {
            let mut new = pending();
            let starts = match &self.tracks[i].check {
                Check::Searched { text, whole, .. } => {
                    // "Look for X on Google, then search for X in Wikipedia": the first one is not both.
                    let twice = whole.is_some() && self.tracks[..i].iter().any(|t| matches!(&t.check, Check::Searched { text: x, .. } if same_value(x, text)));
                    new.said.extend(e.before.controls.iter().filter(|c| !c.role.takes_text()).map(|c| c.name.clone()));
                    let typed = boxes(e.before).iter().any(|c| c.value.as_deref().is_some_and(|v| same_value(v, text)));
                    // Enter, the button beside it, or one of the suggestions.
                    let goes = matches!(e.act, Act::Key { key } if key == "enter") || pressed.is_some_and(|c| !c.role.takes_text());
                    e.changed && typed && goes && !twice && self.here(i, &e.before.window)
                }
                Check::Added { text, .. } => {
                    let has = |v: &View| boxes(v).iter().any(|c| c.value.as_deref().is_some_and(|v| same_value(v, text)));
                    let goes = matches!(e.act, Act::Key { key } if key == "enter") || pressed.is_some_and(|c| c.role == Role::Button);
                    e.changed && goes && has(e.before) && !has(e.after) && e.after.window.id == w
                }
                Check::Closed { .. } => self.tracks[i].window == Some(w) && e.after.window.id != w && ["close", "quit", "exit", "x"].iter().any(|c| has_name(&name, c)),
                _ => false,
            };
            if starts {
                self.tracks[i].wait_for(new);
            }
        }

        let own_check = self.tracks.iter().any(|t| match t.check {
            Check::Saved { .. } => t.waiting.as_ref().is_some_and(|p| p.window == w),
            // The new row shows it.
            Check::Added { .. } => t.window == Some(w) || name == "add",
            _ => false,
        });
        if let Some(c) = pressed.filter(|c| c.role == Role::Button && saves && !own_check && ours) {
            self.applied.push(Applied { button: c.label(), before: pending() });
        }

        for t in &mut self.tracks {
            let slipped = std::mem::take(&mut t.slipped);
            if slipped && t.window == Some(w) && (e.question.is_some() || saves || KEEPS.contains(&name.as_str())) {
                t.doubt = Some(format!("{} changed while I did it", t.check.describe()));
            }
        }

        // Boxes that are gone now: did this step take their contents along?
        let keeps = e.question.is_some() || saves || KEEPS.contains(&name.as_str());
        let by_key = matches!(e.act, Act::Key { key } if key == "ctrl+s");
        let gone = |window: Option<u64>, control: Option<u64>, name: &str| {
            window == Some(w) && !e.after.cut && control.is_some_and(|c| e.after.window.id == w && again(e.after, c, name).is_none())
        };
        for t in &mut self.tracks {
            if !content(&t.check) || !t.seen || t.window != Some(w) {
                continue;
            }
            // A settings page that asks for a yes at "Apply" has kept it, and it can still be changed.
            // "Next" in a shop asks for a yes as well, but only turns the page.
            let turns = ["next", "continue"].contains(&name.as_str());
            if !turns && e.question.is_some_and(|q| !matches!(q.risk, Risk::Delete | Risk::Other | Risk::Unknown)) {
                t.kept = Kept::Sent;
            // Ctrl+S saves a document. A settings page has "Apply", or may still be asking whether to.
            } else if keeps && t.kept == Kept::No && !(by_key && matches!(t.check, Check::Switched { .. })) {
                t.kept = Kept::Saved;
            } else if gone(t.window, t.control, &t.name) && t.kept == Kept::No {
                t.seen = false;
            }
        }
        // "Save" showed nothing, and now "Cancel": a window that closes after that saved and sent nothing.
        if TAKES_BACK.contains(&name.as_str()) || matches!(e.act, Act::Key { key } if key.starts_with("esc")) {
            for t in self.tracks.iter_mut() {
                if t.window == Some(w) && t.kept == Kept::Saved {
                    t.kept = Kept::No;
                }
                let guessed = t.waiting.as_ref().is_some_and(|p| p.window == w && !p.firm);
                if guessed && matches!(t.check, Check::Saved { .. } | Check::Did { .. }) {
                    (t.seen, t.waiting) = (false, None);
                }
            }
        }
        // It is there again, whatever stands in front of it.
        if let Act::Open { app } = e.act {
            for t in &mut self.tracks {
                if matches!(&t.check, Check::Closed { place } if *place == words(app) || has_all(app, place)) {
                    (t.seen, t.waiting) = (false, None);
                }
            }
        }
        self.observe(e.after);
        // From one end of the list to the other, page by page, and the row is on none of them.
        if let Act::Scroll { down } = e.act {
            let page = |v: &View| v.controls.iter().filter(|c| c.role == Role::Item).map(|c| c.name.clone()).collect::<Vec<_>>();
            let (old, new) = (page(e.before), page(e.after));
            for t in self.tracks.iter_mut().filter(|t| matches!(t.check, Check::Gone { .. }) && t.waiting.as_ref().is_some_and(|p| !p.failed)) {
                let mine = |v: &View| t.source.as_deref() == Some(v.window.title.as_str()) && !v.busy;
                if !mine(e.before) || !mine(e.after) || old.contains(&t.name) || new.contains(&t.name) {
                    t.sweep = None;
                    continue;
                }
                // The page the last scroll left is the one this scroll began with, and the two overlap.
                let goes_on = t.sweep.take().filter(|(d, last)| d == down && *last == old && (old.is_empty() || new.is_empty() || new.iter().any(|r| old.contains(r))));
                if e.changed {
                    t.sweep = goes_on.map(|_| (*down, new.clone()));
                } else {
                    t.seen |= goes_on.is_some();
                    t.sweep = Some((!*down, new.clone()));
                }
            }
        }
        // The end of a long list, and what stood beside the row is the last thing there.
        if let (Act::Scroll { down }, false, false) = (e.act, e.changed, e.after.busy) {
            let mut rows = e.after.controls.iter().map(Control::label);
            let end = if *down { rows.next_back() } else { rows.next() };
            for t in self.tracks.iter_mut().filter(|t| matches!(t.check, Check::Gone { .. }) && t.waiting.as_ref().is_some_and(|p| !p.failed)) {
                let beside = if *down { &t.beside.0 } else { &t.beside.1 };
                let last = if *down { t.beside.1.is_none() } else { t.beside.0.is_none() };
                t.seen |= last && end.is_some() && end == *beside && t.source.as_deref() == Some(e.after.window.title.as_str());
            }
        }
    }

    /// Something NEXUS wrote into this window that nobody asked for, and that goes out with the rest.
    fn stray(&self, view: &View) -> Option<String> {
        let wanted = |text: &str| {
            self.tracks.iter().any(|t| match &t.check {
                Check::Text { text: x, .. } | Check::Added { text: x, .. } => count(text, x) > 0 || count(x, text) > 0,
                Check::Copied { .. } => t.source.as_deref().is_some_and(|x| same_value(x, text)),
                _ => false,
            })
        };
        let there = |t: &&Typed| again(view, t.control, &t.label).is_some_and(|c| c.value.as_deref().is_some_and(|v| same_value(v, &t.text)));
        let one = self.typed.iter().filter(|t| t.window == view.window.id && !t.lookup).filter(there).find(|t| !wanted(&t.text))?;
        Some(format!("\"{}\" went out too", super::prompt::clean(&one.text, 60)))
    }

    /// Everything the owner said before this is there, and what the same clause wants to go out stands in this window.
    fn contents_ready(&self, clause: usize, window: u64) -> bool {
        let written = |t: &&Track| t.clause <= clause && content(&t.check) && !matches!(t.check, Check::Switched { .. });
        // "Fill in the form and submit it": submitted from that window, and not from one that came up in between.
        let sends = self.tracks.iter().any(|t| t.clause == clause && matches!(t.check, Check::Did { risk: Risk::Send, .. }));
        if sends && self.tracks.iter().filter(written).next_back().is_some_and(|t| t.window != Some(window)) {
            return false;
        }
        self.tracks
            .iter()
            .filter(|t| t.clause <= clause && content(&t.check))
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

    /// A message, an order or the like went out, and the program has not said so yet.
    pub(crate) fn owed(&self) -> bool {
        self.tracks.iter().any(|t| matches!(t.check, Check::Did { .. }) && !t.seen && t.waiting.as_ref().is_some_and(|p| !p.failed))
    }

    /// This row was added a moment ago and does not show yet. A second time would make two of it.
    pub(crate) fn adding(&self, view: &View, new: &str) -> bool {
        self.tracks.iter().any(|t| {
            matches!(&t.check, Check::Added { text, .. } if same_value(text, new))
                && !t.seen
                && t.waiting.as_ref().is_some_and(|p| p.window == view.window.id && !p.failed)
                && !boxes(view).iter().any(|c| c.value.as_deref().is_some_and(|v| same_value(v, new)))
        })
    }

    /// This row is there already, and it was written in this very box. Once more would make two of it.
    pub(crate) fn added(&self, view: &View, control: u64, new: &str) -> bool {
        let w = view.window.id;
        let Some(label) = view.control(control).map(Control::label) else { return false };
        self.typed.iter().any(|t| t.window == w && t.label == label && same_value(&t.text, new))
            && self.tracks.iter().any(|t| t.seen && t.window == Some(w) && matches!(&t.check, Check::Added { text, .. } if same_value(text, new)))
            && !self.tracks.iter().any(|t| !t.seen && matches!(&t.check, Check::Added { text, .. } if same_value(text, new)))
    }

    /// The last look. What turns out not to be there counts as missing again. `Ok`: what was seen, one line each. `Err`: what is missing or was not asked for.
    pub(crate) fn confirm(&mut self, front: &View, at: &mut Look) -> Result<Vec<String>, String> {
        if !self.open.is_empty() {
            return Err(format!("I can't tell from the screen whether \"{}\" is done", self.open.join(" ")));
        }
        let mut applied = std::mem::take(&mut self.applied);
        for i in (0..applied.len()).rev() {
            if at(applied[i].before.window)?.is_none_or(|v| applied[i].shown(&v)) {
                applied.remove(i);
            }
        }
        self.applied = applied;
        if let Some(a) = self.applied.first() {
            return Err(format!("I can't see that \"{}\" had an effect", a.button));
        }
        if self.tracks.is_empty() {
            return Err("I can't tell when this would be finished".into());
        }
        let missing = self.missing();
        if !missing.is_empty() {
            return Err(format!("I don't see this yet: {}", missing.join(", ")));
        }
        let last = self.tracks.len() - 1;
        let clause = self.tracks[last].clause;
        let beside: Vec<Vec<String>> = self.tracks.iter().filter(|t| t.clause == clause && matches!(t.check, Check::Window { .. })).map(|t| t.check.place().to_vec()).collect();
        for (i, t) in self.tracks.iter_mut().enumerate() {
            if let Check::Window { place } = &t.check {
                // "open Word and Excel": whichever came last.
                if i == last && !names_words(place, &front.window) && !beside.iter().any(|p| names_words(p, &front.window)) {
                    t.seen = false;
                    return Err(format!("{} is not in front", place.join(" ")));
                }
            }
            for w in std::mem::take(&mut t.windows) {
                if at(w)?.is_some() {
                    t.seen = false;
                    t.windows.push(w);
                    return Err(format!("I can't see that it is so: {}", t.check.describe()));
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
            if !content(&t.check) || t.kept != Kept::No {
                continue;
            }
            let view = t.window.map_or(Ok(None), &mut *at)?.ok_or_else(|| format!("the window with {} is closed", t.check.describe()))?;
            let still = match (&t.check, t.control.and_then(|c| again(&view, c, &t.name))) {
                (Check::Switched { on, .. }, Some(c)) => c.on == Some(*on),
                (Check::Added { text, .. }, None) if t.control.is_none() => rows_named(&view, text) > t.before.unwrap_or(0),
                (Check::Text { text, .. } | Check::Added { text, .. }, Some(c)) => box_has(c, text, &self.typed, &view.window),
                (Check::Copied { .. }, Some(c)) => {
                    t.source.as_deref().is_some_and(|text| box_has(c, text, &self.typed, &view.window))
                }
                _ => false,
            };
            if !still {
                t.seen = false;
                return Err(format!("I no longer see {}", t.check.describe()));
            }
            if to_save(t, &view, &self.typed, &self.flipped) {
                t.unsaved = true;
                return Err(format!("{} is not saved yet", t.check.describe()));
            }
        }
        if let Some(extra) = self.not_asked_for(at) {
            return Err(extra);
        }
        Ok(self.tracks.iter().map(|t| self.told(t)).collect())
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
            // Two boxes of one name: then only the box itself counts, not what it is called.
            let others = self.typed.iter().any(|o| o.window == t.window && o.label == t.label && o.control != t.control)
                || self.tracks.iter().any(|k| k.window == Some(t.window) && k.name == t.label && k.control.is_some_and(|c| c != t.control));
            let (twins, alive) = at(t.window).ok().flatten().filter(|_| others).map_or((false, true), |v| {
                (boxes(&v).iter().filter(|c| c.label() == t.label).count() > 1, v.control(t.control).is_some())
            });
            let same_box = |o: &Typed| o.window == t.window && (o.control == t.control || (!twins && o.label == t.label));
            let dialog_name = norm(&t.title).starts_with("save") && self.tracks.iter().any(|t| matches!(t.check, Check::Saved { .. }));
            if dialog_name || t.lookup || (!t.document && self.typed[..i].iter().any(same_box)) {
                continue;
            }
            // The page was drawn anew and the box has another number now: what is in it tells which one it was.
            let says = |k: &Track, text: &str| match &k.check {
                Check::Text { text: x, .. } | Check::Added { text: x, .. } => same_value(x, text),
                Check::Copied { .. } => k.source.as_deref().is_some_and(|x| same_value(x, text)),
                _ => false,
            };
            // A box somebody asked about was checked above, whatever was typed into it on the way.
            let wanted = self.tracks.iter().any(|k| {
                k.window == Some(t.window)
                    && (k.control == Some(t.control) || (k.name == t.label && (!twins || (!alive && says(k, &t.text)))))
                    && match &k.check {
                        Check::Text { text, .. } | Check::Added { text, .. } => !t.document || same_value(text, &t.text),
                        Check::Copied { .. } => !t.document || k.source.as_deref().is_some_and(|s| same_value(s, &t.text)),
                        _ => false,
                    }
            });
            // What was looked up stays in its box.
            let looked_up = self.tracks.iter().any(|k| matches!(&k.check, Check::Searched { text, .. } if (k.window == Some(t.window) || k.waiting.as_ref().is_some_and(|p| p.window == t.window)) && same_value(text, &t.text)));
            if wanted || looked_up {
                continue;
            }
            let there = match at(t.window) {
                Ok(v) => v,
                Err(why) => return Some(why),
            };
            let still = match there {
                Some(v) => match again(&v, t.control, &t.label) {
                    Some(c) if t.document => count(c.value.as_deref().unwrap_or(""), &t.text) > count(&t.before, &t.text),
                    // A box that does not say what is in it may well hold it.
                    Some(c) => c.value.as_deref().is_none_or(|v| v != t.before),
                    None => true, // out of sight is not gone
                },
                None => true, // nor is a window that closed: programs keep drafts
            };
            if still {
                return Some(format!("I also wrote into {}", super::prompt::clean(&t.label, 40)));
            }
        }
        for f in &self.flipped {
            let wanted = self.tracks.iter().any(|k| matches!(k.check, Check::Switched { .. }) && k.window == Some(f.window) && (k.control == Some(f.control) || k.name == f.label));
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
    spells(title, &norm(name))
}

/// Letter by letter and as a whole word: "Old backups" does not speak of the file "old".
fn spells(text: &str, name: &str) -> bool {
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    !name.is_empty() && text.match_indices(name).any(|(i, n)| edge(text[..i].chars().next_back()) && edge(text[i + n.len()..].chars().next()))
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

fn box_has(c: &Control, text: &str, typed: &[Typed], window: &Window) -> bool {
    let value = c.value.as_deref().unwrap_or("");
    let box_of = |t: &&Typed| (t.control == c.id || t.label == c.label()) && count(&t.text, text) > 0;
    // Two windows of one program can show the same draft.
    let ours = typed.iter().find(|t| t.window == window.id && box_of(t)).or_else(|| typed.iter().find(|t| t.title == window.title && box_of(t)));
    match (c.role, ours) {
        // A document has other text too: ours must have been added exactly once.
        (Role::Document, Some(t)) => count(value, text) == count(&t.before, text) + 1,
        (Role::Document, None) => false,
        _ => same_value(value, text),
    }
}

/// The box this check means in this window, and whether it holds the text.
fn holds(view: &View, label: &[String], nth: Option<usize>, text: &str, typed: &[Typed]) -> Option<(u64, bool)> {
    let all = boxes(view);
    if !label.is_empty() {
        let c = find_nth(label, nth, &all)?;
        return Some((c.id, box_has(c, text, typed, &view.window)));
    }
    // No box named: the one NEXUS typed it into. In a search box it only counts when there is no other.
    let other = all.iter().any(|c| !risk::lookup(c));
    all.iter()
        .filter(|c| !(other && risk::lookup(c)))
        .filter(|c| typed.iter().any(|t| t.window == view.window.id && (t.control == c.id || t.label == c.label()) && same_value(&t.text, text)))
        .map(|c| (c.id, box_has(c, text, typed, &view.window)))
        .max_by_key(|(_, yes)| *yes)
}

/// NEXUS changed this box or switch, and a button in its window still wants to be pressed for it.
fn to_save(t: &Track, view: &View, typed: &[Typed], flipped: &[Flipped]) -> bool {
    let Some(c) = t.control.and_then(|c| again(view, c, &t.name)) else { return false };
    let (w, label) = (view.window.id, c.label());
    let ours = typed.iter().any(|x| x.window == w && (x.control == c.id || x.label == label)) || flipped.iter().any(|x| x.window == w && (x.control == c.id || x.label == label));
    ours && matches!(c.role, Role::Edit | Role::Check) && view.controls.iter().any(|c| c.enabled && c.role == Role::Button && saving(&norm(&c.name)))
}

fn settle(t: &mut Track, view: &View, hit: Option<(u64, bool)>) {
    if t.kept == Kept::Sent {
        return;
    }
    if let Some((control, yes)) = hit {
        // It stands in the program it was meant for. Another one with a box of that name says nothing about that.
        if !yes && t.seen && t.pid.is_some_and(|p| p != view.window.pid) {
            return;
        }
        t.seen = yes;
        t.kept = if yes { t.kept } else { Kept::No };
        t.window = Some(view.window.id);
        t.pid = Some(view.window.pid);
        t.control = Some(control);
        t.name = view.control(control).map(Control::label).unwrap_or_default();
    }
}
