//! "Close it", "close everything", "close the others", "put Chrome in the top right corner", "undo that", "open it
//! again", "do it again": commands about the window in front and about what NEXUS did last.
//!
//! Copied from bungeejump (`yemcube/bungeejump` at `bec5979`, Apache-2.0; see THIRD_PARTY_NOTICES.md): the phrase
//! patterns (`crates/bj-exec/src/reflex.rs`), the list of earlier requests with their ways back
//! (`crates/bj-exec/src/undo.rs`) and how a way back is taken (`crates/bj-exec/src/lib.rs`, `apply_back`). Modified by
//! NEXUS: phrases that mean something else here are left out, windows go through `window_tile` and `power_close`, apps are
//! started again through the saved-session code, and a result is only claimed when it was seen.
//!
//! In memory only: the last few requests of this run.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::memcore::restore::Item;
use crate::window_tile::{list_top_windows, PlaceResult, RealTileEnv, Rect, TileEnv, TopWin};

/// The intent label these commands travel under; the slots are a `Cmd`.
pub(crate) const LABEL: &str = "system_window_action";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub(crate) enum Cmd {
    /// The window in front ("close it").
    CloseTop,
    /// Every window of one app ("close all Chrome windows").
    CloseApp { app: String },
    /// Every window, or all but the one in front. Asks first.
    CloseAll { keep_top: bool },
    /// Move the window in front (or an app's) to a part of the screen.
    Place { app: Option<String>, place: String },
    Undo { times: u32 },
    /// The last thing that was closed or hidden.
    Reopen,
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("window action pattern")
}

const THING: &str = r"(?:things?|tasks?|steps?|actions?|changes?|ones?|requests?|commands?)";

static CLOSE_TOP: Lazy<Regex> = Lazy::new(|| {
    re(r"^close (?:it|this|that|this one|that one|the top one|the one on top|the one in front|whatever is on top|whatever's on top|what's on top|the top (?:window|app|application|program)|the front (?:window|app|application|program)|the (?:app|window|program) (?:on top|in front)|(?:this|that|the current|current|the active|the focused|active|focused) (?:app|application|program|window))$")
});
static CLOSE_ALL: Lazy<Regex> = Lazy::new(|| {
    re(r"^(?:close|quit) (?:everything|all|all of them|all (?:the |my |of the |of my )?(?:open )?(?:windows|apps|applications|programs)|every (?:window|app|program))(?: (?:that'?s?|which is|that are) open)?$")
});
static CLOSE_OTHERS: Lazy<Regex> = Lazy::new(|| {
    re(r"^(?:close|quit) (?:all )?(?:of )?(?:the )?(?:other|others|rest)(?: (?:windows|apps|applications|programs|ones))?$|^(?:close|quit) (?:everything|all|all (?:the )?windows) (?:else|(?:except|but) (?:for )?(?:this|this one|this window|this app|the top one))$")
});
static CLOSE_APP_ALL: Lazy<Regex> = Lazy::new(|| {
    re(r"^(?:close|quit) (?:all (?:of )?(?:the |my )?|every )([a-z0-9][a-z0-9 .+&'-]{0,30}?) windows?$|^(?:close|quit) (?:all (?:the )?windows of )([a-z0-9][a-z0-9 .+&'-]{0,30}?)$")
});
static PLACE_TO: Lazy<Regex> = Lazy::new(|| {
    re(r"^(?:move|put|snap|place|send|drag|throw) (?:(.+?) )?(?:to|on|into|in|at|onto|over to) (.+?)(?: (?:of|on) (?:the|my) (?:screen|monitor|display))?$")
});
static PLACE_BARE: Lazy<Regex> = Lazy::new(|| {
    re(r"^(?:snap|move|put) (?:(?:it|this|that|this window|the window) )?((?:top|bottom|upper|lower)?\s*(?:left|right|top|bottom|up|down))$")
});
static MAKE_SIZE: Lazy<Regex> = Lazy::new(|| {
    re(r"^(?:make|resize) (?:it|this|this window|the window|that) (?:to )?(?:a |one )?(quarter|half|third|full screen|fullscreen)(?: (?:of|the) (?:the )?(?:screen|size|monitor))*$")
});
static UNDO: Lazy<Regex> = Lazy::new(|| {
    re(&format!(
        r"^(?:undo|revert|reverse|take back)(?: (?:it|this|that|everything|all that|that change|what you (?:just )?did|the last {THING}|(?:the )?last (\w+) {THING}|(twice|two times|three times|(\w+) times)))?(?: again)?$|^take that back$"
    ))
});
static REOPEN: Lazy<Regex> = Lazy::new(|| {
    re(r"^restore (?:the (?:one|window|app) i (?:just )?closed|what (?:i|you) (?:just )?closed)$|^(?:re-?open|bring back|get back) (?:it|that|this|them|the (?:window|app|application|program)|the last (?:one|window|app)|the (?:one|window|app) (?:i|you) (?:just )?closed|what (?:i|you) (?:just )?closed)(?: again)?$|^(?:open|bring|get) (?:it|that|this|them|the (?:window|app|application|last one)) (?:again|back)(?: again)?$")
});
static AGAIN: Lazy<Regex> = Lazy::new(|| {
    re(&format!(r"^(?:(?:do|try) (?:it|that|this|the same(?: thing)?) again|once more|one more time|same again|repeat (?:the last {THING})|do the same(?: thing)?(?: again)?)$"))
});
static REDO: Lazy<Regex> = Lazy::new(|| re(r"^redo(?: (?:it|this|that|the last (?:one|thing|step)))?$"));

