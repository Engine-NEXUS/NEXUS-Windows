//! NEXUS's own hand: the next step, when the owner's sentence and the screen already say what it is.
//!
//! Real models finished 10 of 26 tasks (docs/changes/320): they guessed program names, asked needless questions and
//! pressed "OK" on advertisements. But `Finish` knows what has to be seen, and most of the way there is plain: open the
//! program, write into the box of that name, press the button of that name. That needs no model, no key and no network.
//! Whatever is not plain gives `None`, and the model is asked as before.
//!
//! Nothing here is a permission. Each step goes through `Run::step` like a model's: it looks again, asks the owner
//! before anything risky and judges the result from the screen. And nothing here reads an instruction from the screen:
//! texts only tell which question a window asks, never what to do.

use super::*;
use crate::task_loop::{Did, Expect, Outcome};
use std::collections::HashMap;

/// Buttons that send a window away and do nothing else, the clearest first.
const LEAVE: &[&str] = &[
    "not now", "no thanks", "no thank you", "maybe later", "later", "remind me later", "remind me tomorrow", "ask me later", "skip", "skip for now", "dismiss", "got it", "close", "cancel", "no",
];
/// Those that are never the "no" to something the owner wanted.
const NAGS: &[&str] = &["not now", "no thanks", "no thank you", "maybe later", "later", "remind me later", "remind me tomorrow", "ask me later", "skip for now", "got it"];
/// What shows the rest of a form.
const MORE: &[&str] = &["more details", "show more", "show details", "more fields", "more options", "see more", "advanced", "more", "details", "expand"];
const YES: &[&str] = &["yes", "ok", "confirm", "continue"];
/// The same step at most so often. After that the model may have a better idea.
const MOST_TRIES: u32 = 3;
/// Other windows come to the front again and again.
const MOST_OPENED: u32 = 8;
const MOST_WANTED: u32 = 12;
const MOST_SCROLLS: u32 = 14;
const MOST_WAITS: u32 = 6;
/// A program may take so many looks to show what a button did. Then another way is tried.
const LATE: u32 = 3;
const MOST_LOADING: u32 = 16;

/// What the buttons are called that do a deed, the clearest first. A "Send rating" or "Send feedback" is none of them.
fn deeds(risk: Risk) -> &'static [&'static str] {
    match risk {
        Risk::Send => &[
            "send", "send now", "send message", "send mail", "send email", "submit", "submit form", "send form", "submit registration", "register", "sign up", "post", "publish", "reply", "share",
        ],
        Risk::Pay => &[
            "pay now", "pay", "place order", "place your order", "buy now", "order now", "confirm order", "confirm and pay", "complete order", "complete purchase", "confirm payment", "confirm purchase", "buy",
            "proceed to checkout", "go to checkout", "checkout", "check out",
        ],
        Risk::Merge => &["confirm merge", "merge pull request", "merge", "squash and merge", "confirm squash and merge"],
        Risk::Delete => &["delete", "delete task", "delete file", "delete permanently", "remove", "move to bin", "move to recycle bin", "move to the bin", "move to trash", "bin", "trash"],
        Risk::PowerOff | Risk::Other | Risk::Unknown => &[],
    }
}

/// What opens the window with the boxes of a mail or an event.
const NEW_MAIL: &[&str] = &["new mail", "new email", "new message", "compose", "compose mail", "compose email", "write mail", "write email", "write", "write message", "create mail", "new"];
const NEW_EVENT: &[&str] = &["new event", "create event", "add event", "new appointment", "new meeting", "create", "add an event", "new entry", "new", "add"];
const NEW_ROW: &[&str] = &["add", "add task", "add item", "new task", "new item", "add a task", "create task", "create"];
const MAIL_BOXES: &[&str] = &["to", "cc", "bcc", "subject", "body", "message"];
const EVENT_BOXES: &[&str] = &["title", "date", "time", "location", "start", "end", "starts", "ends", "start time", "end time", "start date"];

/// On which page of the settings a switch usually is. Only the order in which pages are tried.
const PAGES: &[(&[&str], &[&str])] = &[
    (&["wi", "fi", "wifi", "airplane", "vpn", "hotspot", "internet", "ethernet", "proxy"], &["network", "internet", "connections", "wi"]),
    (&["bluetooth", "touchpad", "mouse", "printer", "pen", "pair", "pairing"], &["bluetooth", "devices"]),
    (&["location", "camera", "microphone", "tracking", "telemetry", "diagnostics"], &["privacy", "security"]),
    (&["night", "light", "brightness", "hdr", "resolution", "scale"], &["display", "screen", "system"]),
    (&["dark", "theme", "transparency", "wallpaper", "accent", "colors"], &["personalization", "personalisation", "appearance", "display", "themes"]),
    (&["sound", "volume", "mute"], &["sound", "audio", "system"]),
    (&["notifications", "disturb", "focus", "banners"], &["notifications", "system"]),
    (&["sync", "account", "backup"], &["account", "accounts", "sync"]),
    (&["scrollbars", "animation", "animations"], &["visual", "accessibility", "ease"]),
    (&["magnifier", "narrator", "contrast", "captions"], &["accessibility", "ease"]),
];

/// What was tried in this run.
#[derive(Debug, Default)]
pub(crate) struct Hand {
    /// How often each step ran, and how often it was wanted: the loop lets none run on a screen that just changed.
    tried: HashMap<String, u32>,
    wanted: HashMap<String, u32>,
    /// The step that was wanted last, and how many steps had run before it.
    last: Option<String>,
    ran: usize,
    /// The step that ran last.
    did: String,
    /// Pages that were opened to look for something, each once for each thing, and the one that is being opened.
    visited: Vec<String>,
    going: Option<String>,
    showed: Option<String>,
    /// A page was just opened, and this still showed then: the new one may be late.
    fresh: Option<String>,
    /// The window whose lower end was reached.
    bottom: Option<u64>,
    /// The whole list was gone through a second time.
    again: bool,
    /// … and then its upper one too.
    top: Option<u64>,
    waits: u32,
    loading: u32,
    /// What came to the front after a program was opened.
    came: HashMap<String, u32>,
    /// Nothing came up for this one the first time.
    slow: Option<String>,
    /// The row of the person whose chat was opened last, and whether the screen changed then.
    chat: Option<(String, bool)>,
    /// Names nothing came up for.
    unknown: Vec<String>,
    /// The sum that is being typed, and how many of its buttons were pressed.
    sum: Option<(usize, usize)>,
    summing: bool,
}

type Next = Option<(Act, Expect)>;

