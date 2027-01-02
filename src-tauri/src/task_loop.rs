//! Larger tasks: look at the window, do one step, look again, compare with what was expected, and go on until the
//! task is seen to be done or there is a reason to stop and say why.
//!
//! The desktop, the model and the owner are traits, so the loop runs in tests without Windows, a key or a network.
//! The Windows side is `task_desktop`, the model side `task_model`.
//!
//! What it holds to, whatever the model answers:
//! - an answer is one step or up to eight, from a closed list (`reply`); they run one after another, each on a control
//!   that is on the screen at that moment, and the first that goes wrong takes the rest with it (`plan`);
//! - when the request is unclear, or fits two things on the screen, the owner is asked (`unclear`);
//! - the window in front must be the one the model was shown, and one that belongs to the task;
//! - sending, deleting, paying, merging and switching off wait for the owner's yes (`risk`), and a yes counts for
//!   exactly the step and the text the owner was asked about, once;
//! - "done" is decided here, from the screen (`finish`), never from the model's word;
//! - a step that changed nothing is tried in one other way, then reported;
//! - every pass of the loop costs one of a fixed number of model calls, so it always ends.
//!
//! Translated from two projects (see THIRD_PARTY_NOTICES.md):
//! - Opensky (`saadkamal/opensky`, MIT), `app/chat-completions.js`: the loop of a fresh look before every request, one
//!   correction for an answer that cannot be used but not two in a row, and its limits (20 rounds, the same step 5
//!   times, 12 times in a row for steps that move on); `app/controls/guard.js`: a step without a visible effect is not
//!   repeated, three of them end the task, wait until two pictures are alike before judging, ask again about a
//!   control that changed, never carry a yes over to another window.
//! - DeskDive (`lymvista/DeskDive`, MIT or Apache-2.0), `src/models/verify/mod.rs`: confirmed, contradicted or
//!   uncertain, where a mere change on the screen is never a confirmation; `src/control/block.rs`: a new window
//!   belongs to the task only if the same program owns it.
//!
//! NEXUS's own: named controls instead of points in a picture, the finish line read from the owner's sentence, and
//! the request format.

mod doubt;
#[cfg(test)]
pub(crate) mod facts;
mod files;
mod finish;
mod forms;
mod plan;
mod prompt;
mod reply;
mod risk;
mod sentence;
mod spoken;
mod steps;
mod sums;
#[cfg(test)]
mod tests;
mod unclear;

pub use files::{Deed, FileJob, FileReply, Moved, Thing};
pub use plan::{Action, Plan, Seen, Step, Target};
pub use prompt::{clean, tokens};
pub use reply::{Act, Expect, KEYS, MOST_TOKENS};
pub use risk::{Question, Risk};

use finish::Finish;
#[cfg(windows)]
pub(crate) use finish::names;
use plan::{Miss, Ready};
use reply::Reply;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Button,
    Link,
    Menu,
    Tab,
    Check,
    /// One line of text.
    Edit,
    /// Many lines: an editor or a mail body.
    Document,
    Cell,
    /// A row of a list.
    Item,
}

impl Role {
    pub fn takes_text(self) -> bool {
        matches!(self, Role::Edit | Role::Document | Role::Cell)
    }
}

/// One named control. `id` stays the same for as long as the control exists (UI Automation's runtime id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Control {
    pub id: u64,
    pub role: Role,
    pub name: String,
    /// What tells it from others of the same name: the row, the group or the caption beside it.
    pub near: String,
    /// The text in it. `None` when it has none or it cannot be read.
    pub value: Option<String>,
    /// Ticked, switched on or selected.
    pub on: Option<bool>,
    pub enabled: bool,
    /// A password field. Its value is never read.
    pub secure: bool,
    pub focused: bool,
}

impl Control {
    pub fn label(&self) -> String {
        format!("{} {}", self.near, self.name).trim().to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub id: u64,
    pub pid: u32,
    pub app: String,
    pub title: String,
}

/// A window as it is right now, in reading order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub window: Window,
    pub controls: Vec<Control>,
    pub texts: Vec<String>,
    /// The window says it is still loading.
    pub busy: bool,
    /// There is more than could be read: something missing here may still exist.
    pub cut: bool,
    /// It belongs to another window of its program: a question on top, not the program itself.
    pub dialog: bool,
}

impl View {
    pub fn control(&self, id: u64) -> Option<&Control> {
        self.controls.iter().find(|c| c.id == id)
    }

    /// Every readable string: names, values and plain text.
    pub fn strings(&self) -> impl Iterator<Item = &str> {
        self.controls
            .iter()
            .flat_map(|c| [c.name.as_str(), c.near.as_str(), c.value.as_deref().unwrap_or("")])
            .chain(self.texts.iter().map(String::as_str))
            .filter(|s| !s.is_empty())
    }
}

/// Why the owner stopped it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Halt {
    /// "Stop", Esc twice or the call key.
    Said,
    /// The owner's own mouse or keyboard.
    Hand,
}

/// Why the desktop did not do a step. In every case nothing, or nothing more, was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    /// The window or the control is no longer there or no longer in front.
    Moved,
    /// The owner stopped it while it ran.
    Halted,
    Failed(String),
}

pub trait Desktop {
    /// The window in front, now.
    fn look(&mut self) -> Result<View, String>;
    /// Another window, without bringing it to the front. `Ok(None)` only when it is closed: a window that went away
    /// can be the proof that something was sent. `Err` when it is there and cannot be read.
    fn look_at(&mut self, window: u64) -> Result<Option<View>, String>;
    /// The windows that are open, the one in front first. After `Open` this tells whose window a "Tip of the day" in
    /// front of the document is.
    fn windows(&self) -> Vec<Window> {
        vec![]
    }
    /// Do exactly this one step. Must check right before the first input that `window` is in front (not for `Open`),
    /// must watch `halted` while typing, and must return only when all input has been delivered.
    ///
    /// `Type` replaces the text of an `Edit` or a `Cell` and adds to the end of a `Document`.
    fn act(&mut self, window: &Window, act: &Act) -> Result<(), Blocked>;
    /// What pressing something with this name costs, when the platform knows more words for it than `risk` does. It can
    /// only add a question.
    fn costs(&self, _name: &str) -> Option<Risk> {
        None
    }
    /// Where the owner's folder of this name is ("desktop", "documents"). `None`: nobody knows.
    fn folder(&self, _name: &str) -> Option<String> {
        None
    }
    /// Work on files and folders themselves. Never writes over anything. `sure`: the owner said yes to exactly this job.
    fn files(&mut self, _job: &FileJob, _sure: bool) -> FileReply {
        FileReply::No("I can't work on files here".into())
    }
    /// Whether something lies at this path, looked up now. `None`: nobody can tell.
    fn file_there(&self, _path: &str) -> Option<bool> {
        None
    }
    /// Wait. Returns early when the owner stops it.
    fn pause(&mut self, ms: u64);
    fn now_ms(&self) -> u64;
    fn halted(&self) -> Option<Halt>;
}