/// The part of the screen a phrase names ("the top left corner", "left half", "a quarter of the screen").
fn place_of(phrase: &str) -> Option<&'static str> {
    let p = phrase.replace('-', " ");
    let p = p.trim().trim_start_matches("the ").trim_start_matches("a ").trim();
    const VOCAB: &[&str] = &[
        "left", "right", "top", "bottom", "upper", "lower", "half", "quarter", "corner", "third", "center", "middle", "side",
        "part", "portion", "screen", "monitor", "display", "full", "whole", "entire", "of", "the", "my", "a", "one",
        "fullscreen", "hand",
    ];
    if p.split_whitespace().any(|w| !VOCAB.contains(&w)) {
        return None;
    }
    let has = |w: &str| p.split_whitespace().any(|x| x == w);
    if ["full screen", "fullscreen", "whole screen", "entire screen"].iter().any(|w| p.contains(w)) {
        return Some("full");
    }
    let (left, right) = (has("left"), has("right"));
    let (top, bottom) = (has("top") || has("upper"), has("bottom") || has("lower"));
    if has("third") {
        return Some(if left { "left-third" } else if right { "right-third" } else { "center-third" });
    }
    Some(match (top, bottom, left, right) {
        (true, _, true, _) => "top-left",
        (true, _, _, true) => "top-right",
        (_, true, true, _) => "bottom-left",
        (_, true, _, true) => "bottom-right",
        (_, _, true, _) => "left",
        (_, _, _, true) => "right",
        (true, ..) => "top",
        (_, true, ..) => "bottom",
        _ if has("quarter") || has("corner") => "quarter",
        _ if has("center") || has("middle") => "center",
        _ if has("half") => "left",
        _ => return None,
    })
}

/// "it", "this window" = the window in front; anything else is an app name.
fn window_words(app: &str) -> Option<String> {
    match app.trim().trim_start_matches("the ").trim_start_matches("my ").trim_end_matches(" window").trim_end_matches(" app").trim() {
        "" | "it" | "this" | "that" | "window" | "current" => None,
        a => Some(a.to_string()),
    }
}

fn times(word: &str) -> Option<u32> {
    Some(match word.trim_end_matches(" times") {
        "two" | "2" | "twice" => 2,
        "three" | "3" => 3,
        "four" | "4" => 4,
        "five" | "5" => 5,
        _ => return None,
    })
}

/// What the sentence asks for. "Undo" and "open it again" are only claimed when there is something of NEXUS's own to put
/// back; otherwise they keep their older meanings (the app's own undo, the last file action).
pub(crate) fn parse(text: &str) -> Option<Cmd> {
    let t = crate::desktop_keys::clean(text);
    let t = t.trim_start_matches("now ").trim();
    if CLOSE_OTHERS.is_match(t) {
        return Some(Cmd::CloseAll { keep_top: true });
    }
    if CLOSE_ALL.is_match(t) {
        return Some(Cmd::CloseAll { keep_top: false });
    }
    if CLOSE_TOP.is_match(t) {
        return Some(Cmd::CloseTop);
    }
    if let Some(c) = CLOSE_APP_ALL.captures(t) {
        let app = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().trim().to_string())?;
        if !matches!(app.as_str(), "other" | "open" | "the" | "my" | "browser" | "private") {
            return Some(Cmd::CloseApp { app });
        }
    }
    if let Some(c) = MAKE_SIZE.captures(t) {
        let place = match &c[1] {
            "quarter" => "quarter",
            "half" => "left",
            "third" => "center-third",
            _ => "full",
        };
        return Some(Cmd::Place { app: None, place: place.into() });
    }
    if let Some(c) = PLACE_BARE.captures(t) {
        let place = place_of(&c[1].replace("up", "top").replace("down", "bottom"))?;
        return Some(Cmd::Place { app: None, place: place.into() });
    }
    if let Some(c) = PLACE_TO.captures(t) {
        if let Some(place) = place_of(&c[2]) {
            let app = c.get(1).and_then(|m| window_words(m.as_str()));
            // "send the message to the right ..." is no window: only a short app name.
            if app.as_ref().is_none_or(|a| a.split_whitespace().count() <= 3 && !a.starts_with("a ")) {
                return Some(Cmd::Place { app, place: place.into() });
            }
        }
    }
    if let Some(c) = UNDO.captures(t) {
        let n = [c.get(1), c.get(2), c.get(3)].into_iter().flatten().find_map(|m| times(m.as_str())).unwrap_or(1);
        // A bare "undo" after something NEXUS cannot take back is the app's own undo, as before.
        return match last_change() {
            Some(Change::Tracked) => Some(Cmd::Undo { times: n }),
            Some(Change::Other) if t != "undo" => Some(Cmd::Undo { times: n }),
            _ => None,
        };
    }
    if REOPEN.is_match(t) && (can_reopen() || crate::action_kernel::voice::parse(t).is_none()) {
        return Some(Cmd::Reopen);
    }
    None
}

