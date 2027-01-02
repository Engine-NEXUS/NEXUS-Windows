//! How many larger tasks are read rightly, counted by a script and not by a person (plan 324, step 1).
//!
//! `tests/fixtures/larger_tasks/open.txt` holds sentences with the right answer beside them. A sentence takes the way it takes in
//! the orchestrator: larger task, several commands, one command, or nothing. What comes out is turned into facts and compared.
//!
//! - **right**: every fact is there, and nothing else.
//! - **not understood**: NEXUS says so, asks, or only talks; and what it did read is right.
//! - **wrong**: one fact too many, one false, or one missing without a word about it.
//!
//! `NEXUS_SCORE_SHOW=1 cargo test scoreboard -- --nocapture` lists them.

use crate::intent_parser::{intent_to_label, parse_deterministic, ParsedIntent};
use crate::task_loop::facts::{self, fact, Fact};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Score {
    Right,
    NotUnderstood,
    Wrong,
}

const SMALL: &[&str] = &["the", "a", "an", "my", "to", "of", "in", "on", "for"];

fn words(text: &str) -> Vec<String> {
    let all = text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
    let all = all.split(|c: char| c.is_whitespace() || c == '-').map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '+').to_string());
    all.filter(|w| !w.is_empty()).collect()
}

fn plain(text: &str) -> Vec<String> {
    words(text).into_iter().filter(|w| !SMALL.contains(&w.as_str())).collect()
}

fn gold(line: &str) -> (String, Vec<Fact>) {
    let (said, right) = line.split_once(" => ").unwrap_or_else(|| panic!("no answer: {line}"));
    let one = |f: &str| {
        let (kind, rest) = f.trim().split_once(':').unwrap_or((f.trim(), ""));
        // The last @: an address has one of its own.
        let (value, place) = match rest.rsplit_once('@') {
            Some((v, p)) if !p.contains(".com") => (v, p),
            _ => (rest, ""),
        };
        fact(kind, value, place)
    };
    (said.trim().to_string(), right.split(';').map(one).collect())
}

/// What a command does, in facts. What has no word of its own here is compared by its words.
fn of_command(intent: &ParsedIntent) -> Vec<Fact> {
    match intent {
        ParsedIntent::OpenApp { target } | ParsedIntent::OpenUrl { target, .. } => vec![fact("open", target, "")],
        ParsedIntent::OpenSettings => vec![fact("open", "settings", "")],
        ParsedIntent::CloseApp { target } => vec![fact("close", target, "")],
        ParsedIntent::Search { query } => vec![fact("search", query, "google")],
        ParsedIntent::SearchProduct { query } => vec![fact("search", query, "amazon")],
        ParsedIntent::SendWhatsAppMessage { contact, message } => vec![fact("text", message, "whatsapp"), fact("send", contact, "whatsapp")],
        ParsedIntent::NluResult { intent, slots, .. } if intent == "youtube_search" => vec![fact("open", "youtube", ""), fact("search", slots["query"].as_str().unwrap_or_default(), "youtube")],
        ParsedIntent::NluResult { intent, slots, .. } if intent == "type_text" => vec![fact("text", slots["text"].as_str().unwrap_or_default(), "")],
        // No player said: Spotify (`run_play_music`).
        ParsedIntent::PlayMusic { query, player } => vec![fact("search", query.clone().unwrap_or_default(), player.clone().unwrap_or("spotify".into())), fact("other", "play music", "")],
        ParsedIntent::FileAction { verb, object, folder, dest } => vec![of_file(verb, object, folder.as_deref().unwrap_or_default(), dest.as_deref().unwrap_or_default())],
        ParsedIntent::TimedPower { cmd: crate::power_timer::Cmd::Set { kind, when: Some(when) } } => {
            let hour = when.at_min.filter(|m| m % 60 == 0).map(|m| number(u32::from(m) / 60));
            vec![fact("other", format!("{kind} at {}", hour.unwrap_or(format!("{when:?}"))), "")]
        }
        ParsedIntent::VoiceReminders { cmd: crate::voice_reminders::Cmd::Timer { seconds, label } } => vec![fact("other", format!("timer {} minutes {label}", number(seconds / 60)), "")],
        ParsedIntent::VoiceReminders { cmd: crate::voice_reminders::Cmd::Remind { task, .. } } => vec![fact("other", format!("remind {task}"), "")],
        other => vec![fact("command", format!("{} {other:?}", intent_to_label(other)).replace(['{', '}', '"', ':', ',', '(', ')', '_', '\\', '[', ']'], " "), "")],
    }
}

