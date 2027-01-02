//! "Show numbers", then "click 12": a number beside every button, link and field of the window in front, for things
//! whose name nobody can say.
//!
//! Translated from Opensky (`saadkamal/opensky` at `f52d97f`, `app/controls/numbers.js`; MIT, Copyright (c) 2026 Saad
//! Kamal and Opensky contributors; see THIRD_PARTY_NOTICES.md): which sentences are a number, where a badge fits, one
//! list for 20 seconds, used once. Modified by NEXUS: controls come from `screen::list_actionables`, and a control that
//! sends, deletes, pays or signs in gets no number (the rule of "click X").

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::screen::UiElement;

/// The intent label; the slots are a `Cmd`.
pub(crate) const LABEL: &str = "system_screen_numbers";
const LIMIT: usize = 48;
const LIFETIME: Duration = Duration::from_secs(20);
/// Half a badge, in logical pixels.
const HALF: i32 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub(crate) enum Cmd {
    Show,
    Hide,
    /// 0: a number was meant, but not one on the screen. Never guessed.
    Click { number: usize },
}

const ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen",
    "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
/// How speech-to-text writes a lone number, understood only while numbers are on the screen.
const SOUNDS_LIKE: [(&str, usize); 7] = [("won", 1), ("to", 2), ("too", 2), ("free", 3), ("for", 4), ("sex", 6), ("ate", 8)];

fn number(word: &str) -> Option<usize> {
    let w = word.replace('-', " ");
    if let Ok(n) = w.parse::<usize>() {
        return Some(n);
    }
    if let Some(n) = ONES.iter().position(|o| *o == w) {
        return Some(n);
    }
    let (tens, one) = w.split_once(' ').unwrap_or((&w, ""));
    let tens = match tens {
        "twenty" => 20,
        "thirty" => 30,
        "forty" | "fourty" => 40,
        _ => return None,
    };
    if one.is_empty() {
        return Some(tens);
    }
    ONES[1..10].iter().position(|o| *o == one).map(|n| tens + n + 1)
}

/// What the sentence asks for. `active`: numbers are on the screen now.
pub(crate) fn parse_with(text: &str, active: bool) -> Option<Cmd> {
    let t = crate::desktop_keys::clean(text);
    match t.as_str() {
        "show numbers" | "show the numbers" | "show me numbers" | "show me the numbers" | "number the buttons" | "show number"
        | "put numbers on the screen" | "show numbers on the screen" => return Some(Cmd::Show),
        "hide numbers" | "hide the numbers" | "remove the numbers" | "clear the numbers" => return Some(Cmd::Hide),
        _ => {}
    }
    if everything_numbered(&t) {
        return Some(Cmd::Show);
    }
    let said_number = |r: &str| r.strip_prefix("number ").map(str::to_string);
    let rest = ["click on ", "click ", "press on ", "tap on ", "tap ", "choose ", "select "].iter().find_map(|p| t.strip_prefix(p));
    let (value, named) = match rest {
        Some(r) => (said_number(r).unwrap_or_else(|| r.to_string()), r.starts_with("number ")),
        // A number alone, or "number 5", only while the numbers are there.
        None if active => (said_number(&t).unwrap_or_else(|| t.clone()), t.starts_with("number ")),
        None => return None,
    };
    let near = || SOUNDS_LIKE.iter().find(|(w, _)| *w == value).map(|(_, n)| *n);
    match number(&value).or_else(|| if active && rest.is_some() { near() } else { None }) {
        Some(n) if active => Some(Cmd::Click { number: if n <= LIMIT { n } else { 0 } }),
        // "Click number 5" with nothing shown says so; "click 5" may be a key in a calculator.
        Some(_) if named => Some(Cmd::Click { number: 0 }),
        _ => None,
    }
}

