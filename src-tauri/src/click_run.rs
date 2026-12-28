//! A spoken click from the sentence to the press: read the window (`control_tree`), choose (`click_target`), ask when two
//! fit or when a mistake would cost something (`needs_yes`), press (`desktop_hands`), and say what was seen.
//!
//! Two that fit: numbers go on just those (`screen_numbers`), and "the left one" or "two" answers.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::click_target::{Act, Hit, Request};
use crate::control_tree::{Area, NameFrom, Reading, Role};
use crate::needs_yes::{Press, Waiting};

pub(crate) enum Out {
    Say(String),
    /// Only after a yes.
    Confirm { what: Waiting, question: String },
    /// Two or more fit: numbers on these.
    Which { act: Act, question: String, window: isize, places: Vec<crate::screen::UiElement> },
    /// Neither a control nor words on the screen have that name.
    NotFound,
}

// ── may it be pressed? ──────────────────────────────────────────────────────

/// Buttons that say yes to whatever the window asks.
fn says_yes(name: &str) -> bool {
    let n = crate::click_target::words_of(name).join(" ");
    matches!(
        n.as_str(),
        "ok" | "okay" | "yes" | "yes to all" | "continue" | "confirm" | "proceed" | "apply" | "accept" | "agree" | "i agree" | "done" | "finish" | "go" | "go ahead" | "next" | "ja" | "weiter" | "do it" | "sure" | "got it"
    )
}

/// What stands around a control: only asked for buttons that say yes, because there the question is the danger.
fn question_around(r: &Reading) -> Vec<String> {
    let small = r.controls.iter().filter(|c| c.in_view && !c.in_title_bar()).count() <= 12;
    if r.dialog.is_none() && !small {
        return Vec::new();
    }
    r.words.iter().filter(|w| w.in_view).map(|w| w.text.clone()).chain(r.dialog.clone()).chain(Some(r.title.clone())).filter(|t| !t.is_empty() && t.len() <= 400).take(40).collect()
}

/// May this be done to that control? Moving the cursor into a box, opening a list or a menu, and scrolling cost nothing.
pub(crate) fn gate(act: &Act, r: &Reading, hit: Hit, place: Option<&str>) -> Press {
    let ask_about = |name: &str| match crate::needs_yes::press(&[name], &[]) {
        Press::Go => None,
        other => Some(other),
    };
    match act {
        Act::Show | Act::Right | Act::Fill { .. } => return Press::Go,
        // dropping something on the bin deletes it
        Act::Drag { .. } => {
            let bin = |n: &str| crate::click_target::words_of(n).iter().any(|w| matches!(w.as_str(), "bin" | "trash" | "recycle" | "papierkorb" | "delete" | "junk"));
            return match place {
                Some(p) if bin(p) => Press::Ask { name: p.to_string(), cost: crate::needs_yes::Cost::Delete },
                _ => Press::Go,
            };
        }
        _ => {}
    }
    let Hit::Control(n) = hit else {
        return ask_about(r.name_of(hit)).unwrap_or(Press::Go);
    };
    let c = &r.controls[n];
    if matches!(c.role, Role::Field | Role::Date | Role::Slider | Role::Drop) || c.role == Role::Menu && c.expanded.is_some() {
        return Press::Go;
    }
    // an email called "How to delete your account" is opened, not carried out
    if matches!(c.role, Role::Item | Role::Row | Role::Cell) && c.name.split(' ').count() > 6 {
        return Press::Go;
    }
    let mut own: Vec<&str> = vec![c.name.as_str()];
    own.extend(c.also.iter().map(String::as_str).filter(|a| a.split(' ').count() <= 6));
    let verdict = crate::needs_yes::press(&own, &[]);
    if verdict != Press::Go {
        return verdict;
    }
    if says_yes(&c.name) {
        for words in question_around(r) {
            if let Some(cost) = match crate::needs_yes::press(&[words.as_str()], &[]) {
                Press::Ask { cost, .. } => Some(cost),
                Press::Leave { .. } => Some(crate::needs_yes::named(&words).unwrap_or(crate::needs_yes::Cost::Agree)),
                Press::Go => None,
            } {
                return Press::Ask { name: c.name.clone(), cost };
            }
        }
    }
    Press::Go
}