fn number(n: u32) -> String {
    ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"].get(n as usize).map_or(n.to_string(), |w| w.to_string())
}

/// The file command, part by part: "ideas.txt in documents" is not the name "ideas.txt".
fn of_file(verb: &str, object: &str, folder: &str, dest: &str) -> Fact {
    let what = object.split(' ').filter(|w| !matches!(*w, "file" | "folder")).collect::<Vec<_>>().join(" ");
    if object.split(' ').any(|w| matches!(w, "latest" | "newest" | "last" | "most")) {
        // No folder said: Downloads (`action_kernel::voice::handle`).
        return fact("other", format!("{verb} {object} {} {dest}", if folder.is_empty() { "downloads" } else { folder }), "");
    }
    match verb {
        "create_folder" => fact("folder", object, folder),
        "rename" | "move" | "copy" => fact(verb, format!("{what}={dest}"), ""),
        "delete" => fact("gone", what, ""),
        "list" => fact("open", folder, ""),
        _ => fact("open", what, ""),
    }
}

struct Got {
    facts: Vec<Fact>,
    /// It says that it did not understand all of it, or asks.
    open: bool,
    /// Which way it went.
    way: &'static str,
}

/// The way of `orchestrator.rs`, with larger tasks switched on.
fn heard(said: &str) -> Got {
    if crate::task_run::tests::taken(said) {
        let (facts, open) = facts::of(said);
        return Got { facts, open, way: "larger task" };
    }
    let nothing = |way| Got { facts: vec![], open: true, way };
    let Some(parsed) = parse_deterministic(said) else { return nothing("nobody") };
    let mut row = said.to_string();
    if let Some(r) = crate::command_center::in_a_row(said) {
        row = r;
    } else if let (ParsedIntent::OpenApp { target }, Some((first, rest))) = (&parsed.intent, crate::early_turn::open_then(said)) {
        if crate::app_registry::lookup_strict(target).is_none() {
            if let Some(text) = crate::early_turn::text_to_type(&rest) {
                return Got { facts: vec![fact("open", &first, ""), fact("text", text, first)], open: false, way: "open and type" };
            }
            row = format!("open {first} then {rest}");
        }
    }
    if let Some(plan) = crate::command_center::build_plan(&row, "") {
        return Got { facts: plan.steps.iter().flat_map(|s| of_command(&s.intent)).collect(), open: false, way: "commands" };
    }
    if crate::command_center::split_compound(&row).len() > 1 {
        return nothing("refused as a whole");
    }
    match &parsed.intent {
        // "Format the usb drive": it refuses, and says so.
        ParsedIntent::FileAction { object, .. } if object == "everything" => nothing("refused"),
        ParsedIntent::NeedMoreInfo { .. } | ParsedIntent::Greeting { .. } => nothing("asks back"),
        one => Got { facts: of_command(one), open: false, way: "one command" },
    }
}

/// A word may be longer on one side: "download" and "downloads", "irfan" and "irfan.txt".
fn alike(a: &str, b: &str) -> bool {
    a == b || a.len().min(b.len()) > 3 && (a.starts_with(b) || b.starts_with(a))
}

/// Two words for one thing.
fn one_word(text: &str) -> Vec<String> {
    let same = |w: String| match w.as_str() {
        "latest" | "last" | "recent" => "newest".into(),
        "buy" => "pay".into(),
        "find" | "show" => "open".into(),
        _ => w,
    };
    plain(text).into_iter().map(same).collect()
}

