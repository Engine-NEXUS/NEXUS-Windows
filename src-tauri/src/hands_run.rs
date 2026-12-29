//! Four cursors at once (`hands`), from a spoken sentence or a finished plan to the report. Only with the setting
//! `fourCursors`.
//!
//! "Click save in Notepad and seven in Calculator, then close": "and" goes together, "then" waits for all before it.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::click_target::Act;
use crate::hands::{Hands, Order, Step, HANDS};

pub(crate) const LABEL: &str = "system_four_cursors";

/// One order of the sentence, before it is known which programs are open.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Part {
    #[serde(flatten)]
    request: crate::click_target::Request,
    /// Waits for everything before it.
    then: bool,
}

static DIR: OnceLock<PathBuf> = OnceLock::new();

pub(crate) fn init(app_data_dir: PathBuf) {
    let _ = DIR.set(app_data_dir);
}

fn on() -> bool {
    DIR.get().is_some_and(|d| crate::memcore::flag(d, "fourCursors", false))
}

/// Several clicks in one sentence, when the setting is on.
pub(crate) fn parse(text: &str) -> Option<Vec<Part>> {
    parts(text).filter(|_| on())
}

/// Pure. `None` unless every part is an order for a control; anything else in it is for the planner.
fn parts(text: &str) -> Option<Vec<Part>> {
    const VERBS: &[&str] = &["click", "press", "tap", "tick", "untick", "check", "uncheck", "choose", "select", "pick", "fill", "put", "type", "enter", "set", "double", "right", "hit", "push", "turn", "scroll"];
    const JOINS: &[(&str, bool)] = &[(", and then ", true), (" and then ", true), (", then ", true), (" then ", true), (", and ", false), (" and ", false), (", ", false)];
    let text = text.trim().trim_end_matches(['.', '!', '?']).to_lowercase();
    let mut out: Vec<(String, bool)> = Vec::new();
    let (mut from, mut at, mut then) = (0, 0, false);
    while at < text.len() {
        let join = text.is_char_boundary(at).then(|| JOINS.iter().find(|(j, _)| text[at..].starts_with(j) && VERBS.iter().any(|v| text[at + j.len()..].strip_prefix(v).is_some_and(|r| r.starts_with(' '))))).flatten();
        match join {
            Some((j, waits)) => {
                out.push((text[from..at].to_string(), then));
                then = *waits;
                at += j.len();
                from = at;
            }
            None => at += 1,
        }
    }
    out.push((text[from..].to_string(), then));
    if out.len() < 2 || out.len() > 12 {
        return None;
    }
    out.into_iter()
        .map(|(said, then)| {
            let request = crate::click_target::parse(&crate::click_target::without_fillers(&said, crate::rephrase::bare)).or_else(|| crate::click_target::parse(&format!("click {}", said.strip_prefix("press ").or_else(|| said.strip_prefix("hit "))?)))?;
            // the hands press, tick, fill and choose; the one mouse drags and scrolls
            matches!(request.act, Act::Press | Act::Tick { .. } | Act::Fill { .. } | Act::Choose { .. }).then_some(Part { request, then })
        })
        .collect()
}

/// The steps of the sentence. `open`: is a program of this name open? `front`: the one in front, for a part that names
/// none and has none before it. Pure.
fn steps(parts: Vec<Part>, front: &str, open: &dyn Fn(&str) -> bool) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    let mut program = front.to_string();
    let (mut before, mut together): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
    for (n, p) in parts.into_iter().enumerate() {
        let id = n as u32 + 1;
        let mut target = p.request.target;
        let named = [" in the ", " in ", " on the ", " on ", " of "].iter().find_map(|m| {
            let (what, app) = target.rsplit_once(m)?;
            let app = app.trim_end_matches(" window").trim_end_matches(" app").trim();
            (!what.trim().is_empty() && open(app)).then(|| (what.trim().to_string(), app.to_string()))
        });
        if let Some((what, app)) = named {
            target = what;
            program = app;
        }
        if p.then {
            before = std::mem::take(&mut together);
        }
        together.push(id);
        out.push(Step { id, program: program.clone(), target, action: p.request.act, after: before.clone(), risky: false });
    }
    out
}

/// What the stage draws: each cursor with its number and place, in physical pixels.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
struct Cursor {
    n: usize,
    x: i32,
    y: i32,
    /// Its button is not there yet: it waits beside the window.
    waits: bool,
}

fn draw<R: tauri::Runtime>(app: &tauri::AppHandle<R>, cursors: &[Cursor], rings: &[Cursor]) {
    crate::commands::emit_logged(app, "stage:hands", serde_json::json!({ "cursors": cursors, "rings": rings }));
}