/// Does nobody say what it is called? Then it is asked about, whatever it is.
fn nameless(r: &Reading, hit: Hit, act: &Act) -> bool {
    let Hit::Control(n) = hit else { return false };
    let c = &r.controls[n];
    c.from >= NameFrom::Id && !matches!(act, Act::Show | Act::Right | Act::Fill { .. }) && !matches!(c.role, Role::Field | Role::Drop | Role::Date | Role::Slider)
}

// ── what waits, and what was last ───────────────────────────────────────────

/// A press that waits for a yes or a number.
#[derive(Debug, Clone)]
struct Held {
    act: Act,
    name: String,
    area: Area,
    window: isize,
    to: Option<Area>,
    until: Instant,
}
static HELD: Mutex<Option<Held>> = Mutex::new(None);

#[derive(Debug, Clone)]
struct Last {
    area: Area,
    role: Option<Role>,
    name: String,
    window: isize,
    at: Instant,
}
static LAST: Mutex<Option<Last>> = Mutex::new(None);

/// "That one below" means the one from this long ago at most.
const LAST_FOR: Duration = Duration::from_secs(90);
const HELD_FOR: Duration = Duration::from_secs(45);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The answer to "which one?" in words, as the number on the screen (they go from the top, each line from the left).
pub(crate) fn answer(text: &str, count: usize) -> Option<usize> {
    let t = text.trim().trim_end_matches(['.', '!', '?', ',']).to_lowercase();
    let t = ["click on ", "click ", "press ", "tap ", "i mean ", "no ", "take ", "choose "].iter().fold(t.as_str(), |t, p| t.strip_prefix(p).unwrap_or(t));
    let t = t.strip_prefix("the ").unwrap_or(t);
    let t = t.strip_suffix(" one").or_else(|| t.strip_suffix(" button")).unwrap_or(t);
    let n = match t {
        "first" | "upper" | "top" | "left" | "one on the left" | "one on top" | "one at the top" | "one above" => 1,
        "second" => 2,
        "third" => 3,
        "fourth" => 4,
        "fifth" => 5,
        "last" | "lower" | "bottom" | "right" | "one on the right" | "one at the bottom" | "one below" => count,
        _ => return None,
    };
    // of three, "left" and "upper" are no answer
    let place = !matches!(t, "first" | "second" | "third" | "fourth" | "fifth" | "last");
    (n <= count && !(place && count != 2)).then_some(n)
}

fn short(name: &str) -> String {
    let n = name.trim();
    if n.is_empty() {
        return "it".into();
    }
    if n.chars().count() > 40 {
        return format!("{}...", n.chars().take(38).collect::<String>().trim_end());
    }
    n.to_string()
}

fn leave(name: &str) -> String {
    format!("{} looks like a button that sends, deletes or pays. I leave that press to you, sir.", short(name))
}

/// What NEXUS says after it did it. `seen` false: it was done, and nothing on the screen changed.
fn told(act: &Act, name: &str, seen: bool) -> String {
    let n = short(name);
    match (act, seen) {
        (Act::Press, true) => format!("Clicked {n}, sir."),
        (Act::Press, false) => format!("I pressed {n}, sir, but I see no change."),
        (Act::Double, true) => format!("Double-clicked {n}, sir."),
        (Act::Double, false) => format!("I double-clicked {n}, sir, but I see no change."),
        (Act::Right, true) => format!("Right-clicked {n}, sir."),
        (Act::Right, false) => format!("I right-clicked {n}, sir, but no menu came up."),
        (Act::Show, true) => format!("Here is {n}, sir."),
        (Act::Show, false) => format!("I couldn't scroll to {n}, sir."),
        (Act::Tick { on: true }, true) => format!("{n} is on, sir."),
        (Act::Tick { on: false }, true) => format!("{n} is off, sir."),
        (Act::Tick { .. }, false) => format!("I pressed {n}, sir, but it did not change."),
        (Act::Choose { option }, true) => format!("Chose {option}, sir."),
        (Act::Choose { option }, false) => format!("I pressed {option}, sir, but {n} did not change."),
        (Act::Fill { .. }, true) => format!("Filled in {n}, sir."),
        (Act::Fill { .. }, false) => format!("I wrote into {n}, sir, but I can't read it back."),
        (Act::Drag { .. }, true) => format!("Moved {n}, sir."),
        (Act::Drag { .. }, false) => format!("I dragged {n}, sir, but I see no change."),
    }
}

