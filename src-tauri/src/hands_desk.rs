//! Carries a plan of `hands` out: every program gets its own thread, so four programs are pressed at the same time, and
//! a loop that looks every few milliseconds whether the owner wants it to stop. `Desk` is the desktop; on Windows it is
//! `WindowsDesk` below.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;

use crate::hands::{Event, Found, Hands, Order, Pressed, Spot, Step};

pub trait Desk: Send + Sync + 'static {
    /// Looks for targets of one program. `true`: it is that step's turn, so it may be scrolled to.
    fn look(&self, steps: &[(usize, Step, bool)]) -> Vec<(usize, Found)>;
    /// Presses it when it is still there, then looks whether it had an effect.
    fn press(&self, step: &Step, spot: &Spot, front: bool, stop: &dyn Fn() -> bool) -> Pressed;
    /// The thread that worked for one program ends: it lets go of what it kept. Windows itself does that too late: it then
    /// holds a lock that every other thread of NEXUS needs, and all of them stand still.
    fn leave(&self) {}
}
/// Also when a job panics.
struct Leave(Arc<dyn Desk>);
impl Drop for Leave {
    fn drop(&mut self) {
        self.0.leave();
    }
}

pub enum End {
    /// All done, or as far as it went.
    Told(String),
    /// Goes on with `Event::Yes` or `Event::No`.
    Asks { question: String, hands: Box<Hands> },
}

static CLOCK: Lazy<Instant> = Lazy::new(Instant::now);
/// So often the owner's hand and a "stop" are looked at. A stop has 100 ms.
const ROUND: Duration = Duration::from_millis(8);

type Job = Box<dyn FnOnce() + Send>;
/// One thread for each program: a program does one thing after another anyway, and what was read stays with its thread.
#[derive(Default)]
struct Threads(HashMap<String, mpsc::Sender<Job>>);
impl Threads {
    fn run(&mut self, desk: &Arc<dyn Desk>, program: &str, job: Job) {
        let to = self.0.entry(program.to_lowercase()).or_insert_with(|| {
            let (to, jobs) = mpsc::channel::<Job>();
            // ends when the plan is over and `to` is gone
            let leave = Leave(desk.clone());
            std::thread::spawn(move || {
                let _leave = leave;
                jobs.into_iter().for_each(|job| job());
            });
            to
        });
        let _ = to.send(job);
    }
}

/// `stop`: why everything has to stop, if so. `draw`: the cursors after each change; must not wait for anything.
pub fn carry_out(desk: Arc<dyn Desk>, mut hands: Hands, first: Event, stop: &dyn Fn() -> Option<String>, draw: &mut dyn FnMut(&Hands, &[Order])) -> End {
    let off = Arc::new(AtomicBool::new(false));
    let (tell, told) = mpsc::channel::<Event>();
    let now = || CLOCK.elapsed().as_millis() as u64;
    let mut threads = Threads::default();
    let whose = desk.clone();
    let mut event = first;
    loop {
        if let Some(why) = stop() {
            // first the switch every press looks at, then the rest
            off.store(true, Ordering::SeqCst);
            event = Event::Stop(why);
        }
        let orders = hands.take(now(), event);
        if !orders.is_empty() {
            draw(&hands, &orders);
        }
        let mut question = None;
        for order in orders {
            match order {
                Order::Look(all) => {
                    let steps: Vec<(usize, Step, bool)> = all.iter().map(|n| (*n, hands.step(*n).clone(), hands.is_turn(*n))).collect();
                    let Some(program) = steps.first().map(|s| s.1.program.clone()) else { continue };
                    let (desk, tell) = (desk.clone(), tell.clone());
                    threads.run(&whose, &program, Box::new(move || drop(tell.send(Event::Found(desk.look(&steps))))));
                }
                Order::Press { step, spot, front } => {
                    let (desk, tell, off, what) = (desk.clone(), tell.clone(), off.clone(), hands.step(step).clone());
                    let program = what.program.clone();
                    threads.run(&whose, &program, Box::new(move || {
                        let how = desk.press(&what, &spot, front, &|| off.load(Ordering::SeqCst));
                        let _ = tell.send(Event::Pressed(step, how));
                    }));
                }
                Order::Ask { question: q, .. } => question = Some(q),
                Order::Ring { .. } | Order::Home(_) => {}
            }
        }
        if hands.finished() {
            return End::Told(hands.told());
        }
        if let Some(question) = question {
            return End::Asks { question, hands: Box::new(hands) };
        }
        event = told.recv_timeout(ROUND).unwrap_or(Event::Tick);
    }
}