/// "Do it again" and "redo" are the earlier sentence said once more, so it takes the same way and the same questions.
pub(crate) enum Repeat {
    Say(String),
    Nothing,
}

pub(crate) fn repeats(text: &str) -> Option<Repeat> {
    let t = crate::desktop_keys::clean(text);
    if AGAIN.is_match(&t) {
        return Some(last_said().map_or(Repeat::Nothing, Repeat::Say));
    }
    // Nothing of ours was undone: "redo" stays the app's own.
    (REDO.is_match(&t)).then(take_redo).flatten().map(Repeat::Say)
}

// ─── What was done, and the way back ─────────────────────────────────

/// One way back from something a request did.
#[derive(Debug, Clone)]
pub(crate) enum Back {
    /// A window was closed: start the app again (a browser: its own "reopen closed window").
    Reopen { exe: String, name: String, item: Option<Item>, windows: usize },
    /// The window was minimized.
    Show { hwnd: isize },
    /// The window was moved or maximized.
    Placed { hwnd: isize, rect: Rect },
    /// An app was opened: these windows were already there.
    Opened { app: String, before: Vec<isize> },
    /// A key that reverses the change, in the same window.
    Key { hwnd: isize, chord: &'static str, reopens: bool },
    /// The volume before.
    Volume { percent: u32 },
}

impl Back {
    fn reopens(&self) -> bool {
        matches!(self, Back::Reopen { .. } | Back::Show { .. } | Back::Key { reopens: true, .. })
    }
}

/// What kind of thing the last request was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// Only answered something.
    None,
    /// A file action: it has its own undo.
    File,
    /// Did something that is not tracked here.
    Other,
    /// Did something with a way back.
    Tracked,
}

#[derive(Debug, Clone)]
struct Entry {
    said: String,
    change: Change,
    backs: Vec<Back>,
    at: Instant,
}

struct State {
    done: Vec<Entry>,
    /// Undone requests, newest last.
    undone: Vec<(String, Instant)>,
}

static STATE: Mutex<State> = Mutex::new(State { done: Vec::new(), undone: Vec::new() });
const KEEP: usize = 8;
/// "Undo that" and "do it again" mean a request of ours only this soon after it.
const UNDO_WINDOW: Duration = Duration::from_secs(5 * 60);
const REOPEN_WINDOW: Duration = Duration::from_secs(30 * 60);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A request is about to be carried out. What it changes is added by `add_back`.
pub(crate) fn note_request(said: &str, change: Change) {
    let mut s = state();
    if change != Change::None {
        s.undone.clear();
    }
    s.done.push(Entry { said: said.trim().to_string(), change, backs: Vec::new(), at: Instant::now() });
    while s.done.len() > KEEP {
        s.done.remove(0);
    }
}

pub(crate) fn add_back(back: Back) {
    if let Some(e) = state().done.last_mut() {
        e.change = Change::Tracked;
        e.backs.push(back);
    }
}

fn last_change() -> Option<Change> {
    state().done.iter().rev().find(|e| e.change != Change::None).filter(|e| e.at.elapsed() < UNDO_WINDOW).map(|e| e.change)
}

fn can_reopen() -> bool {
    state().done.iter().any(|e| e.at.elapsed() < REOPEN_WINDOW && e.backs.iter().any(Back::reopens))
}

fn last_said() -> Option<String> {
    state().done.last().filter(|e| e.at.elapsed() < UNDO_WINDOW).map(|e| e.said.clone())
}

/// The newest request that changed something, taken off the list and kept for "redo".
fn take_last() -> Option<Entry> {
    let mut s = state();
    let i = s.done.iter().rposition(|e| e.change != Change::None).filter(|i| s.done[*i].at.elapsed() < UNDO_WINDOW)?;
    let e = s.done.remove(i);
    if e.change == Change::Tracked {
        s.undone.push((e.said.clone(), Instant::now()));
    }
    Some(e)
}