// ── doing it ────────────────────────────────────────────────────────────────

/// The sentence, from reading the window to the answer. Blocking.
#[cfg(target_os = "windows")]
pub(crate) fn carry_out<R: tauri::Runtime>(app: &tauri::AppHandle<R>, request: &Request) -> Out {
    use crate::click_target::{choose, choose_place, spoken, which_one, Before, Choice};
    use crate::desktop_hands::{read_window, see_colors, Live};
    let started = Instant::now();
    let stop = || crate::ghost_guard::stop_requested();
    let mut front = crate::desktop_native::foreground();
    for _ in 0..8 {
        if front.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        front = crate::desktop_native::foreground();
    }
    let Some(window) = front else { return Out::Say("I don't see an app window in front, sir.".into()) };
    crate::needs_yes::get_ready();
    let before = Before {
        last: lock(&LAST).as_ref().filter(|l| l.window == window.hwnd && l.at.elapsed() < LAST_FOR).map(|l| (l.area, l.role, l.name.clone())),
        mouse: crate::live::commands::mouse::current_pos(),
    };
    let colors = crate::click_target::names_a_color(&request.target);
    let look = |whole: bool| -> Result<(Live, Reading), String> {
        let live = read_window(&window, whole)?;
        let mut r = live.reading();
        if colors {
            see_colors(&mut r);
        }
        Ok((live, r))
    };
    let (mut live, mut r) = match look(false) {
        Ok(x) => x,
        Err(why) => return Out::Say(format!("{} Please try again, sir.", why.trim())),
    };
    let read_ms = started.elapsed().as_millis() as u64;
    let mut choice = choose(request, &r, &before);
    // it may be scrolled away, folded in, or told late
    if matches!(choice, Choice::Nothing(_) | Choice::Unsure(_)) {
        if let Ok((l, whole)) = look(true) {
            let second = choose(request, &whole, &before);
            if !matches!(second, Choice::Nothing(_)) {
                (live, r, choice) = (l, whole, second);
            }
        }
    }
    // a program that names nothing: its words, read from the picture
    if matches!(choice, Choice::Nothing(_)) && !matches!(request.act, Act::Fill { .. } | Act::Tick { .. }) {
        let mut read = r.clone();
        read.words.extend(words_in_picture(app, &window, r.window));
        choice = choose(request, &read, &before);
        if matches!(choice, Choice::One(Hit::Words(_)) | Choice::Ask(_)) {
            r = read;
        }
    }
    // out of view: bring it here, then look again
    let scroll_to = match &choice {
        Choice::Away(i) => Some(*i),
        Choice::Ask(h) if h.iter().all(|h| matches!(h, Hit::Control(i) if !r.controls[*i].in_view)) => h.first().and_then(|h| if let Hit::Control(i) = h { Some(*i) } else { None }),
        _ => None,
    };
    if let Some(i) = scroll_to {
        let name = r.controls[i].name.clone();
        let shown = live.act(&r, Hit::Control(i), &Act::Show, None, true, &stop);
        if request.act == Act::Show {
            let seen = shown.as_ref().is_ok_and(|d| d.seen);
            return Out::Say(shown.map_or_else(|e| e, |_| told(&Act::Show, &name, seen)));
        }
        std::thread::sleep(Duration::from_millis(120));
        match look(false) {
            Ok(x) => (live, r) = x,
            Err(why) => return Out::Say(why),
        }
        choice = choose(request, &r, &before);
        if matches!(choice, Choice::Away(_)) {
            return Out::Say(format!("{} is out of view, sir, and I couldn't scroll to it.", short(&name)));
        }
    }
    let hit = match choice {
        Choice::One(h) => h,
        Choice::Unsure(h) => {
            let a = r.area_of(h);
            let name = r.name_of(h).to_string();
            hold(&request.act, &name, a, window.hwnd, None);
            let (x, y) = a.center();
            return Out::Confirm { question: format!("Do you mean {}, sir?", spoken(&r, h)), what: Waiting::Press { name, x, y, window: window.hwnd } };
        }
        Choice::Ask(hits) => {
            let places = hits
                .iter()
                .map(|h| {
                    let a = r.area_of(*h);
                    crate::screen::UiElement { name: r.name_of(*h).to_string(), kind: String::new(), x: a.x, y: a.y, w: a.w, h: a.h }
                })
                .collect();
            return Out::Which { act: request.act.clone(), question: which_one(&r, &hits), window: window.hwnd, places };
        }
        Choice::Grey(i) => return Out::Say(format!("{} is greyed out, sir.", short(&r.controls[i].name))),
        Choice::Away(_) => return Out::NotFound,
        Choice::Nothing(names) if names.is_empty() => return Out::NotFound,
        Choice::Nothing(names) if matches!(request.act, Act::Press) && !before_known(&request.target) => {
            tracing::info!("[CLICK] nothing by that name; near: {}", names.len());
            return Out::NotFound;
        }
        Choice::Nothing(names) => return Out::Say(format!("I don't see that, sir. There is {}.", names.join(", "))),
    };
    let to = match &request.act {
        Act::Drag { to } => match choose_place(to, &r, &before) {
            Choice::One(h) => Some((r.area_of(h), r.name_of(h).to_string())),
            _ => return Out::Say(format!("I'm not sure where {to} is, sir, so I moved nothing.")),
        },
        _ => None,
    };
    let name = r.name_of(hit).to_string();
    let area = r.area_of(hit);
    let verdict = gate(&request.act, &r, hit, to.as_ref().map(|t| t.1.as_str()));
    let ghost = crate::ghost::session_active();
    let question = match &verdict {
        Press::Leave { name } => return Out::Say(leave(name)),
        // Ghost Mode obeys without this question
        Press::Ask { .. } if ghost => None,
        Press::Ask { name, cost } => Some(crate::needs_yes::press_question(name, *cost)),
        Press::Go if nameless(&r, hit, &request.act) && !ghost => Some(format!("I see {} there, sir. Shall I press it?", if name.is_empty() { spoken(&r, hit) } else { format!("something its program calls {}", short(&name)) })),
        Press::Go => None,
    };
    if let Some(question) = question {
        hold(&request.act, &name, area, window.hwnd, to.map(|t| t.0));
        let (x, y) = area.center();
        return Out::Confirm { what: Waiting::Press { name, x, y, window: window.hwnd }, question };
    }
    let line = press(&live, &r, hit, &request.act, to.map(|t| t.0), &window);
    tracing::info!("[CLICK] {} controls read in {read_ms} ms, done after {} ms", r.controls.len(), started.elapsed().as_millis());
    Out::Say(line)
}