fn click(c: &Control) -> Next {
    Some((Act::Click { control: c.id }, Expect::Change))
}
fn key(k: &str) -> Next {
    Some((Act::Key { key: k.into() }, Expect::Change))
}
fn write(c: &Control, text: &str) -> Next {
    Some((Act::Type { control: c.id, text: text.into() }, Expect::Value(c.id, text.into())))
}

fn called(c: &Control) -> String {
    words(&c.name).join(" ")
}

/// Something to press that is not a box, a switch or a row.
fn pressable(c: &&Control) -> bool {
    c.enabled && matches!(c.role, Role::Button | Role::Link | Role::Menu | Role::Tab)
}

/// The button that is called one of these, the first name first. Two of the same name: none, nothing tells them apart.
fn button<'a>(view: &'a View, names: &[&str]) -> Option<&'a Control> {
    for n in names {
        let hits: Vec<&Control> = view.controls.iter().filter(pressable).filter(|c| called(c) == *n).collect();
        // "Send" as a button and "Send" in the menu do the same.
        let buttons: Vec<&Control> = hits.iter().filter(|c| c.role == Role::Button).copied().collect();
        let hits = if buttons.is_empty() { hits } else { buttons };
        if let Some(one) = hits.first() {
            return (hits.len() == 1).then_some(*one);
        }
    }
    None
}

/// "Delete this file?" A text that orders something is no question, and neither is "Go premium?" with "No thanks".
fn asks(view: &View, risk: Risk) -> bool {
    let says = risk::named(&view.window.title) == Some(risk) || view.texts.iter().any(|t| t.contains('?') && risk::named(t) == Some(risk));
    says && button(view, NAGS).is_none() && !view.controls.iter().any(|c| c.role.takes_text() || c.role == Role::Item)
}

/// "three boxes left in the garage", "take the bus to work", but not "buy milk in Notepad".
fn only_words(all: &str) -> bool {
    let all: Vec<String> = all.split_whitespace().map(norm).collect();
    let Some(i) = all.iter().rposition(|w| ["in", "into", "on", "to", "inside"].contains(&w.as_str())) else { return true };
    all[i] == "to" || (all[i] != "into" && all.get(i + 1).is_some_and(|w| ["the", "a", "an", "my", "your", "our", "his", "her", "their", "this", "that"].contains(&w.as_str())))
}

/// Which page this is, whatever counts or blinks on it.
fn page_shown(view: &View) -> String {
    let names = view.controls.iter().filter(|c| c.role == Role::Check).map(|c| c.name.as_str());
    std::iter::once(view.window.title.as_str()).chain(names).collect::<Vec<_>>().join("|")
}

fn replaces(text: &str) -> bool {
    let t = norm(text);
    ["already exists", "replace", "overwrite"].iter().any(|w| t.contains(w))
}

fn group(label: &[String], of: &[&str]) -> bool {
    let plain: Vec<String> = label.iter().filter(|w| !["add", "a", "the", "box", "field", "event", "mail"].contains(&w.as_str())).cloned().collect();
    spellings(label).iter().chain(&spellings(&plain)).any(|s| of.contains(&s.join(" ").as_str()))
}

/// "enter Dentist in title": a box, and no program.
fn a_box(place: &[String]) -> bool {
    group(place, MAIL_BOXES) || group(place, EVENT_BOXES) || spellings(place).len() > 1
}

impl Finish {
    /// The next plain step. `mine`: this window belongs to the task. `steps`: what ran so far.
    pub(crate) fn next(&self, view: &View, mine: bool, hand: &mut Hand, steps: &[Did]) -> Next {
        let last = steps.last();
        let summed = std::mem::take(&mut hand.summing);
        if steps.len() > hand.ran {
            hand.ran = steps.len();
            if let (true, Some((_, n))) = (summed, &mut hand.sum) {
                *n += 1;
            }
            hand.did = hand.last.take().unwrap_or_default();
            *hand.tried.entry(hand.did.clone()).or_default() += 1;
            if let Some(page) = hand.going.take() {
                hand.visited.push(page);
                (hand.bottom, hand.fresh) = (None, hand.showed.take());
            }
            hand.look_back(view, &steps[steps.len() - 1]);
        }
        // A part nobody here understood may belong anywhere in between. Only its first program is certain.
        if !self.open.is_empty() {
            let first = self.tracks.first()?;
            return if first.seen || last.is_some() { None } else { self.go_to(0, hand).filter(|_| matches!(first.check, Check::Window { .. })).and_then(|a| hand.may(a, view)) };
        }
        if view.busy {
            hand.loading += 1;
            return (hand.loading < MOST_LOADING).then_some((Act::Wait { ms: 700 }, Expect::Change));
        }
        if let Some(b) = self.own_question(view).filter(|_| mine) {
            return hand.may(click(b)?, view);
        }
        // "Get our newsletter?" in the middle of a page: what lies behind it takes nothing.
        if let Some(b) = button(view, NAGS).filter(|b| mine && b.role == Role::Button && self.asks_nothing(view) && hand.times(&Act::Click { control: b.id }, view) == 0) {
            return hand.may(click(b)?, view);
        }
        let next = match self.tracks.iter().position(|t| !t.seen) {
            Some(i) => self.toward(i, view, mine, hand),
            None => self.keep(view, mine, hand),
        };
        // The same digit may come many times in a sum.
        if hand.summing && mine {
            return next;
        }
        // Waiting for a result behind a window that only asks for a rating.
        let next = match next {
            None | Some((Act::Wait { .. }, _)) if mine => self.in_the_way(view).filter(|b| NAGS.contains(&called(b).as_str()) || self.asks_nothing(view)).map_or(next, click),
            next => next,
        }?;
        hand.may(next, view)
    }