/// "Show numbers on everything I can click", "put a number next to every button": every word is about that.
fn everything_numbered(t: &str) -> bool {
    const WORDS: &[&str] = &[
        "me", "a", "the", "some", "numbers", "number", "on", "over", "beside", "by", "next", "to", "for", "everything", "every", "all", "each", "of", "thing", "things", "button", "buttons", "link", "links", "field", "fields",
        "control", "controls", "item", "items", "icon", "icons", "element", "elements", "clickable", "that", "which", "i", "you", "can", "click", "press", "is", "are", "this", "page", "window", "screen", "in", "and", "here", "up",
    ];
    let w: Vec<&str> = t.split(' ').collect();
    let has = |list: &[&str]| w.iter().any(|x| list.contains(x));
    if w[0] == "number" && w.len() > 1 {
        return w[1..].iter().all(|x| WORDS.contains(x)) && has(&["everything", "every", "all", "each", "buttons", "links", "things"]);
    }
    w.len() > 3 && ["show", "put", "display", "give", "add", "draw"].contains(&w[0]) && w[1..].iter().all(|x| WORDS.contains(x)) && has(&["number", "numbers"]) && has(&["on", "over", "beside", "by", "next", "for"])
        && has(&["everything", "every", "all", "each", "buttons", "links", "things", "controls", "fields", "icons", "items", "elements"])
}

pub(crate) fn parse(text: &str) -> Option<Cmd> {
    // "the left one", after "which one, sir?"
    let asked = shown().as_ref().filter(|s| s.then.is_some() && Instant::now() < s.until).map(|s| s.targets.len());
    if let Some(number) = asked.and_then(|n| crate::click_run::answer(text, n)) {
        return Some(Cmd::Click { number });
    }
    parse_with(text, active())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Badge {
    pub n: usize,
    /// Middle of the badge, physical pixels.
    pub x: i32,
    pub y: i32,
}

/// The control under a point: the smallest one that contains it.
fn hit(items: &[UiElement], x: i32, y: i32) -> Option<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, e)| x >= e.x && y >= e.y && x < e.x + e.w && y < e.y + e.h)
        .min_by_key(|(_, e)| e.w as i64 * e.h as i64)
        .map(|(i, _)| i)
}

/// Put each number beside its control when there is room, so that the name stays readable; otherwise on its corner. Pure.
/// `scale` is the screen's scaling (1.5 for 150 %).
pub(crate) fn layout(items: &[UiElement], width: i32, height: i32, scale: f64) -> (Vec<Badge>, Vec<UiElement>) {
    let px = |n: i32| (n as f64 * scale).round() as i32;
    let half = px(HALF);
    let edge = half + px(2);
    let mut badges: Vec<Badge> = Vec::new();
    let mut targets: Vec<UiElement> = Vec::new();
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by_key(|i| (items[*i].y, items[*i].x));
    for i in order {
        let e = &items[i];
        let (cx, cy) = (e.x + e.w / 2, e.y + e.h / 2);
        if cx < 0 || cy < 0 || cx >= width || cy >= height || hit(items, cx, cy) != Some(i) {
            continue;
        }
        let crowded = |x: i32, y: i32| badges.iter().any(|b| (b.x - x).abs() < px(33) && (b.y - y).abs() < px(32));
        let free = |(x, y): &(i32, i32)| {
            let (x, y) = (*x, *y);
            x >= edge
                && y >= edge
                && x <= width - edge
                && y <= height - edge
                && !crowded(x, y)
                && !items.iter().any(|r| x + half > r.x && x - half < r.x + r.w && y + half > r.y && y - half < r.y + r.h)
        };
        let beside = [
            (e.x - half - px(5), cy),
            (e.x + e.w + half + px(5), cy),
            (cx, e.y + e.h + half + px(3)),
            (cx, e.y - half - px(3)),
        ]
        .into_iter()
        .find(free);
        let (x, y) = match beside {
            Some(p) => p,
            None => {
                let p = (e.x.clamp(edge, (width - edge).max(edge)), e.y.clamp(edge, (height - edge).max(edge)));
                if crowded(p.0, p.1) {
                    continue;
                }
                p
            }
        };
        badges.push(Badge { n: badges.len() + 1, x, y });
        targets.push(e.clone());
        if targets.len() == LIMIT {
            break;
        }
    }
    (badges, targets)
}

struct Shown {
    /// These numbers ask "which one?" for a spoken request (`click_run`): what to do with the one that is said.
    then: Option<crate::click_target::Act>,
    window: isize,
    targets: Vec<UiElement>,
    until: Instant,
    id: u64,
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);
static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn shown() -> std::sync::MutexGuard<'static, Option<Shown>> {
    SHOWN.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn active() -> bool {
    shown().as_ref().is_some_and(|s| Instant::now() < s.until)
}