#[cfg(windows)]
pub use on_windows::*;

#[cfg(windows)]
mod on_windows {
    use super::*;
    use crate::click_target::{choose, names_a_color, Act, Before, Choice, Hit, Request};
    use crate::control_tree::Reading;
    use crate::desktop_control::WindowIdentity;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    use crate::desktop_hands::{read_watched, read_window, see_colors, Live, Watch, NEEDS_FRONT, TYPE_IT};

    pub struct WindowsDesk {
        /// The window of a program that is spoken of by name.
        pub window: Box<dyn Fn(&str) -> Option<WindowIdentity> + Send + Sync>,
        pub to_front: Box<dyn Fn(&WindowIdentity) -> bool + Send + Sync>,
        /// Types into the box that has the keyboard; whether the text was seen in it.
        pub type_text: Box<dyn Fn(&str) -> Result<bool, String> + Send + Sync>,
        /// The question to ask before this is pressed. An error: it is not pressed at all.
        pub ask: Box<dyn Fn(&Reading, Hit, &Act) -> Result<Option<String>, String> + Send + Sync>,
        /// While the real mouse or keyboard is used, moving it is not the owner's doing.
        pub own_input: Arc<AtomicBool>,
    }

    /// What is known of the program this thread works for.
    struct Seen {
        watch: Option<Watch>,
        live: Option<(Instant, Live, Reading)>,
        pid: u32,
    }
    thread_local! {
        static SEEN: std::cell::RefCell<Seen> = const { std::cell::RefCell::new(Seen { watch: None, live: None, pid: 0 }) };
    }
    /// So long a reading is good for the press right after it, also when the program does not say what changes in it.
    const FRESH: Duration = Duration::from_millis(120);

    fn see(w: &WindowIdentity, target: &str) -> Result<(Live, Reading), String> {
        let live = SEEN.with(|s| {
            let mut s = s.borrow_mut();
            if s.pid != w.pid {
                *s = Seen { watch: Watch::new(w.pid), live: None, pid: w.pid };
            }
            match &s.watch {
                Some(watch) => read_watched(w, watch),
                None => read_window(w, false),
            }
        })?;
        let mut r = live.reading();
        if names_a_color(target) {
            see_colors(&mut r);
        }
        Ok((live, r))
    }
    fn last() -> Option<(Instant, Live, Reading)> {
        SEEN.with(|s| s.borrow_mut().live.take())
    }
    fn keep(at: Instant, live: Live, r: Reading) {
        SEEN.with(|s| s.borrow_mut().live = Some((at, live, r)));
    }