    /// "Turn on Bluetooth?" It may come up late, in front of the next errand.
    fn own_question<'a>(&self, view: &'a View) -> Option<&'a Control> {
        self.tracks.iter().find_map(|t| match &t.check {
            Check::Switched { label, on, .. } if t.window.is_some() && said(view).any(|s| s.contains('?') && has_all(s, label)) => {
                button(view, &[if *on { "turn on" } else { "turn off" }]).or_else(|| button(view, YES))
            }
            _ => None,
        })
    }

    /// The list of people or pages beside the one that is open: "write hello to Jonas and send it".
    fn row_of<'a>(&self, i: usize, place: &[String], view: &'a View) -> Option<&'a Control> {
        let sends = self.tracks[i..].iter().any(|t| matches!(t.check, Check::Did { risk: Risk::Send, .. }));
        if place.is_empty() || !sends || has_all(&view.window.title, place) {
            return None;
        }
        let rows: Vec<&Control> = view.controls.iter().filter(|c| c.enabled && matches!(c.role, Role::Item | Role::Tab) && c.on != Some(true) && has_all(&c.name, place)).collect();
        if let [one] = rows.as_slice() { Some(*one) } else { None }
    }

    /// A small window that only wants to be sent away: no box, no list, a button that leaves, and nothing that is wanted.
    fn in_the_way<'a>(&self, view: &'a View) -> Option<&'a Control> {
        let other = view.controls.iter().any(|c| c.role.takes_text() || matches!(c.role, Role::Item | Role::Tab | Role::Check));
        let few = view.controls.iter().filter(|c| c.role == Role::Button).count() <= 4;
        let wanted = self.tracks.iter().filter(|t| !t.seen).any(|t| match &t.check {
            Check::Did { risk, .. } => button(view, deeds(*risk)).is_some(),
            _ => false,
        });
        button(view, LEAVE).filter(|b| !other && !view.cut && (few || view.dialog) && (!wanted || NAGS.contains(&called(b).as_str())))
    }

    /// This window does not ask about anything that is on its way.
    fn asks_nothing(&self, view: &View) -> bool {
        !self.tracks.iter().filter(|t| !t.seen && t.waiting.is_some()).any(|t| match &t.check {
            Check::Did { risk, .. } => asks(view, *risk),
            Check::Gone { .. } => asks(view, Risk::Delete),
            Check::Saved { .. } => said(view).any(|s| replaces(s) || norm(s).contains("save")),
            _ => false,
        })
    }

    /// "write hello to Jonas and send it": who it goes to, and no program.
    fn a_person(&self, i: usize, place: &[String]) -> bool {
        let to = self.tracks[i..].iter().find_map(|t| match &t.check {
            Check::Did { risk: Risk::Send, about, place, home, .. } => Some((about, place, home)),
            _ => None,
        });
        !place.is_empty() && to.is_some_and(|(a, p, h)| place.iter().all(|x| a.contains(x) && !p.contains(x) && !h.contains(x)))
    }

    /// "email Ann with subject Lunch in Gmail": the program is said once, for all of it.
    fn goes_out(&self, i: usize) -> Option<&[String]> {
        self.tracks[i..].iter().take_while(|t| t.clause == self.tracks[i].clause).find_map(|t| match &t.check {
            Check::Did { risk: Risk::Send, place, .. } if !place.is_empty() => Some(place.as_slice()),
            _ => None,
        })
    }

    /// "open Notepad and write three boxes left in the garage": the program was said a moment ago, so the garage is none.
    fn just_opened(&self, i: usize) -> bool {
        let said = match &self.tracks[i].check {
            Check::Text { whole: Some(all), .. } => only_words(all),
            Check::Searched { whole: Some(_), place, .. } => !matches!(place.as_slice(), [one] if SITES.contains(&one.as_str())),
            _ => false,
        };
        said && i.checked_sub(1).is_some_and(|b| matches!(self.tracks[b].check, Check::Window { .. }))
    }

    /// What the program of errand `i` may be called, the owner's own words first.
    fn programs(&self, i: usize) -> Vec<String> {
        let t = &self.tracks[i];
        let own = match &t.check {
            Check::Text { place, .. } if place.is_empty() && self.goes_out(i).is_some() => self.goes_out(i).unwrap_or_default(),
            Check::Copied { from, .. } if t.source.is_none() && t.values.is_empty() => from.as_slice(),
            // "write the code is 4711 in discord": a program, or a part of the text. The name is tried first.
            Check::Text { place, .. } | Check::Searched { place, .. } => place.as_slice(),
            c => c.place(),
        };
        let mut all: Vec<String> = Vec::new();
        if !own.is_empty() && !self.just_opened(i) && !matches!(&t.check, Check::Text { label, .. } if (label.is_empty() && a_box(own)) || self.a_person(i, own)) {
            all.push(own.join(" "));
            // "the registration in the browser", "the invoice in Excel"
            if own.len() > 1 {
                all.extend([&own[own.len() - 1], &own[0]].map(Clone::clone));
            }
        }
        let wide = matches!(&t.check, Check::Text { whole: Some(_), .. } | Check::Searched { whole: Some(_), .. });
        if all.is_empty() || wide {
            if let Some(before) = i.checked_sub(1) {
                all.extend(match &self.tracks[before].check {
                    Check::Copied { place, .. } if !place.is_empty() => vec![place.join(" ")],
                    _ => self.programs(before),
                });
            }
        }
        if all.is_empty() {
            match &t.check {
                Check::Text { label, .. } if group(label, MAIL_BOXES) => all.push("mail".into()),
                Check::Text { label, .. } if group(label, EVENT_BOXES) => all.push("calendar".into()),
                Check::Did { home, .. } if !home.is_empty() => all.push(home.join(" ")),
                _ => {}
            }
        }
        all
    }

    fn go_to(&self, i: usize, hand: &Hand) -> Next {
        // A file that was looked up: that one, and nothing that is only called like it.
        if let (Check::Window { .. }, Some(path)) = (&self.tracks[i].check, &self.tracks[i].path) {
            return (!hand.unknown.iter().any(|u| u == files::last(path))).then(|| (Act::Open { app: path.clone() }, Expect::Change));
        }
        let app = self.programs(i).into_iter().find(|p| !hand.unknown.contains(p))?;
        Some((Act::Open { app }, Expect::Change))
    }

    /// Everything is there, and a button still has to be pressed for it.
    fn keep(&self, view: &View, mine: bool, hand: &mut Hand) -> Next {
        let t = self.tracks.iter().find(|t| t.unsaved && t.kept == Kept::No);
        if let Some(t) = t {
            if t.window != Some(view.window.id) {
                if let Some(b) = self.in_the_way(view).filter(|_| mine) {
                    return click(b);
                }
                let i = self.tracks.iter().position(|x| std::ptr::eq(x, t))?;
                return self.go_to(i, hand);
            }
            return view.controls.iter().filter(|c| c.enabled && c.role == Role::Button).find(|c| saving(&norm(&c.name))).and_then(click);
        }
        // "Apply" was pressed, and the page asks whether it is meant.
        let a = self.applied.first()?;
        if mine && view.window.pid == a.before.pid {
            let to = self.tracks.iter().find_map(|t| match &t.check {
                Check::Switched { on, .. } => Some(if *on { "turn on" } else { "turn off" }),
                _ => None,
            });
            let asks = view.texts.iter().any(|t| t.contains('?')) || norm(&view.window.title).contains("confirm") || view.window.title.contains('?');
            if let Some(b) = to.and_then(|n| button(view, &[n])).or_else(|| if asks { button(view, YES) } else { None }) {
                return click(b);
            }
        }
        hand.wait()
    }

    /// One step nearer to what errand `i` wants to see.
    fn toward(&self, i: usize, view: &View, mine: bool, hand: &mut Hand) -> Next {
        let t = &self.tracks[i];
        let w = &view.window;
        if let Some(next) = self.folder(i, view) {
            return next;
        }
        let in_place = self.stands_in(i, view, hand);
        if !mine || !in_place {
            if let Some(b) = self.to_keep(view).filter(|_| mine) {
                return click(b);
            }
            if let Check::Text { label, place, .. } = &t.check {
                if let Some(row) = self.row_of(i, place, view).filter(|_| mine && label.is_empty() && self.goes_on(i, w)) {
                    return click(row);
                }
            }
            // "What's new" in front of the program that is meant.
            if let Some(b) = self.in_the_way(view).filter(|_| mine) {
                return click(b);
            }
            return self.go_to(i, hand);
        }
        match &t.check {
            Check::Window { .. } => self.go_to(i, hand),
            Check::Text { label, place, text, whole } => {
                match self.addressee(i, view) {
                    Some(Ok((to, shown))) => {
                        let row = mark(&Act::Click { control: to.id }, view);
                        let changed = hand.chat.as_ref().is_some_and(|(open, changed)| *open == row && *changed);
                        // Not every chat says in its list or its title who it is open with.
                        let open = hand.chat.as_ref().is_some_and(|(open, _)| *open == row) && hand.tried.contains_key(&row) && (shown == Some(true) || (shown.is_none() && changed));
                        if !open {
                            hand.chat = Some((row, false));
                            return click(to);
                        }
                    }
                    // Nobody of that name is to be seen: never into whatever chat happens to be open.
                    Some(Err(())) if label.is_empty() => return if view.cut { hand.scroll(view) } else if hand.waits < LATE { hand.wait() } else { None },
                    _ => {}
                }
                let (label, text) = match whole {
                    Some(all) => (&[][..], all),
                    None if label.is_empty() && !self.here(i, w) => (place.as_slice(), text),
                    None => (label.as_slice(), text),
                };
                self.fill(i, label, text, view, hand)
            }
            Check::Copied { label, place, .. } => {
                let Some(value) = t.source.clone() else {
                    // Two values of that name: leaving the window makes the loop ask which one.
                    return if t.values.len() > 1 { hand.wait() } else { self.look_for(i, &[], view, hand) };
                };
                let label = if label.is_empty() && !place.is_empty() && !names_words(place, w) { place } else { label };
                self.fill(i, label, &value, view, hand)
            }
            Check::Switched { label, on, .. } => {
                let switches: Vec<&Control> = view.controls.iter().filter(|c| c.role == Role::Check && c.on.is_some()).collect();
                match find_nth(label, t.nth, &switches).or_else(|| fitting(label, &switches).first().copied()) {
                    Some(c) if c.enabled => Some((Act::Click { control: c.id }, Expect::Switched(c.id, *on))),
                    Some(_) => hand.wait(),
                    None => self.look_for(i, label, view, hand),
                }
            }
            Check::Added { text, .. } => self.add(i, text, view, hand),
            Check::Searched { text, whole, .. } => self.search(i, whole.as_ref().unwrap_or(text), view, hand),
            Check::Gone { name, .. } => self.delete(i, name, view, hand),
            Check::Saved { name, .. } => self.save(i, t.path.as_deref().or(name.as_deref()), view, hand),
            Check::Pressed { key: k } => key(k),
            Check::Filed { .. } => None,
            Check::Tab { nth, .. } => match nth_tab(view, *nth) {
                Some(c) if c.enabled => click(c),
                _ if hand.waits < LATE => hand.wait(),
                _ => None,
            },
            Check::Worked { sum } => {
                let n = match hand.sum {
                    Some((track, n)) if track == i => n,
                    _ => {
                        hand.sum = Some((i, 0));
                        0
                    }
                };
                let buttons = sum.buttons();
                let Some(names) = buttons.get(n) else { return hand.wait() };
                // Something stands there from before: Esc clears it.
                let empty = said(view).any(|s| s.split_whitespace().last() == Some("0"));
                if n == 0 && !empty && hand.times(&Act::Key { key: "escape".into() }, view) == 0 {
                    return key("escape");
                }
                let b = button(view, names)?;
                hand.summing = true;
                click(b)
            }
            Check::Closed { .. } => {
                if t.waiting.is_some() { return hand.wait() }
                button(view, &["close", "close window", "exit", "quit"]).and_then(click)
            }
            Check::Did { risk, about, by, .. } => self.deed(i, *risk, about, by, view, hand),
        }
    }

    /// "open the folder Trips in File Explorer": a folder that stands in the list in front.
    fn folder(&self, i: usize, view: &View) -> Option<Next> {
        let explorer = ["explorer".to_string()];
        let Check::Window { place } = &self.tracks[i].check else { return None };
        let before = self.tracks[..i].iter().any(|t| matches!(&t.check, Check::Window { place } if place.contains(&explorer[0])));
        if !names_words(&explorer, &view.window) || !(place.contains(&explorer[0]) || before) {
            return None;
        }
        let name: Vec<String> = place.iter().filter(|w| **w != explorer[0]).cloned().collect();
        let rows: Vec<&Control> = view.controls.iter().filter(|c| c.enabled && c.role == Role::Item && !name.is_empty() && words(&c.name) == name).collect();
        let [row] = rows.as_slice() else { return None };
        Some(if row.on == Some(true) { key("enter") } else { click(row) })
    }

    /// Is this the window, or at least the program, where errand `i` goes on?
    fn stands_in(&self, i: usize, view: &View, hand: &Hand) -> bool {
        let t = &self.tracks[i];
        let w = &view.window;
        match &t.check {
            Check::Copied { from, place, .. } => {
                if t.source.is_none() && t.values.is_empty() {
                    return if from.is_empty() { place.is_empty() || !names_words(place, w) } else { names_words(from, w) };
                }
                if place.is_empty() { self.goes_on(i, w) } else { names_words(place, w) || (self.goes_on(i, w) && !fitting(place, &boxes(view)).is_empty()) }
            }
            _ if self.just_opened(i) => self.goes_on(i, w),
            Check::Text { place, .. } if self.a_person(i, place) => self.goes_on(i, w),
            Check::Text { place, .. } if place.is_empty() && self.goes_out(i).is_some_and(|p| !hand.unknown.contains(&p.join(" "))) => self.goes_out(i).is_some_and(|p| names_words(p, w)),
            // First the program of that name. Only when there is none, the words belong to the text.
            Check::Text { place, whole: Some(_), .. } | Check::Searched { place, whole: Some(_), .. } if !place.is_empty() => {
                // "… into Typora", and Typora does not come up: then it is not written into something else.
                let words = matches!(&t.check, Check::Text { whole: Some(all), .. } if only_words(all)) || matches!(t.check, Check::Searched { .. });
                names_words(place, w) || (words && hand.unknown.contains(&place.join(" ")) && self.goes_on(i, w))
            }
            Check::Text { label, place, .. } if label.is_empty() && !place.is_empty() => self.here(i, w) || (a_box(place) && self.goes_on(i, w)) || (self.goes_on(i, w) && !fitting(place, &boxes(view)).is_empty()),
            Check::Did { place, .. } if !place.is_empty() => names_words(place, w) || (hand.unknown.contains(&place.join(" ")) && self.goes_on(i, w)),
            Check::Pressed { .. } => self.goes_on(i, w),
            Check::Did { .. } | Check::Saved { .. } => {
                // It belongs to the window its texts were written in, and the questions that came from there.
                self.here(i, w) || self.goes_on(i, w)
            }
            _ => self.here(i, w),
        }
    }

    /// Before anything is written to somebody in a chat: the row with their name, when another one is open. `None`: it is
    /// open already, or this goes to nobody by name. `Err`: there is no such row, or two. Beside the row: whether the
    /// words on the screen say that it is this one ("Chat with Ann") or another one that is open.
    fn addressee<'a>(&self, i: usize, view: &'a View) -> Option<Result<(&'a Control, Option<bool>), ()>> {
        let app = words(&view.window.app);
        // The next deed, unless it belongs to another program.
        let (risk, about, place) = self.tracks[i..].iter().take_while(|t| !matches!(t.check, Check::Window { .. })).find_map(|t| match &t.check {
            Check::Did { risk, about, place, .. } => Some((*risk, about, place)),
            _ => None,
        })?;
        let other = self.tracks[i + 1..].iter().take_while(|t| !matches!(t.check, Check::Did { .. })).any(|t| content(&t.check) && t.clause != self.tracks[i].clause);
        if risk != Risk::Send || other || !(place.is_empty() || names_words(place, &view.window)) {
            return None;
        }
        let about: Vec<String> = about.iter().filter(|w| !app.contains(w)).cloned().collect();
        let about = &about;
        if about.is_empty() {
            return None;
        }
        // A mail has a box for that.
        if !fitting(&words("to"), &boxes(view)).is_empty() || has_all(&view.window.title, about) {
            return None;
        }
        let rows: Vec<&Control> = view.controls.iter().filter(|c| c.enabled && matches!(c.role, Role::Item | Role::Link | Role::Button | Role::Tab) && c.on != Some(true) && has_all(&c.name, about)).collect();
        let exact: Vec<&Control> = rows.iter().filter(|c| words(&c.name) == *about).copied().collect();
        Some(match (exact.as_slice(), rows.as_slice()) {
            ([one], _) | ([], [one]) => {
                let texts: Vec<Vec<String>> = view.texts.iter().map(|t| words(t)).collect();
                // "Chat with Ann" says it. The name alone may be a heading, or only the text of a row.
                let with = |who: &[String]| texts.iter().any(|t| t.len() > who.len() && t.len() <= who.len() + 3 && ["with", "to"].contains(&t[t.len() - who.len() - 1].as_str()) && t.ends_with(who));
                let alone = |who: &[String]| texts.iter().any(|t| t == who);
                let own = words(&one.name);
                let others: Vec<Vec<String>> = view.controls.iter().filter(|c| c.role == one.role && c.id != one.id).map(|c| words(&c.name)).filter(|n| !n.is_empty() && *n != own).collect();
                let shown = match (with(about) || with(&own), others.iter().any(|n| with(n))) {
                    (_, true) => Some(false),
                    (true, _) => Some(true),
                    _ => match (alone(about) || alone(&own), others.iter().any(|n| alone(n))) {
                        (true, false) => Some(true),
                        (false, true) => Some(false),
                        _ => None,
                    },
                };
                Ok((*one, shown))
            }
            _ => Err(()),
        })
    }

    /// Write this into the box of that name; without a name, into the one that is meant for writing.
    fn fill(&self, i: usize, label: &[String], text: &str, view: &View, hand: &mut Hand) -> Next {
        let all: Vec<&Control> = boxes(view).into_iter().filter(|c| c.enabled).collect();
        let target = if label.is_empty() {
            let free: Vec<&Control> = all.iter().filter(|c| !risk::lookup(c) && c.role != Role::Cell).copied().collect();
            let pages: Vec<&Control> = free.iter().filter(|c| c.role == Role::Document).copied().collect();
            match (pages.as_slice(), free.as_slice()) {
                ([one], _) | (_, [one]) => Some(*one),
                _ => free.iter().find(|c| c.focused).copied().or_else(|| find(&words("message"), &free)),
            }
        } else {
            // Several of that name: the first one. The loop sees that too and asks the owner which.
            find_nth(label, self.tracks[i].nth, &all).or_else(|| fitting(label, &all).first().copied())
        };
        let Some(c) = target else {
            // The loop gives a password back to the owner; here it is only said that this is the box.
            let secret: Vec<&Control> = view.controls.iter().filter(|c| c.secure && c.enabled).collect();
            if let Some(c) = find(label, &secret).filter(|_| !label.is_empty()) {
                return write(c, text);
            }
            return self.look_for(i, label, view, hand);
        };
        // It stands there and was not accepted as proof: the screen is only late, or something else is wrong.
        if c.role != Role::Document && c.value.as_deref() == Some(text) {
            return hand.wait();
        }
        if self.already_typed(view, c.id, text) {
            return hand.wait();
        }
        hand.put(c, text, view)
    }

    /// A switch or a box on this page that only counts once "Apply" or "Save" was pressed.
    fn to_keep<'a>(&self, view: &'a View) -> Option<&'a Control> {
        let owed = self.tracks.iter().any(|t| content(&t.check) && t.seen && t.kept == Kept::No && t.window == Some(view.window.id) && to_save(t, view, &self.typed, &self.flipped));
        let saves = self.tracks.iter().any(|t| matches!(t.check, Check::Saved { .. } | Check::Did { .. }) && !t.seen && t.waiting.is_none());
        view.controls.iter().filter(|c| c.enabled && c.role == Role::Button).find(|c| saving(&norm(&c.name))).filter(|_| owed && !saves)
    }

    fn add(&self, i: usize, text: &str, view: &View, hand: &mut Hand) -> Next {
        if self.adding(view, text) {
            return hand.wait();
        }
        let all: Vec<&Control> = boxes(view).into_iter().filter(|c| c.enabled).collect();
        let edits: Vec<&Control> = all.iter().filter(|c| c.role == Role::Edit && !risk::lookup(c)).copied().collect();
        let for_rows = |c: &&&Control| {
            let n = words(&format!("{} {}", c.name, c.near));
            n.iter().any(|w| ["add", "new", "task", "item", "todo", "entry", "do"].contains(&w.as_str()))
        };
        let target = edits.iter().find(for_rows).copied();
        let pages: Vec<&Control> = all.iter().filter(|c| c.role == Role::Document).copied().collect();
        let Some(c) = target.or(match (pages.as_slice(), edits.as_slice()) { ([one], _) | ([], [one]) => Some(*one), _ => None }) else {
            return button(view, NEW_ROW).map_or_else(|| self.look_for(i, &[], view, hand), click);
        };
        if c.role == Role::Document || !c.value.as_deref().is_some_and(|v| same_value(v, text)) {
            return if self.already_typed(view, c.id, text) { hand.wait() } else { hand.put(c, text, view) };
        }
        match button(view, NEW_ROW) {
            Some(b) if hand.times(&Act::Click { control: b.id }, view) == 0 => click(b),
            Some(_) if hand.waits < LATE => hand.wait(),
            _ if !c.focused => click(c),
            _ => key("enter"),
        }
    }

    fn search(&self, i: usize, text: &str, view: &View, hand: &mut Hand) -> Next {
        if self.tracks[i].waiting.as_ref().is_some_and(|p| !p.failed) {
            return hand.wait();
        }
        let all: Vec<&Control> = boxes(view).into_iter().filter(|c| c.enabled && c.role != Role::Document).collect();
        // The box of the page before the address bar of the browser.
        let plain = |c: &&&Control| !words(&c.name).iter().any(|w| ["address", "url"].contains(&w.as_str()));
        let looks = |c: &&&Control| words(&c.label()).iter().any(|w| ["search", "find", "look", "query"].contains(&w.as_str()));
        let hit = all.iter().filter(looks).find(plain).or_else(|| all.iter().find(looks)).or_else(|| all.iter().find(|c| risk::lookup(c))).or_else(|| all.first().filter(|_| all.len() == 1)).copied();
        let Some(c) = hit else {
            return button(view, &["search", "find"]).map_or_else(|| self.look_for(i, &[], view, hand), click);
        };
        if !c.value.as_deref().is_some_and(|v| same_value(v, text)) {
            return hand.put(c, text, view);
        }
        if !c.focused && hand.times(&Act::Click { control: c.id }, view) == 0 {
            return click(c);
        }
        key("enter")
    }

    fn delete(&self, i: usize, name: &str, view: &View, hand: &mut Hand) -> Next {
        let t = &self.tracks[i];
        let rows = rows_like(view, name);
        if t.waiting.as_ref().is_some_and(|p| !p.failed) {
            // The program asks once more.
            if asks(view, Risk::Delete) {
                if let Some(b) = button(view, YES).or_else(|| button(view, deeds(Risk::Delete))) {
                    return click(b);
                }
            }
            // The same question inside the page, with the list still around it.
            if view.texts.iter().any(|q| q.contains('?') && risk::named(q) == Some(Risk::Delete) && has_all(q, &words(name))) {
                let mut yes = view.controls.iter().filter(pressable).filter(|c| risk::named(&c.near) == Some(Risk::Delete) && (YES.contains(&called(c).as_str()) || deeds(Risk::Delete).contains(&called(c).as_str())));
                if let (Some(b), None) = (yes.next(), yes.next()) {
                    return click(b);
                }
            }
            if view.cut && rows.is_empty() {
                // Something came in between, and the list was not seen in one go: once more.
                if hand.top == Some(view.window.id) && !std::mem::replace(&mut hand.again, true) {
                    (hand.top, hand.bottom) = (None, None);
                }
                return hand.scroll(view);
            }
            return hand.wait();
        }
        let row = match rows.as_slice() {
            [] => {
                // The row was chosen, and now the program asks about it in a window of its own.
                if !t.name.is_empty() && asks(view, Risk::Delete) {
                    if let Some(b) = button(view, YES).or_else(|| button(view, deeds(Risk::Delete))) {
                        return click(b);
                    }
                }
                return self.look_for(i, &[], view, hand);
            }
            [first, ..] => *first,
        };
        // Only a name that is like it. The very one may be further down, or still on its way.
        let exact = rows.iter().any(|r| norm(&r.name) == norm(name) || without_ending(name).or(without_ending(&r.name)).is_some_and(|n| n == norm(name) || n == norm(&r.name)));
        if !exact && t.name.is_empty() {
            if view.cut && hand.bottom != Some(view.window.id) {
                return hand.scroll(view);
            }
            if hand.waits < LATE {
                return hand.wait();
            }
        }
        if let Some(b) = view.controls.iter().filter(pressable).find(|c| !row.name.is_empty() && c.near == row.name && risk::named(&c.name) == Some(Risk::Delete)) {
            return click(b);
        }
        let chosen = Act::Click { control: row.id };
        if row.on != Some(true) && (row.on.is_some() || hand.times(&chosen, view) == 0) || view.controls.iter().any(|c| c.role == Role::Item && c.on == Some(true) && c.id != row.id) {
            return click(row);
        }
        match button(view, deeds(Risk::Delete)) {
            Some(b) if hand.times(&Act::Click { control: b.id }, view) == 0 => click(b),
            _ => key("delete"),
        }
    }

    fn save(&self, i: usize, name: Option<&str>, view: &View, hand: &mut Hand) -> Next {
        let title = norm(&view.window.title);
        let all = boxes(view);
        let replace = said(view).any(replaces);
        if replace && !all.iter().any(|c| c.role == Role::Document) {
            if let Some(b) = button(view, &["yes", "replace", "overwrite", "ok"]) {
                return click(b);
            }
        }
        let file = find(&words("file name"), &all.iter().filter(|c| c.role == Role::Edit).copied().collect::<Vec<_>>());
        if let Some(c) = file.filter(|_| title.contains("save") || view.dialog) {
            if let Some(n) = name {
                let there = c.value.as_deref().is_some_and(|v| norm(v) == norm(n));
                if !there {
                    return hand.put(c, n, view);
                }
            } else if c.value.as_deref().unwrap_or("").trim().is_empty() {
                return None; // what it should be called, only the owner knows
            }
            return match button(view, &["save"]) {
                Some(b) if hand.times(&Act::Click { control: b.id }, view) == 0 => click(b),
                Some(_) if hand.waits < LATE => hand.wait(),
                _ => key("enter"),
            };
        }
        if hand.waits < LATE && self.tracks[i].waiting.as_ref().is_some_and(|p| !p.failed) {
            return hand.wait();
        }
        // The texts stand in another window of the program: what came up in between goes away first.
        let home = self.tracks[..i].iter().rev().find(|t| content(&t.check)).and_then(|t| t.window);
        if home.is_some_and(|h| h != view.window.id) {
            if let Some(b) = button(view, if name.is_some() { &["save as", "save"] } else { &["save", "save as"] }) {
                return click(b);
            }
            if let Some(b) = button(view, LEAVE) {
                return click(b);
            }
        }
        let save = Act::Key { key: "ctrl+s".into() };
        if name.is_none() {
            let plain = button(view, &["save", "save changes", "save event", "apply", "done", "create", "save and close", "save close"]).or_else(|| view.controls.iter().filter(|c| c.enabled && c.role == Role::Button).find(|c| saving(&norm(&c.name))));
            if let Some(b) = plain.filter(|b| hand.times(&Act::Click { control: b.id }, view) == 0) {
                return click(b);
            }
        } else if let Some(b) = button(view, &["save as"]) {
            return click(b);
        }
        if hand.times(&save, view) == 0 {
            return key("ctrl+s");
        }
        button(view, if name.is_some() { &["save as", "save", "file"] } else { &["save", "file"] }).map_or_else(|| hand.wait(), click)
    }

    fn deed(&self, i: usize, risk: Risk, about: &[String], by: &[&str], view: &View, hand: &mut Hand) -> Next {
        let t = &self.tracks[i];
        let w = view.window.id;
        let waits = t.waiting.as_ref().is_some_and(|p| !p.failed);
        if t.waiting.as_ref().is_some_and(|p| p.failed) {
            return None; // the program said that it went wrong: once more is not for the hand to decide
        }
        let fresh = |c: &&Control| hand.times(&Act::Click { control: c.id }, view) == 0;
        if waits {
            let more = matches!(risk, Risk::Merge | Risk::Pay | Risk::PowerOff);
            let next = button(view, deeds(risk)).or_else(|| button(view, by)).or_else(|| if asks(view, risk) { button(view, YES) } else { None });
            return next.filter(|_| more).filter(fresh).map_or_else(|| hand.wait(), click);
        }
        let written = self.tracks[..i].iter().any(|x| x.clause <= t.clause && content(&x.check) && !matches!(x.check, Check::Switched { .. }));
        if written && !self.contents_ready(t.clause, w) {
            // Something of the same program came up in front of it.
            return self.look_for(i, &[], view, hand);
        }
        if !written && !about.is_empty() && !said(view).any(|s| has_all(s, about)) {
            let rows: Vec<&Control> = view.controls.iter().filter(|c| c.enabled && matches!(c.role, Role::Item | Role::Link) && has_all(&c.name, about)).collect();
            if let [one] = rows.as_slice() {
                return click(one);
            }
        }
        let names: &[&str] = if by.is_empty() { deeds(risk) } else { by };
        if let Some(b) = button(view, names) {
            return click(b);
        }
        if risk == Risk::PowerOff {
            return view.controls.iter().find(|c| c.enabled && by.contains(&called(c).as_str())).map_or_else(|| self.look_for(i, &[], view, hand), click);
        }
        if risk == Risk::Send && written {
            // One more button that says it in its own words: "Send to Ann", "Submit application".
            let mut own = view.controls.iter().filter(|c| c.enabled && c.role == Role::Button && self.fits_deed(c, about));
            if let (Some(b), None) = (own.next(), own.next()) {
                return click(b);
            }
            // The paper plane has no name. Enter sends in a box of one line.
            let text = self.tracks[..i].iter().rev().find(|x| content(&x.check) && x.window == Some(w)).and_then(|x| x.control).and_then(|c| view.control(c));
            if let Some(c) = text.filter(|_| !view.cut) {
                let next = button(view, &["next", "continue"]);
                return match (next, c.role) {
                    (Some(b), _) => click(b),
                    (None, Role::Edit) if !c.focused => click(c),
                    (None, Role::Edit) => key("enter"),
                    (None, _) if boxes(view).len() == 1 && !c.focused => click(c),
                    (None, _) => key(if boxes(view).len() == 1 { "enter" } else { "ctrl+enter" }),
                };
            }
        }
        self.look_for(i, &[], view, hand)
    }

    /// "Send to Ann" and "Submit application", but not "Send rating": every word is the deed, a small word or the owner's.
    fn fits_deed(&self, c: &Control, about: &[String]) -> bool {
        let name = words(&c.name);
        let small = ["to", "the", "my", "form", "application", "message", "mail", "email", "now", "registration", "order", "request", "and", "close", "it", "this", "answers", "details"];
        let deed = ["send", "submit", "register", "post"];
        name.first().is_some_and(|f| deed.contains(&f.as_str())) && name[1..].iter().all(|w| small.contains(&w.as_str()) || about.contains(w))
    }

    /// What is wanted is not to be seen here: send away what stands in front, open the page or the window it is on,
    /// turn the page, scroll, or give it a moment.
    fn look_for(&self, i: usize, label: &[String], view: &View, hand: &mut Hand) -> Next {
        let t = &self.tracks[i];
        let writes = view.controls.iter().any(|c| c.role.takes_text());
        let ours = self.tracks.iter().any(|t| t.seen && t.window == Some(view.window.id) && content(&t.check));
        if let Some(b) = self.in_the_way(view).filter(|_| !ours) {
            return click(b);
        }
        if !label.is_empty() {
            let new = if group(label, MAIL_BOXES) { NEW_MAIL } else if group(label, EVENT_BOXES) { NEW_EVENT } else { &[] };
            if let Some(b) = button(view, new) {
                let act = Act::Click { control: b.id };
                // Pressed, and nothing came up: the key does the same.
                return if hand.times(&act, view) > 0 && hand.times(&Act::Key { key: "ctrl+n".into() }, view) == 0 { key("ctrl+n") } else { click(b) };
            }
        }
        if !label.is_empty() && matches!(t.check, Check::Text { .. } | Check::Copied { .. }) {
            if let Some(b) = button(view, MORE).filter(|b| hand.times(&Act::Click { control: b.id }, view) == 0) {
                return click(b);
            }
        }
        if let Check::Switched { label, .. } = &t.check {
            if let Some(b) = self.to_keep(view) {
                return click(b);
            }
            if let Some(old) = hand.fresh.take() {
                let same = old == page_shown(view);
                if same && hand.waits < LATE + 1 {
                    hand.fresh = Some(old);
                }
                if same && hand.waits < LATE + 1 || hand.waits == 0 {
                    return hand.wait();
                }
            }
            hand.showed = Some(page_shown(view));
            if let Some(tab) = self.page_with(label, view, hand) {
                return click(tab);
            }
            hand.going = None;
        }
        // The rest of a form stands on the next page, once this one is filled in.
        if writes && ours && matches!(t.check, Check::Text { .. } | Check::Did { .. }) && !view.cut {
            if let Some(b) = button(view, &["next", "continue"]) {
                return click(b);
            }
        }
        if view.cut {
            return hand.scroll(view);
        }
        // Only a guess where it belongs, and it is not here.
        if t.check.place().is_empty() && !ours {
            let there = |act: &Act| matches!(act, Act::Open { app } if hand.came.get(app).is_some_and(|pid| *pid == view.window.pid && (names(app, &view.window) || hand.times(act, view) > 1)));
            if let Some(go) = self.go_to(i, hand).filter(|(act, _)| !there(act)) {
                return Some(go);
            }
        }
        hand.wait()
    }

    /// A page of this window that was not opened yet, the likeliest first.
    fn page_with<'a>(&self, label: &[String], view: &'a View, hand: &mut Hand) -> Option<&'a Control> {
        let likely: Vec<&str> = PAGES.iter().filter(|(things, _)| label.iter().any(|w| things.contains(&w.as_str()))).flat_map(|(_, pages)| pages.iter().copied()).collect();
        let about = |c: &Control| {
            let n = words(&c.name);
            let known = || PAGES.iter().flat_map(|(_, p)| p.iter()).any(|p| n.iter().any(|w| w == p));
            likely.iter().position(|p| n.iter().any(|w| w == p)).or_else(|| n.iter().any(|w| label.contains(w)).then_some(0)).or_else(|| known().then_some(99))
        };
        let mut pages: Vec<(usize, &Control)> = view
            .controls
            .iter()
            .filter(|c| c.enabled && c.on != Some(true) && risk::named(&c.name).is_none())
            .filter_map(|c| match (c.role, about(c)) {
                (Role::Tab | Role::Item | Role::Link | Role::Button, Some(n)) => Some((n, c)),
                (Role::Tab, None) => Some((100, c)),
                _ => None,
            })
            .collect();
        pages.sort_by_key(|(n, _)| *n);
        let mark = |c: &Control| format!("{}|{}|{}", view.window.pid, label.join(" "), called(c));
        // Twice round: a page can be late, or a window came in front of it.
        let been = |c: &Control| hand.visited.iter().filter(|v| **v == mark(c)).count();
        let (far, next) = pages.iter().find(|(_, c)| been(c) == 0).or_else(|| pages.iter().find(|(_, c)| been(c) == 1)).copied()?;
        // The rest of this page comes before a page that is only a guess.
        if far >= 99 && view.cut && hand.bottom != Some(view.window.id) && !hand.visited.is_empty() {
            return None;
        }
        hand.going = Some(mark(next));
        Some(next)
    }
}

