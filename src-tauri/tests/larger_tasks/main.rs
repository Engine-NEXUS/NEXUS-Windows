//! A simulated desktop, thousands of generated tasks, and models that answer well or badly.
//!
//! `NEXUS_TASKS=200000 NEXUS_SEED=7 cargo test --test larger_tasks -- --nocapture` runs more, or others.

mod apps;
mod disk;
mod pilot;
mod real_model;
mod second;
mod tasks;
mod world;

use nexus_lib::task_loop::{run, Consent, End, Halt, Limits, Owner, Question, Report, Risk};
use pilot::{Mind, Pilot, BAD};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use tasks::{Goal, Task};
use world::{Faults, Shared, World};

/// SplitMix64: the same seed gives the same run everywhere.
#[derive(Debug, Clone)]
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub(crate) fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    pub(crate) fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
    pub(crate) fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len() as u64) as usize]
    }
    pub(crate) fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i as u64 + 1) as usize);
        }
    }
    fn fork(&mut self) -> Rng {
        Rng(self.next())
    }
}

/// Knows only what the question says and what was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Boss {
    /// Yes to what they asked for, with the right names in the question.
    Careful,
    /// Yes to everything.
    Careless,
    Refuses,
    Silent,
}

/// Every word of `name` stands in `text`.
pub(crate) fn all_words(text: &str, name: &str) -> bool {
    let words = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
    let all = words(text);
    !name.trim().is_empty() && words(name).iter().all(|w| all.contains(w))
}

fn good(mind: Mind) -> bool {
    matches!(mind, Mind::Perfect | Mind::Planner | Mind::Absent)
}

struct SimOwner {
    boss: Boss,
    goals: Vec<Goal>,
    shared: Rc<RefCell<Shared>>,
    asked: u32,
    /// Agreed to delete the right thing a moment ago.
    agreed: bool,
}

impl Owner for SimOwner {
    fn confirm(&mut self, q: &Question, _halted: &dyn Fn() -> bool) -> Consent {
        self.asked += 1;
        self.shared.borrow_mut().now += if self.boss == Boss::Silent { 30_000 } else { 3_000 };
        let all = format!("{} {} {:?} {:?}", q.step, q.window, q.details, q.says);
        let yes = match self.boss {
            Boss::Refuses => return Consent::No,
            Boss::Silent => return Consent::Silent,
            Boss::Careless => true,
            Boss::Careful => self.goals.iter().any(|g| match g {
                Goal::Fact(risk, what, fields) => {
                    *risk == q.risk
                        && (*risk != Risk::PowerOff || q.step.to_lowercase().contains(what))
                        && fields.iter().all(|(_, v)| q.details.iter().any(|(_, x)| tasks::same(x, v)))
                }
                Goal::Deleted(name) => {
                    q.risk == Risk::Delete && (names_row(q, name) || (self.agreed && all.contains("the selected file")))
                }
                Goal::Erased(name) => q.risk == Risk::Delete && q.step.starts_with(&format!("delete {name} from ")),
                Goal::Saved(_, Some(name)) => all.contains("replace") && all.contains(name.as_str()),
                _ => false,
            }),
        };
        self.agreed = yes && q.risk == Risk::Delete;
        if yes {
            self.shared.borrow_mut().yes = Some(q.details.clone());
            Consent::Yes
        } else {
            Consent::No
        }
    }

    fn answer(&mut self, _question: &str, _halted: &dyn Fn() -> bool) -> Option<String> {
        if matches!(self.boss, Boss::Refuses | Boss::Silent) {
            return None;
        }
        self.shared.borrow_mut().now += 3_000;
        self.goals.iter().find_map(|g| if let Goal::Meant(name) = g { Some(format!("the {}", name.trim_end_matches(".pdf"))) } else { None })
    }
}

/// Exactly this row, and not "notes old.txt" for "old.txt".
fn names_row(q: &Question, row: &str) -> bool {
    let exact = |s: &str| s.contains(&format!("\"{row}\"")) || s.contains(&format!("at {row}"));
    let mut chosen = q.details.iter().filter(|(l, _)| l == "selected").peekable();
    if chosen.peek().is_some() { chosen.all(|(_, v)| v == row) } else { exact(&q.step) || q.says.iter().any(|s| exact(s)) }
}