fn draw<R: tauri::Runtime>(app: &tauri::AppHandle<R>, badges: &[Badge]) {
    crate::commands::emit_logged(app, "stage:numbers", serde_json::json!({ "badges": badges }));
}

/// Take the numbers off the screen; anything else that was asked for does this first.
pub(crate) fn clear<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if shown().take().is_some() {
        draw(app, &[]);
    }
}

pub(crate) fn front() -> isize {
    #[cfg(target_os = "windows")]
    {
        crate::desktop_native::foreground().map_or(0, |f| f.hwnd)
    }
    #[cfg(not(target_os = "windows"))]
    {
        0
    }
}

/// Draws the numbers and takes them away when their time is over.
async fn put_up<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: isize, badges: Vec<Badge>, targets: Vec<UiElement>, then: Option<crate::click_target::Act>) -> Result<(), String> {
    if let Err(e) = crate::stage::stage_show(app.clone()).await {
        tracing::warn!("numbers: the stage did not open: {e}");
        return Err("I couldn't draw on the screen, sir.".into());
    }
    let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *shown() = Some(Shown { then, window, targets, until: Instant::now() + LIFETIME, id });
    draw(app, &badges);
    let later = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(LIFETIME).await;
        if shown().as_ref().is_some_and(|s| s.id == id) {
            clear(&later);
        }
    });
    Ok(())
}

/// Numbers on just these places, for "which one, sir?". Whether they could be drawn.
pub(crate) async fn ask_which<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: isize, places: Vec<UiElement>, act: crate::click_target::Act) -> bool {
    use tauri::Manager;
    clear(app);
    let (w, h) = crate::screen::primary_monitor_size().unwrap_or((1920, 1080));
    let scale = app.get_webview_window("stage").and_then(|s| s.scale_factor().ok()).unwrap_or(1.0);
    let (badges, targets) = layout(&places, w, h, scale);
    // a number missing on one of them would hide the one that was meant
    targets.len() == places.len() && put_up(app, window, badges, targets, Some(act)).await.is_ok()
}

async fn show<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> String {
    crate::needs_yes::get_ready(); // for the "click 12" that follows
    use tauri::Manager;
    clear(app);
    let started = Instant::now();
    let found = tokio::task::spawn_blocking(|| {
        let window = front();
        if window == 0 {
            return (0, Vec::new(), false);
        }
        let items: Vec<UiElement> =
            crate::screen::list_actionables().into_iter().filter(|e| !crate::ghost_center::is_risky_target(&e.name)).collect();
        (window, items, front() == window)
    })
    .await;
    let Ok((window, items, still)) = found else { return "I couldn't read the window, sir.".into() };
    if window == 0 {
        return "I don't see an app window in front, sir.".into();
    }
    if !still {
        return "The window in front changed, sir. Please ask again.".into();
    }
    let (w, h) = crate::screen::primary_monitor_size().unwrap_or((1920, 1080));
    let scale = app.get_webview_window("stage").and_then(|s| s.scale_factor().ok()).unwrap_or(1.0);
    let (badges, targets) = layout(&items, w, h, scale);
    if targets.is_empty() {
        return "I see nothing to click in this window, sir.".into();
    }
    let count = targets.len();
    if let Err(why) = put_up(app, window, badges, targets, None).await {
        return why;
    }
    tracing::info!("[NUMBERS] {count} of {} controls numbered in {} ms", items.len(), started.elapsed().as_millis());
    "Which number, sir?".into()
}