/// Two programs can have a window and a button of the same name, and a key does something else in each. Opening does not
/// depend on what is in front.
fn mark(act: &Act, view: &View) -> String {
    match act {
        Act::Open { .. } => act.signature(view),
        _ => format!("{}|{}", act.signature(view), view.window.pid),
    }
}

impl Hand {
    fn look_back(&mut self, view: &View, d: &Did) {
        let nothing = d.result == Outcome::Nothing;
        if let Some((_, changed)) = self.chat.as_mut().filter(|(row, _)| *row == self.did) {
            *changed = !nothing;
        }
        if d.what == "scroll down" && nothing {
            self.bottom = Some(view.window.id);
        }
        if d.what == "scroll up" {
            self.top = nothing.then_some(view.window.id);
        } else if d.what != "wait" {
            self.top = None;
        }
        if d.what != "wait" {
            self.waits = 0;
            self.loading = 0;
        }
        // Something came up each time, but never what was meant.
        if let Some(app) = d.what.strip_prefix("open ") {
            self.came.insert(app.into(), view.window.pid);
            let tried = self.tried.get(&self.did).copied().unwrap_or(0);
            // It may only be slow: a little later once more.
            self.slow = (nothing && tried < 2).then(|| app.to_string());
            if (nothing && tried > 1) || (!names(app, &view.window) && tried > 2) {
                self.unknown.push(app.into());
            }
        }
    }