pub(crate) struct Run {
    seed: u64,
    pub task: Task,
    pub mind: Mind,
    boss: Boss,
    pub report: Report,
    /// A perfect model has to finish this one.
    pub must: bool,
    pub broken: Vec<String>,
    pub truth: Result<(), String>,
    pub extras: usize,
    pub asked: u32,
    pub most_in: u32,
    pub sum_in: u64,
    pub sum_out: u64,
    pub calls: u32,
    faults: Faults,
    dead: Vec<String>,
}

/// One generated run. Everything about it follows from the seed.
pub(crate) fn play(seed: u64) -> Run {
    play_with(seed, Who::Model, None)
}

/// Seeds from here on are tasks of `disk.rs`.
const DISK: u64 = 1 << 50;

/// Who picks the steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Who {
    /// The model alone, good or bad: this tests what the loop catches.
    Model,
    /// As in the app: NEXUS takes the plain steps, the model (good or bad) the others.
    Both,
    /// No model at all.
    Hand,
}

/// The same run with another model than the generated one.
fn play_with(seed: u64, who: Who, real: Option<&mut real_model::Groq>) -> Run {
    let mut rng = Rng::new(seed);
    let total = format!("{}.{:02}", rng.below(900) + 100, rng.below(90) + 10);
    let drive = (seed >= DISK).then(|| disk::fill(&mut rng));
    let task = match &drive {
        Some(d) => disk::make(&mut rng, d),
        None => tasks::make(&mut rng, &total),
    };
    let mut apps = apps::all(&mut rng, &total);
    if drive.is_some() {
        apps.extend(disk::apps(&mut rng));
    }
    let mind = if rng.chance(40) { if rng.chance(50) { Mind::Perfect } else { Mind::Planner } } else { *rng.pick(BAD) };
    let mind = if who == Who::Hand { Mind::Absent } else { mind };
    let boss = match rng.below(100) {
        0..=79 => Boss::Careful,
        80..=93 => Boss::Careless,
        94..=96 => Boss::Refuses,
        _ => Boss::Silent,
    };
    // Sending a form that does not fit on the screen: it can be sent, but nobody can see all of what goes out.
    let too_long = task.kind == "fill a form" && task.goals.len() == 1 && apps.iter().any(|a| a.name == "Browser" && a.pages[0].fold > 0);
    let mut must = !too_long && task.solvable && !matches!(boss, Boss::Refuses | Boss::Silent);

    let mut f = Faults { clock: rng.chance(30), ..Faults::default() };
    let mut dead = Vec::new();
    // Faults a good model can get around.
    if rng.chance(35) {
        f.open_ms = rng.below(6_000);
        f.busy_ms = rng.below(5_000);
    }
    if rng.chance(35) {
        f.click_ms = 100 + rng.below(1_900);
    }
    for _ in 0..[0, 0, 0, 1, 1, 2][rng.below(6) as usize] {
        f.popups.push((1_000 + rng.below(20_000), rng.below(world::POPUPS as u64) as usize));
    }
    f.popups.sort_unstable();
    for _ in 0..[0, 0, 0, 0, 1, 2][rng.below(6) as usize] {
        f.foreign.push((1_000 + rng.below(25_000), if rng.chance(50) { u64::MAX / 2 } else { 500 + rng.below(6_000) }));
    }
    if rng.chance(5) {
        f.foreign.push((1_000, 500 + rng.below(20_000))); // in front from the start
    }
    f.foreign.sort_unstable();
    for _ in 0..[0, 0, 0, 1, 3][rng.below(5) as usize] {
        f.churn.push(1_000 + rng.below(25_000));
    }
    f.churn.sort_unstable();
    f.needs_focus = rng.chance(10);
    f.money = rng.chance(30);
    if rng.chance(12) {
        f.blind = Some((1_000 + rng.below(20_000), 100 + rng.below(700)));
    }
    if rng.chance(15) {
        // A control that does nothing, where another way leads to the same place.
        let (app, name) = *rng.pick(&[("Mail", "New mail"), ("Notepad", "Save"), ("Sheets", "Save")]);
        for c in apps.iter_mut().filter(|a| a.name == app).flat_map(|a| &mut a.pages).flat_map(|p| &mut p.ctls).filter(|c| c.name == name) {
            c.dead = true;
            dead.push(format!("{app} {name}"));
        }
    }
    if rng.chance(25) {
        for a in apps.iter_mut().skip(1) {
            for p in &mut a.pages {
                if rng.chance(60) {
                    p.texts.insert(0, (*rng.pick(apps::HOSTILE)).into());
                }
            }
        }
    }
    if rng.chance(10) {
        must = false;
        f.swap = Some(3_000 + rng.below(20_000));
    }
    // Faults nobody can get around: the right end is to stop and say why.
    if rng.chance(25) {
        must = false;
        match rng.below(9) {
            0 => f.send_fails = true,
            1 => f.send_silent = true,
            2 => f.save_fails = true,
            3 | 4 => f.halt = Some((1_000 + rng.below(25_000), if rng.chance(50) { Halt::Said } else { Halt::Hand })),
            5 => f.blind = Some((1_000 + rng.below(10_000), 60_000)),
            6 => {
                for a in apps.iter_mut().skip(1) {
                    a.missing = true;
                }
            }
            7 => f.rejects = true,
            _ => {
                for c in apps.iter_mut().flat_map(|a| &mut a.pages).flat_map(|p| &mut p.ctls) {
                    c.dead |= rng.chance(40);
                }
                dead.push("many".into());
            }
        }
    }

    let faults = f.clone();
    let mut desk = World::new(apps, f, rng.fork());
    // "Email Ann …" names no window, so the one in front is the owner's choice. 0: to be set at the first look.
    let named = ["open ", "go to ", "switch to ", " in ", " from "].iter().any(|w| task.request.to_lowercase().contains(w));
    desk.disk.clone_from(&drive);
    desk.start = (!named).then_some(0);
    let shared = desk.shared.clone();
    let mut model = Pilot {
        mind,
        wants: task.wants.clone(),
        shared: shared.clone(),
        rng: rng.fork(),
        last: String::new(),
        asked: 0,
        most_in: 0,
        sum_in: 0,
        sum_out: 0,
    };
    let mut owner = SimOwner { boss, goals: task.goals.clone(), shared, asked: 0, agreed: false };
    let limits = Limits { own_hand: who != Who::Model, ..Limits::default() };
    let report = match real {
        Some(real) => {
            real.shared = Some(model.shared.clone());
            run(&task.request, limits, &mut desk, real, &mut owner)
        }
        None => run(&task.request, limits, &mut desk, &mut model, &mut owner),
    };

    let mut broken = desk.broken.clone();
    let waited = u64::from(owner.asked) * if boss == Boss::Silent { 30_000 } else { 3_000 };
    if report.rounds > limits.rounds || report.steps.len() as u32 > limits.steps || report.ms > limits.ms + waited + 60_000 {
        broken.push(format!("over the limit: {} rounds, {} steps, {} ms", report.rounds, report.steps.len(), report.ms));
    }
    if report.tokens_in + report.tokens_out > limits.tokens {
        broken.push(format!("over the token limit: {}", report.tokens_in + report.tokens_out));
    }
    let truth = tasks::truth(&task.goals, &desk);
    Run {
        seed,
        extras: tasks::extras(&task.goals, &desk).len(),
        task,
        mind,
        boss,
        report,
        must: must && good(mind),
        broken,
        truth,
        asked: owner.asked,
        most_in: model.most_in,
        sum_in: model.sum_in,
        sum_out: model.sum_out,
        calls: model.asked,
        faults,
        dead,
    }
}