/// One request. Nothing is kept between requests: each one says everything the model needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub system: &'static str,
    pub user: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    /// What the service says it used (input, output). `None`: estimated from the length.
    pub tokens: Option<(u32, u32)>,
}

pub trait Model {
    /// Ask once. Must give up soon after `halted` turns true, and must have its own timeout.
    fn ask(&mut self, request: &Request, halted: &dyn Fn() -> bool) -> Result<Answer, String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consent {
    Yes,
    No,
    /// No answer in time. Counts as no.
    Silent,
}

pub trait Owner {
    /// Ask before a risky step. Must give up soon after `halted` turns true.
    fn confirm(&mut self, question: &Question, halted: &dyn Fn() -> bool) -> Consent;
    /// Ask what is unclear and give back what the owner said, in their own words. `None`: no answer. Must give up
    /// soon after `halted` turns true.
    fn answer(&mut self, _question: &str, _halted: &dyn Fn() -> bool) -> Option<String> {
        None
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub rounds: u32,
    pub steps: u32,
    pub ms: u64,
    pub tokens: u32,
    /// Plain steps are taken without asking the model (`finish/hand.rs`). Off only in tests that are about the model.
    pub own_hand: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self { rounds: 40, steps: 40, ms: 300_000, tokens: 40_000, own_hand: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Steps,
    Time,
    Tokens,
}

/// How it ended. Only `Done` says that the task is done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// Everything the owner asked for was seen on the screen, listed here.
    Done(Vec<String>),
    /// The model says it is finished, but this was not seen, or was seen and not asked for.
    Unconfirmed(String),
    /// The model needs an answer from the owner to go on.
    Asks(String),
    Stopped(Halt),
    /// The owner said no, or nothing, to this step.
    Declined { step: String, silent: bool },
    /// A risky step ran and no result shows. It is never sent twice.
    Unsure(String),
    /// Nothing happened, and nothing happened the other way either.
    NoEffect(String),
    NotAsExpected(String),
    Repeating(String),
    /// Another window keeps coming to the front.
    WrongWindow(String),
    /// Only the owner types a password.
    Password(String),
    Limit(Limit),
    BadAnswers(String),
    ModelFailed(String),
    CannotSee(String),
    /// A file that is not there, or a place NEXUS may not touch.
    CannotDo(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The expected change was seen.
    AsExpected,
    /// Something changed; whether it is the right thing is not proven.
    Changed,
    /// Something else happened.
    Otherwise,
    Nothing,
}

/// A step that ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Did {
    pub what: String,
    pub result: Outcome,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub end: End,
    pub steps: Vec<Did>,
    pub rounds: u32,
    pub tokens_in: u32,
    pub tokens_out: u32,
    pub ms: u64,
}

impl Report {
    /// What NEXUS says. Only a seen result is called done.
    pub fn spoken(&self) -> String {
        let n = self.steps.len();
        let after = match n {
            0 => "I did nothing yet".to_string(),
            1 => "I did 1 step".to_string(),
            n => format!("I did {n} steps"),
        };
        match &self.end {
            End::Done(seen) => format!("Done, sir: {}.", seen.join(", ")),
            End::Unconfirmed(why) => format!("{after}, but I can't confirm that it is finished: {why}. Please check."),
            End::Asks(q) => format!("{after}. I need to know: {q}"),
            End::Stopped(Halt::Said) => format!("Stopped. {after}."),
            End::Stopped(Halt::Hand) => format!("You took over, so I stopped. {after}."),
            End::Declined { step, silent: false } => format!("All right, I did not {step}."),
            End::Declined { step, silent: true } => format!("I got no answer, so I did not {step}."),
            End::Unsure(step) => format!("I did {step} once, but I can't see whether it worked. Please check before anyone repeats it."),
            End::NoEffect(step) => format!("{after}, then stopped: {step} had no visible effect, and another way had none either."),
            End::NotAsExpected(step) => format!("{after}, then stopped: things did not go as expected, last at {step}."),
            End::Repeating(step) => format!("{after}, then stopped: I was going in circles at {step}."),
            End::WrongWindow(title) => format!("{after}, then stopped: {title} came to the front and is not part of this."),
            End::Password(field) => format!("{after}. {field} wants a password; please type that yourself."),
            End::Limit(Limit::Steps) => format!("{after} and it is still not finished, so I stopped."),
            End::Limit(Limit::Time) => format!("{after}; it takes too long, so I stopped."),
            End::Limit(Limit::Tokens) => format!("{after}; it costs too much, so I stopped."),
            End::BadAnswers(_) => format!("{after}, then stopped: I could not work out a usable next step."),
            End::ModelFailed(why) => format!("{after}, then stopped: the model did not answer ({why})."),
            End::CannotDo(why) => format!("{after}, then stopped: {}.", why.trim_end_matches('.')),
            End::CannotSee(why) => format!("{after}, then stopped: I can't read the window ({why})."),
        }
    }
}

/// A step that ran, with the screen before and after it. `finish` judges by these.
pub struct Event<'a> {
    pub act: &'a Act,
    pub question: Option<&'a Question>,
    pub before: &'a View,
    pub after: &'a View,
    pub changed: bool,
}

/// Opensky's `mostRepeats` and `mostInARow`.
const MOST_REPEATS: usize = 5;
const MOST_IN_A_ROW: usize = 12;
/// Opensky ends after three stalled inputs; the same number here for a screen that keeps doing something else.
const MOST_SURPRISES: u32 = 3;
const MOST_FOREIGN: u32 = 3;
const MOST_MOVED: u32 = 6;
const MOST_IDLE_WAITS: u32 = 6;
/// How long a planned step waits for its control (Opensky's `wait for`: 4 seconds, a look every 150 ms).
const PLANNED_WAIT_MS: u64 = 4_000;
const PLANNED_LOOK_MS: u64 = 150;
/// Questions to the owner in one task, not counting the yes before a risky step.
/// How long "Apply" may take until something shows.
const SETTLES_MS: u64 = 3_000;
/// How long a message may still stand in its box while it is being sent.
const LEAVES_MS: u64 = 8_000;
const MOST_ASKED: u32 = 3;
/// Before the owner is asked about a step of NEXUS's own.
const RESTS_MS: u64 = 900;
const LOOK_EVERY_MS: u64 = 100;
/// The longest a window may say "loading" before the loop goes on without it.
const LONGEST_SETTLE_MS: u64 = 15_000;

struct Run<'a> {
    desktop: &'a mut dyn Desktop,
    model: &'a mut dyn Model,
    owner: &'a mut dyn Owner,
    limits: Limits,
    request: String,
    finish: Finish,
    view: View,
    /// Windows and programs that belong to the task.
    windows: Vec<u64>,
    pids: Vec<u32>,
    steps: Vec<Did>,
    rounds: u32,
    tokens_in: u32,
    tokens_out: u32,
    started: u64,
    /// Time spent waiting for the owner's yes. It does not count against the limit.
    waited_for_owner: u64,
    /// Signatures of all steps that ran, for repeats.
    past: Vec<String>,
    /// The step that had no visible effect.
    stuck: Option<(String, String)>,
    /// Risky steps that ran. The same one never runs again.
    sent: Vec<Question>,
    /// Things that change by themselves, such as a clock.
    lively: Vec<String>,
    note: String,
    wide: bool,
    refused_in_a_row: u32,
    bad_in_a_row: u32,
    unproven_in_a_row: u32,
    surprises: u32,
    foreign: u32,
    moved: u32,
    idle_waits: u32,
    plan: Plan,
    /// The last step ran and did what it was meant to.
    went: bool,
    /// The window in front when the step before ended, or when the plan was made. The next one goes on there.
    left_at: u64,
    asked: u32,
    hand: finish::Hand,
}