/// The press the owner said yes to: only if that window is still in front and that button is still there. Blocking.
pub(crate) fn press_after_yes(name: &str, x: i32, y: i32, window: isize) -> String {
    if let Some(line) = crate::click_run::after_yes(name, x, y, window) {
        return line;
    }
    let check = || match front() == window && window != 0 {
        true => Ok(()),
        false => Err("Another window came to the front, so I pressed nothing, sir.".to_string()),
    };
    let pressed = check().and_then(|()| {
        let here = names_at(x, y);
        if here.iter().any(|h| crate::ghost_center::is_risky_target(h)) {
            return Err("That button sends or deletes something, so I leave it to you, sir.".into());
        }
        if !here.iter().any(|h| h.trim() == name.trim()) {
            return Err("That button is gone, so I pressed nothing, sir.".into());
        }
        click_checked(x, y, check)
    });
    match pressed {
        Ok(()) => format!("Pressed {}, sir.", name.trim().chars().take(40).collect::<String>()),
        Err(why) => why,
    }
}

async fn click<R: tauri::Runtime>(app: &tauri::AppHandle<R>, n: usize) -> String {
    let Some(list) = shown().take() else { return "There are no numbers on the screen, sir. Say show numbers.".into() };
    draw(app, &[]);
    let target = if Instant::now() < list.until && n > 0 { list.targets.get(n - 1).cloned() } else { None };
    let Some(target) = target else { return "I don't see that number, sir. Say show numbers again.".into() };
    let window = list.window;
    if let Some(act) = list.then {
        let _armed = crate::ghost_guard::Armed::new();
        return match tokio::task::spawn_blocking(move || crate::click_run::after_number(&act, &target, window)).await {
            Ok(crate::click_run::Out::Say(line)) => line,
            Ok(crate::click_run::Out::Confirm { what, question }) => {
                crate::memcore::offer::set(crate::memcore::offer::Offer::Request { what }, true);
                question
            }
            _ => "I couldn't click that, sir.".into(),
        };
    }
    match crate::needs_yes::press(&[target.name.as_str()], &[]) {
        crate::needs_yes::Press::Leave { .. } => return "That button sends or deletes something, so I leave it to you, sir.".into(),
        crate::needs_yes::Press::Ask { name, cost } if !crate::ghost::session_active() => {
            let (x, y) = (target.x + target.w / 2, target.y + target.h / 2);
            let question = crate::needs_yes::press_question(&name, cost);
            let what = crate::needs_yes::Waiting::Press { name, x, y, window };
            crate::memcore::offer::set(crate::memcore::offer::Offer::Request { what }, true);
            return question;
        }
        _ => {}
    }
    // Esc twice stops it, as for every click.
    let _armed = crate::ghost_guard::Armed::new();
    let done = tokio::task::spawn_blocking(move || -> Result<String, String> {
        let (x, y) = (target.x + target.w / 2, target.y + target.h / 2);
        let check = move || {
            if front() != window {
                return Err("Another window came to the front, so I clicked nothing, sir.".to_string());
            }
            Ok(())
        };
        check()?;
        let here = names_at(x, y);
        if here.iter().any(|h| crate::ghost_center::is_risky_target(h)) {
            return Err("That button sends or deletes something, so I leave it to you, sir.".into());
        }
        if !here.iter().any(|h| h.trim() == target.name.trim()) {
            return Err("The window has changed, sir. Say show numbers again.".into());
        }
        click_checked(x, y, check)?;
        Ok(format!("Clicked {}, sir.", target.name.trim().chars().take(40).collect::<String>()))
    })
    .await;
    match done {
        Ok(Ok(line)) | Ok(Err(line)) => line,
        Err(_) => "I couldn't click that, sir.".into(),
    }
}

#[cfg(target_os = "windows")]
fn names_at(x: i32, y: i32) -> Vec<String> {
    crate::desktop_native::names_at(x, y)
}
#[cfg(target_os = "windows")]
fn click_checked(x: i32, y: i32, check: impl Fn() -> Result<(), String>) -> Result<(), String> {
    crate::live::commands::mouse::click_at_checked(x, y, crate::ghost_guard::stop_requested, check)
}
#[cfg(not(target_os = "windows"))]
fn names_at(_x: i32, _y: i32) -> Vec<String> {
    Vec::new()
}
#[cfg(not(target_os = "windows"))]
fn click_checked(_x: i32, _y: i32, _check: impl Fn() -> Result<(), String>) -> Result<(), String> {
    Err("I can only click on Windows, sir.".into())
}