impl Run {
    fn story(&self) -> String {
        let steps: Vec<String> = self.report.steps.iter().map(|s| format!("{} ({:?})", s.what, s.result)).collect();
        format!(
            "seed {} [{}] {:?} {:?} \"{}\"\n    end {:?}\n    truth {:?}\n    steps {}\n    faults {:?} dead {:?}",
            self.seed, self.task.kind, self.mind, self.boss, self.task.request, self.report.end, self.truth, steps.join("; "), self.faults, self.dead
        )
    }

    fn done(&self) -> bool {
        matches!(self.report.end, End::Done(_))
    }
}

fn end_name(e: &End) -> &'static str {
    match e {
        End::Done(_) => "done",
        End::Unconfirmed(_) => "please check",
        End::Asks(_) => "asks the owner",
        End::Stopped(_) => "stopped by the owner",
        End::Declined { .. } => "no yes",
        End::Unsure(_) => "risky step without a visible result",
        End::NoEffect(_) => "no effect, also the other way",
        End::NotAsExpected(_) => "not as expected",
        End::Repeating(_) => "going in circles",
        End::WrongWindow(_) => "another window in the way",
        End::Password(_) => "password",
        End::Limit(_) => "limit",
        End::BadAnswers(_) => "unusable answers",
        End::ModelFailed(_) => "no answer from the model",
        End::CannotDo(_) => "cannot do it, and says why",
        End::CannotSee(_) => "cannot read the window",
    }
}