/// "That one below" with nothing before it is no name to look for with a picture model.
fn before_known(target: &str) -> bool {
    let t = target.trim();
    t.starts_with("that one") || t.starts_with("the one") || t.starts_with("one ")
}

#[cfg(target_os = "windows")]
fn hold(act: &Act, name: &str, area: Area, window: isize, to: Option<Area>) {
    *lock(&HELD) = Some(Held { act: act.clone(), name: name.to_string(), area, window, to, until: Instant::now() + HELD_FOR });
}

#[cfg(target_os = "windows")]
fn words_in_picture<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &crate::desktop_control::WindowIdentity, area: Area) -> Vec<crate::control_tree::Words> {
    let (mw, mh) = crate::screen::primary_monitor_size().unwrap_or((1920, 1080));
    // a bank or a password manager is not read
    if crate::screen_context::collect_window_blocking(mw, mh).sensitive || crate::desktop_native::check_window(window).is_err() {
        return Vec::new();
    }
    let Some(seen) = area.meet(&Area::new(0, 0, mw, mh)) else { return Vec::new() };
    let region = crate::ghost_locate::Rect { x: seen.x, y: seen.y, w: seen.w, h: seen.h };
    let Some(bgra) = crate::ghost_vision::capture_without_nexus(app, region) else { return Vec::new() };
    let lines = crate::ocr::recognize_bgra(&bgra, seen.w as u32, seen.h as u32).unwrap_or_default();
    lines.iter().flat_map(|l| phrases(l, (seen.x, seen.y))).collect()
}