/// Where each cursor is. `beside`: a place next to a program's window.
fn cursors(hands: &Hands, beside: &mut dyn FnMut(&str) -> Option<(i32, i32)>) -> Vec<Cursor> {
    hands
        .places()
        .into_iter()
        .enumerate()
        .filter_map(|(h, p)| {
            let (step, area) = p?;
            let (x, y) = match area {
                Some(a) => a.center(),
                None => { let (x, y) = beside(&hands.step(step).program)?; (x, y + h as i32 * 44) }
            };
            Some(Cursor { n: h + 1, x, y, waits: area.is_none() })
        })
        .collect()
}

fn rings(orders: &[Order]) -> Vec<Cursor> {
    orders.iter().filter_map(|o| if let Order::Ring { hand, at } = o { Some(Cursor { n: hand + 1, x: at.center().0, y: at.center().1, waits: false }) } else { None }).collect()
}

pub(crate) enum Out {
    Say(String),
    Confirm(String),
}

/// A plan that waits for a yes.
static HELD: Mutex<Option<(Box<Hands>, Instant)>> = Mutex::new(None);
const HELD_FOR: Duration = Duration::from_secs(45);

pub(crate) enum Said {
    Parts(Vec<Part>),
    /// To the question of a plan that waits.
    Answer(bool),
}

