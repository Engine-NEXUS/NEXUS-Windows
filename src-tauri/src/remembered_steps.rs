//! Steps that worked are remembered, per app: the same request in the same app runs them again without asking a model.
//!
//! Copied from bungeejump (`yemcube/bungeejump` at `bec5979`, `crates/bj-exec/src/memory.rs`, and from `lib.rs`
//! `points_at_something` and `is_canvas`; Apache-2.0; see THIRD_PARTY_NOTICES.md). Modified by NEXUS: steps are the lines
//! of `ghost_lines`, so every replay passes the same refusals as a fresh plan; the file is sealed with NEXUS's memory key
//! and rewritten as a whole, so forgotten steps are really gone; at most 200 requests; "forget those steps" by voice.
//!
//! Remembered only when the plan ran to its end, every step was confirmed, and the request does not write something or
//! point at something ("make it bigger").

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::ghost_lines::{parse_line, Line, Parsed};
use crate::ghost_planner::{End, Report};
use crate::memcore::crypto::{self, Key};

/// The intent label; the slots are a `Cmd`.
pub(crate) const LABEL: &str = "system_remembered_steps";
const LIMIT: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Program {
    pub app: String,
    pub intent: String,
    norm: String,
    pub steps: Vec<String>,
    pub done: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub(crate) enum Cmd {
    Count,
    ForgetLast,
    ForgetAll,
}

/// The request whose steps were saved or replayed last, for "forget those steps".
static LAST: Lazy<Mutex<Option<(String, String)>>> = Lazy::new(|| Mutex::new(None));
/// One reader or writer of the file at a time.
static FILE: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

const STOP: &[&str] = &[
    "a", "an", "the", "in", "on", "of", "to", "and", "it", "as", "here", "this", "that", "with", "for", "into", "my",
    "please", "then",
];

/// Writing requests ("draft an email", "reply to ..."): their text differs every time, so they are never replayed.
fn is_writing(intent: &str) -> bool {
    const VERBS: &[&str] = &["draft", "write", "compose", "reply", "respond", "email", "e-mail", "message", "text", "dictate"];
    let n = normalize(intent);
    n.split(|c: char| !c.is_alphanumeric() && c != '-').take(4).any(|w| VERBS.contains(&w))
}

/// Does the request point at something on the screen or from just before ("align that", "make it bigger", "again")?
fn points_at_something(intent: &str) -> bool {
    let i = format!(" {} ", intent.to_lowercase().replace(['.', ',', '!', '?'], " "));
    [" that ", " it ", " this ", " these ", " those ", " them ", " again ", " still ", " the same ", " selected ", " selection "]
        .iter()
        .any(|w| i.contains(w))
}

/// Drawing apps: what is selected, and where, changes every time.
fn is_canvas(app: &str, title: &str) -> bool {
    const APPS: &[&str] = &[
        "figma", "mspaint", "photoshop", "illustrator", "canva", "miro", "blender", "krita", "inkscape", "gimp", "excalidraw",
        "affinity", "clipstudiopaint", "obs64", "resolve",
    ];
    const TITLES: &[&str] = &[
        "figma", "excalidraw", "miro", "canva", "tldraw", "google maps", "whiteboard", "draw.io", "diagrams.net", "photopea",
    ];
    let (a, t) = (app.to_lowercase(), title.to_lowercase());
    APPS.iter().any(|x| a.contains(x)) || TITLES.iter().any(|x| t.contains(x))
}

/// The request without the call, politeness, punctuation and case.
fn normalize(intent: &str) -> String {
    let s = intent.replace(',', " ").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let mut s = s.trim_end_matches(['.', '!', '?']);
    for p in ["nexus ", "please ", "can you ", "could you "] {
        s = s.strip_prefix(p).unwrap_or(s);
    }
    s.strip_suffix(" please").unwrap_or(s).trim().to_string()
}

fn words(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !STOP.contains(w))
        .map(String::from)
        .collect()
}

/// May this request, in this window, be answered from memory or be put into it?
pub(crate) fn may_replay(intent: &str, app: &str, title: &str) -> bool {
    !app.trim().is_empty() && !is_writing(intent) && !points_at_something(intent) && !is_canvas(app, title)
}

pub(crate) struct Store {
    path: PathBuf,
    key: Key,
    programs: Vec<Program>,
}

impl Store {
    /// `None` without a key: steps can hold typed words, so they are never written in the clear.
    pub fn open(dir: &Path) -> Option<Store> {
        Some(Self::with_key(dir, crypto::process_key()?))
    }

    fn with_key(dir: &Path, key: Key) -> Store {
        let path = dir.join("ghost").join("remembered_steps.bin");
        let programs = std::fs::read(&path)
            .ok()
            .and_then(|b| crypto::open(&key, &b))
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Store { path, key, programs }
    }