    /// Has the owner touched the mouse or the keyboard? What NEXUS sends itself is not looked at.
    pub struct Owner {
        input: u32,
        mouse: (i32, i32),
        own: Arc<AtomicBool>,
        was_own: bool,
    }
    fn last_input() -> u32 {
        let mut i = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        unsafe { GetLastInputInfo(&mut i) };
        i.dwTime
    }
    fn mouse() -> (i32, i32) {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) };
        (p.x, p.y)
    }
    impl Owner {
        pub fn new(own: Arc<AtomicBool>) -> Self {
            Self { input: last_input(), mouse: mouse(), own, was_own: false }
        }
        pub fn acts(&mut self) -> bool {
            let (now, at, own) = (last_input(), mouse(), self.own.load(Ordering::SeqCst));
            // one more look after NEXUS's own input, which may arrive a little later
            if own || std::mem::replace(&mut self.was_own, own) {
                (self.input, self.mouse, self.was_own) = (now, at, own);
                return false;
            }
            if now == self.input {
                return false;
            }
            self.input = now;
            // a table that shakes is no hand on the mouse
            at == self.mouse || (at.0 - self.mouse.0).abs() + (at.1 - self.mouse.1).abs() > 8
        }
    }

    impl Desk for WindowsDesk {
        fn leave(&self) {
            let kept = SEEN.with(|s| std::mem::replace(&mut *s.borrow_mut(), Seen { watch: None, live: None, pid: 0 }));
            drop(kept);
        }

        fn look(&self, steps: &[(usize, Step, bool)]) -> Vec<(usize, Found)> {
            let Some((_, first, _)) = steps.first() else { return Vec::new() };
            let all = |f: Found| steps.iter().map(|(n, _, _)| (*n, f.clone())).collect::<Vec<_>>();
            let Some(w) = (self.window)(&first.program) else { return all(Found::Gone(format!("I don't see {} open", first.program))) };
            let colored = steps.iter().map(|(_, s, _)| s.target.as_str()).find(|t| names_a_color(t)).unwrap_or("");
            // no part came or went since the last look, and every target is still in its place: no need to read it again
            if let Some((live, r)) = last().filter(|_| colored.is_empty()).and_then(|(_, live, _)| live.refreshed(&w).map_err(|why| tracing::debug!("[hands] {} is read again: {why}", first.program)).ok()) {
                let found: Vec<_> = steps.iter().map(|(n, s, turn)| (*n, self.find(&live, &r, s, *turn))).collect();
                let good = |f: &Found| if let Found::At(spot) = f { hit_of(&r, spot).is_some_and(|h| live.still_good(&w, &r, h)) } else { false };
                if found.iter().all(|(_, f)| good(f)) {
                    keep(Instant::now(), live, r);
                    return found;
                }
            }
            let read_at = Instant::now();
            // a window that is just drawing itself may not answer; it is asked again
            let Ok((live, r)) = see(&w, colored) else { return all(Found::NotYet) };
            let found = steps.iter().map(|(n, s, turn)| (*n, self.find(&live, &r, s, *turn))).collect();
            keep(read_at, live, r);
            found
        }

        fn press(&self, step: &Step, spot: &Spot, front: bool, stop: &dyn Fn() -> bool) -> Pressed {
            let Some(w) = (self.window)(&step.program) else { return Pressed::Failed("its window was closed".into()) };
            if front {
                self.own_input.store(true, Ordering::SeqCst);
                let how = if (self.to_front)(&w) { self.do_it(&w, step, spot, true, stop) } else { Pressed::Failed("its window did not come to the front".into()) };
                self.own_input.store(false, Ordering::SeqCst);
                return how;
            }
            self.do_it(&w, step, spot, false, stop)
        }
    }

    /// The same control at the same place, or nothing.
    fn hit_of(r: &Reading, spot: &Spot) -> Option<Hit> {
        let near = |a: &crate::control_tree::Area| (a.x - spot.area.x).abs() <= 3 && (a.y - spot.area.y).abs() <= 3;
        let hit = r.controls.iter().position(|c| c.in_view && c.enabled && c.name == spot.name && near(&c.area)).map(Hit::Control);
        hit.or_else(|| r.words.iter().position(|x| x.in_view && x.text == spot.name && near(&x.area)).map(Hit::Words))
    }

    impl WindowsDesk {
        fn find(&self, live: &Live, r: &Reading, s: &Step, turn: bool) -> Found {
            let q = Request { act: s.action.clone(), target: s.target.clone() };
            let spot = |h: Hit, sure: bool| match (self.ask)(r, h, &s.action) {
                Err(why) => Found::Unclear(why),
                Ok(ask) => {
                    let name = r.name_of(h).to_string();
                    let ask = ask.or_else(|| (!sure).then(|| format!("Do you mean {name}, sir?")));
                    Found::At(Spot { name, area: r.area_of(h), ask })
                }
            };
            match choose(&q, r, &Before::default()) {
                Choice::One(h) => spot(h, true),
                Choice::Unsure(h) => spot(h, false),
                Choice::Ask(hits) => Found::Unclear(format!("{} controls fit", hits.len())),
                Choice::Away(i) if turn => {
                    let _ = live.act(r, Hit::Control(i), &Act::Show, None, false, &|| false);
                    Found::NotYet
                }
                Choice::Away(_) | Choice::Grey(_) | Choice::Nothing(_) => Found::NotYet,
            }
        }

        fn do_it(&self, w: &WindowIdentity, step: &Step, spot: &Spot, front: bool, stop: &dyn Fn() -> bool) -> Pressed {
            if stop() {
                return Pressed::Stopped;
            }
            let ready = last().filter(|(at, live, r)| !front && hit_of(r, spot).is_some_and(|h| live.still_good(w, r, h) || at.elapsed() < FRESH && live.window == *w));
            let (read_at, live, r) = match ready {
                Some(x) => x,
                None => {
                    let at = Instant::now();
                    let Ok((live, r)) = see(w, "") else { return Pressed::Moved };
                    (at, live, r)
                }
            };
            let Some(hit) = hit_of(&r, spot) else { return Pressed::Moved };
            let done = live.act(&r, hit, &step.action, None, front, stop);
            let plain = !matches!(step.action, Act::Choose { .. } | Act::Fill { .. }) && !front && done.as_ref().is_ok_and(|d| d.seen);
            let how = match (&step.action, done) {
                (_, Err(_)) if stop() => Pressed::Stopped,
                (Act::Choose { option }, Ok(_)) => match live.choose_in(&r, hit, option, front, &|name| self.plain_option(name), stop) {
                    // some lists take only a real press
                    Ok(Ok(d)) if !d.seen && !front => Pressed::NeedsFront,
                    Ok(Ok(d)) => seen(d.seen),
                    Ok(Err(_)) => Pressed::Failed(format!("it has no {option}")),
                    Err(why) => Pressed::Failed(why),
                },
                (_, Ok(d)) => seen(d.seen),
                (_, Err(why)) if why == NEEDS_FRONT || why == TYPE_IT && !front => Pressed::NeedsFront,
                (Act::Fill { text }, Err(why)) if why == TYPE_IT => match live.act(&r, hit, &Act::Press, None, true, stop) {
                    Ok(_) if !stop() => (self.type_text)(text).map_or_else(Pressed::Failed, seen),
                    Ok(_) => Pressed::Stopped,
                    Err(why) => Pressed::Failed(why),
                },
                (_, Err(why)) => Pressed::Failed(why),
            };
            if plain {
                // the next look asks whether it is still true
                keep(read_at, live, r);
            }
            how
        }

        /// An option that costs something is not chosen on the way.
        fn plain_option(&self, name: &str) -> Result<(), String> {
            let one = Reading { controls: Vec::new(), words: vec![crate::control_tree::Words { text: name.to_string(), area: Default::default(), row: None, heading: 0, in_view: true }], ..Default::default() };
            match (self.ask)(&one, Hit::Words(0), &Act::Press) {
                Ok(None) => Ok(()),
                Ok(Some(_)) => Err(format!("{name} needs your yes")),
                Err(why) => Err(why),
            }
        }
    }

    fn seen(yes: bool) -> Pressed {
        if yes { Pressed::Worked } else { Pressed::NoEffect }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::click_target::Act;
    use crate::control_tree::Area;
    use std::sync::Mutex;

    /// Programs that take their time, and a list of what was pressed when.
    struct Slow {
        takes: Duration,
        log: Mutex<Vec<(String, Instant)>>,
    }
    impl Desk for Slow {
        fn look(&self, steps: &[(usize, Step, bool)]) -> Vec<(usize, Found)> {
            steps.iter().map(|(n, s, _)| (*n, Found::At(Spot { name: s.target.clone(), area: Area::new(1, 1, 20, 20), ask: None }))).collect()
        }
        fn press(&self, step: &Step, _: &Spot, _: bool, stop: &dyn Fn() -> bool) -> Pressed {
            if stop() {
                return Pressed::Stopped;
            }
            self.log.lock().unwrap().push((step.target.clone(), Instant::now()));
            std::thread::sleep(self.takes);
            Pressed::Worked
        }
    }
    fn plan(n: u32) -> Vec<Step> {
        (1..=n).map(|i| Step { id: i, program: format!("p{}", i % 4), target: format!("b{i}"), action: Act::Press, after: vec![], risky: false }).collect()
    }
    fn run(count: usize, stop: &dyn Fn() -> Option<String>) -> (String, Duration, Arc<Slow>) {
        let desk = Arc::new(Slow { takes: Duration::from_millis(60), log: Mutex::default() });
        let started = Instant::now();
        let end = carry_out(desk.clone(), Hands::new(plan(8), count).unwrap(), Event::Tick, stop, &mut |_, _| {});
        let End::Told(line) = end else { panic!("asked") };
        (line, started.elapsed(), desk)
    }

    #[test]
    fn four_programs_take_at_most_half_the_time_of_one_cursor() {
        let (line, four, _) = run(4, &|| None);
        assert_eq!(line, "Done, sir, all 8 steps.");
        let (_, one, _) = run(1, &|| None);
        assert!(four * 2 <= one, "{four:?} against {one:?}");
    }

    #[test]
    fn a_stop_ends_everything_within_100_ms_and_nothing_is_pressed_afterwards() {
        let begin = Instant::now();
        let at = Duration::from_millis(80);
        let (line, took, desk) = run(4, &|| (begin.elapsed() >= at).then(|| "you moved the mouse".into()));
        assert!(line.starts_with("Stopped, sir, you moved the mouse."), "{line}");
        assert!(took < at + Duration::from_millis(100), "{took:?}");
        std::thread::sleep(Duration::from_millis(150));
        assert!(desk.log.lock().unwrap().iter().all(|(_, t)| *t < begin + at + Duration::from_millis(20)));
    }
}