/// A line of recognised words, cut where a wide gap stands: "File   Edit   View" are three names.
fn phrases(line: &[crate::ghost_locate::Word], at: (i32, i32)) -> Vec<crate::control_tree::Words> {
    let mut out: Vec<crate::control_tree::Words> = Vec::new();
    let mut right = f32::MIN;
    for w in line {
        let area = Area::new(at.0 + w.x as i32, at.1 + w.y as i32, w.w as i32, w.h as i32);
        match out.last_mut() {
            Some(p) if w.x - right < w.h * 0.9 => {
                p.text.push(' ');
                p.text.push_str(&w.text);
                let (r, b, y) = (area.right().max(p.area.right()), area.bottom().max(p.area.bottom()), area.y.min(p.area.y));
                p.area = Area::new(p.area.x, y, r - p.area.x, b - y);
            }
            _ => out.push(crate::control_tree::Words { text: w.text.clone(), area, row: None, heading: 0, in_view: true }),
        }
        right = w.x + w.w;
    }
    out
}

/// The press itself, and what was seen.
#[cfg(target_os = "windows")]
fn press(live: &crate::desktop_hands::Live, r: &Reading, hit: Hit, act: &Act, to: Option<Area>, window: &crate::desktop_control::WindowIdentity) -> String {
    let stop = || crate::ghost_guard::stop_requested();
    let name = crate::click_target::spoken(r, hit);
    let area = r.area_of(hit);
    let role = if let Hit::Control(n) = hit { Some(r.controls[n].role) } else { None };
    *lock(&LAST) = Some(Last { area, role, name: r.name_of(hit).to_string(), window: window.hwnd, at: Instant::now() });
    let done = live.act(r, hit, act, to, true, &stop);
    match (act, done) {
        (Act::Choose { option }, Ok(_)) => choose_option(live, r, hit, option, window),
        // the program takes no text that way: the cursor goes there and it is typed
        (Act::Fill { text }, Err(why)) if why.contains("typed") => type_it(live, r, hit, text, &name),
        (_, Ok(d)) => told(act, &name, d.seen),
        (_, Err(why)) => with_sir(&why),
    }
}

fn with_sir(why: &str) -> String {
    if why.contains("sir") { why.to_string() } else { format!("{}, sir.", why.trim().trim_end_matches('.')) }
}

#[cfg(target_os = "windows")]
fn type_it(live: &crate::desktop_hands::Live, r: &Reading, hit: Hit, text: &str, name: &str) -> String {
    let stop = || crate::ghost_guard::stop_requested();
    if let Err(why) = live.act(r, hit, &Act::Press, None, true, &stop) {
        return with_sir(&why);
    }
    match crate::desktop_native::insert_text_checked(text, || crate::live::commands::keyboard::type_text(text)) {
        Ok(seen) => told(&Act::Fill { text: text.to_string() }, name, seen),
        Err(_) => format!("I couldn't type into {name}, sir."),
    }
}