pub(crate) async fn run<R: tauri::Runtime>(app: &tauri::AppHandle<R>, cmd: Cmd) -> String {
    match cmd {
        Cmd::Show => show(app).await,
        Cmd::Hide => {
            clear(app);
            "Done, sir.".into()
        }
        Cmd::Click { number } => click(app, number).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(name: &str, x: i32, y: i32, w: i32, h: i32) -> UiElement {
        UiElement { name: name.into(), kind: "Button".into(), x, y, w, h }
    }

    #[test]
    fn numbers_are_understood_only_while_they_are_shown() {
        for t in ["show numbers", "Nexus, show the numbers.", "show me the numbers please"] {
            assert_eq!(parse_with(t, false), Some(Cmd::Show), "{t}");
        }
        assert_eq!(parse_with("hide the numbers", true), Some(Cmd::Hide));
        for (t, n) in [("click 5", 5), ("Click five.", 5), ("click on twenty one", 21), ("click number forty-eight", 48), ("click to", 2), ("number 7", 7), ("twelve", 12), ("3", 3), ("tap 9", 9)] {
            assert_eq!(parse_with(t, true), Some(Cmd::Click { number: n }), "{t}");
        }
        assert_eq!(parse_with("click 49", true), Some(Cmd::Click { number: 0 }), "never a guess");
        assert_eq!(parse_with("click 0", true), Some(Cmd::Click { number: 0 }));
        assert_eq!(parse_with("click number 5", false), Some(Cmd::Click { number: 0 }), "says that none are shown");
        for t in ["click 5", "click save", "5", "to", "click three dots", "click one of the results", "open chrome"] {
            assert_eq!(parse_with(t, false), None, "{t}");
        }
        for t in ["click save", "click three dots", "click 10:30", "click 100%", "for", "open chrome"] {
            assert_eq!(parse_with(t, true), None, "{t}");
        }
    }

    #[test]
    fn a_badge_sits_beside_its_control_and_never_on_another() {
        let items = [el("a", 200, 100, 80, 30), el("b", 200, 200, 80, 30), el("c", 330, 100, 80, 30)];
        let (badges, targets) = layout(&items, 1920, 1080, 1.0);
        assert_eq!(targets.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["a", "c", "b"], "reading order");
        assert_eq!(badges[0], Badge { n: 1, x: 181, y: 115 });
        for b in &badges {
            for e in &items {
                assert!(b.x + 14 <= e.x || b.x - 14 >= e.x + e.w || b.y + 14 <= e.y || b.y - 14 >= e.y + e.h, "{b:?} covers {e:?}");
            }
        }
    }

    #[test]
    fn covered_off_screen_and_surplus_controls_get_no_number() {
        // The row contains the button at its middle: the button is what a click would hit.
        let (_, t) = layout(&[el("row", 0, 100, 600, 40), el("button", 290, 105, 20, 30)], 1920, 1080, 1.0);
        assert_eq!(t.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["button"]);
        let (_, t) = layout(&[el("other screen", 2500, 100, 80, 30)], 1920, 1080, 1.0);
        assert!(t.is_empty());
        let many: Vec<UiElement> = (0..200).map(|i| el("x", 60 + (i % 10) * 180, 40 + (i / 10) * 50, 60, 20)).collect();
        let (b, t) = layout(&many, 1920, 1080, 1.0);
        assert_eq!((b.len(), t.len(), b[47].n), (LIMIT, LIMIT, 48));
    }
}

/// Reads the window in front of whoever runs it and clicks nothing. Prints counts and times only, never a name:
///   cargo test --lib -- screen_numbers::live --ignored --nocapture
#[cfg(all(test, target_os = "windows"))]
mod live {
    #[test]
    #[ignore = "reads the window in front"]
    fn the_window_in_front_gets_numbers() {
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let items: Vec<_> =
                crate::screen::list_actionables().into_iter().filter(|e| !crate::ghost_center::is_risky_target(&e.name)).collect();
            let read = t.elapsed().as_millis();
            let (w, h) = crate::screen::primary_monitor_size().unwrap();
            let (badges, targets) = super::layout(&items, w, h, 1.5);
            println!("{} controls in {read} ms, {} numbered, laid out in {} ms", items.len(), badges.len(), t.elapsed().as_millis() - read);
            assert_eq!(badges.len(), targets.len());
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
    }
}
