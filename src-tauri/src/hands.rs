//! Four cursors that carry out one plan together (plan 309). Knows nothing about Windows and has no clock of its own: it
//! is told what happened and answers with what to do next. `hands_run` does that on the desktop, the simulation in
//! `scripts/clicking-harness` does it a million times.
//!
//! The rules: a step runs when everything it waits for is done **and seen to have worked**; in one program one thing at a
//! time, in order; different programs together; a press without effect stops everything behind it; something that costs
//! waits for a yes while the others stand still; a stop ends all four at once.

use crate::click_target::Act;
use crate::control_tree::Area;

pub const HANDS: usize = 4;
const MOST_STEPS: usize = 40;
/// How long a target may take to appear once it is its turn.
const APPEARS: u64 = 8_000;
/// A program that does not answer for this long is left alone.
const ANSWERS: u64 = 10_000;
const LOOK_AGAIN: u64 = 120;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Step {
    pub id: u32,
    pub program: String,
    pub target: String,
    #[serde(flatten)]
    pub action: Act,
    #[serde(default)]
    pub after: Vec<u32>,
    #[serde(default)]
    pub risky: bool,
}

/// A target that was found.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    pub name: String,
    pub area: Area,
    /// What pressing it would cost, as the question to ask first.
    pub ask: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    At(Spot),
    /// Not there yet: it may appear after an earlier press.
    NotYet,
    /// It cannot be told which one, and why.
    Unclear(String),
    /// The program is not there.
    Gone(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pressed {
    Worked,
    NoEffect,
    /// It was no longer where it was found, so nothing was pressed.
    Moved,
    /// Only possible with the real mouse or keyboard, with the window in front. Nothing was pressed.
    NeedsFront,
    /// Stopped before it was pressed.
    Stopped,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Found(Vec<(usize, Found)>),
    Pressed(usize, Pressed),
    Stop(String),
    Yes,
    No,
    /// Time has passed.
    Tick,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// Look for these targets, all in one program, with one reading.
    Look(Vec<usize>),
    /// `front`: with the real mouse or keyboard; nothing else is pressed meanwhile.
    Press { step: usize, spot: Spot, front: bool },
    /// The press is done: a short ring there.
    Ring { hand: usize, at: Area },
    Home(usize),
    /// Nothing is pressed until there is an answer.
    Ask { step: usize, question: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Waiting,
    Pressing,
    Done,
    Failed(String),
    /// Something before it did not work.
    Dropped,
}

#[derive(Debug, Clone)]
struct Item {
    step: Step,
    /// Positions of the steps before it: those it names, and the one before it in the same program.
    needs: Vec<usize>,
    state: State,
    spot: Option<Spot>,
    /// Since when it is its turn.
    turn: Option<u64>,
    since: u64,
    look_at: u64,
    looking: bool,
    /// The name a yes was given for.
    allowed: Option<String>,
    front: bool,
    moved: u8,
}

#[derive(Debug, Clone)]
pub struct Hands {
    items: Vec<Item>,
    /// The order in which everything can run.
    line: Vec<usize>,
    hand: [Option<usize>; HANDS],
    count: usize,
    asked: Option<usize>,
    stopped: Option<String>,
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

impl Hands {
    /// `count`: how many cursors, one to four.
    pub fn new(steps: Vec<Step>, count: usize) -> Result<Hands, String> {
        if steps.is_empty() || steps.len() > MOST_STEPS {
            return Err(format!("A plan has 1 to {MOST_STEPS} steps."));
        }
        let mut needs: Vec<Vec<usize>> = Vec::new();
        for (n, s) in steps.iter().enumerate() {
            if steps[..n].iter().any(|o| o.id == s.id) {
                return Err(format!("Two steps have the number {}.", s.id));
            }
            let mut all = Vec::new();
            for id in &s.after {
                match steps.iter().position(|o| o.id == *id) {
                    Some(at) if at != n => all.push(at),
                    _ => return Err(format!("Step {} waits for step {id}, which is not there.", s.id)),
                }
            }
            needs.push(all);
        }
        let mut line: Vec<usize> = Vec::new();
        while line.len() < steps.len() {
            match (0..steps.len()).find(|n| !line.contains(n) && needs[*n].iter().all(|b| line.contains(b))) {
                Some(n) => line.push(n),
                None => return Err("The steps wait for each other.".into()),
            }
        }
        // one window handles its presses one after another, so the order there is fixed
        for (at, n) in line.iter().enumerate() {
            if let Some(before) = line[..at].iter().rev().find(|b| same(&steps[**b].program, &steps[*n].program)) {
                if !needs[*n].contains(before) {
                    needs[*n].push(*before);
                }
            }
        }
        let items = steps.into_iter().zip(needs).map(|(step, needs)| Item { step, needs, state: State::Waiting, spot: None, turn: None, since: 0, look_at: 0, looking: false, allowed: None, front: false, moved: 0 }).collect();
        Ok(Hands { items, line, hand: [None; HANDS], count: count.clamp(1, HANDS), asked: None, stopped: None })
    }

    pub fn step(&self, n: usize) -> &Step {
        &self.items[n].step
    }
    #[cfg(test)]
    pub fn state(&self, n: usize) -> &State {
        &self.items[n].state
    }

    /// Nothing left to do: all done, or stopped.
    pub fn finished(&self) -> bool {
        self.stopped.is_some() || self.items.iter().all(|i| matches!(i.state, State::Done | State::Failed(_) | State::Dropped))
    }
    /// Waits for a yes.
    pub fn asks(&self) -> bool {
        self.asked.is_some() && !self.finished()
    }

    pub fn take(&mut self, now: u64, event: Event) -> Vec<Order> {
        let mut out = Vec::new();
        if self.stopped.is_some() {
            return out;
        }
        match event {
            Event::Stop(why) => {
                self.stopped = Some(why);
                self.asked = None;
                out.extend((0..HANDS).filter(|h| self.hand[*h].take().is_some()).map(Order::Home));
                return out;
            }
            Event::Found(all) => {
                for (n, found) in all {
                    self.found(now, n, found);
                }
            }
            Event::Pressed(n, how) => self.pressed(now, n, how, &mut out),
            Event::Yes => {
                if let Some(n) = self.asked.take() {
                    let i = &mut self.items[n];
                    i.allowed = i.spot.as_ref().map(|s| s.name.clone());
                    // the answer took a while: look again before the press
                    for i in &mut self.items {
                        i.looking = false;
                        i.spot = None;
                        i.look_at = now;
                        i.turn = i.turn.map(|_| now);
                    }
                }
            }
            Event::No => {
                if let Some(n) = self.asked.take() {
                    self.items[n].state = State::Failed("you said no".into());
                }
            }
            Event::Tick => {}
        }
        self.too_long(now);
        self.drop_behind();
        self.hand_out(&mut out);
        self.go_on(now, &mut out);
        out
    }

    fn found(&mut self, now: u64, n: usize, found: Found) {
        let turn = self.is_turn(n);
        let i = &mut self.items[n];
        // a program that answers after it was given up changes nothing
        if !std::mem::take(&mut i.looking) || i.state != State::Waiting {
            return;
        }
        i.look_at = now + LOOK_AGAIN;
        match found {
            Found::At(spot) => i.spot = Some(spot),
            Found::NotYet => i.spot = None,
            Found::Gone(why) | Found::Unclear(why) if turn => i.state = State::Failed(why),
            Found::Gone(_) | Found::Unclear(_) => i.spot = None,
        }
    }

    fn pressed(&mut self, now: u64, n: usize, how: Pressed, out: &mut Vec<Order>) {
        if self.items[n].state != State::Pressing {
            return;
        }
        let ring = self.items[n].spot.as_ref().map(|s| s.area);
        let program = self.items[n].step.program.clone();
        // whatever happened, this program may look different now
        for i in self.items.iter_mut().filter(|i| same(&i.step.program, &program)) {
            i.spot = None;
            i.look_at = now;
        }
        let i = &mut self.items[n];
        i.turn = Some(now);
        i.state = match how {
            Pressed::Worked => State::Done,
            Pressed::NoEffect => State::Failed("nothing changed after the press".into()),
            Pressed::Failed(why) => State::Failed(why),
            Pressed::Stopped => State::Failed("it was stopped".into()),
            Pressed::NeedsFront if i.front => State::Failed("it cannot be pressed".into()),
            Pressed::NeedsFront => {
                i.front = true;
                State::Waiting
            }
            Pressed::Moved if i.moved >= 5 => State::Failed("it does not stand still".into()),
            Pressed::Moved => {
                i.moved += 1;
                State::Waiting
            }
        };
        if self.items[n].state == State::Done {
            if let (Some(hand), Some(at)) = (self.hand.iter().position(|h| *h == Some(n)), ring) {
                out.push(Order::Ring { hand, at });
            }
        }
    }

    /// Everything before it is done and seen to have worked.
    pub fn is_turn(&self, n: usize) -> bool {
        self.items[n].needs.iter().all(|b| self.items[*b].state == State::Done)
    }

    fn too_long(&mut self, now: u64) {
        if self.asked.is_some() {
            return;
        }
        for n in 0..self.items.len() {
            // without a free cursor nobody has looked for it yet
            let turn = self.is_turn(n) && self.hand.contains(&Some(n));
            let i = &mut self.items[n];
            if i.state == State::Waiting && turn && i.turn.is_none() {
                i.turn = Some(now);
            }
            let hangs = (i.state == State::Pressing || i.looking) && now > i.since + ANSWERS;
            if hangs {
                i.looking = false;
            }
            if hangs && matches!(i.state, State::Pressing | State::Waiting) {
                i.state = State::Failed(format!("{} does not answer", i.step.program));
            } else if i.state == State::Waiting && !i.looking && i.spot.is_none() && i.turn.is_some_and(|t| now > t + APPEARS) {
                i.state = State::Failed(format!("I don't see {}", i.step.target));
            }
        }
    }

    fn drop_behind(&mut self) {
        for at in 0..self.line.len() {
            let n = self.line[at];
            if self.items[n].state == State::Waiting && self.items[n].needs.iter().any(|b| matches!(self.items[*b].state, State::Failed(_) | State::Dropped)) {
                self.items[n].state = State::Dropped;
            }
        }
    }

    /// Which cursor goes to which step: those whose turn it is first, then those that come next.
    fn hand_out(&mut self, out: &mut Vec<Order>) {
        let mut next: Vec<usize> = self.line.iter().copied().filter(|n| matches!(self.items[*n].state, State::Waiting | State::Pressing)).collect();
        next.sort_by_key(|n| (self.items[*n].state != State::Pressing, !self.is_turn(*n)));
        next.truncate(self.count);
        for h in 0..HANDS {
            if self.hand[h].is_some_and(|n| !next.contains(&n)) {
                self.hand[h] = None;
                // it has somewhere else to go, or goes home
                if !next.iter().any(|n| !self.hand.contains(&Some(*n))) {
                    out.push(Order::Home(h));
                }
            }
        }
        for n in next {
            if self.hand.contains(&Some(n)) {
                continue;
            }
            if let Some(h) = (0..self.count).find(|h| self.hand[*h].is_none()) {
                self.hand[h] = Some(n);
            }
        }
    }

    fn go_on(&mut self, now: u64, out: &mut Vec<Order>) {
        if self.asked.is_some() || self.finished() {
            return;
        }
        let held: Vec<usize> = self.line.iter().copied().filter(|n| self.hand.contains(&Some(*n))).collect();
        let costs = |i: &Item| i.spot.as_ref().filter(|s| (i.step.risky || s.ask.is_some()) && i.allowed.as_ref() != Some(&s.name)).map(|s| s.ask.clone().unwrap_or_else(|| format!("Shall I press {}, sir?", s.name)));
        let busy = self.items.iter().any(|i| i.state == State::Pressing);
        // something that costs: nobody starts anything new, and when all are done it is asked
        if let Some((n, question)) = held.iter().filter(|n| self.items[**n].state == State::Waiting && self.is_turn(**n)).find_map(|n| costs(&self.items[*n]).map(|q| (*n, q))) {
            if !busy {
                self.asked = Some(n);
                out.push(Order::Ask { step: n, question });
            }
            // standing still is no reason to say that something did not appear
            for i in &mut self.items {
                i.turn = i.turn.map(|_| now);
            }
            return;
        }
        for &n in &held {
            let i = &self.items[n];
            if i.state != State::Waiting || i.looking || !self.is_turn(n) || self.program_busy(n) {
                continue;
            }
            let Some(spot) = i.spot.clone() else { continue };
            let pressing = self.items.iter().any(|i| i.state == State::Pressing);
            // the one real mouse and keyboard: alone
            if i.front && pressing || self.items.iter().any(|i| i.front && i.state == State::Pressing) {
                continue;
            }
            let front = i.front;
            let i = &mut self.items[n];
            i.state = State::Pressing;
            i.since = now;
            out.push(Order::Press { step: n, spot, front });
        }
        // one reading of a window finds all the targets in it
        let mut seen: Vec<usize> = Vec::new();
        for &n in &held {
            if seen.contains(&n) || self.program_busy(n) {
                continue;
            }
            let program = self.items[n].step.program.clone();
            let there: Vec<usize> = held.iter().copied().filter(|m| { let i = &self.items[*m]; same(&i.step.program, &program) && i.state == State::Waiting && i.spot.is_none() && now >= i.look_at }).collect();
            if there.is_empty() {
                continue;
            }
            for m in &there {
                self.items[*m].looking = true;
                self.items[*m].since = now;
            }
            seen.extend(&there);
            out.push(Order::Look(there));
        }
    }

    fn program_busy(&self, n: usize) -> bool {
        let program = &self.items[n].step.program;
        self.items.iter().any(|i| same(&i.step.program, program) && (i.state == State::Pressing || i.looking))
    }

    /// Which step each cursor is at, and where to draw it: at its target, or (without a place) waiting beside the window.
    /// Only drawn; no press waits for a cursor to arrive.
    pub fn places(&self) -> [Option<(usize, Option<Area>)>; HANDS] {
        self.hand.map(|h| h.map(|n| (n, self.items[n].spot.as_ref().map(|s| s.area))))
    }

    /// What NEXUS says at the end.
    pub fn told(&self) -> String {
        let all = self.items.len();
        let done = self.items.iter().filter(|i| i.state == State::Done).count();
        let count = |n: usize| if n == 1 { "1 step".to_string() } else { format!("{n} steps") };
        if let Some(why) = &self.stopped {
            return format!("Stopped, sir{}. {} of {} done.", if why.is_empty() { String::new() } else { format!(", {why}") }, done, count(all));
        }
        if done == all {
            return if all == 1 { "Done, sir.".into() } else { format!("Done, sir, all {}.", count(all)) };
        }
        let failed: Vec<String> = self.items.iter().filter_map(|i| if let State::Failed(why) = &i.state { Some(format!("{} in {}: {}", i.step.target, i.step.program, why.trim_end_matches('.').trim_end_matches(", sir"))) } else { None }).collect();
        let dropped = self.items.iter().filter(|i| i.state == State::Dropped).count();
        let behind = if dropped > 0 { format!(" I left out {} behind it.", count(dropped)) } else { String::new() };
        format!("I did {done} of {}, sir. {}.{behind}", count(all), failed.join(". "))
    }
}