/// The list is open: find the option in it and press that.
#[cfg(target_os = "windows")]
fn choose_option(live: &crate::desktop_hands::Live, r: &Reading, list: Hit, option: &str, window: &crate::desktop_control::WindowIdentity) -> String {
    use crate::click_target::{choose, Before, Choice};
    let stop = || crate::ghost_guard::stop_requested();
    let end = Instant::now() + Duration::from_millis(1200);
    let ask = Request { act: Act::Press, target: option.to_string() };
    let mut names: Vec<String> = Vec::new();
    while Instant::now() < end && !stop() {
        if let Ok(now) = crate::desktop_hands::read_window(window, true) {
            let mut open = now.reading();
            // only what the open list holds, or another button called "Large" would do
            open.words.clear();
            for c in &mut open.controls {
                c.enabled &= matches!(c.role, Role::Item | Role::Menu | Role::Radio | Role::Check);
            }
            open.controls.retain(|c| c.enabled);
            names = open.controls.iter().filter(|c| c.on_top && !c.name.is_empty()).map(|c| c.name.clone()).take(5).collect();
            let found = match choose(&ask, &open, &Before::default()) {
                Choice::One(h) => Some(h),
                Choice::Away(n) => Some(Hit::Control(n)),
                _ => None,
            };
            if let Some(h) = found {
                // "choose delete from the actions menu" is a press like any other
                if crate::needs_yes::press(&[open.name_of(h)], &[]) != Press::Go {
                    return leave(open.name_of(h));
                }
                let act = Act::Choose { option: open.name_of(h).to_string() };
                return match now.act(&open, h, &Act::Press, None, true, &stop) {
                    Ok(d) => told(&act, r.name_of(list), d.seen),
                    Err(why) => with_sir(&why),
                };
            }
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    if let Hit::Control(n) = list {
        live.fold(r, n);
    }
    if names.is_empty() {
        return format!("I don't see {option} in that list, sir.");
    }
    format!("I don't see {option} in that list, sir. It has {}.", names.join(", "))
}

/// Presses what a yes or a number was given for, when it is still there. `None`: this press was not asked about here.
/// Blocking.
pub(crate) fn after_yes(name: &str, x: i32, y: i32, window: isize) -> Option<String> {
    let held = lock(&HELD).take()?;
    if held.name != name || held.window != window || held.area.center() != (x, y) || Instant::now() > held.until {
        return None;
    }
    match press_held(held, true) {
        Out::Say(line) => Some(line),
        _ => None,
    }
}

/// The same for a number on the screen.
pub(crate) fn after_number(act: &Act, place: &crate::screen::UiElement, window: isize) -> Out {
    let area = Area::new(place.x, place.y, place.w, place.h);
    let held = Held { act: act.clone(), name: place.name.clone(), area, window, to: None, until: Instant::now() + HELD_FOR };
    // a number says which one, not that it may be sent or deleted
    press_held(held, false)
}

#[cfg(target_os = "windows")]
fn press_held(held: Held, allowed: bool) -> Out {
    let Some(window) = crate::desktop_native::foreground().filter(|w| w.hwnd == held.window) else {
        return Out::Say("Another window came to the front, so I pressed nothing, sir.".into());
    };
    let live = match crate::desktop_hands::read_window(&window, false) {
        Ok(l) => l,
        Err(why) => return Out::Say(with_sir(&why)),
    };
    let mut r = live.reading();
    let near = |a: &Area| (a.center().0 - held.area.center().0).abs() <= 6 && (a.center().1 - held.area.center().1).abs() <= 6;
    let hit = r.controls.iter().position(|c| c.in_view && c.enabled && c.name == held.name && near(&c.area)).map(Hit::Control);
    let hit = hit.or_else(|| r.words.iter().position(|w| w.in_view && w.text == held.name && near(&w.area)).map(Hit::Words));
    let Some(hit) = hit else {
        return Out::Say("The window has changed, so I pressed nothing, sir.".into());
    };
    if !allowed {
        match gate(&held.act, &r, hit, None) {
            Press::Leave { name } => return Out::Say(leave(&name)),
            Press::Ask { name, cost } if !crate::ghost::session_active() => {
                let (x, y) = held.area.center();
                let what = Waiting::Press { name: held.name.clone(), x, y, window: held.window };
                *lock(&HELD) = Some(held);
                return Out::Confirm { what, question: crate::needs_yes::press_question(&name, cost) };
            }
            _ => {}
        }
    }
    if let Hit::Control(n) = hit {
        r.controls[n].area = held.area;
    }
    Out::Say(press(&live, &r, hit, &held.act, held.to, &window))
}

#[cfg(not(target_os = "windows"))]
fn press_held(held: Held, _allowed: bool) -> Out {
    let _ = (held.act, held.area, held.window, held.to);
    Out::Say("I can only click on Windows, sir.".into())
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn carry_out<R: tauri::Runtime>(_app: &tauri::AppHandle<R>, _request: &Request) -> Out {
    Out::NotFound
}
