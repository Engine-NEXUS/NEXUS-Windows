//! What a sentence was read as, in plain facts: `text:hello@notepad`. Only for counting (`scoreboard.rs`).

use super::files::{Deed, FileJob};
use super::finish::Check;
use super::risk::Risk;

/// `kind:value@place`. `or`: the other way to take it, when only the screen can tell ("… left in the garage").
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fact {
    pub kind: String,
    pub value: String,
    pub place: String,
    pub or: Option<String>,
}

pub(crate) fn fact(kind: &str, value: impl Into<String>, place: impl Into<String>) -> Fact {
    Fact { kind: kind.into(), value: value.into(), place: place.into(), or: None }
}

/// The facts of a sentence, and whether NEXUS says that it did not understand all of it, or asks.
pub(crate) fn of(request: &str) -> (Vec<Fact>, bool) {
    let read = super::sentence::read(request);
    (read.checks.iter().flat_map(|(_, c)| of_check(c)).collect(), !read.open.is_empty() || super::unclear::gap(request).is_some())
}

fn of_check(c: &Check) -> Vec<Fact> {
    vec![match c {
        Check::Window { place } => fact("open", place.join(" "), ""),
        Check::Closed { place } => fact("close", place.join(" "), ""),
        Check::Text { label, place, text, whole } if label.is_empty() => Fact { or: whole.clone(), ..fact("text", text, place.join(" ")) },
        Check::Text { label, place, text, .. } => fact("field", format!("{}={text}", label.join(" ")), place.join(" ")),
        Check::Added { text, place } => fact("add", text, place.join(" ")),
        Check::Searched { text, place, whole } => Fact { or: whole.clone(), ..fact("search", text, place.join(" ")) },
        Check::Copied { what, from, label, place } => fact("other", format!("copy {} {} {} {}", what.join(" "), from.join(" "), label.join(" "), place.join(" ")), ""),
        Check::Switched { label, on: true, .. } if matches!(label.as_slice(), [one] if ["bold", "italic", "underline"].contains(&one.as_str())) => fact("style", &label[0], ""),
        Check::Switched { label, on, place } => fact(if *on { "on" } else { "off" }, label.join(" "), place.join(" ")),
        Check::Gone { name, place } => fact("gone", name, place.join(" ")),
        Check::Saved { name, folder } => fact("save", name.clone().unwrap_or_default(), folder.clone().unwrap_or_default()),
        Check::Worked { sum } => fact("sum", format!("{}", sum.result), ""),
        Check::Filed { job } => of_file(job),
        Check::Tab { nth, place } => fact("tab", if *nth == 0 { "last".into() } else { nth.to_string() }, place.join(" ")),
        Check::Pressed { key } => fact("press", key, ""),
        Check::Did { risk: Risk::PowerOff, about, by, .. } => fact("power", format!("{} {}", if by.contains(&"restart") { "restart" } else { "shutdown" }, about.join(" ")), ""),
        Check::Did { risk: Risk::Send, about, place, .. } => fact("send", about.join(" "), place.join(" ")),
        Check::Did { risk, about, place, .. } => fact("other", format!("{risk:?} {} {}", about.join(" "), place.join(" ")), ""),
    }]
}

fn of_file(job: &FileJob) -> Fact {
    let from = job.what.folder.clone().unwrap_or_default();
    let to = job.to.as_ref().map(|t| t.name.clone()).unwrap_or_default();
    let what = &job.what.name;
    let newest = ["newest", "latest", "last", "recent"].iter().any(|w| what.split(' ').any(|x| x == *w));
    match job.deed {
        // "the newest pdf": no name was said, so all of it is compared word by word.
        deed if newest => fact("other", format!("{deed:?} {what} {from} {to} {}", job.name), ""),
        Deed::NewFolder => fact("folder", &job.name, to),
        Deed::Rename => fact("rename", format!("{what}={}", job.name), ""),
        Deed::Move => fact("move", format!("{what}={to}"), ""),
        Deed::Copy => fact("copy", format!("{what}={to}"), ""),
        Deed::Delete => fact("gone", what, ""),
        Deed::Open => fact("open", what, ""),
    }
}
