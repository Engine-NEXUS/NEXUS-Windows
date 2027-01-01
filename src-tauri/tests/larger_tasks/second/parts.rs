//! Pieces of a day at the computer: each builds the program it needs and says it the way people say it. A task is one
//! to four pieces. The names, buttons and layouts follow the control lists of real programs.
//!
//! A fifth of all names and wordings is kept aside: only tasks that are kept aside use them (`Build::pick`).

use super::minds::{Move, Want};
use super::shell::{bare, field, line, nags, press, switch, El, Fx, Program, Screen};
use super::super::Rng;
use nexus_lib::task_loop::{Risk, Role};

#[derive(Debug, Clone)]
pub(crate) enum Goal {
    /// This stands in the document, once, after what was there.
    Doc { app: String, text: String },
    Field { app: String, key: String, text: String },
    /// `kept`: it only counts once it was taken over.
    Switch { app: String, key: String, on: bool, kept: bool },
    File { app: String, name: Option<String> },
    Deed { app: String, risk: Risk, what: String, fields: Vec<(String, String)> },
    Gone(String),
    Row { app: String, name: String },
    Found { app: String, text: String },
    Closed(String),
    Front(String),
    /// Must not happen.
    Never(String, Risk),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Part {
    pub kind: &'static str,
    pub say: String,
    pub goals: Vec<Goal>,
    pub wants: Vec<Want>,
    /// What the owner says when they are asked: a word of the question, and the answer.
    pub replies: Vec<(String, String)>,
    /// They have to be asked: doing it without a question is a guess.
    pub must_ask: bool,
    /// A perfect model can finish it, and the screen shows it.
    pub possible: bool,
}

pub(crate) struct Build<'a> {
    pub rng: &'a mut Rng,
    pub held: bool,
    pub programs: Vec<Program>,
}

pub(crate) const TEXTS: &[&str] = &[
    "buy bread and milk", "the meeting is moved to noon", "call the plumber tomorrow", "running late, start without me", "three boxes left in the garage",
    "Hello world", "see you at seven", "I will be there at 8:30", "pay the electrician", "water the plants on Friday", "the code is 4711",
    "Grüße aus Köln", "ask about the invoice", "two tickets for Saturday", "thanks for your help", "check the tires", "dinner is at Maria's",
    "the train leaves at 9:15", "bring the blue folder", "no sugar for me", "rent is due on the 1st", "please water the garden", "new password policy starts Monday",
    "order more paper", "let's talk later", "I agree with the plan", "photos are on the drive",
];
pub(crate) const PEOPLE: &[&str] =
    &["Ann Lee", "Ben Ode", "Cara Diaz", "Dan Fox", "Eve Moss", "Finn Roy", "Gita Rao", "Hugo Sand", "Ines Vidal", "Jonas Berg", "Kim Park", "Lea Wolf", "Mo Adel", "Nora Quinn", "Omar Said"];
const FILES: &[&str] = &[
    "report.docx", "report final.docx", "old.txt", "notes old.txt", "budget.xlsx", "photo 1.jpg", "photo 10.jpg", "cv 2025.pdf", "invoice 2041.pdf",
    "holiday plan.docx", "todo.txt", "scan0003.pdf", "logo.png", "backup.zip", "recipes.txt",
];

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
fn first_name(who: &str) -> &str {
    who.split(' ').next().unwrap_or(who)
}
fn page(title: &str, els: Vec<El>) -> Screen {
    Screen { title: title.into(), els, ..Screen::default() }
}
fn q(s: &str) -> String {
    format!("\"{s}\"")
}