/// The ways back of the newest request that closed or hid something. The request stays, without them.
fn take_reopen() -> Option<Vec<Back>> {
    let mut s = state();
    let i = s.done.iter().rposition(|e| e.at.elapsed() < REOPEN_WINDOW && e.backs.iter().any(Back::reopens))?;
    let (backs, rest) = std::mem::take(&mut s.done[i].backs).into_iter().partition(Back::reopens);
    s.done[i].backs = rest;
    if s.done[i].backs.is_empty() {
        s.done[i].change = Change::None;
    }
    Some(backs)
}

fn take_redo() -> Option<String> {
    let mut s = state();
    s.undone.last().filter(|(_, at)| at.elapsed() < UNDO_WINDOW)?;
    s.undone.pop().map(|(said, _)| said)
}

#[cfg(test)]
pub(crate) fn forget_all() {
    let mut s = state();
    s.done.clear();
    s.undone.clear();
}

// ─── Doing it ────────────────────────────────────────────────────────

/// A window named to the owner before it is closed. It is closed only if it is still that window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Named {
    pub hwnd: isize,
    pub exe: String,
}

pub(crate) enum Reply {
    Say(String),
    /// Asks first; a yes closes exactly these.
    Ask { question: String, windows: Vec<Named> },
}

fn is_browser(exe: &str) -> bool {
    matches!(exe, "chrome.exe" | "msedge.exe" | "brave.exe" | "firefox.exe" | "vivaldi.exe" | "opera.exe" | "arc.exe")
}

/// What to call a window: "Brave", "Notepad", for a folder or a Store app its title.
fn name_of(w: &TopWin) -> String {
    if matches!(w.exe.as_str(), "explorer.exe" | "applicationframehost.exe" | "") {
        let last = w.title.rsplit(" - ").next().unwrap_or(&w.title).trim();
        return last.chars().take(30).collect();
    }
    crate::memcore::resume::friendly_app(&w.exe)
}