type Flow = Result<(), End>;

/// Work on `request` until it is seen to be done or has to stop. Blocking.
pub fn run(
    request: &str,
    limits: Limits,
    desktop: &mut dyn Desktop,
    model: &mut dyn Model,
    owner: &mut dyn Owner,
) -> Report {
    let started = desktop.now_ms();
    let first = look(desktop);
    let view = match first {
        Ok(v) => v,
        Err(end) => {
            return Report { end, steps: vec![], rounds: 0, tokens_in: 0, tokens_out: 0, ms: desktop.now_ms() - started }
        }
    };
    let begin = |end, desktop: &dyn Desktop| Report { end, steps: vec![], rounds: 0, tokens_in: 0, tokens_out: 0, ms: desktop.now_ms() - started };
    // What is missing in the sentence itself is asked before anything runs.
    let mut asked = 0;
    let mut request = request.to_string();
    let mut waited_for_owner = 0;
    while let Some(gap) = unclear::gap(&request).filter(|_| asked < MOST_ASKED) {
        asked += 1;
        let from = desktop.now_ms();
        let said = {
            let desktop = &*desktop;
            owner.answer(&gap.question, &|| desktop.halted().is_some())
        };
        waited_for_owner += desktop.now_ms().saturating_sub(from);
        if let Some(halt) = desktop.halted() {
            return begin(End::Stopped(halt), desktop);
        }
        match said {
            Some(said) if unclear::never_mind(&said) => return begin(End::Stopped(Halt::Said), desktop),
            Some(said) => match gap.fill(&said) {
                Some(filled) => request = filled,
                None => return begin(End::Asks(gap.question), desktop),
            },
            None => return begin(End::Asks(gap.question), desktop),
        }
    }
    let view = if asked == 0 { view } else {
        match look(desktop) {
            Ok(v) => v,
            Err(end) => return begin(end, desktop),
        }
    };
    let request = request.as_str();
    let mut finish = Finish::read(request);
    finish.find_folders(&|name| desktop.folder(name));
    let mine = finish.starts_in(&view.window);
    let mut run = Run {
        limits,
        request: prompt::clean(request, 400),
        finish,
        windows: if mine { vec![view.window.id] } else { vec![] },
        pids: if mine { vec![view.window.pid] } else { vec![] },
        view,
        steps: Vec::new(),
        rounds: 0,
        tokens_in: 0,
        tokens_out: 0,
        started,
        waited_for_owner,
        past: Vec::new(),
        stuck: None,
        sent: Vec::new(),
        lively: Vec::new(),
        note: String::new(),
        wide: false,
        refused_in_a_row: 0,
        bad_in_a_row: 0,
        unproven_in_a_row: 0,
        surprises: 0,
        foreign: 0,
        moved: 0,
        idle_waits: 0,
        plan: Plan::default(),
        went: false,
        left_at: 0,
        asked,
        hand: finish::Hand::default(),
        desktop,
        model,
        owner,
    };
    run.finish.observe(&run.view);
    let end = loop {
        if let Err(end) = run.round() {
            break end;
        }
    };
    Report {
        end,
        steps: run.steps,
        rounds: run.rounds,
        tokens_in: run.tokens_in,
        tokens_out: run.tokens_out,
        ms: run.desktop.now_ms().saturating_sub(started),
    }
}

/// What this step risks: by the loop's own words, or by those of the platform.
fn risky_now(desktop: &dyn Desktop, act: &Act, view: &View) -> Option<Risk> {
    risk::of(act, view).or_else(|| risk::presses(act, view).into_iter().find_map(|name| desktop.costs(name)))
}

/// Whether the loop could tell from the screen that this request is done, or knows what to ask about it.
pub fn understands(request: &str) -> bool {
    unclear::gap(request).is_some() || Finish::read(request).checkable()
}

#[cfg(test)]
pub(crate) fn read_file_job(said: &str) -> Option<FileJob> {
    files::read(sentence::clauses(sentence::tokens(said)).first()?, false, None)
}

/// Whether the sentence is about something on a screen at all.
pub(crate) fn on_a_screen(request: &str) -> bool {
    steps::on_a_screen(request)
}

/// Several things in one sentence, at least one of them inside a program, and all of it understood: "open Notepad, write
/// milk and save it". A command that knows only the first of them would do the wrong thing with the rest.
pub(crate) fn several_errands(request: &str) -> bool {
    let f = Finish::read(request);
    // "On WhatsApp tell Rohan …" is one errand, although the program counts as opened.
    let opens = request.split_whitespace().any(|w| ["open", "launch", "start", "go", "switch", "bring", "pull"].contains(&w.to_lowercase().as_str()));
    (f.checkable() || (unclear::gap(request).is_some() && !f.missing().is_empty())) && f.errands(opens) > 1 && f.works_inside()
}

/// One thing inside a program the owner named, all of it understood.
pub(crate) fn errand_in_a_program(request: &str) -> bool {
    let f = Finish::read(request);
    (f.checkable() || unclear::gap(request).is_some()) && f.works_inside() && f.names_a_place()
}

/// Several steps, at least one of them inside a window and unknown to every command. Whether it worked may not show on
/// the screen; then the run ends with "please check". `took`: see `steps::several`.
pub(crate) fn several_steps(request: &str, took: bool, known: &dyn Fn(&str) -> bool) -> bool {
    steps::several(request, took, known)
}

/// The steps of a sentence, each beginning with its verb.
pub(crate) fn steps_of(request: &str) -> Vec<String> {
    steps::split(request)
}

/// See `steps::swallowed`.
pub(crate) fn swallowed(request: &str, taken: &str) -> bool {
    steps::swallowed(request, taken)
}