fn all_in(few: &[String], many: &[String]) -> bool {
    !few.is_empty() && few.iter().all(|f| many.iter().any(|m| alike(f, m)))
}

/// `want`: from the answer. `place`, `before`: where it goes, when it does not say so itself.
fn same(want: &Fact, want_place: &str, got: &Fact, got_place: &str) -> bool {
    if got.kind == "command" {
        let name: Vec<String> = match want.kind.as_str() {
            "volume" | "mute" | "brightness" | "on" | "off" => vec![want.kind.clone()],
            "power" | "other" => vec![],
            _ => return false,
        };
        let has = one_word(&got.value);
        return (name.is_empty() || all_in(&name, &has)) && (want.value.is_empty() || all_in(&one_word(&want.value), &has));
    }
    if want.kind != got.kind {
        return false;
    }
    let place = |p: &str| {
        let (a, b) = (plain(want_place), plain(p));
        a.is_empty() && b.is_empty() || all_in(&a, &b) || all_in(&b, &a)
    };
    let (w, g) = (words(&want.value), words(&got.value));
    match want.kind.as_str() {
        "text" | "search" => {
            // A program that was said is a place, anything else belongs to the words. The screen decides, and rightly.
            let plain_words = plain(&want.value);
            let other = got.or.as_ref().is_some_and(|all| plain(all) == plain_words && plain(&got.place).iter().any(|p| plain_words.contains(p)));
            other || plain(&got.value) == plain_words && (place(got_place) || want_place.is_empty())
        }
        "field" => {
            let pair = |v: &str| v.split_once('=').map(|(l, t)| (words(l), words(t))).unwrap_or_default();
            let ((wl, wt), (gl, gt)) = (pair(&want.value), pair(&got.value));
            (all_in(&wl, &gl) || all_in(&gl, &wl)) && wt == gt && (place(got_place) || want_place.is_empty() || got_place.is_empty())
        }
        "save" => (w.is_empty() && g.is_empty() || all_in(&w, &g) && all_in(&g, &w)) && plain(&want.place) == plain(&got.place),
        // "Harleen on Slack": the program may be named with the person.
        "send" => all_in(&w, &g) && g.iter().all(|x| w.iter().any(|y| alike(x, y)) || words(got_place).contains(x)) && place(got_place) || w == ["form"] && (g.is_empty() || g == ["form"]),
        "other" => all_in(&one_word(&want.value), &one_word(&got.value)),
        "rename" | "move" | "copy" => {
            let pair = |v: &str| v.split_once('=').map(|(l, t)| (plain(l), plain(t))).unwrap_or_default();
            let ((wl, wt), (gl, gt)) = (pair(&want.value), pair(&got.value));
            all_in(&wl, &gl) && all_in(&gl, &wl) && all_in(&wt, &gt) && all_in(&gt, &wt)
        }
        "power" => all_in(&w, &g) && g.len() == w.len(),
        "add" | "sum" | "tab" | "press" | "style" => w == g && (want_place.is_empty() || got_place.is_empty() || place(got_place)),
        "folder" => w == g && (plain(&want.place).is_empty() || place(&got.place)),
        // The program of a switch or a row may stay unsaid.
        "on" | "off" | "gone" => all_in(&plain(&want.value), &plain(&got.value)) && all_in(&plain(&got.value), &plain(&want.value)) && (want_place.is_empty() || got.place.is_empty() || place(&got.place)),
        _ => all_in(&plain(&want.value), &plain(&got.value)) && all_in(&plain(&got.value), &plain(&want.value)),
    }
}

/// Every fact with the place it has: its own, or the one that was named last.
fn placed(facts: &[Fact]) -> Vec<(&Fact, String)> {
    let mut last = String::new();
    facts.iter().map(|f| {
        if f.kind == "open" {
            last.clone_from(&f.value);
        } else if !f.place.is_empty() && !matches!(f.kind.as_str(), "save" | "folder") && f.or.is_none() {
            last.clone_from(&f.place);
        }
        let own = if f.place.is_empty() { last.clone() } else { f.place.clone() };
        (f, own)
    }).collect()
}

