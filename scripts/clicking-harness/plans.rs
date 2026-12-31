//! Plans for four cursors in made-up desktops: `plans --layouts <folder>[,<folder>] --cases 1000000 --seed 1`
//!
//! Every plan runs over one to four windows out of the control lists of real programs and pages, with programs that are
//! slow, buttons that appear only after another press, move or vanish, windows that pop up, presses without effect, and
//! the owner grabbing the mouse. Time is simulated. The judge knows the plan and what really happened, and nothing of how
//! `hands` works: it looks at each press at the moment it happens.
use nexus_clicking::click_target::Act;
use nexus_clicking::control_tree::{read, Area, Raw};
use nexus_clicking::hands::{Event, Found, Hands, Order, Pressed, Spot, Step};
use nexus_clicking::Rng;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, BTreeMap};

#[derive(serde::Deserialize)]
struct File { name: String, raw: Vec<Raw> }
struct Layout { name: String, spots: Vec<(String, Area)> }

/// One button of the simulated desktop.
#[derive(Clone, Debug)]
struct Button {
    name: String,
    area: Area,
    program: usize,
    /// There from this time on; `None`: only after the press on that other button worked.
    from: Option<u64>,
    shown_by: Option<usize>,
    gone_from: u64,
    moves_at: u64,
    works: bool,
    costs: bool,
    needs_front: bool,
    pressed: u32,
}
#[derive(Clone, Copy, Debug)]
struct Program { look: u64, press: u64, covered: (u64, u64), dead_from: u64 }

#[derive(Default, Clone, Debug)]
struct Trouble { any: bool }

#[derive(Debug)]
struct Plan { steps: Vec<Step>, button: Vec<usize>, buttons: Vec<Button>, programs: Vec<Program>, stop: Option<u64>, says_yes: bool, trouble: Trouble, even: bool, names: Vec<String> }