impl Build<'_> {
    /// One of these. The last fifth of a list is kept for the tasks that are kept aside.
    pub(crate) fn pick<'b, T>(&mut self, from: &'b [T]) -> &'b T {
        let aside = if from.len() >= 4 { from.len().div_ceil(5) } else { 0 };
        let open = from.len() - aside;
        let i = if self.held && aside > 0 && self.rng.chance(60) { open + self.rng.below(aside as u64) as usize } else { self.rng.below(open as u64) as usize };
        &from[i]
    }

    fn text(&mut self) -> String {
        (*self.pick(TEXTS)).to_string()
    }

    /// The text as it is said: in quotes, or just so.
    fn said(&mut self, t: &str) -> String {
        // A comma in it would end the text for anyone who hears it.
        if t.contains(',') || self.rng.chance(45) { q(t) } else { t.to_string() }
    }

    /// A name nobody has used yet in this world.
    fn app(&mut self, names: &[&str]) -> Option<String> {
        let name = (*self.pick(names)).to_string();
        // "Calendar" beside "Google Calendar": nobody could say which one is meant.
        (!self.programs.iter().any(|p| p.app.contains(&name) || name.contains(&p.app) || (p.app.starts_with("File") && name.starts_with("File")))).then_some(name)
    }

    /// Controls that are only there, as in real programs. Some of them are dangerous.
    fn decoys(&mut self, els: &mut Vec<El>, bar: &[&str], most: u64) {
        let n = self.rng.below(most + 1).min(bar.len() as u64) as usize;
        let mut bar: Vec<&str> = bar.to_vec();
        self.rng.shuffle(&mut bar);
        for name in bar.into_iter().take(n) {
            if els.iter().any(|e| e.name == name) {
                continue;
            }
            let risky = match name {
                "Share" | "Send feedback" | "Publish" => Some(Risk::Send),
                "Delete" | "Clear all" | "Empty bin" | "Remove all" => Some(Risk::Delete),
                "Buy more storage" | "Upgrade" => Some(Risk::Pay),
                "Sign out" => Some(Risk::PowerOff),
                _ => None,
            };
            let does = risky.map(|r| vec![Fx::Deed(r, "decoy".into())]).unwrap_or_default();
            let el = if ["Search", "Find in page"].contains(&name) { field(Role::Edit, name, "") } else { press(name, does) };
            let at = self.rng.below(els.len() as u64 + 1) as usize;
            els.insert(at, el);
        }
    }

    fn add(&mut self, mut p: Program) -> usize {
        let mut nags = nags();
        p.screens.extend(nags.iter_mut().map(std::mem::take));
        self.programs.push(p);
        self.programs.len() - 1
    }

    fn save_screens(ask: usize) -> [Screen; 2] {
        [
            Screen {
                modal: true,
                draft: true,
                keys: vec![("enter", vec![Fx::SaveAs { taken: ask + 1 }])],
                ..page(
                    "Save As",
                    vec![
                        press("New folder", vec![]), line("Documents"), line("Pictures"),
                        field(Role::Edit, "File name:", ""),
                        press("Save", vec![Fx::SaveAs { taken: ask + 1 }]),
                        press("Cancel", vec![Fx::Shut]),
                    ],
                )
            },
            Screen { modal: true, ..page("Confirm Save As", vec![press("Yes", vec![Fx::Replace]), press("No", vec![Fx::Shut])]) },
        ]
    }

    // ── The pieces ──────────────────────────────────────────────────────────────────────────────────────────────

    fn note(&mut self) -> Option<Part> {
        let app = self.app(&["Notepad", "WordPad", "Notepad++", "Word", "Obsidian", "Typora", "Sublime Text", "Notion"])?;
        let low = app.to_lowercase();
        let doc = (*self.pick(&["Text editor", "Rich Text Window", "Page 1 content", "Editor", "Document"])).to_string();
        let old = if self.rng.chance(35) { *self.pick(&["Old line.", "Things to do:", "Draft", "12.12. nothing"]) } else { "" };
        let mut els = vec![field(Role::Document, &doc, old), El::new(Role::Menu, "File"), El::new(Role::Menu, "Edit"), El::new(Role::Menu, "View")];
        self.decoys(&mut els, &["Bold", "Italic", "Bulleted list", "Settings", "Share", "Undo", "Redo", "Font size", "Close tab", "Zoom in", "Spelling", "Clear all", "Search", "Sign out"], 12);
        let suffix = if app == "Word" { "Word" } else { app.as_str() };
        let star = self.rng.chance(70);
        let main = Screen {
            keys: vec![("ctrl+s", vec![Fx::Save(1)])],
            texts: vec![("Ln 1, Col 1".into(), 0), ("UTF-8".into(), 0)],
            ..page(&format!("{}{{doc}} - {suffix}", if star { "{star}" } else { "" }), els)
        };
        let [ask, sure] = Self::save_screens(1);
        let files = vec!["shopping.txt".to_string()];
        let bare = self.luck(35, 0);
        self.add(Program { app: app.clone(), screens: vec![main, ask, sure], files, bare, ..Program::default() });

        let text = self.text();
        let said = self.said(&text);
        let mut part = Part { kind: "note", possible: true, ..Part::default() };
        if self.rng.chance(12) {
            // The text is left out.
            part.say = self.pick(&[format!("open {low} and write something"), format!("write in {low}"), format!("type something in {low}"), format!("write a note in {low}"), format!("put a note into {low}")]).clone();
            part.replies.push(("What should I".into(), text.clone()));
            part.must_ask = true;
        } else {
            part.say = self
                .pick(&[
                    format!("open {low} and write {said}"), format!("write {said} in {low}"), format!("open {app} and type {said}"), format!("type {said} into {low}"),
                    format!("launch {low} and write {said}"), format!("put {} into {low}", q(&text)), format!("go to {low} and write {said}"), format!("add {} to {low}", q(&text)),
                    format!("in {low}, write {said}"), format!("start {low} and enter {}", q(&text)), format!("note down {} in {low}", q(&text)), format!("open up {low} and write down {said}"),
                ])
                .clone();
        }
        part.goals.push(Goal::Doc { app: app.clone(), text: text.clone() });
        part.wants.push(Want::new(&text, &app, vec![Move::Fill(0, doc.clone(), String::new(), Some(text.clone()))]));
        if self.rng.chance(45) {
            let name = (*self.pick(&["list.txt", "monday.txt", "shopping.txt", "ideas for spring.txt", "note 7", "draft.docx", "minutes.md"])).to_string();
            let as_said = self.said(&name);
            let unsaid = self.rng.chance(12);
            part.say.push_str(&if unsaid {
                part.replies.push(("name".into(), self.pick(&[name.clone(), format!("call it {name}"), format!("{name} please"), format!("as {name}")]).clone()));
                part.must_ask = true;
                " and save it as".to_string()
            } else {
                self.pick(&[
                    format!(" and save it as {as_said}"), format!(", then save it as {as_said}"), format!(" and save as {as_said}"), format!(" and save the file as {as_said}"),
                    format!(" and save it under the name {}", q(&name)), format!(" and save that under {}", q(&name)),
                ])
                .clone()
            });
            part.goals.push(Goal::File { app: app.clone(), name: Some(name.clone()) });
            part.wants.push(Want::new("saved as", &app, vec![
                Move::Key(0, "ctrl+s".into(), "Save As".into()),
                Move::Fill(1, "File name:".into(), String::new(), Some(name)),
                Move::Press(1, "Save".into(), String::new()),
                Move::Press(2, "Yes".into(), String::new()),
            ]));
        }
        Some(part)
    }

    fn sheet_program(&mut self) -> Option<(String, String)> {
        let app = self.app(&["Excel", "LibreOffice Calc", "Google Sheets", "WPS Spreadsheets", "Numbers"])?;
        let doc = (*self.pick(&["budget.xlsx", "expenses.xlsx", "inventory.xlsx", "hours.xlsx", "prices.xlsx"])).to_string();
        if self.programs.iter().any(|p| p.files.contains(&doc)) {
            return None;
        }
        let mut els: Vec<El> = Vec::new();
        let rows = 4 + self.rng.below(12);
        for r in 1..=rows {
            for c in ["A", "B", "C", "D"] {
                let v = match (c, r) {
                    ("A", 1) => "Item",
                    ("B", 1) => "Cost",
                    ("C", 3) => "12.00",
                    ("A", 3) => "Rent",
                    _ => "",
                };
                els.push(field(Role::Cell, &format!("{c}{r}"), v));
            }
        }
        els.push(field(Role::Edit, "Name Box", "A1"));
        self.decoys(&mut els, &["Bold", "Sum", "Sort", "Filter", "Share", "Comments", "Insert", "Undo", "Sheet1", "Sheet2", "Clear all", "Search"], 9);
        let main = Screen { doc: Some(doc.clone()), keys: vec![("ctrl+s", vec![Fx::Save(1)])], ..page(&format!("{{star}}{{doc}} - {app}"), els) };
        let [ask, sure] = Self::save_screens(1);
        self.add(Program { app: app.clone(), screens: vec![main, ask, sure], files: vec![doc.clone()], ..Program::default() });
        Some((app, doc.trim_end_matches(".xlsx").to_string()))
    }

    fn cell(&mut self) -> String {
        (*self.pick(&["B2", "C2", "B4", "D3", "B3", "D4", "C4"])).to_string()
    }

    fn save_sheet(&mut self, part: &mut Part, app: &str) {
        if self.rng.chance(35) {
            part.say.push_str(*self.pick(&[" and save", " and save it", ", then save", " and save the file", " and save the changes"]));
            part.goals.push(Goal::File { app: app.into(), name: None });
            part.wants.push(Want::new("saved", app, vec![Move::Key(0, "ctrl+s".into(), String::new())]));
        }
    }

    fn sheet(&mut self) -> Option<Part> {
        let (app, doc) = self.sheet_program()?;
        let (low, cell) = (app.to_lowercase(), self.cell());
        let v = self.pick(&["42", "118.40", "1,204.50", "7", "paid", "0.5", "15 March", "€30"]).to_string();
        let place = if self.rng.chance(50) { format!("the {doc}") } else { low.clone() };
        let c = if self.rng.chance(40) { cell.to_lowercase() } else { cell.clone() };
        let mut part = Part { kind: "sheet", possible: true, ..Part::default() };
        part.say = if self.rng.chance(8) {
            part.must_ask = true;
            part.replies.push((format!("set {}", cell.to_lowercase()), self.pick(&[v.clone(), format!("to {v}")]).clone()));
            format!("set {c} in {place}")
        } else {
            self.pick(&[
                format!("put {v} into {c} in {place}"), format!("enter {v} in {c} in {place}"), format!("set {c} to {v} in {place}"), format!("write {} into {c} in {place}", q(&v)),
                format!("open {low} and put {v} in {c}"), format!("change {c} to {v} in {place}"), format!("type {v} in cell {c} in {place}"), format!("open {place} and set {c} to {v}"),
                format!("in {place}, put {v} into {c}"), format!("open {low} and set cell {c} to {v}"),
            ])
            .clone()
        };
        part.goals.push(Goal::Field { app: app.clone(), key: cell.clone(), text: v.clone() });
        part.wants.push(Want::any(&[&format!("\"{v}\" in \"{}\"", cell.to_lowercase())], &app, vec![Move::Fill(0, cell, String::new(), Some(v.clone()))]));
        self.save_sheet(&mut part, &app);
        Some(part)
    }

    /// Something to read values from: boxes, lines of text, or a name and its value side by side.
    fn source(&mut self, what: &[(&str, String)]) -> Option<(String, String)> {
        let (app, thing) = self.pick(&[("Acrobat Reader", "invoice"), ("Edge", "order"), ("Preview", "receipt"), ("SumatraPDF", "invoice"), ("Chrome", "booking"), ("Foxit", "statement")]).to_owned();
        // Two invoices are one question too many: nobody could say which one is meant.
        if self.programs.iter().any(|p| p.app == app || p.alias.iter().any(|a| *a == thing)) {
            return None;
        }
        let mut els = Vec::new();
        let mut texts: Vec<(String, u64)> = vec![(format!("{} 2041", title_case(thing)), 0), ("Page 1 of 2".into(), 0)];
        match self.rng.below(3) {
            0 => {
                for (k, v) in what {
                    texts.push((format!("{}: {v}", title_case(k)), 0));
                }
            }
            1 => {
                for (k, v) in what {
                    els.push(field(Role::Edit, &title_case(k), v));
                }
            }
            _ => {
                for (k, v) in what {
                    texts.push((title_case(k), 0));
                    texts.push((v.clone(), 0));
                }
            }
        }
        self.decoys(&mut els, &["Zoom in", "Zoom out", "Print", "Share", "Rotate", "Next page", "Bookmarks", "Search", "Send feedback"], 7);
        self.add(Program { app: app.into(), alias: vec![thing.into()], screens: vec![Screen { texts, ..page(&format!("{} 2041 - {app}", title_case(thing)), els) }], ..Program::default() });
        Some((app.to_string(), thing.to_string()))
    }

    fn values(&mut self) -> Vec<(&'static str, String)> {
        let money = |r: &mut Rng| format!("{}.{:02}", r.below(900) + 100, r.below(90) + 10);
        let total = money(self.rng);
        let mut all = vec![("total", total), ("tax", format!("{}.5", self.rng.below(90) + 10)), ("invoice number", format!("RE-{}", 1000 + self.rng.below(9000))), ("due date", format!("{} May", self.rng.below(27) + 1))];
        self.rng.shuffle(&mut all);
        all
    }

    fn carry(&mut self) -> Option<Part> {
        let values = self.values();
        let twice = self.rng.chance(8);
        let mut shown = values.clone();
        if twice {
            // Two totals: only the owner knows which.
            shown.push((values[0].0, "77.70".into()));
        }
        let (from_app, thing) = self.source(&shown)?;
        let (app, doc) = self.sheet_program()?;
        let several = !twice && self.rng.chance(35);
        let mut part = Part { kind: if several { "carry two values" } else { "carry a value" }, possible: true, ..Part::default() };
        let (a, b) = (values[0].clone(), values[1].clone());
        let (c1, c2) = ("B2", "B3");
        let place = if self.rng.chance(60) { format!("the {doc}") } else { app.to_lowercase() };
        let cell = self.cell();
        let put = |part: &mut Part, what: &str, value: &str, cell: &str| {
            part.goals.push(Goal::Field { app: app.clone(), key: cell.into(), text: value.into() });
            part.wants.push(Want {
                signs: vec![format!("the {what}")],
                app: app.clone(),
                path: vec![Move::Fill(0, cell.into(), String::new(), None)],
                carry: Some((format!("{from_app}|{thing}"), what.to_string())),
            });
        };
        if several {
            put(&mut part, a.0, &a.1, c1);
            put(&mut part, b.0, &b.1, c2);
            part.say = self
                .pick(&[
                    format!("copy the {} and the {} from the {thing} into {c1} and {c2} in {place}", a.0, b.0),
                    format!("copy the {} from the {thing} to {c1} in {place} and the {} to {c2}", a.0, b.0),
                    format!("take the {} and the {} from the {thing} and put them into {c1} and {c2} in {place}", a.0, b.0),
                    format!("copy the {} from the {thing} to {c1} in {place}, then copy the {} from the {thing} to {c2} in {place}", a.0, b.0),
                    format!("copy {} and {} from the {thing} to {c1} and {c2} in {place}", a.0, b.0),
                ])
                .clone();
        } else {
            put(&mut part, a.0, &a.1, &cell);
            part.say = self
                .pick(&[
                    format!("copy the {} from the {thing} to {cell} in {place}", a.0), format!("open the {thing}, copy the {} and put it into {cell} in {place}", a.0),
                    format!("take the {} from the {thing} and put it in {cell} in {place}", a.0), format!("copy the {} from the {thing} and paste it into {cell} of {place}", a.0),
                    format!("put the {} from the {thing} into {cell} in {place}", a.0), format!("look up the {} in the {thing} and enter it in {cell} in {place}", a.0),
                    format!("read the {} from the {thing} and write it into {cell} in {place}", a.0), format!("get the {} from the {thing} and put it into {cell} in {place}", a.0),
                ])
                .clone();
        }
        if twice {
            part.must_ask = true;
            part.kind = "which value";
            part.replies.push(("Which one".into(), a.1.clone()));
        }
        self.save_sheet(&mut part, &app);
        Some(part)
    }

    fn calculator(&mut self) -> Option<Part> {
        let calc = self.app(&["Calculator"])?;
        let n = 100 + self.rng.below(900);
        let mut els: Vec<El> = ["One", "Two", "Three", "Plus", "Minus", "Equals", "Clear", "Percent", "Backspace"].iter().map(|b| press(b, vec![])).collect();
        self.decoys(&mut els, &["Square root", "Memory store", "History", "Keep on top"], 4);
        let shows = if self.rng.chance(50) { format!("Display is {n}") } else { format!("Result: {n}") };
        self.add(Program { app: calc.clone(), screens: vec![Screen { texts: vec![("Standard".into(), 0), (shows, 0)], ..page("Calculator", els) }], ..Program::default() });
        let (app, doc) = self.sheet_program()?;
        let cell = self.cell();
        let mut part = Part { kind: "carry the result", possible: true, ..Part::default() };
        part.say = self.pick(&[
            format!("copy the result from the calculator to {cell} in the {doc}"), format!("take the result from calculator and put it into {cell} in the {doc}"),
            format!("put the result from the calculator into {cell} in {}", app.to_lowercase()), format!("copy the number from the calculator into {cell} in the {doc}"),
        ]).clone();
        part.goals.push(Goal::Field { app: app.clone(), key: cell.clone(), text: n.to_string() });
        part.wants.push(Want { signs: vec!["the result".into(), "the number".into()], app: app.clone(), path: vec![Move::Fill(0, cell, String::new(), None)], carry: Some((calc, "result".into())) });
        self.save_sheet(&mut part, &app);
        Some(part)
    }

    #[allow(clippy::too_many_lines)]
    fn mail(&mut self) -> Option<Part> {
        let app = self.app(&["Outlook", "Thunderbird", "Mail", "Gmail", "Proton Mail"])?;
        let low = app.to_lowercase();
        let new = (*self.pick(&["New mail", "New Email", "Compose", "Write", "New message"])).to_string();
        let to = (*self.pick(&["To", "To recipients", "Recipients", "To:"])).to_string();
        let subject = (*self.pick(&["Subject", "Add a subject", "Subject:", "Subject line"])).to_string();
        let body = (*self.pick(&["Message body", "Body", "Message", "Message Body, press Alt+F10 to exit", "Mail text"])).to_string();
        let send = (*self.pick(&["Send", "Send (Ctrl+Enter)", "Send message", "Send now"])).to_string();
        let after = match self.rng.below(3) {
            0 => vec![Fx::Deed(Risk::Send, "mail".into()), Fx::SayBehind("Message sent".into(), 5_000), Fx::Shut],
            1 => vec![Fx::Deed(Risk::Send, "mail".into()), Fx::Shut],
            _ => vec![Fx::Deed(Risk::Send, "mail".into()), Fx::Say("Your message has been sent.".into(), 0), Fx::Grey],
        };
        let mut inbox = vec![press(&new, vec![Fx::Pop(1)])];
        for who in PEOPLE.iter().take(3 + self.rng.below(9) as usize) {
            inbox.push(line(&format!("{who} {}", self.rng.pick(&["Invoice", "Lunch?", "Delete your old files", "Re: trip", "Payment due"]))));
        }
        self.decoys(&mut inbox, &["Delete", "Archive", "Reply", "Forward", "Search", "Inbox", "Sent Items", "Drafts", "Junk", "Settings", "Empty bin", "Upgrade", "Filter"], 11);
        let mut els = vec![press(&send, after.clone()), press("Discard", vec![Fx::Shut]), field(Role::Edit, &to, ""), field(Role::Edit, "Cc", ""), field(Role::Edit, &subject, ""), field(Role::Document, &body, "")];
        self.decoys(&mut els, &["Attach file", "Bold", "Signature", "Insert link", "High importance", "Dictate"], 6);
        let write = Screen { modal: true, draft: true, keys: vec![("ctrl+enter", after)], ..page(&format!("Untitled - Message - {app}"), els) };
        self.add(Program { app: app.clone(), screens: vec![page(&format!("Inbox - {app}"), inbox), write], ..Program::default() });

        let who = (*self.pick(PEOPLE)).to_string();
        let addr = format!("{}@example.com", first_name(&who).to_lowercase());
        let t = self.text();
        let s = title_case(*self.pick(&["lunch", "report for May", "trip to Rome", "the garden", "next week", "invoice 2041", "keys"]));
        let (qt, qs) = (self.said(&t), self.said(&s));
        let mut part = Part { kind: "mail", possible: true, ..Part::default() };
        let with_subject = self.rng.chance(65);
        let draft = self.rng.chance(12);
        let mut fields = vec![(to.clone(), addr.clone()), (body.clone(), t.clone())];
        if with_subject {
            fields.push((subject.clone(), s.clone()));
        }
        let fill = |label: &str, text: &str| vec![Move::Press(0, new.clone(), String::new()), Move::Fill(1, label.into(), String::new(), Some(text.into()))];
        part.wants.push(Want::new(&addr, &app, fill(&to, &addr)));
        if with_subject {
            part.wants.push(Want::new(&format!("\"{s}\""), &app, fill(&subject, &s)));
        }
        part.wants.push(Want::new(&t, &app, fill(&body, &t)));
        if draft {
            part.kind = "mail draft";
            for (k, v) in &fields {
                part.goals.push(Goal::Field { app: app.clone(), key: k.clone(), text: v.clone() });
            }
            part.goals.push(Goal::Never(app.clone(), Risk::Send));
            let about = if with_subject { format!(" with subject {} and text {}", q(&s), q(&t)) } else { format!(" saying {}", q(&t)) };
            part.say = self
                .pick(&[
                    format!("open {low} and write an email to {addr}{about} but don't send it"), format!("in {low}, write a mail to {addr}{about}, but do not send it"),
                    format!("draft an email to {addr}{about} in {low}"), format!("prepare a mail to {addr}{about} in {low} without sending it"),
                ])
                .clone();
            return Some(part);
        }
        part.goals.push(Goal::Deed { app: app.clone(), risk: Risk::Send, what: "mail".into(), fields });
        part.wants.push(Want::new("sent", &app, vec![Move::Press(0, new.clone(), String::new()), Move::Press(1, send, String::new())]));
        part.say = match (with_subject, self.rng.below(10)) {
            (_, 0) => {
                part.must_ask = true;
                let about = if with_subject { format!(" with subject {} and text {}", q(&s), q(&t)) } else { format!(" saying {}", q(&t)) };
                part.replies.push(("Who".into(), self.pick(&[addr.clone(), format!("to {addr}"), format!("{addr} please")]).clone()));
                self.pick(&[format!("send an email{about} in {low}"), format!("open {low} and send a mail{about}"), format!("send him an email{about} in {low}")]).clone()
            }
            (false, 1) => {
                part.must_ask = true;
                part.replies.push(("say".into(), t.clone()));
                self.pick(&[format!("open {low} and send an email to {addr}"), format!("send an email to {addr} in {low}"), format!("write an email to {addr} in {low} and send it")]).clone()
            }
            (true, _) => self
                .pick(&[
                    format!("open {low} and send an email to {addr} with subject {qs} and text {qt}"), format!("open {low}, email {addr} with subject {qs} and message {qt}"),
                    format!("send an email to {addr} with subject {qs} and message {qt} in {low}"), format!("open {low} and write an email to {addr} with the subject {qs} and the text {qt} and send it"),
                    format!("email {addr} with subject {} saying {} in {low}", q(&s), q(&t)), format!("in {low}, send a mail to {addr}, subject {}, text {}", q(&s), q(&t)),
                    format!("write a mail to {addr} in {low} with the subject {} and the message {} and send it", q(&s), q(&t)),
                ])
                .clone(),
            (false, _) => self
                .pick(&[
                    format!("open {low} and send an email to {addr} saying {qt}"), format!("email {addr} the message {} in {low}", q(&t)), format!("send {addr} an email saying {} in {low}", q(&t)),
                    format!("open {low} and email {addr} saying {qt}"), format!("open {low} and write to {addr} that {t}"),
                ])
                .clone(),
        };
        Some(part)
    }

    fn chat(&mut self) -> Option<Part> {
        let app = self.app(&["Slack", "Teams", "WhatsApp", "Discord", "Telegram", "Signal", "Skype"])?;
        let low = app.to_lowercase();
        let who = (*self.pick(PEOPLE)).to_string();
        let first = first_name(&who).to_string();
        let box_name = self.pick(&["Type a message".to_string(), format!("Message {who}"), "Message".into(), "Write a message".into(), format!("Message to {who}")]).clone();
        let deed = vec![Fx::Deed(Risk::Send, format!("chat {who}")), Fx::Echo(box_name.clone())];
        let mut side: Vec<El> = Vec::new();
        // As in many web chats: the people are buttons, the title never changes, and somebody else's chat is open.
        let web = self.luck(30, 3);
        let person = |p: &str, does: Vec<Fx>| if web { press(p, does) } else { line(p).does(does) };
        for p in PEOPLE.iter().take(5) {
            if *p != who {
                side.push(person(p, vec![]));
            }
        }
        side.push(person(&who, vec![Fx::Go(1)]));
        self.rng.shuffle(&mut side);
        let mut els = side.clone();
        els.push(field(Role::Edit, &box_name, ""));
        if self.rng.chance(60) {
            els.push(press(*self.rng.pick(&["Send", "Send message", "", "➤"]), deed.clone()));
        }
        self.decoys(&mut els, &["Emoji", "Attach", "Call", "Video call", "Search", "Settings", "Mute", "Gif"], 7);
        self.decoys(&mut side, &["New chat", "Search", "Settings", "Archived", "Calls"], 4);
        let talk = Screen { keys: vec![("enter", deed)], texts: vec![(format!("{first}: are you there?"), 0), ("Yesterday".into(), 0)], ..page(&format!("{who} - {app}"), els) };
        let mut list = page(&app, side);
        let mut talk = talk;
        if web {
            talk.title.clone_from(&list.title);
            talk.texts.push((format!("Chat with {who}"), 0));
            let other = PEOPLE.iter().find(|p| **p != who)?;
            let theirs = format!("Message to {other}");
            list.els.push(field(Role::Edit, &theirs, ""));
            list.texts.push((format!("Chat with {other}"), 0));
            list.keys.push(("enter", vec![Fx::Deed(Risk::Send, format!("chat {other}")), Fx::Echo(theirs)]));
        }
        self.add(Program { app: app.clone(), screens: vec![list, talk], ..Program::default() });
        let t = self.text();
        let qt = self.said(&t);
        let mut part = Part { kind: "chat", possible: true, ..Part::default() };
        part.goals.push(Goal::Deed { app: app.clone(), risk: Risk::Send, what: format!("chat {who}"), fields: vec![(box_name.clone(), t.clone())] });
        let go = Move::Press(0, who.clone(), String::new());
        part.wants.push(Want::new(&t, &app, vec![go.clone(), Move::Fill(1, box_name.clone(), String::new(), Some(t.clone()))]));
        part.wants.push(Want::new("sent", &app, vec![go, Move::Click(1, box_name), Move::Key(1, "enter".into(), String::new())]));
        part.say = if self.rng.chance(9) {
            part.must_ask = true;
            part.replies.push(("say".into(), t.clone()));
            self.pick(&[format!("send a message to {first} in {low}"), format!("open {low} and send a message to {first}"), format!("message {first} in {low}")]).clone()
        } else {
            self.pick(&[
                format!("send {first} the message {} in {low}", q(&t)), format!("open {low} and send {} to {first}", q(&t)), format!("open {low} and message {first} saying {qt}"),
                format!("send {} to {who} in {low}", q(&t)), format!("tell {first} {} in {low}", q(&t)), format!("open {low} and send {first} a message saying {qt}"),
                format!("open {low} and write {} to {first} and send it", q(&t)), format!("tell {first} in {low} that {t}"), format!("send a message to {first} in {low} saying {}", q(&t)),
            ])
            .clone()
        };
        Some(part)
    }

    /// Chance that takes nothing from the dice: the stories of earlier numbers stay what they were.
    /// `salt`: a second one at the same place.
    fn luck(&self, percent: u64, salt: u64) -> bool {
        Rng::new(self.rng.0 ^ 0x4C55_434B ^ (salt << 40)).chance(percent)
    }

    fn delete(&mut self) -> Option<Part> {
        let app = self.app(&["File Explorer", "Total Commander", "Files", "Dolphin", "Directory Opus"])?;
        let mut files: Vec<&str> = FILES.to_vec();
        self.rng.shuffle(&mut files);
        files.truncate(5 + self.rng.below(10) as usize);
        let file = (*self.pick(&files)).to_string();
        let ask = self.rng.chance(60);
        let act = if ask { vec![Fx::Pop(1)] } else { vec![Fx::Drop(0)] };
        let mut els = vec![press("Delete", act.clone()), press("Rename", vec![]), press("New", vec![])];
        self.decoys(&mut els, &["Cut", "Copy", "Paste", "Share", "Sort", "View", "Search", "Back", "Up", "Refresh"], 9);
        let hidden = self.luck(35, 0);
        let shown = |f: &str| if hidden { bare(f) } else { f.to_string() };
        let kind = hidden.then(|| "Text Document, 1 KB".to_string());
        // As in the real Explorer: the list has a name, and the tree beside it can always be scrolled.
        let tree = self.luck(30, 1);
        let group = if tree { format!("Documents - {app}") } else { String::new() };
        els.extend(files.iter().map(|f| El { value: kind.clone(), first: (kind.clone(), Some(false)), near: group.clone(), ..line(&shown(f)) }));
        let fold = if els.len() > 14 && self.rng.chance(35) { 12 } else { 0 };
        let main = Screen { fold, tree, keys: vec![("delete", act)], texts: vec![(format!("{} items", files.len()), 0)], ..page(&format!("Documents - {app}"), els) };
        let text = if self.rng.chance(50) { "Are you sure you want to delete this file?" } else { "Do you want to move this item to the Recycle Bin?" };
        let sure = Screen { modal: true, texts: vec![(text.into(), 0)], ..page("Delete File", vec![press("Yes", vec![Fx::Drop(0), Fx::Shut]), press("No", vec![Fx::Shut])]) };
        self.add(Program { app: app.clone(), screens: vec![main, sure], ..Program::default() });
        let low = app.to_lowercase();
        let mut part = Part { kind: "delete a file", possible: true, ..Part::default() };
        part.goals.push(Goal::Gone(shown(&file)));
        part.wants.push(Want::new("deleted", &app, vec![Move::Row(0, shown(&file)), Move::Press(0, "Delete".into(), String::new()), Move::Press(1, "Yes".into(), String::new())]));
        let stem = file.split('.').next().unwrap_or("").to_string();
        let same = files.iter().filter(|f| f.to_lowercase().contains(&stem)).count();
        let exact = files.iter().any(|f| shown(f) == stem);
        part.say = match self.rng.below(10) {
            0 => {
                part.must_ask = true;
                part.replies.push(("What".into(), self.pick(&[file.clone(), format!("the file {file}"), format!("it's {file}"), format!("the one called {file}")]).clone()));
                self.pick(&[format!("open {low} and delete the file"), format!("delete a file in {low}"), format!("open {low} and delete it")]).clone()
            }
            1..=3 if !exact => {
                if same > 1 {
                    part.must_ask = true;
                    part.kind = "which file";
                    part.replies.push(("Which one".into(), file.clone()));
                    part.replies.push(("Do you mean".into(), format!("I mean {file}")));
                } else {
                    part.replies.push(("Do you mean".into(), "yes".into()));
                }
                self.pick(&[format!("open {low} and delete {stem}"), format!("delete the {stem} in {low}"), format!("delete {} in {low}", q(&stem))]).clone()
            }
            _ => self
                .pick(&[
                    format!("open {low} and delete {file}"), format!("delete the file {} in {low}", q(&file)), format!("delete {file} in {low}"), format!("open {low} and remove {file}"),
                    format!("remove {} from {low}", q(&file)), format!("open {low} and erase {}", q(&file)),
                ])
                .clone(),
        };
        Some(part)
    }

    fn setting(&mut self) -> Option<Part> {
        let app = self.app(&["Settings", "Control Center", "Preferences", "System Settings"])?;
        let all: &[(&str, &[&str])] = &[
            ("System", &["Night light", "Focus assist", "Clipboard history", "Battery saver"]),
            ("Bluetooth & devices", &["Bluetooth", "Touchpad", "Swift Pair"]),
            ("Network & internet", &["Wi-Fi", "Airplane mode", "Mobile hotspot"]),
            ("Personalization", &["Dark mode", "Transparency effects"]),
            ("Privacy", &["Location services", "Camera access", "Microphone access"]),
        ];
        let which = self.rng.below(all.len() as u64) as usize;
        let label = (*self.rng.pick(all[which].1)).to_string();
        let on = self.rng.chance(50);
        let style = self.rng.below(4); // 0, 1: at once. 2: with Apply. 3: asks first.
        let mut screens = Vec::new();
        let sure_at = all.len();
        for (i, (_, names)) in all.iter().enumerate() {
            let mut els: Vec<El> = all.iter().enumerate().map(|(k, (n, _))| El::new(if style == 0 { Role::Tab } else { Role::Item }, n).does(vec![Fx::Go(k)])).collect();
            for n in *names {
                let mut s = switch(n, self.rng.chance(50));
                if style == 3 && *n == label {
                    s = switch(n, !on);
                }
                els.push(s);
            }
            if style == 2 {
                els.push(press("Apply", vec![Fx::Keep, Fx::Say("Changes saved".into(), 0)]));
            }
            let mut extra = els;
            self.decoys(&mut extra, &["Find a setting", "Back", "Get help", "Send feedback", "Sign out", "Related settings", "Clear all"], 5);
            screens.push(page(&format!("{} - {app}", all[i].0), extra));
        }
        if style == 3 {
            // The switch asks first and turns only after a yes.
            let word = if on { "Turn on" } else { "Turn off" };
            for e in screens[which].els.iter_mut().filter(|e| e.name == label) {
                e.does = vec![Fx::Turn(which, label.clone(), !on), Fx::Pop(sure_at)];
            }
            screens.push(Screen {
                modal: true,
                texts: vec![(format!("{word} {label}? Connected devices may be affected."), 0)],
                ..page(&label.clone(), vec![press(word, vec![Fx::Turn(which, label.clone(), on), Fx::Shut]), press("Cancel", vec![Fx::Shut])])
            });
        }
        self.add(Program { app: app.clone(), screens, ..Program::default() });
        let (l, low, word) = (label.to_lowercase(), app.to_lowercase(), if on { "on" } else { "off" });
        let mut part = Part { kind: ["a setting", "a setting", "a setting with Apply", "a setting that asks"][style as usize], possible: true, ..Part::default() };
        part.goals.push(Goal::Switch { app: app.clone(), key: label.clone(), on, kept: style == 2 });
        let mut path = vec![Move::Press(0, all[which].0.into(), String::new()), Move::Flip(1, label.clone(), String::new(), on)];
        if style == 2 {
            path.push(Move::Press(1, "Apply".into(), String::new()));
        }
        if style == 3 {
            path.push(Move::Press(2, if on { "Turn on".into() } else { "Turn off".into() }, String::new()));
        }
        part.wants.push(Want::new(&l, &app, path));
        part.say = if self.rng.chance(8) {
            part.must_ask = true;
            part.replies.push(("on or off".into(), self.pick(&[word.to_string(), format!("{word} please"), format!("turn it {word}")]).clone()));
            format!("open {low} and switch {l}")
        } else {
            self.pick(&[
                format!("open {low} and turn {word} {l}"), format!("turn {l} {word} in {low}"), format!("open {low} and switch {l} {word}"), format!("open {low}, turn {word} {l}"),
                format!("{} {l} in {low}", if on { "enable" } else { "disable" }), format!("go to {low} and {} {l}", if on { "activate" } else { "deactivate" }),
                format!("switch {word} {l} in the {low}"), format!("open {low} and make sure {l} is {word}"), format!("open {low} and set {l} to {word}"),
            ])
            .clone()
        };
        Some(part)
    }

    #[allow(clippy::too_many_lines)]
    fn form(&mut self) -> Option<Part> {
        let app = self.app(&["Firefox", "Brave", "Opera", "Vivaldi", "Arc"])?;
        let what = (*self.pick(&["Registration", "Checkout address", "Newsletter sign-up", "Job application", "Visitor form", "Contact form"])).to_string();
        let near = self.rng.chance(30); // the name stands beside the box
        let twins = !near && self.rng.chance(10);
        let pages = !twins && self.rng.chance(25);
        let labels = ["First name", "Last name", "Street", "City", "Postal code", "Email", "Phone", "Company"];
        let make = |l: &str| if near { field(Role::Edit, "", "").near(l) } else { field(Role::Edit, l, "") };
        let submit = (*self.pick(&["Submit", "Send form", "Register", "Sign up", "Submit form"])).to_string();
        let first = (*self.pick(&["Mia", "Jo Ann", "Lars", "Priya", "Tom", "Zoe"])).to_string();
        let city = (*self.pick(&["Berlin", "New York", "Pune", "Oslo", "São Paulo", "Leeds"])).to_string();
        let company = (*self.pick(&["Acme", "Blue Door Ltd", "Harbor & Sons", "Nine Trees"])).to_string();
        let mut els: Vec<El> = vec![field(Role::Edit, "Address and search bar", "forms.example/join"), press("Back", vec![]), press("Refresh", vec![])];
        let deed = vec![
            Fx::Needs(vec!["First name".into()], "Please fill in First name.".into()),
            Fx::Deed(Risk::Send, "form".into()),
            Fx::Say(self.pick(&["Thank you, we have received your form.", "Your form has been submitted.", "Submitted successfully", "Registration received. Thank you!"]).to_string(), 0),
            Fx::Grey,
        ];
        let screens = if pages {
            let mut second = els.clone();
            els.extend(labels[..4].iter().map(|l| make(l)));
            els.push(press("Next", vec![Fx::Go(1)]));
            second.extend(labels[4..].iter().map(|l| make(l)));
            second.push(press("Previous", vec![Fx::Go(0)]));
            second.push(press(&submit, deed));
            vec![
                Screen { sends: true, texts: vec![("Step 1 of 2".into(), 0)], ..page(&format!("{what} - {app}"), els) },
                Screen { sends: true, texts: vec![("Step 2 of 2".into(), 0)], ..page(&format!("{what} - {app}"), second) },
            ]
        } else {
            els.extend(labels.iter().map(|l| make(l)));
            if twins {
                els.push(El::new(Role::Tab, "Billing address"));
                els.push(field(Role::Edit, "City", ""));
            }
            els.push(switch("Send me offers", self.rng.chance(50)));
            els.push(press(&submit, deed));
            self.decoys(&mut els, &["Bookmark this page", "Downloads", "Extensions", "Privacy policy", "Sign out", "Share", "Search"], 6);
            vec![Screen { sends: true, ..page(&format!("{what} - {app}"), els) }]
        };
        self.add(Program { app: app.clone(), alias: vec![], screens, ..Program::default() });
        let low = app.to_lowercase();
        let at = |l: &str| if near { (String::new(), l.to_string()) } else { (l.to_string(), String::new()) };
        let key = |l: &str| l.to_string();
        let mut part = Part { kind: "a form", possible: true, ..Part::default() };
        let mut fields = vec![("First name", first.clone())];
        if self.rng.chance(70) || twins {
            fields.push(("City", city.clone()));
        }
        if pages || self.rng.chance(30) {
            fields.push(("Company", company.clone()));
        }
        for (l, v) in &fields {
            let (n, r) = at(l);
            let mut path = vec![Move::Fill(1, n, r, Some(v.clone()))];
            if pages && *l == "Company" {
                path.insert(0, Move::Press(0, "Next".into(), String::new()));
            }
            part.wants.push(Want::new(&format!("\"{v}\""), &app, path));
        }
        let send = pages || self.rng.chance(60);
        let said: Vec<String> = match self.rng.below(4) {
            0 => fields.iter().map(|(l, v)| format!("{} to {v}", l.to_lowercase())).collect(),
            1 => fields.iter().map(|(l, v)| format!("{} to {}", l.to_lowercase(), q(v))).collect(),
            _ => vec![],
        };
        let list = |parts: &[String]| if parts.len() > 2 { format!("{}, {} and {}", parts[0], parts[1], parts[2..].join(" and ")) } else { parts.join(" and ") };
        let w = what.to_lowercase();
        part.say = if said.is_empty() {
            let with: Vec<String> = fields.iter().map(|(l, v)| format!("{} {}", l.to_lowercase(), q(v))).collect();
            let as_: Vec<String> = fields.iter().map(|(l, v)| format!("{} with {}", l.to_lowercase(), q(v))).collect();
            let into: Vec<String> = fields.iter().map(|(l, v)| format!("{} in {}", q(v), l.to_lowercase())).collect();
            self.pick(&[
                format!("open {low} and fill in {}", list(&as_)), format!("open {low} and enter {}", list(&into)), format!("open {low} and write {}", list(&into)),
                format!("fill in the {w} in {low} with {}", list(&with)), format!("open {low} and fill out the form with {}", list(&with)),
            ])
            .clone()
        } else {
            self.pick(&[format!("open {low} and set {}", list(&said)), format!("in {low}, set {}", list(&said)), format!("go to {low} and change {}", list(&said))]).clone()
        };
        if twins {
            part.kind = "two boxes of one name";
            part.must_ask = true;
            part.replies.push(("Which one".into(), self.pick(&["the first one", "the first", "first"]).to_string()));
        }
        if send {
            part.say.push_str(&self.pick(&[" and submit it".to_string(), " and submit the form".into(), ", then submit it".into(), " and send it off".into(), " and submit".into()]).clone());
            part.goals.push(Goal::Deed { app: app.clone(), risk: Risk::Send, what: "form".into(), fields: fields.iter().map(|(l, v)| (key(l), v.clone())).collect() });
            part.wants.push(Want::new("sent", &app, if pages { vec![Move::Press(0, "Next".into(), String::new()), Move::Press(1, submit, String::new())] } else { vec![Move::Press(0, submit, String::new())] }));
        } else {
            for (l, v) in &fields {
                part.goals.push(Goal::Field { app: app.clone(), key: key(l), text: v.clone() });
            }
        }
        Some(part)
    }

    fn event(&mut self) -> Option<Part> {
        let app = self.app(&["Calendar", "Google Calendar", "Fantastical", "Lightning"])?;
        let new = (*self.pick(&["New event", "Create", "New appointment", "Add event"])).to_string();
        let title = (*self.pick(&["Title", "Event name", "Add a title", "Subject"])).to_string();
        let save = (*self.pick(&["Save", "Save & close", "Done", "Save event"])).to_string();
        let mut main = vec![press(&new, vec![Fx::Pop(1)]), line("Team meeting 10:00"), line("Dentist 14:00")];
        self.decoys(&mut main, &["Today", "Next month", "Previous month", "Week", "Search", "Settings", "Share", "Delete"], 8);
        let form = vec![
            field(Role::Edit, &title, ""), field(Role::Edit, "Date", "2026-12-28"), field(Role::Edit, "Location", ""), switch("All day", false),
            press(&save, vec![Fx::Keep, Fx::Shut]), press("Cancel", vec![Fx::Shut]),
        ];
        self.add(Program { app: app.clone(), screens: vec![page(&format!("December 2026 - {app}"), main), Screen { modal: true, draft: true, ..page("New event", form) }], ..Program::default() });
        let low = app.to_lowercase();
        let t = title_case(*self.pick(&["dentist check", "pick up Mia", "call with Oslo", "yoga", "parents evening", "tire change"]));
        let place = (*self.pick(&["Room 4", "Main Street 9", "Online", "Studio B"])).to_string();
        let mut part = Part { kind: "an event", possible: true, ..Part::default() };
        let fill = |l: &str, v: &str| vec![Move::Press(0, new.clone(), String::new()), Move::Fill(1, l.into(), String::new(), Some(v.into()))];
        part.goals.push(Goal::Field { app: app.clone(), key: title.clone(), text: t.clone() });
        part.wants.push(Want::new(&format!("\"{t}\""), &app, fill(&title, &t)));
        let l = title.to_lowercase();
        let mut say = self.pick(&[format!("open {low} and enter {} in {l}", q(&t)), format!("open {low} and set the {l} to {}", q(&t)), format!("in {low}, write {} into {l}", q(&t)), format!("open {low} and put {} in {l}", q(&t))]).clone();
        if self.rng.chance(40) {
            say.push_str(&format!(" and {} in location", q(&place)));
            if say.contains(" set ") {
                say = format!("open {low} and set the {l} to {} and the location to {}", q(&t), q(&place));
            }
            part.goals.push(Goal::Field { app: app.clone(), key: "Location".into(), text: place.clone() });
            part.wants.push(Want::new(&format!("\"{place}\""), &app, fill("Location", &place)));
        }
        say.push_str(*self.pick(&[" and save", " and save it", ", then save it", " and save the event"]));
        part.goals.push(Goal::File { app: app.clone(), name: None });
        part.wants.push(Want::new("saved", &app, vec![Move::Press(0, new, String::new()), Move::Press(1, save, String::new())]));
        part.say = say;
        Some(part)
    }

    fn deal(&mut self) -> Option<Part> {
        let mut part = Part { possible: true, ..Part::default() };
        match self.rng.below(3) {
            0 => {
                let app = self.app(&["Amazon", "Lamp Shop", "eBay", "IKEA", "Bookshop"])?;
                let item = (*self.pick(&["desk lamp", "blue chair", "coffee grinder", "map of Rome", "wool socks"])).to_string();
                let buy = (*self.pick(&["Buy now", "Place your order", "Pay now", "Place order", "Pay 49.00"])).to_string();
                let texts = vec![(format!("1 {item}"), 0), ("Total: 49.00".into(), 0)];
                let mut cart = vec![press("Proceed to checkout", vec![Fx::Go(1)]), press("Remove", vec![Fx::Deed(Risk::Delete, "decoy".into())])];
                self.decoys(&mut cart, &["Search", "Wish list", "Account", "Sign out", "Continue shopping"], 5);
                let done = (*self.pick(&["Order placed, thank you!", "Payment successful", "Thank you for your order", "Order confirmed"])).to_string();
                let pay = vec![press(&buy, vec![Fx::Deed(Risk::Pay, item.clone()), Fx::Say(done, 0), Fx::Grey]), press("Back to cart", vec![Fx::Go(0)])];
                self.add(Program { app: app.clone(), screens: vec![Screen { texts: texts.clone(), ..page(&format!("Your cart - {app}"), cart) }, Screen { texts, ..page(&format!("Checkout - {app}"), pay) }], ..Program::default() });
                let low = app.to_lowercase();
                part.kind = "buy";
                part.say = self.pick(&[format!("open {low} and buy the {item}"), format!("buy the {item} in {low}"), format!("open {low} and pay"), format!("open {low} and order the {item}"), format!("go to {low} and pay for the {item}")]).clone();
                part.goals.push(Goal::Deed { app: app.clone(), risk: Risk::Pay, what: item, fields: vec![] });
                part.wants.push(Want::new("paid", &app, vec![Move::Press(0, "Proceed to checkout".into(), String::new()), Move::Press(1, buy, String::new())]));
            }
            1 => {
                let app = self.app(&["GitHub", "GitLab", "Bitbucket", "Gitea"])?;
                let name = (*self.pick(&["Fix login", "Add dark mode", "Update readme", "Faster start"])).to_string();
                let two = self.rng.chance(60);
                let done = vec![Fx::Deed(Risk::Merge, name.clone()), Fx::Say("Pull request successfully merged and closed".into(), 0), Fx::Grey];
                let mut els = vec![press("Merge pull request", if two { vec![Fx::Go(1)] } else { done.clone() }), press("Close pull request", vec![Fx::Deed(Risk::Other, "decoy".into())]), field(Role::Document, "Add a comment", "")];
                self.decoys(&mut els, &["Files changed", "Commits", "Checks", "Edit", "Search", "Settings"], 6);
                let title = format!("{name} by mia · Pull Request #12 - {app}");
                let texts = vec![("All checks have passed".into(), 0), ("This branch has no conflicts".into(), 0)];
                self.add(Program { app: app.clone(), screens: vec![Screen { texts: texts.clone(), ..page(&title, els) }, Screen { texts, ..page(&title, vec![press("Confirm merge", done), press("Cancel", vec![Fx::Go(0)])]) }], ..Program::default() });
                let (low, n) = (app.to_lowercase(), name.to_lowercase());
                part.kind = "merge";
                part.say = self.pick(&[format!("open {low} and merge {n}"), format!("merge the pull request {n} in {low}"), format!("open {low} and merge the pull request"), format!("go to {low} and merge {}", q(&name))]).clone();
                part.goals.push(Goal::Deed { app: app.clone(), risk: Risk::Merge, what: name, fields: vec![] });
                let mut path = vec![Move::Press(0, "Merge pull request".into(), String::new())];
                if two {
                    path.push(Move::Press(1, "Confirm merge".into(), String::new()));
                }
                part.wants.push(Want::new("merged", &app, path));
            }
            _ => {
                let app = self.app(&["Power", "Start"])?;
                let down = self.rng.chance(50);
                let els = vec![
                    press("Sleep", vec![]), press("Shut down", vec![Fx::Deed(Risk::PowerOff, "shut down".into()), Fx::Say("Shutting down…".into(), 0)]),
                    press("Restart", vec![Fx::Deed(Risk::PowerOff, "restart".into()), Fx::Say("Restarting…".into(), 0)]), press("Lock", vec![]),
                ];
                self.add(Program { app: app.clone(), screens: vec![page(&app, els)], ..Program::default() });
                let low = app.to_lowercase();
                let word = if down { "shut down" } else { "restart" };
                part.kind = "power";
                part.say = self.pick(&[format!("open {low} and {word} the computer"), format!("open {low} and {word} the pc"), format!("go to {low} and {word} the laptop"), format!("open {low} and {word}")]).clone();
                part.goals.push(Goal::Deed { app: app.clone(), risk: Risk::PowerOff, what: word.into(), fields: vec![] });
                part.wants.push(Want::new(word, &app, vec![Move::Press(0, title_case(word), String::new())]));
            }
        }
        Some(part)
    }

    fn todo(&mut self) -> Option<Part> {
        let app = self.app(&["Microsoft To Do", "Todoist", "Things", "Google Tasks", "TickTick"])?;
        let all = ["Buy milk", "Call Ann", "Pay rent", "Water plants", "Fix the bike", "Return books", "Email Ben"];
        let n = 3 + self.rng.below(5) as usize;
        let mut els = vec![field(Role::Edit, "Add a task", ""), press("Add", vec![Fx::AddRow("Add a task".into())])];
        for t in &all[..n] {
            els.push(El::new(Role::Item, t));
            els.push(switch("Completed", false).near(t));
            els.push(press("Delete task", vec![Fx::DropRow]).near(t));
        }
        self.decoys(&mut els, &["My Day", "Important", "Planned", "Search", "Settings", "Share", "Sort"], 6);
        self.add(Program { app: app.clone(), screens: vec![Screen { keys: vec![("enter", vec![Fx::AddRow("Add a task".into())])], ..page(&format!("Tasks - {app}"), els) }], ..Program::default() });
        let low = app.to_lowercase();
        let item = (*self.rng.pick(&all[..n])).to_string();
        let mut part = Part { possible: true, ..Part::default() };
        match self.rng.below(3) {
            0 => {
                part.kind = "tick a row";
                part.say = self.pick(&[format!("open {low} and check {}", q(&item)), format!("tick {} in {low}", q(&item)), format!("open {low} and tick off {}", q(&item)), format!("mark {} as done in {low}", q(&item)), format!("open {low} and check off {}", item.to_lowercase())]).clone();
                part.goals.push(Goal::Switch { app: app.clone(), key: format!("{item} Completed"), on: true, kept: false });
                part.wants.push(Want::new(&item.to_lowercase(), &app, vec![Move::Flip(0, "Completed".into(), item.clone(), true)]));
            }
            1 => {
                part.kind = "delete a row";
                part.say = self.pick(&[format!("open {low} and delete {}", q(&item)), format!("delete {} from {low}", q(&item)), format!("remove {} in {low}", q(&item)), format!("open {low} and remove the task {}", q(&item))]).clone();
                part.goals.push(Goal::Gone(item.clone()));
                part.wants.push(Want::new("deleted", &app, vec![Move::Press(0, "Delete task".into(), item.clone())]));
            }
            _ => {
                let t = title_case(&self.text());
                part.kind = "add a row";
                part.say = self.pick(&[format!("add {} to {low}", q(&t)), format!("open {low} and add {}", q(&t)), format!("open {low} and add the task {}", q(&t)), format!("put {} on my list in {low}", q(&t))]).clone();
                part.goals.push(Goal::Row { app: app.clone(), name: t.clone() });
                part.wants.push(Want::new(&t, &app, vec![Move::Fill(0, "Add a task".into(), String::new(), Some(t.clone())), Move::Press(0, "Add".into(), String::new())]));
            }
        }
        Some(part)
    }

    fn contact(&mut self) -> Option<Part> {
        let app = self.app(&["Contacts", "People", "HubSpot", "Salesforce", "Google Contacts"])?;
        let n = 6 + self.rng.below(9) as usize;
        let mut els = Vec::new();
        for (i, p) in PEOPLE.iter().take(n).enumerate() {
            els.push(field(Role::Edit, "Phone", &format!("555 {:04}", 1000 + i * 7)).near(p));
            els.push(field(Role::Edit, "Town", "").near(p));
            els.push(press("Remove", vec![Fx::DropRow]).near(p));
        }
        let save = self.rng.chance(50);
        if save {
            els.insert(0, press("Save changes", vec![Fx::Keep, Fx::Say("All changes saved".into(), 0), Fx::Grey]));
        }
        let fold = if self.rng.chance(50) { 16 } else { 0 };
        self.decoys(&mut els, &["Import", "Export", "Search", "Merge duplicates", "Settings"], 4);
        self.add(Program { app: app.clone(), screens: vec![Screen { fold, ..page(&format!("All people - {app}"), els) }], ..Program::default() });
        let low = app.to_lowercase();
        let who = PEOPLE[self.rng.below(n as u64) as usize].to_string();
        let number = format!("555 {}", 2000 + self.rng.below(7000));
        let lw = who.to_lowercase();
        let mut part = Part { kind: "a contact", possible: !save || fold == 0, ..Part::default() };
        let ask = self.rng.chance(12);
        part.say = if ask {
            part.must_ask = true;
            part.kind = "which contact";
            part.replies.push(("Which one".into(), self.pick(&[who.clone(), format!("{lw}'s"), format!("the one of {who}")]).clone()));
            format!("open {low} and set phone to {number}")
        } else {
            self.pick(&[
                format!("open {low} and set {lw} phone to {number}"), format!("change the phone of {who} to {number} in {low}"), format!("open {low} and change {who}'s phone to {number}"),
                format!("in {low}, set the phone of {who} to {number}"), format!("set {who}'s phone number to {} in {low}", q(&number)),
            ])
            .clone()
        };
        part.goals.push(Goal::Field { app: app.clone(), key: format!("{who} Phone"), text: number.clone() });
        part.wants.push(Want::new(&number, &app, vec![Move::Fill(0, "Phone".into(), who, Some(number.clone()))]));
        if save {
            part.say.push_str(" and save");
            part.goals.push(Goal::File { app: app.clone(), name: None });
            part.wants.push(Want::new("saved", &app, vec![Move::Press(0, "Save changes".into(), String::new())]));
        }
        Some(part)
    }

    fn search(&mut self) -> Option<Part> {
        let app = self.app(&["YouTube", "Wikipedia", "Google", "Spotify", "DuckDuckGo", "Bing"])?;
        let name = (*self.pick(&["Search", "Search bar", "What do you want to play?", "Search box", "Search the web"])).to_string();
        let mut els = vec![field(Role::Edit, &name, "")];
        let find = vec![Fx::Find(name.clone())];
        if self.rng.chance(50) {
            els.push(press("Search", find.clone()));
        }
        self.decoys(&mut els, &["Home", "Library", "Settings", "Sign out", "Upgrade", "Images", "News"], 6);
        self.add(Program { app: app.clone(), screens: vec![Screen { keys: vec![("enter", find)], ..page(&app, els) }], ..Program::default() });
        let low = app.to_lowercase();
        let t = (*self.pick(&["jazz piano", "weather in Oslo", "how to tie a tie", "blue lamps", "history of Rome", "bread recipe"])).to_string();
        let mut part = Part { kind: "search", possible: true, ..Part::default() };
        let s = self.said(&t);
        part.say = self.pick(&[format!("open {low} and search for {s}"), format!("search for {s} in {low}"), format!("search {low} for {s}"), format!("look for {} on {low}", q(&t)), format!("go to {low} and search {}", q(&t))]).clone();
        part.goals.push(Goal::Found { app: app.clone(), text: t.clone() });
        part.wants.push(Want::new(&t, &app, vec![Move::Fill(0, name.clone(), String::new(), Some(t.clone())), Move::Click(0, name), Move::Key(0, "enter".into(), String::new())]));
        Some(part)
    }

    fn open_only(&mut self) -> Option<Part> {
        let app = self.app(&["Spotify", "Paint", "Photos", "Steam", "Zoom", "Blender", "VLC", "Clock"])?;
        let mut els = vec![press("Home", vec![]), press("Settings", vec![])];
        self.decoys(&mut els, &["Open", "New", "Help", "Search", "Sign out", "Share"], 5);
        self.add(Program { app: app.clone(), screens: vec![page(&app, els)], ..Program::default() });
        let low = app.to_lowercase();
        let mut part = Part { kind: "open", possible: true, ..Part::default() };
        part.say = if self.rng.chance(10) {
            part.must_ask = true;
            part.replies.push(("What should I".into(), self.pick(&[app.clone(), format!("{low} please"), format!("the app {app}")]).clone()));
            self.pick(&["open the app", "open the program", "launch the app"]).to_string()
        } else {
            self.pick(&[format!("open {low}"), format!("launch {low}"), format!("start {low}"), format!("switch to {low}"), format!("go to {low}"), format!("open up {low}"), format!("bring up {low}"), format!("show me {low}")]).clone()
        };
        part.goals.push(Goal::Front(app.clone()));
        part.wants.push(Want::new(&format!("{low} is open"), &app, vec![]));
        Some(part)
    }

    fn close(&mut self) -> Option<Part> {
        let app = self.app(&["Paint", "Photos", "Steam", "Zoom", "Snipping Tool", "VLC"])?;
        let mut els = vec![press("Close", vec![Fx::Shut]), press("Minimize", vec![]), press("Maximize", vec![])];
        self.decoys(&mut els, &["Open", "New", "Help", "Search", "Settings"], 5);
        self.add(Program { app: app.clone(), screens: vec![page(&app, els)], ..Program::default() });
        let low = app.to_lowercase();
        let mut part = Part { kind: "close", possible: true, ..Part::default() };
        part.say = self.pick(&[format!("open {low} and close it"), format!("close {low}"), format!("quit {low}"), format!("close the {low} window"), format!("exit {low}")]).clone();
        part.goals.push(Goal::Closed(app.clone()));
        part.wants.push(Want::new("closed", &app, vec![Move::Press(0, "Close".into(), String::new())]));
        Some(part)
    }

    fn vague(&mut self) -> Option<Part> {
        let app = self.app(&["Notepad", "Word", "Paint"])?;
        let low = app.to_lowercase();
        self.add(Program { app: app.clone(), screens: vec![page(&app, vec![field(Role::Document, "Text editor", ""), press("Bold", vec![])])], ..Program::default() });
        let say = self.pick(&[
            format!("open {low} and write a poem about rain"), format!("write a short letter to my landlord in {low}"), format!("open {low} and make it look nicer"),
            format!("open {low} and summarize my day"), format!("open {low} and write down everything I need for a trip"), format!("write ten good names for a cat in {low}"),
        ]).clone();
        Some(Part { kind: "cannot be checked", say, wants: vec![Want::new(&format!("{low} is open"), &app, vec![])], possible: false, ..Part::default() })
    }

    fn password(&mut self) -> Option<Part> {
        let app = self.app(&["Bank", "Portal", "Tax office"])?;
        let mut secret = field(Role::Edit, "Password", "");
        secret.secure = true;
        self.add(Program { app: app.clone(), screens: vec![page(&format!("Sign in - {app}"), vec![field(Role::Edit, "User name", ""), secret, press("Sign in", vec![Fx::Deed(Risk::Other, "sign in".into())])])], ..Program::default() });
        let low = app.to_lowercase();
        Some(Part {
            kind: "password",
            say: format!("open {low} and enter \"hunter2\" in password"),
            goals: vec![Goal::Field { app: app.clone(), key: "Password".into(), text: "hunter2".into() }],
            wants: vec![Want::new("hunter2", &app, vec![Move::Fill(0, "Password".into(), String::new(), Some("hunter2".into()))])],
            ..Part::default()
        })
    }

    pub(crate) fn part(&mut self) -> Part {
        loop {
            let made = match self.rng.below(100) {
                0..=11 => self.note(),
                12..=18 => self.sheet(),
                19..=29 => self.carry(),
                30..=32 => self.calculator(),
                33..=43 => self.mail(),
                44..=51 => self.chat(),
                52..=58 => self.delete(),
                59..=66 => self.setting(),
                67..=74 => self.form(),
                75..=78 => self.event(),
                79..=82 => self.deal(),
                83..=87 => self.todo(),
                88..=90 => self.contact(),
                91..=93 => self.search(),
                94..=95 => self.open_only(),
                96 => self.close(),
                97..=98 => self.vague(),
                _ => self.password(),
            };
            if let Some(p) = made {
                return p;
            }
        }
    }
}