    /// Some boxes take nothing before the cursor is in them.
    fn put(&self, c: &Control, text: &str, view: &View) -> Next {
        let typed = Act::Type { control: c.id, text: text.into() };
        if self.times(&typed, view) > 0 && !c.focused && self.did != mark(&Act::Click { control: c.id }, view) {
            return click(c);
        }
        write(c, text)
    }

    fn times(&self, act: &Act, view: &View) -> u32 {
        self.tried.get(&mark(act, view)).copied().unwrap_or(0)
    }

    /// The step, unless it was tried often enough.
    fn may(&mut self, (act, expect): (Act, Expect), view: &View) -> Next {
        self.last = None;
        if matches!(act, Act::Scroll { .. } | Act::Wait { .. }) {
            return Some((act, expect)); // counted where they are made
        }
        if matches!(&act, Act::Open { app } if self.slow.as_ref() == Some(app)) {
            self.slow = None;
            return self.wait();
        }
        let most = if matches!(act, Act::Open { .. }) { MOST_OPENED } else { MOST_TRIES };
        let what = mark(&act, view);
        let wanted = self.wanted.entry(what.clone()).or_default();
        *wanted += 1;
        let fine = *wanted <= MOST_WANTED && self.tried.get(&what).copied().unwrap_or(0) < most;
        self.last = Some(what);
        fine.then_some((act, expect))
    }

    fn wait(&mut self) -> Next {
        self.waits += 1;
        (self.waits < MOST_WAITS).then_some((Act::Wait { ms: 700 }, Expect::Change))
    }

    /// Down to the end, then up again.
    fn scroll(&mut self, view: &View) -> Next {
        if self.top == Some(view.window.id) {
            return None;
        }
        let down = self.bottom != Some(view.window.id);
        let n = self.tried.entry(format!("scroll|{down}|{}", view.window.id)).or_default();
        *n += 1;
        (*n <= MOST_SCROLLS).then_some((Act::Scroll { down }, Expect::Change))
    }
}