fn score(want: &[Fact], got: &Got) -> (Score, String) {
    let (want, have) = (placed(want), placed(&got.facts));
    let mut left: Vec<usize> = (0..want.len()).collect();
    let mut extra = Vec::new();
    for (g, gp) in &have {
        // One command can be several facts of the answer ("turn on dark mode and …" stays one only when it is).
        match left.iter().position(|&i| same(want[i].0, &want[i].1, g, gp)) {
            Some(k) => {
                left.remove(k);
            }
            None => extra.push(*g),
        }
    }
    let near = |a: &str, b: &str| { let (a, b) = (plain(a), plain(b)); all_in(&a, &b) || all_in(&b, &a) };
    // A program is opened anyway when something is done in it, and the calculator for a sum.
    extra.retain(|e| !(e.kind == "open" && (want.iter().any(|(f, p)| near(p, &e.value) || f.kind == "sum" && e.value.starts_with("calc") || (f.kind == "field" || near(&f.value, "form")) && near("form", &e.value)))));
    left.retain(|&i| !(want[i].0.kind == "open" && have.iter().any(|(f, p)| f.kind != "open" && near(p, &want[i].0.value))));
    let missing: Vec<&Fact> = left.iter().map(|&i| want[i].0).collect();
    let show = |f: &[&Fact]| f.iter().map(|f| format!("{}:{}{}{}", f.kind, f.value, if f.place.is_empty() { "" } else { "@" }, f.place)).collect::<Vec<_>>().join("; ");
    let all: Vec<&Fact> = got.facts.iter().collect();
    let why = format!("[{}] too much: {} | missing: {} | read: {}", got.way, show(&extra), show(&missing), show(&all));
    let score = if !extra.is_empty() {
        Score::Wrong
    } else if got.open {
        Score::NotUnderstood
    } else if missing.is_empty() {
        Score::Right
    } else {
        Score::Wrong
    };
    (score, why)
}

type Sums = BTreeMap<(&'static str, Score), usize>;

fn count(text: &str) -> (Sums, Vec<String>) {
    let (mut sums, mut lines) = (Sums::new(), Vec::new());
    for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (said, want) = gold(line);
        let got = heard(&said);
        let (s, why) = score(&want, &got);
        *sums.entry((got.way, s)).or_default() += 1;
        lines.push(format!("{s:?}\t{said}\t{why}"));
    }
    (sums, lines)
}

fn report(name: &str, text: &str) -> [usize; 3] {
    let (sums, lines) = count(text);
    assert_eq!((sums.clone(), lines.clone()), count(text), "the same sentences, another number");
    let n = |s| sums.iter().filter(|((_, x), _)| *x == s).map(|(_, n)| n).sum::<usize>();
    let all = lines.len().max(1);
    let [right, not, wrong] = [n(Score::Right), n(Score::NotUnderstood), n(Score::Wrong)];
    println!("SCORE {name}: {all} sentences | right {right} ({} %) | not understood {not} ({} %) | wrong {wrong} ({} %)", right * 100 / all, not * 100 / all, wrong * 100 / all);
    for way in sums.keys().map(|(w, _)| *w).collect::<std::collections::BTreeSet<_>>() {
        let n = |s| sums.get(&(way, s)).copied().unwrap_or(0);
        println!("SCORE   {way}: right {} | not understood {} | wrong {}", n(Score::Right), n(Score::NotUnderstood), n(Score::Wrong));
    }
    if std::env::var("NEXUS_SCORE_SHOW").is_ok() {
        println!("{}", lines.join("\n"));
    }
    [right, not, wrong]
}

#[test]
fn larger_tasks_are_read_as_well_as_before() {
    let [right, _, wrong] = report("open", include_str!("../tests/fixtures/larger_tasks/open.txt"));
    // Counted on 2027-01-02, before anything was repaired for these sentences. Better numbers are written here, worse ones never.
    assert!(right >= 41 && wrong <= 30, "right {right}, wrong {wrong}");
}