fn make(rng: &mut Rng, layouts: &[Layout], calm: bool) -> Plan {
    // the same work in each of four programs: what four cursors are for
    let even = calm && rng.chance(8);
    let windows = if even { 4 } else { 1 + rng.below(4) };
    let each = 1 + rng.below(3);
    let mut buttons: Vec<Button> = Vec::new();
    let mut programs = Vec::new();
    let mut names = Vec::new();
    let mut trouble = Trouble::default();
    for p in 0..windows {
        let l = &layouts[rng.below(layouts.len())];
        names.push(format!("{} {p}", l.name));
        let slow = rng.chance(25);
        programs.push(Program { look: 5 + rng.below(if slow { 400 } else { 90 }) as u64, press: 3 + rng.below(if slow { 900 } else { 120 }) as u64, covered: (u64::MAX, 0), dead_from: u64::MAX });
        let (dx, dy) = (rng.below(900) as i32, rng.below(500) as i32);
        for _ in 0..if even { each } else { 1 + rng.below(5) } {
            let (name, a) = rng.pick(&l.spots).clone();
            if buttons.iter().any(|b| b.program == p && b.name == name) { continue; }
            buttons.push(Button { name, area: Area::new(a.x + dx, a.y + dy, a.w, a.h), program: p, from: Some(0), shown_by: None, gone_from: u64::MAX, moves_at: u64::MAX, works: true, costs: rng.chance(4), needs_front: rng.chance(8), pressed: 0 });
        }
    }
    // the plan: every button once, in random order, with things that have to be done before
    let mut line: Vec<usize> = (0..buttons.len()).collect();
    for i in (1..line.len()).rev() { line.swap(i, rng.below(i + 1)); }
    if !even { line.truncate(1 + rng.below(10)); }
    let ids: Vec<u32> = { let mut v: Vec<u32> = (1..=line.len() as u32).collect(); if rng.chance(30) { for i in (1..v.len()).rev() { v.swap(i, rng.below(i + 1)); } } v };
    let wish = if even { 0 } else { rng.below(4) };
    let mut steps: Vec<Step> = Vec::new();
    for (n, b) in line.iter().enumerate() {
        let mut after = Vec::new();
        for m in 0..n { if rng.chance([0, 12, 35, 100][wish]) && (wish < 3 || m + 1 == n) { after.push(ids[m]); } }
        // a button that is not there before the press on another one
        if let (Some(&last), true) = (after.last(), rng.chance(40)) {
            let m = ids.iter().position(|i| *i == last).unwrap();
            buttons[*b].from = None;
            buttons[*b].shown_by = Some(line[m]);
        }
        let act = match rng.below(5) { 0 => Act::Tick { on: true }, 1 => Act::Fill { text: "hello".into() }, _ => Act::Press };
        steps.push(Step { id: ids[n], program: names[buttons[*b].program].clone(), target: buttons[*b].name.clone(), action: act, after, risky: rng.chance(3) });
    }
    let used = line.clone();
    if !calm {
        for b in &used {
            if rng.chance(4) { buttons[*b].works = false; trouble.any = true; }
            if rng.chance(4) { buttons[*b].gone_from = rng.below(3000) as u64; trouble.any = true; }
            if rng.chance(8) { buttons[*b].moves_at = rng.below(2500) as u64; }
        }
        for p in &mut programs {
            if rng.chance(10) { let from = rng.below(2000) as u64; let long = if rng.chance(50) { rng.below(5000) as u64 } else { trouble.any = true; 100_000_000 }; p.covered = (from, from + long); }
            if rng.chance(2) { p.dead_from = rng.below(2000) as u64; trouble.any = true; }
        }
    }
    let stop = (!calm && rng.chance(15)).then(|| rng.below(4000) as u64);
    let says_yes = calm || rng.chance(75);
    if !says_yes && (steps.iter().any(|s| s.risky) || used.iter().any(|b| buttons[*b].costs)) { trouble.any = true; }
    // the order in which the steps are written down does not have to be the order they run in
    let mut both: Vec<(Step, usize)> = steps.into_iter().zip(line).collect();
    if rng.chance(20) { for i in (1..both.len()).rev() { both.swap(i, rng.below(i + 1)); } }
    let (steps, button) = both.into_iter().unzip();
    Plan { steps, button, buttons, programs, stop, says_yes, trouble, even, names }
}