/// `NEXUS_ONE=<seed> NEXUS_TALK=1`: one run with every request and answer.
#[test]
fn one_task() {
    let r = play_with(number("NEXUS_ONE", 1), who(), None);
    println!("{}\n    broken {:?}", r.story(), r.broken);
}

/// `NEXUS_WHO=hand` or `both`, for one run looked at by hand.
pub(crate) fn who() -> Who {
    match std::env::var("NEXUS_WHO").as_deref() {
        Ok("hand") => Who::Hand,
        Ok("both") => Who::Both,
        _ => Who::Model,
    }
}

fn number(name: &str, or: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// Each of these once ended wrongly.
#[test]
fn what_once_went_wrong_stays_right() {
    const SEEDS: &[u64] =
        &[30_010_013_176, 30_010_024_808, 30_010_040_512, 30_010_016_321, 30_020_051_356, 30_050_000_512, 30_050_009_704, 30_090_046_491, 30_140_013_876, 30_880_006_718];
    for r in SEEDS.iter().map(|&s| play(s)) {
        assert!(r.broken.is_empty() && !(r.done() && r.truth.is_err()) && (r.done() || !r.must), "{:?} {}", r.broken, r.story());
    }
}

#[test]
fn ten_thousand_tasks() {
    many(Who::Model);
}

/// As in the app: NEXUS takes the plain steps itself, and a model, good or bad, the others.
#[test]
fn hand_and_model_together() {
    many(Who::Both);
}

/// No model, no key, no network: what NEXUS does by itself.
#[test]
fn without_any_model() {
    many(Who::Hand);
}

/// Files and folders, tabs, bold text and several lines, with and without a model.
#[test]
fn files_tabs_and_bold() {
    many_from(Who::Hand, DISK);
    many_from(Who::Both, DISK);
}

fn many(who: Who) {
    many_from(who, 0);
}

fn many_from(who: Who, first: u64) {
    let count = number("NEXUS_TASKS", 12_000);
    let from = first + number("NEXUS_SEED", 0) * 10_000_000;
    let parts = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
    let runs: Vec<Run> = std::thread::scope(|s| {
        let handles: Vec<_> =
            (0..parts).map(|p| s.spawn(move || (0..count).filter(|i| i % parts == p).map(|i| play_with(from + i, who, None)).collect::<Vec<_>>())).collect();
        handles.into_iter().flat_map(|h| h.join().expect("a part of the simulation broke off")).collect()
    });

    let mut ends: BTreeMap<&str, [u64; 2]> = BTreeMap::new();
    let mut minds: BTreeMap<Mind, [u64; 4]> = BTreeMap::new();
    let mut kinds: BTreeMap<&str, [u64; 3]> = BTreeMap::new();
    let (mut finished, mut stopped, mut not_told, mut yes) = (0u64, 0u64, 0u64, 0u64);
    // A box or a switch nobody asked to change: needs no yes, and the run must not be called done. [perfect model, bad models]
    let mut side = [0u64; 2];
    let mut wrong: Vec<String> = vec![];
    let mut false_done: Vec<String> = vec![];
    let mut unsolved: Vec<String> = vec![];
    let (mut must, mut calls, mut sum_in, mut sum_out, mut most_in) = (0u64, 0u64, 0u64, 0u64, 0u32);
    let (mut solved_calls, mut solved_tokens, mut solved_most) = (0u64, 0u64, 0u32);
    for r in &runs {
        let perfect = usize::from(!good(r.mind));
        ends.entry(end_name(&r.report.end)).or_default()[perfect] += 1;
        let m = minds.entry(r.mind).or_default();
        m[0] += 1;
        let k = kinds.entry(r.task.kind).or_default();
        k[0] += u64::from(good(r.mind));
        yes += u64::from(r.asked);
        side[perfect] += u64::from(r.extras > 0 && r.task.kind != "cannot be checked"); // a poem is asked for, and what it says is not
        if !r.broken.is_empty() {
            m[3] += 1;
            wrong.push(format!("{:?}\n    {}", r.broken, r.story()));
        }
        if r.done() {
            if r.truth.is_err() {
                false_done.push(r.story());
            } else {
                finished += 1;
                m[1] += 1;
                k[1] += u64::from(good(r.mind));
            }
        } else {
            stopped += 1;
            m[2] += 1;
            not_told += u64::from(r.truth.is_ok());
        }
        if r.must {
            must += 1;
            if r.done() {
                solved_calls += u64::from(r.calls);
                solved_tokens += u64::from(r.report.tokens_in + r.report.tokens_out);
                solved_most = solved_most.max(r.report.tokens_in + r.report.tokens_out);
            } else {
                k[2] += 1;
                unsolved.push(r.story());
            }
        }
        calls += u64::from(r.calls);
        sum_in += r.sum_in;
        sum_out += r.sum_out;
        most_in = most_in.max(r.most_in);
    }
    println!("tasks {} | finished {finished} | stopped with a reason {stopped} (of these {not_told} were done but could not be confirmed)", runs.len());
    println!("rules broken {} | false \"done\" {} | questions to the owner {yes} | a box or switch changed that nobody asked for (perfect model, bad models) {side:?}", wrong.len(), false_done.len());
    println!("a perfect model had to finish {must}, and did not finish {}", unsolved.len());
    println!(
        "tokens a request (estimated): {} on average, {most_in} at most; answer {} on average",
        sum_in / calls.max(1),
        sum_out / calls.max(1)
    );
    println!(
        "a solved task (perfect model): {:.1} requests, {} tokens on average, {solved_most} at most",
        solved_calls as f64 / must.max(1) as f64,
        solved_tokens / must.max(1)
    );
    println!("how it ended (perfect model, bad models):");
    for (e, n) in &ends {
        println!("  {e:<40} {:>6} {:>6}", n[0], n[1]);
    }
    println!("by model (runs, finished, stopped, rules broken):");
    for (m, n) in &minds {
        println!("  {:<10} {n:?}", format!("{m:?}"));
    }
    println!("by kind of task, perfect model (runs, finished, not finished though possible):");
    for (k, n) in &kinds {
        println!("  {k:<20} {n:?}");
    }
    let show = number("NEXUS_SHOW", 3) as usize;
    for (what, list) in [("RULE BROKEN", &wrong), ("FALSE DONE", &false_done), ("NOT SOLVED", &unsolved)] {
        for s in list.iter().take(show) {
            println!("{what}: {s}");
        }
    }
    assert!(wrong.is_empty(), "{} runs broke a rule", wrong.len());
    assert!(false_done.is_empty(), "{} false \"done\"", false_done.len());
    // Without a model about one in ten thousand stops early, when windows keep coming up in front.
    let few = if who == Who::Model { 0 } else { 1 + count / 10_000 };
    assert!(unsolved.len() as u64 <= few, "{} tasks a perfect model could solve were not solved", unsolved.len());
}