fn names(wins: &[TopWin]) -> String {
    let mut out: Vec<String> = Vec::new();
    for w in wins {
        let n = name_of(w);
        if !out.contains(&n) {
            out.push(n);
        }
    }
    let more = out.len().saturating_sub(4);
    out.truncate(4);
    if more > 0 {
        out.push(format!("{more} more"));
    }
    match out.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The app window in front, or the topmost one when the desktop, the taskbar or NEXUS itself is in front.
fn top_window() -> Option<TopWin> {
    let wins = list_top_windows();
    let front = front_hwnd();
    wins.iter().find(|w| Some(w.hwnd) == front).or_else(|| wins.first()).cloned()
}

#[cfg(target_os = "windows")]
fn front_hwnd() -> Option<isize> {
    crate::desktop_native::foreground().map(|f| f.hwnd)
}
#[cfg(not(target_os = "windows"))]
fn front_hwnd() -> Option<isize> {
    None
}

pub(crate) fn windows_of(app: &str) -> Vec<TopWin> {
    let al = app.trim().to_lowercase();
    list_top_windows()
        .into_iter()
        .filter(|w| {
            let title = w.title.to_lowercase();
            w.exe.trim_end_matches(".exe") == al
                || name_of(w).to_lowercase() == al
                || title == al
                || title.ends_with(&format!("- {al}"))
                || title.ends_with(&format!("- google {al}"))
                || title.ends_with(&format!("- microsoft {al}"))
        })
        .collect()
}

/// How each closed window can be opened again. Read before closing: a program's files are only known while it runs.
fn ways_back(wins: &[TopWin]) -> Vec<Back> {
    let snap = wins
        .iter()
        .any(|w| !is_browser(&w.exe))
        .then(|| crate::memcore::session::capture("undo", chrono::Utc::now().timestamp(), wins.iter().any(|w| w.exe == "explorer.exe")));
    let mut seen: HashSet<String> = HashSet::new();
    wins.iter()
        .filter(|w| is_browser(&w.exe) || w.exe == "explorer.exe" || seen.insert(w.exe.clone()))
        .map(|w| {
            let name = name_of(w);
            let item = snap.as_ref().and_then(|s| {
                if w.exe == "explorer.exe" {
                    let folder = s.folders.iter().find(|f| f.rsplit(['\\', '/']).next().is_some_and(|n| w.title.starts_with(n)))?;
                    return Some(Item::Folder { path: folder.clone() });
                }
                s.apps.iter().find(|a| a.exe == w.exe).and_then(|a| crate::memcore::restore::item_for(a, &|p| std::path::Path::new(p).exists()))
            });
            let item = item.or_else(|| Some(Item::Packaged { label: name.clone() }));
            // One start brings an app back once, however many windows it had. A browser and Explorer have one entry each.
            let single = is_browser(&w.exe) || w.exe == "explorer.exe";
            let windows = if single { 1 } else { wins.iter().filter(|o| o.exe == w.exe).count() };
            Back::Reopen { exe: w.exe.clone(), name, item, windows }
        })
        .collect()
}

/// The way back of one window that is about to be closed.
pub(crate) fn way_back(w: &TopWin) -> Option<Back> {
    ways_back(std::slice::from_ref(w)).pop()
}

fn wait_until(ms: u64, seen: &dyn Fn() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if seen() {
            return true;
        }
        if start.elapsed() >= Duration::from_millis(ms) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

/// Ask the windows to close, like their X button. Returns those that are still open: they may be asking to save.
fn close(wins: &[TopWin]) -> Vec<TopWin> {
    let backs = ways_back(wins);
    for w in wins {
        crate::window_tile::ask_to_close(w);
    }
    let open = || wins.iter().filter(|w| RealTileEnv.exists(w.hwnd)).cloned().collect::<Vec<_>>();
    wait_until(if wins.len() > 1 { 4_000 } else { 2_000 }, &|| open().is_empty());
    let left = open();
    for b in backs {
        let gone = matches!(&b, Back::Reopen { exe, .. } if wins.iter().any(|w| &w.exe == exe && !left.iter().any(|l| l.hwnd == w.hwnd)));
        if gone {
            add_back(b);
        }
    }
    left
}

fn closed_line(asked: &[TopWin], left: &[TopWin]) -> String {
    if left.is_empty() {
        return if asked.len() == 1 {
            format!("Closed {}, sir.", names(asked))
        } else {
            format!("Closed {} windows, sir.", asked.len())
        };
    }
    let it = if left.len() == 1 { "It may be" } else { "They may be" };
    let open = format!("{} {} still open. {it} asking whether to save.", names(left), if left.len() == 1 { "is" } else { "are" });
    match asked.len() - left.len() {
        0 => format!("I asked, sir, but {open}"),
        n => format!("Closed {n} of {}, sir. {open}", asked.len()),
    }
}

/// The yes to "Shall I close these windows?".
pub(crate) fn close_named(windows: &[Named]) -> String {
    let wins: Vec<TopWin> =
        list_top_windows().into_iter().filter(|w| windows.iter().any(|n| n.hwnd == w.hwnd && n.exe == w.exe)).collect();
    if wins.is_empty() {
        return "They were already closed, sir.".into();
    }
    let left = close(&wins);
    closed_line(&wins, &left)
}

fn part(work: Rect, now: Rect, place: &str) -> Option<Rect> {
    let place = if place == "quarter" {
        // The corner nearest the window's middle.
        match ((now.left + now.right) / 2 < (work.left + work.right) / 2, (now.top + now.bottom) / 2 < (work.top + work.bottom) / 2) {
            (true, true) => "top-left",
            (false, true) => "top-right",
            (true, false) => "bottom-left",
            (false, false) => "bottom-right",
        }
    } else {
        place
    };
    let (w, h) = (work.width(), work.height());
    let (mx, my, third) = (work.left + w / 2, work.top + h / 2, w / 3);
    let r = |left, top, right, bottom| Some(Rect { left, top, right, bottom });
    match place {
        "full" => Some(work),
        "left" => r(work.left, work.top, mx, work.bottom),
        "right" => r(mx, work.top, work.right, work.bottom),
        "top" => r(work.left, work.top, work.right, my),
        "bottom" => r(work.left, my, work.right, work.bottom),
        "top-left" => r(work.left, work.top, mx, my),
        "top-right" => r(mx, work.top, work.right, my),
        "bottom-left" => r(work.left, my, mx, work.bottom),
        "bottom-right" => r(mx, my, work.right, work.bottom),
        "left-third" => r(work.left, work.top, work.left + third, work.bottom),
        "center-third" => r(work.left + third, work.top, work.left + 2 * third, work.bottom),
        "right-third" => r(work.left + 2 * third, work.top, work.right, work.bottom),
        "center" => {
            let (cw, ch) = ((w * 2 / 3).min(now.width()).max(w / 3), (h * 3 / 4).min(now.height()).max(h / 3));
            let (l, t) = (work.left + (w - cw) / 2, work.top + (h - ch) / 2);
            r(l, t, l + cw, t + ch)
        }
        _ => None,
    }
}

fn place(app: Option<&str>, place: &str) -> String {
    let win = match app {
        None => top_window(),
        Some(a) => windows_of(a).into_iter().next(),
    };
    let Some(win) = win else {
        return app.map_or("There's no app window open, sir.".into(), |a| format!("I don't see a {a} window, sir."));
    };
    let (Some(work), Some(now)) = (crate::window_tile::work_area_of(win.hwnd), crate::window_tile::visible_rect(win.hwnd)) else {
        return "I couldn't read where that window is, sir.".into();
    };
    let Some(target) = part(work, now, place) else { return "I don't know that part of the screen, sir.".into() };
    if RealTileEnv.elevated(win.hwnd) && !RealTileEnv.self_elevated() {
        return "That window runs as administrator, so I can't move it, sir.".into();
    }
    match RealTileEnv.place(win.hwnd, target) {
        PlaceResult::Placed => {
            add_back(Back::Placed { hwnd: win.hwnd, rect: now });
            if app.is_some() {
                bring_forward(win.hwnd);
            }
            "Done, sir.".into()
        }
        PlaceResult::SkippedGone => "That window is gone, sir.".into(),
        PlaceResult::Failed(_) => {
            // Moved, but it kept its own smallest size.
            add_back(Back::Placed { hwnd: win.hwnd, rect: now });
            format!("I moved {}, sir, but it can't get that small.", name_of(&win))
        }
        PlaceResult::SkippedElevated | PlaceResult::Unsupported => "I can't move that window, sir.".into(),
    }
}

#[cfg(target_os = "windows")]
fn bring_forward(hwnd: isize) -> bool {
    crate::live::commands::window::focus_window(windows::Win32::Foundation::HWND(hwnd))
}
#[cfg(not(target_os = "windows"))]
fn bring_forward(_hwnd: isize) -> bool {
    false
}

/// Press a chord in exactly this window.
fn press_in(hwnd: isize, chord: &str) -> Result<(), String> {
    if !bring_forward(hwnd) {
        return Err("I couldn't bring that window to the front, sir.".into());
    }
    let chord = crate::shortcuts::keys::parse_chord(chord).map_err(|e| e.to_string())?;
    crate::shortcuts::exec::send_events(&crate::shortcuts::keys::key_events(&chord)).map_err(|_| "Windows didn't take the keys, sir.".to_string())
}

fn hwnds() -> HashSet<isize> {
    list_top_windows().into_iter().map(|w| w.hwnd).collect()
}

/// Take one way back; says what was seen.
fn apply(back: &Back) -> Result<String, String> {
    match back {
        Back::Reopen { exe, name, item, windows } => {
            let before = list_top_windows();
            let known: HashSet<isize> = before.iter().map(|w| w.hwnd).collect();
            match before.iter().find(|w| is_browser(exe) && &w.exe == exe) {
                // The browser is still running: its own "reopen closed window", with every tab.
                Some(w) => press_in(w.hwnd, "Ctrl+Shift+T")?,
                None => {
                    let item = match (item, is_browser(exe)) {
                        (Some(i), _) => i.clone(),
                        (None, _) => Item::Packaged { label: name.clone() },
                    };
                    crate::memcore::restore::launch(&item).map_err(|e| {
                        tracing::warn!("undo: could not start {name}: {e}");
                        format!("I couldn't open {name} again, sir.")
                    })?;
                }
            }
            if wait_until(8_000, &|| hwnds().iter().any(|h| !known.contains(h))) {
                Ok(match windows {
                    0 | 1 => format!("{name} is open again, sir."),
                    n => format!("{name} is open again, sir, with one window. There were {n}."),
                })
            } else {
                Err(format!("I started {name}, sir, but I don't see its window yet."))
            }
        }
        Back::Show { hwnd } if RealTileEnv.exists(*hwnd) => {
            if bring_forward(*hwnd) {
                Ok("It's back, sir.".into())
            } else {
                Err("Windows didn't bring it back, sir.".into())
            }
        }
        Back::Placed { hwnd, rect } if RealTileEnv.exists(*hwnd) => match RealTileEnv.place(*hwnd, *rect) {
            PlaceResult::Placed => Ok("It's back where it was, sir.".into()),
            _ => Err("I couldn't move it back, sir.".into()),
        },
        Back::Show { .. } | Back::Placed { .. } => Err("That window is closed now, sir.".into()),
        Back::Opened { app, before } => {
            let new: Vec<TopWin> = windows_of(app).into_iter().filter(|w| !before.contains(&w.hwnd)).collect();
            if new.is_empty() {
                return Err(format!("{app} was already open or is gone, sir, so there's nothing to take back."));
            }
            let left = close(&new);
            if left.is_empty() { Ok(closed_line(&new, &left)) } else { Err(closed_line(&new, &left)) }
        }
        Back::Key { hwnd, chord, .. } => {
            if !RealTileEnv.exists(*hwnd) {
                return Err("That window is closed now, sir.".into());
            }
            press_in(*hwnd, chord).map(|_| format!("I pressed {chord}, sir."))
        }
        Back::Volume { percent } => {
            crate::volume::force_restore_volume();
            crate::volume::set_system_volume(*percent as f32 / 100.0).map_err(|_| "I couldn't change the volume, sir.".to_string())?;
            Ok(format!("The volume is back at {percent} percent, sir."))
        }
    }
}

fn apply_all(backs: &[Back]) -> String {
    let results: Vec<Result<String, String>> = backs.iter().rev().map(apply).collect();
    let good = results.iter().filter(|r| r.is_ok()).count();
    match results.as_slice() {
        [] => "There was nothing to put back, sir.".into(),
        [one] => one.clone().unwrap_or_else(|e| e),
        _ => match results.iter().find_map(|r| r.as_ref().err()) {
            None => format!("All {good} are back, sir."),
            Some(e) => format!("{good} of {} are back, sir. {e}", results.len()),
        },
    }
}

fn undo(n: u32) -> String {
    let mut lines: Vec<String> = Vec::new();
    for _ in 0..n {
        let Some(e) = take_last() else { break };
        match e.change {
            Change::Tracked => lines.push(apply_all(&e.backs)),
            Change::File => {
                lines.push("The one before that was a file. Say undo that again for it, sir.".into());
                note_request(&e.said, Change::File);
                break;
            }
            _ => {
                lines.push(format!("I can't take back \"{}\" myself, sir. In a text, say just undo.", e.said));
                break;
            }
        }
    }
    if lines.is_empty() { "There's nothing of mine to undo, sir.".into() } else { lines.join(" ") }
}

/// Carry the command out. Blocking.
pub(crate) fn run(cmd: &Cmd) -> Reply {
    let started = Instant::now();
    let reply = match cmd {
        Cmd::CloseTop => Reply::Say(match top_window() {
            None => "There's no app window open, sir.".into(),
            Some(w) => {
                let w = [w];
                let left = close(&w);
                closed_line(&w, &left)
            }
        }),
        Cmd::CloseApp { app } => {
            let wins = windows_of(app);
            Reply::Say(if wins.is_empty() {
                format!("I don't see a {app} window, sir.")
            } else {
                let left = close(&wins);
                closed_line(&wins, &left)
            })
        }
        Cmd::CloseAll { keep_top } => {
            let mut wins = list_top_windows();
            if *keep_top {
                let keep = top_window().map(|w| w.hwnd);
                wins.retain(|w| Some(w.hwnd) != keep);
            }
            match wins.len() {
                0 if *keep_top => Reply::Say("No other window is open, sir.".into()),
                0 => Reply::Say("No window is open, sir.".into()),
                n => Reply::Ask {
                    question: format!("Shall I close {n} window{}, sir? {}.", if n == 1 { "" } else { "s" }, names(&wins)),
                    windows: wins.into_iter().map(|w| Named { hwnd: w.hwnd, exe: w.exe }).collect(),
                },
            }
        }
        Cmd::Place { app, place: p } => Reply::Say(place(app.as_deref(), p)),
        Cmd::Undo { times } => Reply::Say(undo((*times).clamp(1, 5))),
        Cmd::Reopen => Reply::Say(match take_reopen() {
            Some(backs) => apply_all(&backs),
            None => "I haven't closed anything to open again, sir.".into(),
        }),
    };
    tracing::info!("[WINDOW-ACTION] {cmd:?} in {} ms", started.elapsed().as_millis());
    reply
}

/// The window in front and where it is, for a change that is about to happen (`None` when there is none).
pub(crate) fn front_window() -> Option<(isize, Rect)> {
    let hwnd = front_hwnd()?;
    crate::window_tile::visible_rect(hwnd).map(|r| (hwnd, r))
}

/// "Open X" is about to run: remember what was open, so that undoing closes only what is new.
pub(crate) fn note_opening(app: &str) {
    add_back(Back::Opened { app: app.to_string(), before: hwnds().into_iter().collect() });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place_cmd(app: Option<&str>, place: &str) -> Option<Cmd> {
        Some(Cmd::Place { app: app.map(str::to_string), place: place.into() })
    }

    #[test]
    fn closing_phrases() {
        forget_all();
        for t in ["close it", "Close it.", "close this", "nexus, close the top one", "close whatever is on top", "can you close this app please", "close the app in front"] {
            assert_eq!(parse(t), Some(Cmd::CloseTop), "{t}");
        }
        for t in ["close everything", "close all windows", "close all my windows", "close all the apps", "close all of them", "close every window", "Close everything that's open."] {
            assert_eq!(parse(t), Some(Cmd::CloseAll { keep_top: false }), "{t}");
        }
        for t in ["close the others", "close the other windows", "close everything else", "close everything except this", "close all windows but this one", "close the rest"] {
            assert_eq!(parse(t), Some(Cmd::CloseAll { keep_top: true }), "{t}");
        }
        assert_eq!(parse("close all chrome windows"), Some(Cmd::CloseApp { app: "chrome".into() }));
        assert_eq!(parse("close all the notepad windows"), Some(Cmd::CloseApp { app: "notepad".into() }));
        // Other commands keep their meaning.
        for t in ["close chrome", "close the tab", "close", "close the pull request", "shut it down", "shut everything down", "exit", "close the deal with ram", "close windows"] {
            assert_eq!(parse(t), None, "{t}");
        }
    }

    #[test]
    fn placing_phrases() {
        forget_all();
        assert_eq!(parse("put this in the top right corner"), place_cmd(None, "top-right"));
        assert_eq!(parse("move chrome to the left half"), place_cmd(Some("chrome"), "left"));
        assert_eq!(parse("put notepad on the right side of the screen"), place_cmd(Some("notepad"), "right"));
        assert_eq!(parse("make it full screen"), place_cmd(None, "full"));
        assert_eq!(parse("make this window a quarter of the screen"), place_cmd(None, "quarter"));
        assert_eq!(parse("move it to the bottom left"), place_cmd(None, "bottom-left"));
        assert_eq!(parse("put this window in the centre third"), place_cmd(None, "center-third"));
        for t in ["move the report to documents", "send hi to ram", "put milk on my list", "move the pdf into the left folder", "put a reminder on the left"] {
            assert_eq!(parse(t), None, "{t}");
        }
    }

    #[test]
    fn undo_reopen_redo_and_again() {
        forget_all();
        // Nothing done yet: the older meanings stay.
        for t in ["undo", "undo that", "redo", "bring it back"] {
            assert_eq!(parse(t), None, "{t}");
        }
        assert!(repeats("redo").is_none());
        assert!(matches!(repeats("do it again"), Some(Repeat::Nothing)));
        assert_eq!(parse("open it again"), Some(Cmd::Reopen), "said honestly that there is nothing");

        note_request("close it", Change::Other);
        add_back(Back::Reopen { exe: "figma.exe".into(), name: "Figma".into(), item: None, windows: 1 });
        note_request("what time is it", Change::None);
        assert_eq!(parse("undo that"), Some(Cmd::Undo { times: 1 }));
        assert_eq!(parse("undo the last two things"), Some(Cmd::Undo { times: 2 }));
        assert_eq!(parse("bring it back"), Some(Cmd::Reopen));
        assert!(matches!(repeats("do that again"), Some(Repeat::Say(s)) if s == "what time is it"));

        // "Open it again" takes the way back once; the request itself can no longer be undone.
        assert_eq!(take_reopen().map(|b| b.len()), Some(1));
        assert!(take_reopen().is_none());
        assert_eq!(parse("undo that"), None);

        note_request("open notepad", Change::Other);
        add_back(Back::Opened { app: "notepad".into(), before: vec![] });
        assert_eq!(take_last().map(|e| e.said), Some("open notepad".to_string()));
        assert!(matches!(repeats("redo"), Some(Repeat::Say(s)) if s == "open notepad"));
        assert!(repeats("redo").is_none(), "once");
        // A new change forgets what was undone.
        note_request("open notepad", Change::Other);
        add_back(Back::Opened { app: "notepad".into(), before: vec![] });
        take_last();
        note_request("open paint", Change::Other);
        assert!(repeats("redo").is_none());
        forget_all();
    }

    #[test]
    fn a_file_or_an_untracked_action_keeps_its_own_undo() {
        forget_all();
        note_request("delete the old report", Change::File);
        assert_eq!(parse("undo that"), None, "the file undo answers");
        note_request("type hello", Change::Other);
        assert_eq!(parse("undo"), None, "the app's own undo");
        assert_eq!(parse("undo that"), Some(Cmd::Undo { times: 1 }));
        assert!(undo(1).contains("can't take back"));
        forget_all();
    }

    #[test]
    fn parts_of_the_screen_cover_it_without_gaps() {
        let work = Rect { left: -10, top: 0, right: 1909, bottom: 1031 };
        let now = Rect { left: 1000, top: 700, right: 1400, bottom: 900 };
        let p = |n: &str| part(work, now, n).unwrap();
        assert_eq!(p("left").right, p("right").left);
        assert_eq!(p("top").bottom, p("bottom").top);
        assert_eq!((p("left-third").right, p("center-third").right), (p("center-third").left, p("right-third").left));
        assert_eq!(p("right-third").right, work.right);
        assert_eq!(p("quarter"), p("bottom-right"), "the corner it is nearest to");
        assert_eq!(p("full"), work);
        assert!(part(work, now, "somewhere").is_none());
    }

    #[test]
    fn the_reply_says_what_is_still_open() {
        let w = |h: isize, exe: &str| TopWin { hwnd: h, pid: 1, exe: exe.into(), class: String::new(), title: "x".into() };
        let all = [w(1, "notepad.exe"), w(2, "brave.exe")];
        assert_eq!(closed_line(&all, &[]), "Closed 2 windows, sir.");
        assert!(closed_line(&all, &all[..1]).starts_with("Closed 1 of 2, sir."));
        assert!(closed_line(&all[..1], &all[..1]).starts_with("I asked, sir, but"));
    }
}