    fn save(&self) -> Result<(), String> {
        let bytes = serde_json::to_vec(&self.programs).map_err(|e| e.to_string())?;
        let sealed = crypto::seal(&self.key, &bytes).ok_or("the steps could not be sealed")?;
        std::fs::create_dir_all(self.path.parent().ok_or("no folder")?).map_err(|e| e.to_string())?;
        let temp = self.path.with_extension("tmp");
        std::fs::write(&temp, sealed).and_then(|_| std::fs::rename(&temp, &self.path)).map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            e.to_string()
        })
    }

    fn is(p: &Program, app: &str, norm: &str) -> bool {
        p.app.eq_ignore_ascii_case(app) && p.norm == norm
    }

    /// The steps that worked for exactly this request in this app.
    pub fn exact(&self, app: &str, intent: &str) -> Option<&Program> {
        let n = normalize(intent);
        self.programs.iter().rev().find(|p| Self::is(p, app, &n))
    }

    fn knows(&self, intent: &str) -> bool {
        let n = normalize(intent);
        self.programs.iter().any(|p| p.norm == n)
    }

    fn forget(&mut self, app: &str, intent: &str) -> Result<bool, String> {
        let (n, before) = (normalize(intent), self.programs.len());
        self.programs.retain(|p| !Self::is(p, app, &n));
        if self.programs.len() == before {
            return Ok(false);
        }
        self.save().map(|_| true)
    }

    fn add(&mut self, app: &str, intent: &str, steps: Vec<String>, done: &str) -> Result<(), String> {
        let norm = normalize(intent);
        self.programs.retain(|p| !Self::is(p, app, &norm));
        self.programs.push(Program { app: app.into(), intent: intent.trim().into(), norm, steps, done: done.into() });
        let extra = self.programs.len().saturating_sub(LIMIT);
        self.programs.drain(..extra);
        self.save()
    }

    /// Up to three similar requests that worked in this app, for the planner. Typed text is masked.
    pub fn hints(&self, app: &str, intent: &str) -> Vec<String> {
        let want = words(intent);
        let mut scored: Vec<(f64, &Program)> = self
            .programs
            .iter()
            .filter(|p| p.app.eq_ignore_ascii_case(app))
            .filter_map(|p| {
                let have = words(&p.intent);
                let j = want.intersection(&have).count() as f64 / want.union(&have).count().max(1) as f64;
                (j >= 0.2).then_some((j, p))
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored
            .into_iter()
            .take(3)
            .map(|(_, p)| {
                let steps: Vec<String> = p.steps.iter().map(|s| if s.starts_with("type ") { "type \"<TEXT>\"".into() } else { s.clone() }).collect();
                format!("\"{}\": {}", p.intent, steps.join("; "))
            })
            .collect()
    }
}

/// What to keep of a finished plan: its steps, when it ran to its own "done" and every step was seen to work.
fn worth_keeping(report: &Report) -> Option<(Vec<String>, &str)> {
    let done = report.summary.as_deref()?;
    (report.end == End::Finished && report.all_confirmed && !report.actions.is_empty())
        .then(|| (report.actions.iter().map(Line::text).collect(), done))
}

/// Remember a plan that worked. Blocking (one small file).
pub(crate) fn remember(dir: &Path, app: &str, title: &str, intent: &str, report: &Report) {
    let Some((steps, done)) = worth_keeping(report).filter(|_| may_replay(intent, app, title)) else { return };
    let _one = FILE.lock();
    let Some(mut store) = Store::open(dir) else { return };
    match store.add(app, intent, steps, done) {
        Ok(()) => {
            *LAST.lock() = Some((app.into(), intent.into()));
            tracing::info!("[STEPS] remembered {} step(s) for this request in {app}", report.actions.len());
        }
        Err(e) => tracing::warn!("[STEPS] not remembered: {e}"),
    }
}

/// Is there anything to replay for these words, in whatever app? Asked before the window is looked at. Blocking.
pub(crate) fn known(dir: &Path, intent: &str) -> bool {
    let _one = FILE.lock();
    dir.join("ghost").join("remembered_steps.bin").exists() && Store::open(dir).is_some_and(|s| s.knows(intent))
}

/// The remembered steps for this request in this window, ending with "done". `None` also when a step is no longer
/// allowed; the program is then forgotten. Blocking.
pub(crate) fn recall(dir: &Path, app: &str, title: &str, intent: &str) -> Option<Vec<Parsed>> {
    if !may_replay(intent, app, title) {
        return None;
    }
    let _one = FILE.lock();
    let mut store = Store::open(dir)?;
    let program = store.exact(app, intent)?.clone();
    let mut lines: Vec<Parsed> = program.steps.iter().filter_map(|s| parse_line(s)).collect();
    if lines.len() != program.steps.len() || lines.iter().any(|l| matches!(l, Parsed::Rejected { .. })) {
        let _ = store.forget(app, intent);
        return None;
    }
    *LAST.lock() = Some((app.into(), intent.into()));
    lines.push(Parsed::Line(Line::Done { summary: program.done }));
    Some(lines)
}

/// The steps no longer fit: never try them again. Blocking.
pub(crate) fn forget(dir: &Path, app: &str, intent: &str) {
    let _one = FILE.lock();
    if let Some(Err(e)) = Store::open(dir).map(|mut s| s.forget(app, intent)) {
        tracing::warn!("[STEPS] not forgotten: {e}");
    }
}

/// Blocking.
pub(crate) fn hints(dir: &Path, app: &str, intent: &str) -> Vec<String> {
    let _one = FILE.lock();
    Store::open(dir).map(|s| s.hints(app, intent)).unwrap_or_default()
}

/// "Forget those steps", "forget all the steps you learned", "what steps do you remember".
pub(crate) fn parse(text: &str) -> Option<Cmd> {
    let n = normalize(text);
    let w: Vec<&str> = n.split(' ').collect();
    // what was learned, by the names other assistants have for it
    if matches!(w.as_slice(), ["forget", "that" | "this" | "the", "shortcut" | "skill" | "trick" | "macro"] | ["forget", "that" | "this" | "the", "last", "shortcut" | "skill" | "trick" | "macro"]) {
        return Some(Cmd::ForgetLast);
    }
    if !w.contains(&"steps") || w.len() > 9 {
        return None;
    }
    if matches!(w[0], "forget" | "delete") {
        let known = |x: &&str| {
            ["forget", "delete", "all", "the", "those", "these", "steps", "you", "learned", "learnt", "remembered", "remember", "every", "your", "of", "have"]
                .contains(x)
        };
        if !w.iter().all(|x| known(x)) {
            return None;
        }
        return Some(if w.iter().any(|x| ["all", "every", "your", "learned", "learnt", "remembered", "remember"].contains(x)) {
            Cmd::ForgetAll
        } else {
            Cmd::ForgetLast
        });
    }
    (matches!(w[0], "what" | "which" | "how") && w.contains(&"you") && w.iter().any(|x| ["remember", "remembered", "learned", "learnt"].contains(x)))
        .then_some(Cmd::Count)
}

/// Carry out a voice command. Blocking.
pub(crate) fn run(dir: &Path, cmd: Cmd) -> String {
    let _one = FILE.lock();
    match Store::open(dir) {
        Some(mut store) => run_in(&mut store, cmd, &mut LAST.lock()),
        None => "I can't open my remembered steps, sir.".into(),
    }
}

fn run_in(store: &mut Store, cmd: Cmd, last: &mut Option<(String, String)>) -> String {
    let n = store.programs.len();
    let tasks = |n: usize| if n == 1 { "1 task".to_string() } else { format!("{n} tasks") };
    match cmd {
        Cmd::Count if n == 0 => "I don't remember the steps of any task yet, sir.".into(),
        Cmd::Count => {
            let names: Vec<String> = store.programs.iter().rev().take(3).map(|p| normalize(&p.intent)).collect();
            format!("I remember the steps of {}, sir. The latest: {}.", tasks(n), names.join("; "))
        }
        Cmd::ForgetAll if n == 0 => "There are no remembered steps, sir.".into(),
        Cmd::ForgetAll => {
            store.programs.clear();
            *last = None;
            match store.save() {
                Ok(()) => format!("I've forgotten the steps of {}, sir.", tasks(n)),
                Err(_) => "I couldn't delete the remembered steps, sir.".into(),
            }
        }
        Cmd::ForgetLast => match last.take() {
            Some((app, intent)) => match store.forget(&app, &intent) {
                Ok(true) => format!("I've forgotten the steps for \"{}\", sir.", normalize(&intent)),
                Ok(false) => "Those steps are already forgotten, sir.".into(),
                Err(_) => "I couldn't delete those steps, sir.".into(),
            },
            None => "I haven't used any remembered steps since I started, sir.".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(dir: &Path) -> Store {
        Store::with_key(dir, [7u8; 32])
    }

    fn report(lines: &[&str], confirmed: bool) -> Report {
        let actions = lines.iter().map(|l| match parse_line(l) { Some(Parsed::Line(l)) => l, o => panic!("{o:?}") }).collect();
        Report { actions, end: End::Finished, summary: Some("Opened the downloads".into()), first_action_ms: None, all_confirmed: confirmed }
    }

    #[test]
    fn writing_and_pointing_requests_are_never_replayed() {
        for t in ["draft an email", "Write a message to Ravi", "reply to this", "make it bigger", "click that", "do the same again"] {
            assert!(!may_replay(t, "msedge.exe", "Inbox"), "{t}");
        }
        for t in ["open the downloads folder in explorer", "switch to the drafts tab and scroll down"] {
            assert!(may_replay(t, "msedge.exe", "Inbox"), "{t}");
            assert!(!may_replay(t, "Figma.exe", "Home"), "{t}");
            assert!(!may_replay(t, "msedge.exe", "Plan - Excalidraw"), "{t}");
            assert!(!may_replay(t, "", ""), "an unknown app has no memory");
        }
    }

    #[test]
    fn only_a_whole_plan_with_every_step_confirmed_is_kept() {
        let steps = ["open \"Notepad\"", "press new_tab"];
        assert_eq!(worth_keeping(&report(&steps, true)).unwrap().0, steps);
        assert!(worth_keeping(&report(&steps, false)).is_none(), "a step was not confirmed");
        assert!(worth_keeping(&report(&[], true)).is_none());
        assert!(worth_keeping(&Report { summary: None, ..report(&steps, true) }).is_none(), "the plan was cut off");
        assert!(worth_keeping(&Report { end: End::Stopped, ..report(&steps, true) }).is_none());
    }

    #[test]
    fn steps_survive_a_restart_sealed_and_are_gone_when_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let steps = vec!["open \"Notepad\"".to_string(), "type \"my secret words\"".to_string()];
        store(dir.path()).add("Explorer.exe", "Open my notes, please.", steps.clone(), "Done").unwrap();
        let raw = std::fs::read(dir.path().join("ghost/remembered_steps.bin")).unwrap();
        assert!(!raw.windows(6).any(|w| w == b"secret"), "not readable on disk");

        let mut s = store(dir.path());
        assert_eq!(s.exact("explorer.exe", "nexus, open my notes").unwrap().steps, steps);
        assert!(s.exact("msedge.exe", "open my notes").is_none(), "another app");
        assert!(s.exact("explorer.exe", "open my old notes").is_none(), "other words");
        let hint = &s.hints("explorer.exe", "open the notes and scroll")[0];
        assert!(hint.contains("<TEXT>") && !hint.contains("secret"), "{hint}");

        assert_eq!(s.forget("explorer.exe", "open my notes"), Ok(true));
        assert!(store(dir.path()).programs.is_empty());
        assert!(Store::with_key(dir.path(), [8u8; 32]).programs.is_empty(), "another key reads nothing");
    }

    #[test]
    fn the_newest_plan_replaces_the_old_one_and_the_list_is_limited() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = store(dir.path());
        s.add("a.exe", "open one", vec!["press new_tab".into()], "x").unwrap();
        s.add("a.exe", "Open one.", vec!["press close_tab".into()], "x").unwrap();
        assert_eq!((s.programs.len(), s.exact("a.exe", "open one").unwrap().steps[0].as_str()), (1, "press close_tab"));
        for i in 0..LIMIT {
            s.add("a.exe", &format!("open page {i}"), vec!["press new_tab".into()], "x").unwrap();
        }
        assert_eq!(s.programs.len(), LIMIT);
        assert!(s.exact("a.exe", "open one").is_none(), "the oldest goes first");
    }

    #[test]
    fn steps_are_forgotten_by_voice() {
        assert_eq!(parse("Forget those steps."), Some(Cmd::ForgetLast));
        assert_eq!(parse("nexus, forget the steps"), Some(Cmd::ForgetLast));
        assert_eq!(parse("forget all the steps you learned"), Some(Cmd::ForgetAll));
        assert_eq!(parse("What steps do you remember?"), Some(Cmd::Count));
        for t in ["forget that", "forget the steps for the cake recipe", "what are the steps to bake bread", "show me the steps", "forget everything"] {
            assert_eq!(parse(t), None, "{t}");
        }
        let dir = tempfile::tempdir().unwrap();
        let mut s = store(dir.path());
        let mut last = None;
        assert!(run_in(&mut s, Cmd::Count, &mut last).contains("any task yet"));
        s.add("a.exe", "open one", vec!["press new_tab".into()], "x").unwrap();
        s.add("a.exe", "open two", vec!["press new_tab".into()], "x").unwrap();
        assert!(run_in(&mut s, Cmd::Count, &mut last).contains("2 tasks"));
        last = Some(("a.exe".into(), "open two".into()));
        assert!(run_in(&mut s, Cmd::ForgetLast, &mut last).contains("open two"));
        assert_eq!(last, None);
        assert!(run_in(&mut s, Cmd::ForgetAll, &mut last).contains("1 task,"));
        assert!(store(dir.path()).programs.is_empty());
    }
}