/// Runs what was said. Blocking.
pub(crate) fn run<R: tauri::Runtime>(app: &tauri::AppHandle<R>, said: Said, stopped: &(dyn Fn() -> bool + Sync)) -> Out {
    use crate::hands::Event;
    match said {
        Said::Parts(parts) => {
            let front = desktop::front_name();
            match Hands::new(steps(parts, &front, &desktop::is_open), HANDS) {
                Ok(hands) => desktop::go(app, hands, Event::Tick, stopped),
                Err(why) => Out::Say(format!("I can't do that plan, sir. {why}")),
            }
        }
        Said::Answer(yes) => {
            let held = HELD.lock().unwrap_or_else(|e| e.into_inner()).take();
            match held.filter(|(_, at)| at.elapsed() < HELD_FOR) {
                Some((hands, _)) => desktop::go(app, *hands, if yes { Event::Yes } else { Event::No }, stopped),
                None if yes => Out::Say("That was too long ago, sir, so I pressed nothing more.".into()),
                None => Out::Say("Understood, sir. I pressed nothing more.".into()),
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod desktop {
    use super::*;
    use crate::hands_desk::{carry_out, End, Owner, WindowsDesk};
    use crate::needs_yes::Press;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    /// Stands for the window in front when the sentence was said.
    const FRONT: &str = "this window";
    static FRONT_WINDOW: Mutex<Option<crate::desktop_control::WindowIdentity>> = Mutex::new(None);

    pub(super) fn front_name() -> String {
        *FRONT_WINDOW.lock().unwrap_or_else(|e| e.into_inner()) = crate::desktop_native::foreground();
        FRONT.into()
    }
    pub(super) fn is_open(app: &str) -> bool {
        !crate::window_actions::windows_of(app).is_empty()
    }
    fn window(program: &str) -> Option<crate::desktop_control::WindowIdentity> {
        if program == FRONT {
            let w = FRONT_WINDOW.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
            // a dialog it opened lies over it
            return Some(crate::desktop_native::foreground().filter(|f| f.pid == w.pid).unwrap_or(w));
        }
        crate::window_actions::windows_of(program).first().and_then(|w| crate::desktop_native::window_identity(w.hwnd))
    }
    fn to_front(w: &crate::desktop_control::WindowIdentity) -> bool {
        let there = || crate::desktop_native::foreground().is_some_and(|f| f.hwnd == w.hwnd);
        if there() {
            return true;
        }
        crate::app_registry::focus_window(w.hwnd);
        let end = Instant::now() + Duration::from_millis(800);
        while !there() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(15));
        }
        there()
    }
    fn type_text(text: &str) -> Result<bool, String> {
        crate::desktop_native::insert_text_checked(text, || crate::live::commands::keyboard::type_text(text)).map_err(|_| "it could not be typed into".to_string())
    }
    /// The question before a press. Ghost Mode does not take it away here: with four cursors nobody sees every press coming.
    fn ask(r: &crate::control_tree::Reading, hit: crate::click_target::Hit, act: &Act) -> Result<Option<String>, String> {
        match crate::click_run::gate(act, r, hit, None) {
            Press::Go if crate::click_run::nameless(r, hit, act) => Ok(Some("I see a button without a name there, sir. Shall I press it?".into())),
            Press::Go => Ok(None),
            Press::Ask { name, cost } => Ok(Some(crate::needs_yes::press_question(&name, cost))),
            Press::Leave { name } => Err(format!("{name} sends, deletes or pays, so I leave that press to you")),
        }
    }

    pub(super) fn go<R: tauri::Runtime>(app: &tauri::AppHandle<R>, hands: Hands, first: crate::hands::Event, stopped: &(dyn Fn() -> bool + Sync)) -> Out {
        crate::needs_yes::get_ready();
        let _ = crate::stage::stage_show_sync(app);
        let own = Arc::new(AtomicBool::new(false));
        let desk = Arc::new(WindowsDesk { window: Box::new(window), to_front: Box::new(to_front), type_text: Box::new(type_text), ask: Box::new(ask), own_input: own.clone() });
        let _armed = crate::ghost_guard::Armed::new();
        let owner = Mutex::new(Owner::new(own));
        let stop = || {
            if stopped() || crate::ghost_guard::stop_requested() {
                return Some(String::new());
            }
            owner.lock().unwrap_or_else(|e| e.into_inner()).acts().then(|| "you took over".to_string())
        };
        let mut before: Vec<Cursor> = Vec::new();
        let mut show = |hands: &Hands, orders: &[Order]| {
            let mut beside = |program: &str| {
                let w = window(program)?;
                let r = crate::window_tile::visible_rect(w.hwnd)?;
                Some((r.right - 28, r.top + 60))
            };
            let now = cursors(hands, &mut beside);
            let rings = rings(orders);
            if now != before || !rings.is_empty() {
                draw(app, &now, &rings);
                before = now;
            }
        };
        let started = Instant::now();
        let end = carry_out(desk, hands, first, &stop, &mut show);
        draw(app, &[], &[]);
        tracing::info!("[HANDS] over after {} ms", started.elapsed().as_millis());
        match end {
            End::Told(line) => Out::Say(line),
            End::Asks { question, hands } => {
                *HELD.lock().unwrap_or_else(|e| e.into_inner()) = Some((hands, Instant::now()));
                Out::Confirm(question)
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod desktop {
    use super::*;
    pub(super) fn front_name() -> String {
        String::new()
    }
    pub(super) fn is_open(_: &str) -> bool {
        false
    }
    pub(super) fn go<R: tauri::Runtime>(app: &tauri::AppHandle<R>, hands: Hands, _: crate::hands::Event, _: &(dyn Fn() -> bool + Sync)) -> Out {
        draw(app, &cursors(&hands, &mut |_| None), &rings(&[]));
        Out::Say("I can only click on Windows, sir.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(said: &str) -> Vec<(String, String, Vec<u32>)> {
        let open = |a: &str| matches!(a, "notepad" | "calculator" | "paint" | "edge");
        steps(parts(said).unwrap_or_else(|| panic!("{said:?} is no plan")), "front", &open).into_iter().map(|s| (s.program, s.target, s.after)).collect()
    }
    fn step(program: &str, target: &str, after: &[u32]) -> (String, String, Vec<u32>) {
        (program.into(), target.into(), after.to_vec())
    }

    #[test]
    fn and_goes_together_and_then_waits_for_all_before_it() {
        assert_eq!(plan("click save in Notepad and press the seven button in Calculator, then click close"), [step("notepad", "save", &[]), step("calculator", "the seven button", &[]), step("calculator", "close", &[1, 2])]);
        assert_eq!(plan("Click file in notepad, click eraser in paint and then tick the wrap box in notepad."), [step("notepad", "file", &[]), step("paint", "eraser", &[]), step("notepad", "the wrap box", &[1, 2])]);
        assert_eq!(plan("click new and click ok"), [step("front", "new", &[]), step("front", "ok", &[])]);
    }

    #[test]
    fn a_place_that_is_no_open_program_stays_part_of_the_target() {
        assert_eq!(plan("click save in the toolbar and click reply")[0], step("front", "save in the toolbar", &[]));
    }

    #[test]
    fn one_order_or_anything_else_is_no_plan() {
        for said in ["click save", "click save and tell me the time", "open chrome and then play music", "click search and replace", "drag a to b and click ok", "what is press and hold"] {
            assert!(parts(said).is_none(), "{said}");
        }
    }

    #[test]
    fn without_the_setting_nothing_changes() {
        assert!(parse("click save in notepad and click seven in calculator").is_none());
    }
}