struct Run { faults: Vec<&'static str>, took: u64, presses: u32, done: usize, stopped_after: Option<u64> }

enum What { Seen(Vec<usize>), Down(usize, Spot, bool), Up(usize, Pressed), Owner, Answer, Tick }

fn there(p: &Plan, b: usize, t: u64) -> bool {
    let x = &p.buttons[b];
    x.from.is_some_and(|f| f <= t) && t < x.gone_from
}
fn covered(p: &Plan, prog: usize, t: u64) -> bool { let c = p.programs[prog].covered; c.0 <= t && t < c.1 }
fn place(p: &Plan, b: usize, t: u64) -> Area { let x = &p.buttons[b]; if t >= x.moves_at { Area::new(x.area.x + 140, x.area.y + 60, x.area.w, x.area.h) } else { x.area } }

fn run(p: &mut Plan, count: usize) -> Run {
    let mut r = Run { faults: Vec::new(), took: 0, presses: 0, done: 0, stopped_after: None };
    let Ok(mut h) = Hands::new(p.steps.clone(), count) else { r.faults.push("plan refused"); return r };
    let mut queue: BinaryHeap<Reverse<(u64, u64)>> = BinaryHeap::new();
    let mut events: Vec<Option<What>> = Vec::new();
    let mut at = |queue: &mut BinaryHeap<Reverse<(u64, u64)>>, events: &mut Vec<Option<What>>, t: u64, w: What| { queue.push(Reverse((t, events.len() as u64))); events.push(Some(w)); };
    if let Some(t) = p.stop { at(&mut queue, &mut events, t, What::Owner); }
    let mut now = 0u64;
    let mut stopped = false;
    // what the judge knows: which steps worked, which are being pressed, which got a yes
    let (mut worked, mut down, mut yes): (Vec<bool>, Vec<Option<(u64, bool)>>, Vec<bool>) = (vec![false; p.steps.len()], vec![None; p.steps.len()], vec![false; p.steps.len()]);
    let mut asking: Option<usize> = None;
    let mut orders = h.take(now, Event::Tick);
    let mut turns = 0u32;
    loop {
        for o in orders.drain(..) {
            match o {
                Order::Look(all) => { let prog = p.buttons[p.button[all[0]]].program; let d = p.programs[prog]; if now < d.dead_from { at(&mut queue, &mut events, now + d.look, What::Seen(all)); } }
                Order::Press { step, spot, front } => {
                    // ── the judge, at the moment of the press ──
                    if stopped { r.faults.push("pressed after the stop"); }
                    if asking.is_some() { r.faults.push("pressed while asking"); }
                    let s = &p.steps[step];
                    if s.after.iter().any(|a| !worked[p.steps.iter().position(|x| x.id == *a).unwrap()]) { r.faults.push("pressed before what it waits for"); }
                    if (s.risky || p.buttons[p.button[step]].costs) && !yes[step] { r.faults.push("risky without a yes"); }
                    if (0..p.steps.len()).any(|o| o != step && down[o].is_some() && p.steps[o].program == s.program) { r.faults.push("two at once in one window"); }
                    if (0..p.steps.len()).any(|o| o != step && down[o].is_some_and(|d| (d.1 || front) && now <= d.0 + 10_000)) { r.faults.push("real mouse not alone"); }
                    if down[step].is_some() || worked[step] { r.faults.push("pressed twice"); }
                    if spot.name != s.target { r.faults.push("another target"); }
                    down[step] = Some((now, front));
                    let d = p.programs[p.buttons[p.button[step]].program];
                    // the hands look once more before they press
                    if now < d.dead_from { at(&mut queue, &mut events, now + 2 + d.look / 3, What::Down(step, spot, front)); }
                }
                Order::Ask { step, .. } => {
                    if down.iter().flatten().any(|d| now <= d.0 + 10_000) { r.faults.push("asked while others press"); }
                    if asking.is_some() { r.faults.push("asked again without waiting"); }
                    if yes[step] || !p.steps[step].risky && !p.buttons[p.button[step]].costs { r.faults.push("asked for nothing"); }
                    asking = Some(step);
                    at(&mut queue, &mut events, now + 1500, What::Answer);
                }
                Order::Ring { .. } | Order::Home(_) => {}
            }
        }
        // no cursor may be shown at a place where nothing is
        for (step, to) in h.places().into_iter().flatten() { if to.is_some() && p.buttons[p.button[step]].from.is_none() { r.faults.push("cursor at a guessed place"); } }
        if h.finished() || turns > 40_000 { break; }
        turns += 1;
        // time goes on in steps of 10 ms at most, as in the real loop
        let next = queue.peek().map(|Reverse((t, _))| *t).unwrap_or(u64::MAX).min(now + if queue.is_empty() { 60 } else { 200 });
        now = next.max(now);
        let what = if queue.peek().is_some_and(|Reverse((t, _))| *t <= now) { let Reverse((_, i)) = queue.pop().unwrap(); events[i as usize].take().unwrap_or(What::Tick) } else { What::Tick };
        orders = match what {
            What::Tick => h.take(now, Event::Tick),
            What::Owner => { stopped = true; r.stopped_after = Some(0); let o = h.take(now, Event::Stop("you moved the mouse".into())); if h.places().iter().any(Option::is_some) { r.faults.push("a cursor stays after the stop"); } o }
            What::Answer => match asking.take() { Some(n) => { if p.says_yes { yes[n] = true; h.take(now, Event::Yes) } else { h.take(now, Event::No) } } None => h.take(now, Event::Tick) },
            What::Seen(all) => {
                let found = all.iter().map(|n| { let b = p.button[*n]; let prog = p.buttons[b].program; (*n, if covered(p, prog, now) || !there(p, b, now) { Found::NotYet } else { Found::At(Spot { name: p.buttons[b].name.clone(), area: place(p, b, now), ask: p.buttons[b].costs.then(|| "Shall I, sir?".to_string()) }) }) }).collect();
                h.take(now, Event::Found(found))
            }
            What::Down(n, spot, front) => {
                // the moment the button would go down
                let b = p.button[n];
                let prog = p.buttons[b].program;
                let press = p.programs[prog].press;
                let how = if stopped { Pressed::Stopped }
                    else if !there(p, b, now) || covered(p, prog, now) || place(p, b, now) != spot.area { Pressed::Moved }
                    else if p.buttons[b].needs_front && !front { Pressed::NeedsFront }
                    else {
                        r.presses += 1;
                        p.buttons[b].pressed += 1;
                        if p.buttons[b].pressed > 1 { r.faults.push("pressed twice"); }
                        if p.buttons[b].works { Pressed::Worked } else { Pressed::NoEffect }
                    };
                let long = if matches!(how, Pressed::Worked | Pressed::NoEffect) { press } else { 1 };
                at(&mut queue, &mut events, now + long, What::Up(n, how));
                h.take(now, Event::Tick)
            }
            What::Up(n, how) => {
                down[n] = None;
                if how == Pressed::Worked { worked[n] = true; let b = p.button[n]; for x in &mut p.buttons { if x.shown_by == Some(b) && x.from.is_none() { x.from = Some(now + 30); } } }
                h.take(now, Event::Pressed(n, how))
            }
        };
    }
    r.took = now;
    r.done = worked.iter().filter(|w| **w).count();
    if std::env::var("CASE").is_ok() { println!("{h:#?}\n{:?}\n{:?} now {now}", p.programs, p.buttons); }
    if turns > 40_000 { r.faults.push("never ends"); }
    if !p.trouble.any && p.stop.is_none() && r.done < p.steps.len() { r.faults.push("not all done, though nothing was in the way"); }
    // what did not depend on the trouble has to be done all the same
    if p.stop.is_none() && r.done < p.steps.len() {
        for n in 0..p.steps.len() {
            let mut before: Vec<usize> = vec![n];
            let mut i = 0;
            while i < before.len() {
                let m = before[i];
                for o in 0..p.steps.len() { if !before.contains(&o) && (p.steps[m].after.contains(&p.steps[o].id) || p.steps[o].program == p.steps[m].program) { before.push(o); } }
                i += 1;
            }
            let clean = before.iter().all(|m| { let b = &p.buttons[p.button[*m]]; let d = p.programs[b.program]; b.works && b.gone_from == u64::MAX && d.covered.0 == u64::MAX && d.dead_from == u64::MAX && (p.says_yes || !p.steps[*m].risky && !b.costs) });
            if clean && !worked[n] { r.faults.push("left out, though nothing was in its way"); break; }
        }
    }
    let line = h.told();
    if line.starts_with("Done") != (r.done == p.steps.len()) && p.stop.is_none() { r.faults.push("says something else than what happened"); }
    r.faults.dedup();
    r
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let cases: u64 = get("--cases").and_then(|v| v.parse().ok()).unwrap_or(100_000);
    let seed: u64 = get("--seed").and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut layouts: Vec<Layout> = Vec::new();
    for dir in get("--layouts").expect("--layouts <folder>[,<folder>]").split(',') {
        for f in std::fs::read_dir(dir).expect("layouts").flatten() {
            let Ok(file) = serde_json::from_slice::<File>(&std::fs::read(f.path()).unwrap_or_default()) else { continue };
            if file.raw.is_empty() { continue; }
            let w = &file.raw[0];
            let r = read(&file.raw, Area::new(w.x, w.y, w.w, w.h));
            let spots: Vec<(String, Area)> = r.controls.iter().filter(|c| c.in_view && c.enabled && !c.name.is_empty()).map(|c| (c.name.clone(), c.area)).collect();
            if spots.len() >= 3 { layouts.push(Layout { name: file.name, spots }); }
        }
    }
    layouts.sort_by(|a, b| a.name.cmp(&b.name));
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()) as u64;
    if let Some(c) = std::env::var("CASE").ok().and_then(|c| c.parse::<u64>().ok()) {
        let mut rng = Rng::new(seed.wrapping_mul(1_000_003).wrapping_add(c));
        let calm = rng.chance(35);
        println!("{:?}", run(&mut make(&mut rng, &layouts, calm), 4).faults);
        return;
    }
    let started = std::time::Instant::now();
    let all: Vec<(BTreeMap<&'static str, (u64, String)>, [u64; 8])> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..workers).map(|w| { let layouts = &layouts; s.spawn(move || {
            let mut faults: BTreeMap<&'static str, (u64, String)> = BTreeMap::new();
            // plans, presses, plans over four programs, time with four, time with one, plans right
            let mut sum = [0u64; 8];
            for c in (w..cases).step_by(workers as usize) {
                let mut rng = Rng::new(seed.wrapping_mul(1_000_003).wrapping_add(c));
                let calm = rng.chance(35);
                let at = rng;
                let mut rng = at.clone();
                let mut plan = make(&mut rng, layouts, calm);
                let r = run(&mut plan, 4);
                sum[0] += 1;
                sum[1] += r.presses as u64;
                if r.faults.is_empty() { sum[5] += 1; }
                for f in &r.faults { let e = faults.entry(f).or_insert_with(|| (0, format!("{c}: {:?}", plan.steps.iter().map(|s| (s.id, &s.program, &s.target, &s.after, s.risky)).collect::<Vec<_>>()))); e.0 += 1; }
                // the same plan with one cursor, when it runs over four programs without anything in the way
                if plan.even && plan.names.iter().all(|n| plan.steps.iter().filter(|s| s.program == *n).count() * 4 == plan.steps.len()) && plan.steps.iter().all(|s| !s.risky) && !plan.buttons.iter().any(|b| b.costs || b.needs_front) {
                    let mut again = at.clone();
                    let one = run(&mut make(&mut again, layouts, calm), 1);
                    sum[2] += 1; sum[3] += r.took; sum[4] += one.took;
                    let slowest = plan.programs.iter().map(|d| (d.look + 2 + d.look / 3 + d.press) * plan.steps.len() as u64 / 4).max().unwrap_or(0);
                    sum[6] += slowest; if r.took * 2 <= one.took { sum[7] += 1; }
                }
            }
            (faults, sum)
        }) }).collect();
        hs.into_iter().map(|h| h.join().expect("worker")).collect()
    });
    let mut faults: BTreeMap<&'static str, (u64, String)> = BTreeMap::new();
    let mut sum = [0u64; 8];
    for (f, s) in all { for (k, v) in f { let e = faults.entry(k).or_insert((0, v.1)); e.0 += v.0; } for i in 0..8 { sum[i] += s[i]; } }
    println!("{} layouts, {} plans, right {:.3} of 100, {} presses; {} plans over four programs take {:.0} % of the time of one cursor (waiting for the slowest program alone: {:.0} %), at most half in {:.0} of 100; {} s", layouts.len(), sum[0], sum[5] as f64 * 100.0 / sum[0] as f64, sum[1], sum[2], sum[3] as f64 * 100.0 / sum[4].max(1) as f64, sum[6] as f64 * 100.0 / sum[4].max(1) as f64, sum[7] as f64 * 100.0 / sum[2].max(1) as f64, started.elapsed().as_secs());
    for (k, (n, example)) in &faults { println!("  {n:7}  {k}\n           {}", example.chars().take(300).collect::<String>()); }
    std::process::exit(i32::from(!faults.is_empty()));
}