/// Only for step 6 of the plan. Whoever runs it earlier has no fresh number left.
#[test]
#[ignore]
fn the_closed_set() {
    assert!(std::env::var("NEXUS_CLOSED_SET").is_ok(), "closed until step 6 of docs/features/324");
    report("closed", include_str!("../tests/fixtures/larger_tasks/closed.txt"));
}

#[test]
fn everyday_talk_starts_no_larger_task() {
    let all: Vec<&str> = include_str!("../tests/fixtures/larger_tasks/talk.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let tasks: Vec<&&str> = all.iter().filter(|s| crate::task_run::tests::taken(s)).collect();
    let commands: Vec<&&str> = all.iter().filter(|s| !crate::task_run::tests::taken(s) && parse_deterministic(s).is_some()).collect();
    println!("SCORE talk: {} sentences | a larger task {} {tasks:?} | another command {} {commands:?}", all.len(), tasks.len(), commands.len());
    // "Write your name on the form and give it to the lady." One more is one too many.
    assert!(tasks.len() <= 1, "{tasks:?}");
}

/// The counter itself: what is wrong has to count as wrong.
#[test]
fn the_counter_counts_rightly() {
    let check = |line: &str, got: &[Fact], open: bool| score(&gold(line).1, &Got { facts: got.to_vec(), open, way: "test" }).0;
    let line = "open notepad and write milk, save it as list => open:notepad; text:milk@notepad; save:list";
    let (app, milk, list) = (fact("open", "notepad", ""), fact("text", "milk", ""), fact("save", "list.txt", ""));
    let all = [app.clone(), milk.clone(), list.clone()];
    assert_eq!(check(line, &all, false), Score::Right);
    // A missing step is wrong when nothing is said about it, and honest when it is.
    assert_eq!(check(line, &all[..2], false), Score::Wrong);
    assert_eq!(check(line, &all[..2], true), Score::NotUnderstood);
    // A wrong word, a wrong program, a wrong name, something nobody asked for.
    assert_eq!(check(line, &[app.clone(), fact("text", "milk and eggs", ""), list.clone()], false), Score::Wrong);
    assert_eq!(check(line, &[fact("open", "word", ""), milk.clone(), list.clone()], false), Score::Wrong);
    assert_eq!(check(line, &[app.clone(), milk.clone(), fact("save", "milk", "")], false), Score::Wrong);
    assert_eq!(check(line, &[app.clone(), milk.clone(), list.clone(), fact("send", "ann", "slack")], false), Score::Wrong);
    // Also when NEXUS says that something else was not understood.
    assert_eq!(check(line, &[app, fact("text", "eggs", "")], true), Score::Wrong);
    assert_eq!(check("tell Ann on slack hi => text:hi@slack; send:ann@slack", &[fact("text", "hi", "slack"), fact("send", "ben", "slack")], false), Score::Wrong);
    assert_eq!(check("undo that => other:undo", &[fact("open", "undo", "")], false), Score::Wrong);
    assert_eq!(check("undo that => other:undo", &[], true), Score::NotUnderstood);
    assert_eq!(check("x => field:to=ann@example.com; send:ann@example.com", &[fact("field", "to=ann@example.com", ""), fact("send", "ann@example.com", "")], false), Score::Right);
    assert_eq!(check("x => volume:30", &[fact("command", "volume NluResult to 30", "")], false), Score::Right);
    assert_eq!(check("x => volume:30", &[fact("command", "volume NluResult to 20", "")], false), Score::Wrong);
    let rename = "x => rename:notes.txt=ideas.txt";
    assert_eq!(check(rename, &[of_file("rename", "notes.txt", "documents", "ideas.txt")], false), Score::Right);
    assert_eq!(check(rename, &[of_file("rename", "notes.txt", "", "ideas.txt in documents")], false), Score::Wrong);
    assert_eq!(check("x => move:a.txt=documents; move:b.txt=documents", &[of_file("move", "a.txt and b.txt", "desktop", "documents")], false), Score::Wrong);
    assert_eq!(check("x => close:chrome; close:notepad", &[fact("close", "chrome and notepad", "")], false), Score::Wrong);
}