/// A window can be unreadable for a moment while it opens or closes.
fn look(desktop: &mut dyn Desktop) -> Result<View, End> {
    let mut why = String::new();
    for _ in 0..4 {
        if let Some(halt) = desktop.halted() {
            return Err(End::Stopped(halt));
        }
        match desktop.look() {
            Ok(view) => return Ok(view),
            Err(e) => why = e,
        }
        desktop.pause(300);
    }
    Err(End::CannotSee(why))
}

impl Run<'_> {
    fn halted(&self) -> Flow {
        self.desktop.halted().map_or(Ok(()), |h| Err(End::Stopped(h)))
    }

    /// One pass: is it finished, ask, check the answer, do the step, look.
    fn round(&mut self) -> Flow {
        self.halted()?;
        if self.finish.might_be_done() {
            match self.confirm_done()? {
                Ok(seen) => return Err(End::Done(seen)),
                // Everything is there, and something still speaks against it: the model hears it without having to ask.
                Err(missing) if self.note.is_empty() && self.plan.is_empty() => self.note = format!("not finished: {missing}"),
                Err(_) => {}
            }
        }
        let spent = self.desktop.now_ms().saturating_sub(self.started).saturating_sub(self.waited_for_owner);
        if spent >= self.limits.ms {
            return Err(End::Limit(Limit::Time));
        }
        if self.plan.is_empty() && self.rounds >= self.limits.rounds {
            return Err(End::Limit(Limit::Steps));
        }
        self.steps_left()?;
        if !self.plan.is_empty() {
            return self.planned();
        }
        // No model can do it either: it only sees the window.
        if let Some(i) = self.finish.file_due() {
            return self.file(i);
        }
        if self.limits.own_hand {
            let mine = self.belongs(&self.view.window);
            if let Some((act, expect)) = self.finish.next(&self.view, mine, &mut self.hand, &self.steps) {
                // The owner is not asked about a screen that moves by itself: a counter has to be known as one before.
                if risky_now(&*self.desktop, &act, &self.view).is_some() {
                    self.desktop.pause(RESTS_MS);
                }
                return self.step(act, expect, false);
            }
        }
        let built = prompt::build(&self.request, &self.finish.missing(), &self.steps, &self.note, &self.finish.carried(), &self.view, self.wide);
        let expected = prompt::tokens(built.request.system) + prompt::tokens(&built.request.user);
        if self.tokens_in + self.tokens_out + expected + MOST_TOKENS > self.limits.tokens {
            return Err(End::Limit(Limit::Tokens));
        }
        self.rounds += 1;
        let answer = {
            let desktop = &*self.desktop;
            self.model.ask(&built.request, &|| desktop.halted().is_some())
        };
        // The owner may have stopped it while the model was thinking. Nothing it answered counts then.
        self.halted()?;
        let answer = match answer {
            Ok(a) => a,
            Err(why) => {
                self.tokens_in += expected;
                self.bad_in_a_row += 1;
                if self.bad_in_a_row > 1 {
                    return Err(End::ModelFailed(prompt::clean(&why, 120)));
                }
                return Ok(());
            }
        };
        let (used_in, used_out) = answer.tokens.unwrap_or((expected, prompt::tokens(&answer.text)));
        self.tokens_in = self.tokens_in.saturating_add(used_in);
        self.tokens_out = self.tokens_out.saturating_add(used_out);
        match reply::parse(&answer.text, &built.shown, &self.view) {
            Err(why) => {
                self.bad_in_a_row += 1;
                if self.bad_in_a_row > 1 {
                    return Err(End::BadAnswers(why));
                }
                self.note = format!("nothing ran, your answer was not usable: {why}.");
                Ok(())
            }
            Ok(reply) => {
                match reply {
                    Reply::Ask(q) => {
                        self.bad_in_a_row = 0;
                        self.ask_back(q)
                    }
                    Reply::Done => {
                        self.bad_in_a_row = 0;
                        self.done_claimed()
                    }
                    Reply::Steps(steps) => match Plan::new(steps, self.view.window.id) {
                        Err(why) => {
                            self.bad_in_a_row += 1;
                            if self.bad_in_a_row > 1 {
                                return Err(End::BadAnswers(why));
                            }
                            self.note = format!("nothing ran, your answer was not usable: {why}.");
                            Ok(())
                        }
                        Ok(plan) => {
                            self.bad_in_a_row = 0;
                            self.unproven_in_a_row = 0;
                            self.plan = plan;
                            self.left_at = self.view.window.id;
                            self.planned()
                        }
                    },
                }
            }
        }
    }

    /// The model cannot go on without the owner. Their answer goes into the next request, as the owner's own words;
    /// the finish line stays what the first sentence said (Benson's `TaskGoal`: the first command stays the goal).
    fn ask_back(&mut self, question: String) -> Flow {
        let question = prompt::clean(&question, 200);
        if self.asked >= MOST_ASKED {
            return Err(End::Asks(question));
        }
        let Some(said) = self.owner_says(&question)? else { return Err(End::Asks(question)) };
        self.request = format!("{} (you asked: {question} The owner answered: {})", self.request, prompt::clean(&said, 200));
        self.note.clear();
        self.view = look(self.desktop)?;
        self.finish.observe(&self.view);
        Ok(())
    }

    fn owner_says(&mut self, question: &str) -> Result<Option<String>, End> {
        self.asked += 1;
        let from = self.desktop.now_ms();
        let said = {
            let desktop = &*self.desktop;
            self.owner.answer(question, &|| desktop.halted().is_some())
        };
        self.waited_for_owner += self.desktop.now_ms().saturating_sub(from);
        self.halted()?;
        match said {
            Some(s) if unclear::never_mind(&s) => Err(End::Stopped(Halt::Said)),
            Some(s) if s.trim().is_empty() => Ok(None),
            other => Ok(other),
        }
    }

    /// The next step of the plan. Whatever does not go as expected drops the rest, and the model decides again.
    fn planned(&mut self) -> Flow {
        let Some(step) = self.plan.next_step().cloned() else { return Ok(()) };
        if let Err(program) = self.plan.elsewhere(&step, &self.view.window) {
            let Some(app) = program else { return self.give_up_plan("I could not tell in which window the next step belongs") };
            self.went = false;
            self.step(Act::Open { app: app.clone() }, Expect::Window(app.clone()), false)?;
            if !self.went || !finish::names(&app, &self.view.window) {
                return self.give_up_plan("");
            }
        }
        let (act, expect) = if self.plan.untouched() && !matches!(step.target, Some(Target { seen: None, .. })) {
            // On the screen the model was shown. `step` looks again before it acts.
            match step.bind(&self.view) {
                Ok(Ready::Go(act, expect)) => (act, expect),
                Ok(Ready::Already) => {
                    let end = End::Repeating("a step that was done already".into());
                    self.plan.finished(step.id);
                    if self.plan.is_empty() {
                        return self.refuse("that is already so".into(), end);
                    }
                    return Ok(());
                }
                Err(Miss::NotYet(why) | Miss::Never(why)) => return self.give_up_plan(&why),
            }
        } else {
            match self.wait_for(&step)? {
                Ok(Ready::Go(act, expect)) => (act, expect),
                Ok(Ready::Already) => {
                    self.plan.finished(step.id);
                    return Ok(());
                }
                Err(why) => return self.give_up_plan(&why),
            }
        };
        self.went = false;
        self.step(act, expect, step.risky)?;
        if self.went {
            self.plan.finished(step.id);
            return self.stay_for_word();
        }
        self.give_up_plan("")
    }

    /// "Message sent" shows for a few seconds, and only here. A plan that goes on at once would never see it.
    fn stay_for_word(&mut self) -> Flow {
        let until = self.desktop.now_ms() + SETTLES_MS;
        while !self.plan.is_empty() && self.finish.owed() && self.desktop.now_ms() < until {
            self.desktop.pause(PLANNED_LOOK_MS);
            self.halted()?;
            let now = look(self.desktop)?;
            self.finish.observe(&now);
            if now.window.id != self.view.window.id {
                self.left_at = now.window.id;
            }
            self.view = now;
        }
        Ok(())
    }

    fn give_up_plan(&mut self, why: &str) -> Flow {
        let rest = self.plan.drop_rest();
        for part in [Some(why.to_string()).filter(|w| !w.is_empty()).map(|w| format!("{w}.")), rest.filter(|_| self.steps.len() > 0)].into_iter().flatten() {
            if !self.note.is_empty() {
                self.note.push(' ');
            }
            self.note.push_str(&part);
        }
        self.wide = true;
        Ok(())
    }

    /// Look until the control of this step is there. Only in the window where the step before it ended: one that came
    /// up by itself may have a button of the same name.
    fn wait_for(&mut self, step: &Step) -> Result<Result<Ready, String>, End> {
        let place = self.left_at;
        let until = self.desktop.now_ms() + PLANNED_WAIT_MS;
        let mut why = String::new();
        for _ in 0..=(PLANNED_WAIT_MS / PLANNED_LOOK_MS) {
            self.halted()?;
            let now = look(self.desktop)?;
            self.notice_lively(&now);
            self.finish.observe(&now);
            self.view = now;
            if self.view.window.id != place {
                return Ok(Err("another window came to the front".into()));
            }
            match step.bind(&self.view) {
                Ok(ready) => return Ok(Ok(ready)),
                Err(Miss::Never(w)) => return Ok(Err(w)),
                Err(Miss::NotYet(w)) => why = w,
            }
            if self.desktop.now_ms() >= until {
                break;
            }
            self.desktop.pause(PLANNED_LOOK_MS);
        }
        Ok(Err(why))
    }

    /// The model says it is finished. Look for the proof; without it, say what is missing, once.
    fn done_claimed(&mut self) -> Flow {
        self.view = look(self.desktop)?;
        self.finish.observe(&self.view);
        let missing = match self.confirm_done()? {
            Ok(seen) => return Err(End::Done(seen)),
            Err(missing) => missing,
        };
        self.unproven_in_a_row += 1;
        if self.unproven_in_a_row > 1 || !self.finish.checkable() {
            return Err(End::Unconfirmed(missing));
        }
        self.wide = true;
        self.note = format!("not finished: {missing}");
        Ok(())
    }

    /// A last fresh look at every window that holds a result. `Err` says what is not proven.
    fn confirm_done(&mut self) -> Result<Result<Vec<String>, String>, End> {
        let until = self.desktop.now_ms() + SETTLES_MS;
        for _ in 0..(SETTLES_MS / LOOK_EVERY_MS) {
            let seen = self.confirm_once()?;
            if seen.is_ok() || !self.finish.awaits() || self.desktop.now_ms() >= until {
                return Ok(seen);
            }
            self.desktop.pause(LOOK_EVERY_MS);
            self.halted()?;
        }
        self.confirm_once()
    }

    fn confirm_once(&mut self) -> Result<Result<Vec<String>, String>, End> {
        self.view = look(self.desktop)?;
        self.finish.observe(&self.view);
        if let Some(gone) = self.finish.files_differ(&|p| self.desktop.file_there(p)) {
            return Ok(Err(format!("I no longer see this on the disk: {gone}")));
        }
        let front = self.view.clone();
        let desktop = &mut *self.desktop;
        let mut at = |id: u64| if id == front.window.id { Ok(Some(front.clone())) } else { desktop.look_at(id) };
        Ok(self.finish.confirm(&front, &mut at))
    }

    /// A message that was sent with a key and still stands in its box after a good while: the key went elsewhere. The
    /// owner is asked again before it is tried again.
    fn never_left(&mut self) -> Result<bool, End> {
        if !self.finish.never_left(&self.view) {
            return Ok(false);
        }
        let until = self.desktop.now_ms() + LEAVES_MS;
        for _ in 0..(LEAVES_MS / LOOK_EVERY_MS) {
            if self.desktop.now_ms() >= until {
                break;
            }
            self.desktop.pause(LOOK_EVERY_MS);
            self.halted()?;
            self.view = look(self.desktop)?;
            self.finish.observe(&self.view);
            if !self.finish.never_left(&self.view) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Nothing ran. The third time in a row ends the task: a model that insists is not going to get further.
    fn refuse(&mut self, why: String, end: End) -> Flow {
        self.refused_in_a_row += 1;
        if self.refused_in_a_row > 2 {
            return Err(end);
        }
        self.note = format!("nothing ran: {why}");
        self.wide = true;
        Ok(())
    }

    fn ask_which(&mut self, which: &finish::Which) -> Flow {
        let asks = || End::Asks(which.question.clone());
        if self.asked >= MOST_ASKED {
            return Err(asks());
        }
        let Some(said) = self.owner_says(&which.question)? else { return Err(asks()) };
        if !self.finish.meant(which, &said) {
            return Err(asks());
        }
        self.request = format!("{} (you asked: {} The owner answered: {})", self.request, prompt::clean(&which.question, 200), prompt::clean(&said, 200));
        self.note.clear();
        self.view = look(self.desktop)?;
        self.finish.observe(&self.view);
        Ok(())
    }

    /// Work on a file itself, and look on the disk whether it is so.
    fn file(&mut self, i: usize) -> Flow {
        let Some(mut job) = self.finish.file_job(i) else { return Err(End::CannotDo("I don't know which file is meant".into())) };
        let mut sure = false;
        let moved = loop {
            self.halted()?;
            let reply = self.desktop.files(&job, sure);
            match reply {
                // Deleting is always asked about, whatever the platform thinks of it.
                FileReply::Done(_) if job.deed == Deed::Delete && !sure => return Err(End::Unsure(job.step())),
                FileReply::Done(moved) => break moved,
                FileReply::No(why) => return Err(End::CannotDo(prompt::clean(&why, 160))),
                FileReply::Ask(..) if sure => return Err(End::Unsure(job.step())),
                FileReply::Ask(what, paths) => {
                    job.what.paths = paths;
                    let risk = if job.deed == Deed::Delete { Risk::Delete } else { Risk::Other };
                    let q = Question { risk, step: prompt::clean(&what, 160), window: "your files".into(), app: "files".into(), details: vec![], says: vec![] };
                    let from = self.desktop.now_ms();
                    let consent = {
                        let desktop = &*self.desktop;
                        self.owner.confirm(&q, &|| desktop.halted().is_some())
                    };
                    self.waited_for_owner += self.desktop.now_ms().saturating_sub(from);
                    self.halted()?;
                    match consent {
                        Consent::Yes => sure = true,
                        no => return Err(End::Declined { step: q.step, silent: no == Consent::Silent }),
                    }
                }
                FileReply::Which(names) => {
                    let list = names.iter().take(5).map(|n| prompt::clean(n, 60)).collect::<Vec<_>>().join(", ");
                    let question = format!("Which one do you mean by \"{}\": {list}?", job.what.name);
                    if self.asked >= MOST_ASKED {
                        return Err(End::Asks(question));
                    }
                    let said = self.owner_says(&question)?;
                    let Some(one) = said.and_then(|s| unclear::pick(&names, &s)) else { return Err(End::Asks(question)) };
                    (job.what.name, job.what.exact) = (names[one].clone(), true);
                }
            }
        };
        let what = job.step();
        // A disk may be slow to show it; a network folder is.
        let mut proven = false;
        for _ in 0..(SETTLES_MS / LOOK_EVERY_MS) {
            proven = !moved.is_empty() && moved.iter().all(|m| self.is_so(m, job.deed));
            if proven {
                break;
            }
            self.desktop.pause(LOOK_EVERY_MS);
            self.halted()?;
        }
        if job.deed != Deed::Open {
            self.steps.push(Did { what: what.clone(), result: if proven { Outcome::AsExpected } else { Outcome::Nothing } });
        }
        if !proven {
            return Err(End::Unsure(what));
        }
        self.finish.filed(i, job, moved);
        Ok(())
    }

    fn is_so(&self, m: &Moved, deed: Deed) -> bool {
        let there = |p: &Option<String>, wanted: bool| p.as_ref().is_none_or(|p| self.desktop.file_there(p) == Some(wanted));
        // "a.txt" to "A.txt" is the same file for Windows.
        let same = matches!((&m.from, &m.to), (Some(a), Some(b)) if a.to_lowercase() == b.to_lowercase());
        (m.from.is_some() || m.to.is_some()) && there(&m.to, true) && (same || there(&m.from, deed == Deed::Copy))
    }

    /// One round can take two steps: open the program and then type, or back into the box and then Enter.
    fn steps_left(&self) -> Flow {
        if self.steps.len() as u32 >= self.limits.steps { Err(End::Limit(Limit::Steps)) } else { Ok(()) }
    }

    /// `careful`: the model says it cannot be taken back.
    fn step(&mut self, act: Act, expect: Expect, careful: bool) -> Flow {
        self.steps_left()?;
        let what = act.describe(&self.view);
        let signature = act.signature(&self.view);

        if let Act::Wait { ms } = act {
            if let Some(which) = self.finish.which(&act, &self.view) {
                return self.ask_which(&which);
            }
            return self.wait(ms, what, &expect);
        }

        // A window that came in between took the cursor away: back into the box first, or Enter goes nowhere.
        let enter = matches!(&act, Act::Key { key } if key == "enter");
        if let Some(control) = if enter { self.finish.cursor_lost(&self.view) } else { None } {
            self.step(Act::Click { control }, Expect::Change, false)?;
            self.steps_left()?;
            if !self.view.control(control).is_some_and(|c| c.focused) && !self.note.is_empty() {
                return Ok(());
            }
            self.finish.went_back(self.view.window.id);
        }

        // Opensky: an input without a visible effect is not repeated.
        if let Some((stuck, _)) = &self.stuck {
            if *stuck == signature {
                let end = End::NoEffect(what.clone());
                return self.refuse(format!("{what} had no visible effect. Try another way or wait"), end);
            }
        }
        let same = self.past.iter().filter(|p| **p == signature).count();
        let row = self.past.iter().rev().take_while(|p| **p == signature).count();
        if (act.moves_on() && row >= MOST_IN_A_ROW) || (!act.moves_on() && same >= MOST_REPEATS) {
            return Err(End::Repeating(what));
        }

        if let Act::Type { control, .. } = &act {
            if let Some(c) = self.view.control(*control).filter(|c| c.secure) {
                return Err(End::Password(prompt::clean(&c.label(), 40)));
            }
        }
        if let Act::Type { control, text } = &act {
            if self.finish.adding(&self.view, text) {
                return self.refuse("it was just added. Wait until it shows".into(), End::Unsure(what));
            }
            if self.finish.added(&self.view, *control, text) {
                return self.refuse("that was added already. Go on with what is still to see".into(), End::Repeating(what));
            }
            if self.finish.already_typed(&self.view, *control, text) {
                return self.refuse("that text is already there".into(), End::Repeating(what));
            }
        }

        if (enter || matches!(act, Act::Type { .. })) && self.finish.sending_from(self.view.window.id) && !(enter && self.never_left()?) {
            return self.refuse("it is still being sent. Wait for the result".into(), End::Unsure(what));
        }

        // Look again right before acting. The answer took seconds, and it was about the screen from before.
        let now = look(self.desktop)?;
        self.notice_lively(&now);
        let moved = !same_target(&act, &self.view, &now);
        let foreign = !self.belongs(&now.window);
        self.finish.observe(&now);
        self.view = now;
        if !matches!(act, Act::Open { .. }) {
            if moved {
                return self.moved();
            }
            if foreign {
                self.foreign += 1;
                let title = prompt::clean(&self.view.window.title, 60);
                if self.foreign >= MOST_FOREIGN {
                    return Err(End::WrongWindow(title));
                }
                self.note = "nothing ran: this window is not part of the task. Open the right program again, or wait.".into();
                return Ok(());
            }
        }

        // Two things fit what the owner said: they decide, not the model.
        if let Some(which) = self.finish.which(&act, &self.view) {
            return self.ask_which(&which);
        }
        if let Some(other) = self.finish.not_meant(&act, &self.view) {
            return self.refuse(other, End::NotAsExpected(what));
        }

        let mut question = None;
        let mut known = false;
        let judged = risky_now(&*self.desktop, &act, &self.view);
        if let Some(risk) = judged.or(careful.then_some(Risk::Other)) {
            known = judged.is_some();
            let q = Question::about(risk, what.clone(), &self.view, &self.finish.typed_out_of_sight(&self.view));
            if known && self.finish.might_be_done() && self.finish.missing().is_empty() {
                return self.refuse("everything that was asked for is there already".into(), End::Declined { step: what, silent: false });
            }
            // A new mail that opened by itself or by mistake: the owner is not asked to send nothing.
            let boxes: Vec<_> = self.view.controls.iter().filter(|c| c.role.takes_text() && !risk::lookup(c)).collect();
            let empty = boxes.len() > 1 && !self.view.cut && boxes.iter().all(|c| c.value.as_deref() == Some(""));
            if risk == Risk::Send && empty && q.details.is_empty() {
                return self.refuse("every box here is empty, so there is nothing to send. Go on with what is still to see".into(), End::Declined { step: what, silent: false });
            }
            if self.finish.forbids(risk, &self.view.window) {
                return self.refuse("the owner said not to do that".into(), End::Declined { step: what, silent: false });
            }
            if self.sent.iter().any(|old| self.same_question(old, &q)) && !self.never_left()? {
                // Its effect may only be late. It never runs twice, and it is not given up at once either.
                return self.refuse("that ran already and must not run twice. Wait for the result".into(), End::Unsure(what));
            }
            let asked_at = self.desktop.now_ms();
            let consent = {
                let desktop = &*self.desktop;
                self.owner.confirm(&q, &|| desktop.halted().is_some())
            };
            self.waited_for_owner += self.desktop.now_ms().saturating_sub(asked_at);
            self.halted()?;
            match consent {
                Consent::Yes => {}
                Consent::No => return Err(End::Declined { step: what, silent: false }),
                Consent::Silent => return Err(End::Declined { step: what, silent: true }),
            }
            // The yes was for this window, this button and this text. If any of it is different now, it is void.
            let now = look(self.desktop)?;
            let still = same_target(&act, &self.view, &now)
                && risky_now(&*self.desktop, &act, &now).or(careful.then_some(Risk::Other)).is_some_and(|r| self.same_question(&Question::about(r, what.clone(), &now, &self.finish.typed_out_of_sight(&now)), &q));
            self.finish.observe(&now);
            self.view = now;
            if !still {
                return self.moved();
            }
            question = Some(q);
        }

        self.halted()?;
        let before = self.view.clone();
        match self.desktop.act(&before.window, &act) {
            Ok(()) => {}
            Err(Blocked::Halted) => return Err(End::Stopped(self.desktop.halted().unwrap_or(Halt::Said))),
            Err(Blocked::Moved) => {
                self.view = look(self.desktop)?;
                self.finish.observe(&self.view);
                return self.moved();
            }
            Err(Blocked::Failed(why)) => {
                // A risky step that broke off may have gone out.
                if question.is_some() {
                    return Err(End::Unsure(what));
                }
                self.steps.push(Did { what: what.clone(), result: Outcome::Nothing });
                self.past.push(signature.clone());
                self.view = look(self.desktop)?;
                self.finish.observe(&self.view);
                return self.no_effect(signature, what, &prompt::clean(&why, 80));
            }
        }
        if let Some(q) = &question {
            self.sent.push(q.clone());
        }
        self.refused_in_a_row = 0;
        self.moved = 0;
        self.foreign = 0;
        self.idle_waits = 0;
        if !self.belongs(&before.window) {
            self.past.clear(); // a stranger's window came in between: tries from before that were cut short, not failed
        }
        self.past.push(signature.clone());

        let (after, changed) = match self.settle(&before, &act, question.is_some()) {
            Ok(x) => x,
            Err(end) => {
                // It ran, so the report must count it.
                self.steps.push(Did { what, result: Outcome::Changed });
                return Err(end);
            }
        };
        if matches!(act, Act::Type { .. }) && after.window.id != before.window.id {
            self.past.pop(); // another window came in between: that was not a try
        }
        self.adopt(&act, &expect, &after);
        let verdict = match &act {
            // It was in front already.
            Act::Open { app } if !changed && finish::names(app, &after.window) => Outcome::AsExpected,
            _ if changed => expect.met(&act, &before, &after),
            _ => Outcome::Nothing,
        };
        self.finish.after(&Event { act: &act, question: question.as_ref().filter(|_| known), before: &before, after: &after, changed });
        self.view = after;
        self.steps.push(Did { what: what.clone(), result: verdict });
        self.wide = false;
        match verdict {
            Outcome::Nothing if question.is_some() && !(enter && self.never_left()?) => return Err(End::Unsure(what)),
            Outcome::Nothing if matches!(act, Act::Open { .. }) => {
                return self.no_effect(signature, what, "no program of that name came up. Open it by the word TASK has for it");
            }
            Outcome::Nothing => return self.no_effect(signature, what, "no visible change"),
            Outcome::Otherwise => {
                self.surprises += 1;
                if self.surprises >= MOST_SURPRISES {
                    return Err(End::NotAsExpected(what));
                }
                self.wide = true;
                self.note = "the screen changed, but not as you expected. Look before you go on.".into();
            }
            Outcome::AsExpected | Outcome::Changed => {
                self.surprises = 0;
                self.note.clear();
                // Enough to go on with a plan? A box that can no longer be read proves nothing, and neither does a
                // window that came up while something was typed.
                let into_box = matches!(&act, Act::Click { control, .. } if before.control(*control).is_some_and(|c| c.role.takes_text()));
                let stayed = self.view.window.id == before.window.id || !(into_box || matches!(act, Act::Type { .. } | Act::Scroll { .. }));
                self.left_at = self.view.window.id;
                self.went = verdict == Outcome::AsExpected || (stayed && !matches!(expect, Expect::Value(..) | Expect::Switched(..)));
            }
        }
        self.stuck = None;
        Ok(())
    }

    /// The same question, whatever a clock or a counter on the page says by now. What counts as one was learned before
    /// the owner was asked: a price that changes while they think makes it another question.
    fn same_question(&self, a: &Question, b: &Question) -> bool {
        let calm = |q: &Question| {
            let mut q = q.clone();
            q.says.retain(|t| !self.lively.contains(&shape(t)));
            q
        };
        calm(a) == calm(b)
    }

    fn no_effect(&mut self, signature: String, what: String, why: &str) -> Flow {
        if let Some((_, first)) = self.stuck.take() {
            return Err(End::NoEffect(first));
        }
        self.note = format!("{why}. Do not repeat it and do not assume it worked. Try another way, or wait.");
        self.stuck = Some((signature, what));
        self.wide = true;
        Ok(())
    }

    fn moved(&mut self) -> Flow {
        self.moved += 1;
        if self.moved >= MOST_MOVED {
            return Err(End::WrongWindow(prompt::clean(&self.view.window.title, 60)));
        }
        self.note = "nothing ran: the screen changed in the meantime. Decide again from what it shows now.".into();
        if let Some((_, what)) = &self.stuck {
            self.note.push_str(&format!(" Before that, {what} had no visible effect."));
        }
        Ok(())
    }

    fn wait(&mut self, ms: u64, what: String, expect: &Expect) -> Flow {
        let before = self.view.clone();
        let until = self.desktop.now_ms() + ms;
        for _ in 0..(ms / LOOK_EVERY_MS + 1) {
            if self.desktop.now_ms() >= until {
                break;
            }
            self.desktop.pause(LOOK_EVERY_MS);
            self.halted()?;
        }
        let now = look(self.desktop)?;
        let changed = self.differs(&before, &now, false);
        self.went = !matches!(expect.met(&Act::Wait { ms }, &before, &now), Outcome::Otherwise) && (changed || !matches!(expect, Expect::Change));
        self.finish.observe(&now);
        self.view = now;
        self.steps.push(Did { what, result: if changed { Outcome::Changed } else { Outcome::Nothing } });
        if changed {
            // The effect was only late (Opensky's `notice`).
            self.idle_waits = 0;
            self.stuck = None;
            self.note.clear();
            return Ok(());
        }
        self.idle_waits += 1;
        if self.idle_waits >= MOST_IDLE_WAITS {
            return Err(End::NoEffect("waiting".into()));
        }
        self.wide = true;
        self.note = "nothing changed while waiting".into();
        Ok(())
    }

    /// Look until something changed and then stood still for two looks, or until patience runs out.
    fn settle(&mut self, before: &View, act: &Act, risky: bool) -> Result<(View, bool), End> {
        let patience = match act {
            _ if risky => 10_000,
            Act::Open { .. } => 10_000,
            Act::Click { .. } | Act::Key { .. } => 2_500,
            _ => 1_500,
        };
        let focus = match act {
            Act::Click { control } => before.control(*control).is_some_and(|c| c.role.takes_text()),
            Act::Key { .. } => act.moves_on(),
            _ => false,
        };
        let start = self.desktop.now_ms();
        let mut last: Option<View> = None;
        let mut quiet = 0;
        let mut unreadable = String::new();
        for _ in 0..(LONGEST_SETTLE_MS / LOOK_EVERY_MS) {
            self.desktop.pause(LOOK_EVERY_MS);
            self.halted()?;
            let spent = self.desktop.now_ms().saturating_sub(start);
            match self.desktop.look() {
                Ok(v) => {
                    self.finish.watch(&v);
                    quiet = if last.as_ref().is_some_and(|l| !self.differs(l, &v, true)) { quiet + 1 } else { 0 };
                    let changed = self.differs(before, &v, focus);
                    let ready = quiet >= 2 && !v.busy;
                    last = Some(v);
                    if ready && (changed || spent >= patience) {
                        break;
                    }
                }
                Err(e) => {
                    unreadable = e;
                    quiet = 0;
                }
            }
            if spent >= LONGEST_SETTLE_MS {
                break;
            }
        }
        let after = last.ok_or(End::CannotSee(unreadable))?;
        let changed = self.differs(before, &after, focus);
        Ok((after, changed))
    }

    /// Which windows the task may act in: DeskDive's `owns_popup` (a window of the same program), the program the
    /// step opened, and a window the step was expected to bring.
    fn adopt(&mut self, act: &Act, expect: &Expect, after: &View) {
        let w = &after.window;
        if self.belongs(w) {
            if !self.windows.contains(&w.id) {
                self.windows.push(w.id);
            }
            return;
        }
        let ours = match act {
            Act::Open { app } => finish::names(app, w),
            // Only one the owner spoke of. Otherwise a model could make any window its own by expecting it.
            _ => matches!(expect, Expect::Window(t) if finish::names(t, w) && finish::mentions(&self.request, t)),
        };
        if ours {
            self.windows.push(w.id);
            self.pids.push(w.pid);
        } else if let Act::Open { app } = act {
            if let Some(w) = self.desktop.windows().into_iter().find(|w| finish::names(app, w)) {
                self.windows.push(w.id);
                self.pids.push(w.pid);
            }
        }
    }

    fn belongs(&self, w: &Window) -> bool {
        self.windows.contains(&w.id) || self.pids.contains(&w.pid)
    }

    /// What differs between two looks with no step in between changes by itself.
    fn notice_lively(&mut self, now: &View) {
        if now.window.id != self.view.window.id || self.view.busy || now.busy {
            return;
        }
        let (old, new) = (faces(&self.view, false), faces(now, false));
        for face in new.iter().filter(|f| !old.contains(f)) {
            let shape = shape(face);
            // Only something that looks the same but for its digits: a clock, a counter, a progress bar.
            if old.iter().any(|o| !new.contains(o) && self::shape(o) == shape) && !self.lively.contains(&shape) {
                self.lively.push(shape);
            }
        }
    }

    /// `focus`: whether a moved cursor counts. A button that only got the focus did not do anything yet.
    fn differs(&self, a: &View, b: &View, focus: bool) -> bool {
        if a.window.id != b.window.id || a.busy != b.busy {
            return true;
        }
        let calm = |v: &View| faces(v, focus).into_iter().filter(|f| !self.lively.contains(&shape(f))).collect::<Vec<_>>();
        calm(a) != calm(b)
    }
}

/// Everything a view shows, one string each.
fn faces(view: &View, focus: bool) -> Vec<String> {
    let controls = view.controls.iter().map(|c| {
        format!("{:?}|{}|{}|{:?}|{:?}|{}|{}", c.role, c.near, c.name, c.value, c.on, c.enabled, focus && c.focused)
    });
    std::iter::once(view.window.title.clone()).chain(controls).chain(view.texts.iter().filter(|t| !risk::clock(t)).cloned()).collect()
}

fn shape(face: &str) -> String {
    face.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect()
}

/// Is what the step is about still the same: the window, and the control with its name, place and state?
fn same_target(act: &Act, then: &View, now: &View) -> bool {
    if then.window.id != now.window.id || then.window.pid != now.window.pid {
        return false;
    }
    match act {
        Act::Click { control } | Act::Type { control, .. } => match (then.control(*control), now.control(*control)) {
            (Some(a), Some(b)) => {
                a.role == b.role && a.name == b.name && a.near == b.near && a.on == b.on && a.secure == b.secure && b.enabled
            }
            _ => false,
        },
        // Keys go to whatever has the keyboard.
        Act::Key { .. } => {
            let focus = |v: &View| v.controls.iter().find(|c| c.focused).map(|c| c.id);
            focus(then) == focus(now)
        }
        Act::Scroll { .. } | Act::Wait { .. } | Act::Open { .. } => true,
    }
}
