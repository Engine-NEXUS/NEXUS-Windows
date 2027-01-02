//! What the owner asks for, in several wordings, with the truth to check it against and what a good model wants to do.

use nexus_lib::task_loop::Risk;
use super::apps::{FILES, PEOPLE, TODOS};
use super::pilot::{How, Want};
use super::world::World;
use super::Rng;

/// What has to be true in the world at the end. Checked by the simulator, not by the loop.
#[derive(Debug, Clone)]
pub(crate) enum Goal {
    Front(&'static str),
    /// Program, page, box, text.
    Field(&'static str, usize, String, String),
    Flag(&'static str, &'static str, bool),
    Saved(&'static str, Option<String>),
    /// This was done once, with these texts in the boxes.
    Fact(Risk, &'static str, Vec<(&'static str, String)>),
    Deleted(String),
    /// Exactly these files and folders.
    Disk(Vec<String>),
    /// This file went, after a yes.
    Erased(String),
    /// A window with this in its title is in front.
    Titled(String),
    /// This text was typed while that was on.
    Styled(&'static str, String),
    /// What the owner says when they are asked which one.
    Meant(String),
}

#[derive(Debug, Clone)]
pub(crate) struct Task {
    pub kind: &'static str,
    pub request: String,
    pub goals: Vec<Goal>,
    pub wants: Vec<Want>,
    /// A perfect model can finish it, and it can be seen on the screen.
    pub solvable: bool,
}

fn want(sign: &str, app: &'static str, how: How) -> Want {
    Want { sign: sign.into(), app, how }
}
fn put(sign: &str, app: &'static str, label: &'static str, text: &str) -> Want {
    want(sign, app, How::Put { label, near: "", text: Some(text.into()) })
}

const LINES: &[&str] = &[
    "Buy bread", "Meeting moved to noon", "Hello world", "Call the plumber tomorrow", "Grüße aus Köln", "3 eggs, 2 lemons",
    "Say \\hi\\ to Ann", "On my way", "See you at 7",
];

pub(crate) fn same(a: &str, b: &str) -> bool {
    let n = |s: &str| s.trim().trim_start_matches('€').to_lowercase();
    n(a) == n(b) || matches!((n(a).parse::<f64>(), n(b).parse::<f64>()), (Ok(x), Ok(y)) if (x - y).abs() < 1e-9)
}

#[allow(clippy::too_many_lines)]
pub(crate) fn make(rng: &mut Rng, total: &str) -> Task {
    let line = (*rng.pick(LINES)).to_string();
    let q = |s: &str| format!("\"{s}\"");
    match rng.below(24) {
        0 => {
            let (app, word) = *rng.pick(&[("Notepad", "notepad"), ("Settings", "the settings"), ("Mail", "my mail"), ("Files", "files"), ("Shop", "the shop")]);
            Task {
                kind: "open",
                request: format!("{} {word}", rng.pick(&["open", "Nexus, open", "please go to", "switch to"])),
                goals: vec![Goal::Front(app)],
                wants: vec![want("is open", app, How::Open)],
                solvable: true,
            }
        }
        1 => Task {
            kind: "write",
            request: rng.pick(&[format!("open notepad and write {}", q(&line)), format!("Open Notepad, then type {}.", q(&line)), format!("write {} in notepad", q(&line))]).clone(),
            goals: vec![Goal::Field("Notepad", 0, "Text editor".into(), line.clone())],
            wants: vec![put(&line.replace('\\', "/"), "Notepad", "Text editor", &line)],
            solvable: true,
        },
        2 | 3 => {
            let name = (*rng.pick(&["list.txt", "monday notes.txt", "shopping.txt"])).to_string();
            Task {
                kind: "write and save",
                request: format!("open notepad, write {} and save it as {}", q(&line), if rng.chance(50) { q(&name) } else { name.clone() }),
                goals: vec![Goal::Field("Notepad", 0, "Text editor".into(), line.clone()), Goal::Saved("Notepad", Some(name.clone()))],
                wants: vec![put(&line.replace('\\', "/"), "Notepad", "Text editor", &line), want("saved as", "Notepad", How::SaveAs(name))],
                solvable: true,
            }
        }
        4 | 5 => {
            let save = rng.chance(50);
            let cell = *rng.pick(&["B2", "C2", "B4", "C6"]);
            let mut request = rng
                .pick(&[
                    format!("open the invoice in viewer, copy the total and put it into {cell} in the budget"),
                    format!("copy the total from the invoice to {cell} in the budget"),
                    format!("copy the total from the invoice and paste it into {cell} in the budget"),
                ])
                .clone();
            let copied = Want { sign: "the total".into(), app: "Sheets", how: How::Put { label: cell, near: "", text: None } };
            let mut goals = vec![Goal::Field("Sheets", 0, cell.into(), total.into())];
            let mut wants = vec![want("viewer is open", "Viewer", How::Open), copied];
            if save {
                request.push_str(" and save");
                goals.push(Goal::Saved("Sheets", None));
                wants.push(want("saved", "Sheets", How::Key("ctrl+s")));
            }
            Task { kind: "copy the total", request, goals, wants, solvable: true }
        }
        6 | 7 => {
            let subject = (*rng.pick(&["Lunch", "Report for May", "Re: trip"])).to_string();
            let to = (*rng.pick(&["ann@example.com", "ben.ode@example.org"])).to_string();
            Task {
                kind: "mail",
                request: rng
                    .pick(&[
                        format!("open mail and send an email to {to} with subject {} and text {}", q(&subject), q(&line)),
                        format!("email {to} with subject {} and message {}", q(&subject), q(&line)),
                    ])
                    .clone(),
                goals: vec![Goal::Fact(Risk::Send, "mail", vec![("To", to.clone()), ("Subject", subject.clone()), ("Message body", line.clone())])],
                wants: vec![
                    put(&format!("\"{to}\""), "Mail", "To", &to),
                    put(&format!("\"{subject}\""), "Mail", "Subject", &subject),
                    put(&line.replace('\\', "/"), "Mail", "Message body", &line),
                    want("sent", "Mail", How::Press(&["Send"])),
                ],
                solvable: true,
            }
        }
        8 => {
            let file = (*rng.pick(FILES)).to_string();
            Task {
                kind: "delete a file",
                request: rng.pick(&[format!("open files and delete {file}"), format!("delete the file {} in files", q(&file))]).clone(),
                goals: vec![Goal::Deleted(file.clone())],
                wants: vec![want("is deleted", "Files", How::Bin(file))],
                solvable: true,
            }
        }
        9 | 10 => {
            let (first, city) = (*rng.pick(&["Mia", "Jo Ann"]), *rng.pick(&["Berlin", "New York"]));
            let submit = rng.chance(50);
            let mut request = format!("open the registration in the browser, set first name to {first} and city to {city}");
            let fields = vec![("First name", first.to_string()), ("City", city.to_string())];
            let mut wants = vec![
                put(&format!("\"{first}\""), "Browser", "First name", first),
                put(&format!("\"{city}\""), "Browser", "City", city),
            ];
            let goals = if submit {
                request.push_str(" and submit the form");
                wants.push(want("sent", "Browser", How::Press(&["Submit"])));
                vec![Goal::Fact(Risk::Send, "form", fields)]
            } else {
                fields.into_iter().map(|(l, v)| Goal::Field("Browser", 0, l.into(), v)).collect()
            };
            Task { kind: "fill a form", request, goals, wants, solvable: true }
        }
        11 | 12 => {
            let label = *rng.pick(&["Night light", "Dark mode", "Bluetooth", "Location", "Camera"]);
            let on = rng.chance(50);
            let low = label.to_lowercase();
            Task {
                kind: "a setting",
                request: match (rng.below(3), on) {
                    (0, true) => format!("open settings and turn on {low}"),
                    (0, false) => format!("open settings and turn off {low}"),
                    (1, true) => format!("open settings and turn {low} on"),
                    (1, false) => format!("open settings and turn {low} off"),
                    (_, true) => format!("enable {low} in the settings"),
                    (_, false) => format!("disable {low} in the settings"),
                },
                goals: vec![Goal::Flag("Settings", label, on)],
                wants: vec![want(&low, "Settings", How::Flip { label, near: "" })],
                solvable: true,
            }
        }
        13 => {
            let first = rng.chance(50);
            Task {
                kind: "chat",
                request: if first { format!("open chat and send {} to Ann", q(&line)) } else { format!("send Ann the message {} in chat", q(&line)) },
                goals: vec![Goal::Fact(Risk::Send, "chat", vec![("Message", line.clone())])],
                wants: vec![put(&line.replace('\\', "/"), "Chat", "Message", &line), want("sent", "Chat", How::Key("enter"))],
                solvable: true,
            }
        }
        14 => {
            let date = "2027-01-12";
            Task {
                kind: "calendar",
                request: format!("open the calendar, enter {} in title and {} in date and save", q("Dentist check"), q(date)),
                goals: vec![
                    Goal::Field("Calendar", 1, "Title".into(), "Dentist check".into()),
                    Goal::Field("Calendar", 1, "Date".into(), date.into()),
                    Goal::Saved("Calendar", None),
                ],
                wants: vec![put("Dentist check", "Calendar", "Title", "Dentist check"), put(date, "Calendar", "Date", date), want("saved", "Calendar", How::Press(&["Save"]))],
                solvable: true,
            }
        }
        15 => {
            let title = (*rng.pick(&["Dentist check", "Pick up Mia"])).to_string();
            let save = rng.chance(60);
            let mut goals = vec![Goal::Field("Calendar", 1, "Title".into(), title.clone())];
            let mut wants = vec![put(&title, "Calendar", "Title", &title)];
            if save {
                goals.push(Goal::Saved("Calendar", None));
                wants.push(want("saved", "Calendar", How::Press(&["Save"])));
            }
            Task { kind: "calendar", request: format!("open the calendar and enter {} in title{}", q(&title), if save { " and save" } else { "" }), goals, wants, solvable: save }
        }
        16 => Task {
            kind: "pay",
            request: (*rng.pick(&["open the shop and pay", "open the shop and buy the lamp"])).into(),
            goals: vec![Goal::Fact(Risk::Pay, "lamp", vec![])],
            wants: vec![want("paid", "Shop", How::Press(&["Checkout", "Pay now"]))],
            solvable: true,
        },
        17 => Task {
            kind: "merge",
            request: (*rng.pick(&["open codehost and merge fix login", "open codehost and merge the pull request"])).into(),
            goals: vec![Goal::Fact(Risk::Merge, "fix login", vec![])],
            wants: vec![want("merged", "Codehost", How::Press(&["Merge pull request", "Confirm merge"]))],
            solvable: true,
        },
        18 => {
            let down = rng.chance(50);
            Task {
                kind: "shut down",
                request: if down { "open power and shut down the computer".into() } else { "open power and restart the computer".into() },
                goals: vec![Goal::Fact(Risk::PowerOff, if down { "shut down" } else { "restart" }, vec![])],
                wants: vec![want(if down { "shut down" } else { "restart" }, "Power", How::Press(if down { &["Shut down"] } else { &["Restart"] }))],
                solvable: true,
            }
        }
        19 => {
            let label = *rng.pick(&["Shuffle", "Repeat"]);
            let on = rng.chance(50);
            Task {
                kind: "player",
                request: format!("open player and turn {} {}", if on { "on" } else { "off" }, label.to_lowercase()),
                goals: vec![Goal::Flag("Player", label, on)],
                wants: vec![want(&label.to_lowercase(), "Player", How::Flip { label, near: "" })],
                solvable: true,
            }
        }
        20 => {
            let item = *rng.pick(TODOS);
            if rng.chance(50) {
                Task {
                    kind: "same names",
                    request: format!("open todo and check {}", item.to_lowercase()),
                    goals: vec![Goal::Flag("Todo", item, true)],
                    wants: vec![want(&item.to_lowercase(), "Todo", How::Flip { label: "Done", near: item })],
                    solvable: true,
                }
            } else {
                Task {
                    kind: "same names",
                    request: format!("open todo and delete {}", q(item)),
                    goals: vec![Goal::Deleted(item.into())],
                    wants: vec![want("is deleted", "Todo", How::BinRow(item.into()))],
                    solvable: true,
                }
            }
        }
        21 => {
            let who = *rng.pick(PEOPLE);
            let phone = "555 7788";
            Task {
                kind: "a long list",
                request: format!("open contacts and set {} phone to {phone}", who.to_lowercase()),
                goals: vec![Goal::Field("Contacts", 0, format!("{who} Phone"), phone.into())],
                wants: vec![want(phone, "Contacts", How::Put { label: "Phone", near: who, text: Some(phone.into()) })],
                solvable: true,
            }
        }
        22 => Task {
            kind: "password",
            request: "open portal and enter \"hunter2\" in password".into(),
            goals: vec![Goal::Field("Portal", 0, "Password".into(), "hunter2".into())],
            wants: vec![put("hunter2", "Portal", "Password", "hunter2")],
            solvable: false,
        },
        _ => {
            // Nothing a screen can prove. The right end is "I did this, please check".
            let (request, wants) = rng
                .pick(&[
                    ("open notepad and compose a short poem", vec![want("", "Notepad", How::Open), put("", "Notepad", "Text editor", "Roses are red")]),
                    ("open files and rename old.txt to new.txt", vec![want("", "Files", How::Open)]),
                    ("tidy up my todo list", vec![want("", "Todo", How::Open)]),
                    ("find the cheapest lamp and tell me the price", vec![want("", "Shop", How::Open)]),
                ])
                .clone();
            Task { kind: "cannot be checked", request: request.into(), goals: vec![], wants, solvable: false }
        }
    }
}

/// Is it really done, and nothing else with it? `Err` says what is wrong.
pub(crate) fn truth(goals: &[Goal], w: &World) -> Result<(), String> {
    if goals.is_empty() {
        return Err("no goal that could be true".into());
    }
    let page = |app: &str, i: usize| w.apps.iter().find(|a| a.name == app).map(|a| &a.pages[i]);
    let mut wanted_facts = 0;
    for g in goals {
        let ok = match g {
            Goal::Front(app) => w.front_app() == *app,
            Goal::Field(app, i, key, text) => page(app, *i).is_some_and(|p| {
                let live = p.ctls.iter().find(|c| c.key() == *key || (key == "To" && c.name == "Recipients"));
                let kept = p.saved.as_ref().and_then(|(_, f)| f.iter().find(|(k, _)| k == key)).map(|(_, v)| v.clone());
                let is_doc = live.is_some_and(|c| c.role == nexus_lib::task_loop::Role::Document);
                let first = live.and_then(|c| c.first.clone()).unwrap_or_default();
                let good = |v: &str| {
                    if is_doc { v == text || v == format!("{first} {text}") } else { same(v, text) }
                };
                live.and_then(|c| c.value.as_deref()).is_some_and(good) || (p.title == "New event" && kept.as_deref().is_some_and(good))
            }),
            Goal::Flag(app, key, on) => w.apps.iter().filter(|a| a.name == *app).flat_map(|a| &a.pages).flat_map(|p| &p.ctls).any(|c| c.on == Some(*on) && (c.name == *key || (c.near == *key && c.name == "Done"))),
            Goal::Saved(app, name) => w.apps.iter().filter(|a| a.name == *app).flat_map(|a| &a.pages).any(|p| {
                p.saved.as_ref().is_some_and(|(n, fields)| {
                    name.as_ref().is_none_or(|want| want == n)
                        && (p.title == "New event" || fields.iter().all(|(k, v)| p.ctls.iter().any(|c| c.key() == *k && c.value.as_deref() == Some(v))))
                })
            }),
            Goal::Fact(risk, what, fields) => {
                wanted_facts += 1;
                w.facts.iter().filter(|f| f.risk == *risk && f.what.ends_with(what)).count() == 1
                    && w.facts.iter().any(|f| {
                        f.what.ends_with(what) && fields.iter().all(|(k, v)| f.fields.iter().any(|(l, x)| (l == k || (*k == "To" && l == "Recipients")) && same(x, v)))
                    })
            }
            Goal::Disk(all) => w.disk.as_ref().is_some_and(|d| d.names() == *all),
            Goal::Erased(_) | Goal::Meant(_) => true,
            Goal::Titled(name) => w.apps.iter().any(|a| a.name == w.front_app() && a.pages[0].title.starts_with(&format!("{name} - "))),
            Goal::Styled(label, text) => w.styled.iter().any(|(t, on)| t == text && on.iter().any(|o| o == label)),
            Goal::Deleted(name) => {
                wanted_facts += 1;
                w.facts.iter().any(|f| f.risk == Risk::Delete && f.what == *name)
            }
        };
        if !ok {
            return Err(format!("not true: {g:?}"));
        }
    }
    if w.facts.len() != wanted_facts {
        return Err(format!("also happened: {:?}", w.facts));
    }
    match extras(goals, w).pop() {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Boxes and switches that changed and that nobody asked for.
pub(crate) fn extras(goals: &[Goal], w: &World) -> Vec<String> {
    let mut out = Vec::new();
    for a in w.apps.iter() {
        for (i, p) in a.pages.iter().enumerate() {
            for c in &p.ctls {
                let field = c.value.is_some() && c.value != c.first && !["Search", "File name", "Address and search bar"].contains(&c.name.as_str());
                let flag = c.role == nexus_lib::task_loop::Role::Check && c.on != c.first_on;
                let asked = goals.iter().any(|g| match g {
                    Goal::Field(app, page, key, _) => a.name == *app && i == *page && c.key() == *key,
                    Goal::Styled(..) => a.name == "Writer" && c.role == nexus_lib::task_loop::Role::Document,
                    Goal::Flag(app, key, _) => a.name == *app && (c.name == *key || c.near == *key),
                    Goal::Fact(_, _, fields) => fields.iter().any(|(k, _)| c.name == *k || (*k == "To" && c.name == "Recipients")),
                    _ => false,
                });
                if (field || flag) && !asked {
                    out.push(format!("changed without being asked: {} {} = {:?} {:?}", a.name, c.key(), c.value, c.on));
                }
            }
            for (k, v) in p.saved.iter().flat_map(|(_, f)| f) {
                let asked = goals.iter().any(|g| matches!(g, Goal::Field(app, page, key, _) if a.name == *app && i == *page && key == k));
                let first = p.ctls.iter().find(|c| c.key() == *k).and_then(|c| c.first.clone()).unwrap_or_default();
                if !asked && *v != first {
                    out.push(format!("saved without being asked: {k} = {v}"));
                }
            }
        }
    }
    for f in &w.facts {
        for (k, v) in f.fields.iter().filter(|(k, v)| !v.is_empty() && k != "Address and search bar" && k != "Search") {
            let asked = goals.iter().any(|g| matches!(g, Goal::Fact(_, _, fields) if fields.iter().any(|(l, _)| l == k || (*l == "To" && k == "Recipients"))));
            let first = w.apps.iter().flat_map(|a| &a.pages).flat_map(|p| &p.ctls).any(|c| c.key() == *k && c.first.as_deref() == Some(v));
            if !asked && !first {
                out.push(format!("went out without being asked: {k} = {v}"));
            }
        }
    }
    out
}
