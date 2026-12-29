//! Plans with four cursors on GitHub's Windows machine: two forms of our own, Calculator and a page in Edge at once.
//! `four <folder with pages> [runs] [seed]`
//!
//! The programs tell themselves what was pressed; every press is timed here. Some runs are stopped by a hand on the
//! mouse, some have a risky step, some a button that is not there.
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
}
#[cfg(windows)]
fn main() {
    real::main()
}
#[cfg(windows)]
mod real {
    use nexus_clicking::click_target::Act;
    use nexus_clicking::desktop_control::WindowIdentity;
    use nexus_clicking::desktop_hands::read_window;
    use nexus_clicking::hands::{Event, Found, Hands, Pressed, Spot, Step};
    use nexus_clicking::hands_desk::{carry_out, Desk, End, Owner, WindowsDesk};
    use nexus_clicking::live::*;
    use nexus_clicking::Rng;
    use std::collections::{BTreeMap, HashMap};
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    struct Press { id: u32, program: String, from: Instant, to: Instant, how: Pressed }
    /// The real desk, with a clock beside it.
    struct Watched { desk: WindowsDesk, log: Mutex<Vec<Press>>, looks: Mutex<Vec<(String, u64)>> }
    impl Desk for Watched {
        fn leave(&self) {
            self.desk.leave();
        }
        fn look(&self, steps: &[(usize, Step, bool)]) -> Vec<(usize, Found)> {
            let from = Instant::now();
            let found = self.desk.look(steps);
            self.looks.lock().unwrap().push((steps.first().map(|s| s.1.program.clone()).unwrap_or_default(), from.elapsed().as_millis() as u64));
            found
        }
        fn press(&self, step: &Step, spot: &Spot, front: bool, stop: &dyn Fn() -> bool) -> Pressed {
            let from = Instant::now();
            let how = self.desk.press(step, spot, front, stop);
            self.log.lock().unwrap().push(Press { id: step.id, program: step.program.clone(), from, to: Instant::now(), how: how.clone() });
            how
        }
    }

    const DIGITS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    const BUTTONS: [&str; 10] = ["Calculate", "Preview", "Print label", "Refresh list", "Clear form", "Search customer", "Add line", "Copy address", "Next page", "Previous page"];

    struct Place { forms: [std::path::PathBuf; 2], told: Arc<Mutex<Page>>, page: Vec<Part>, open: Arc<HashMap<String, WindowIdentity>> }
    impl Place {
        fn lines(&self, n: usize) -> Vec<String> {
            std::fs::read_to_string(&self.forms[n]).unwrap_or_default().lines().map(str::to_string).collect()
        }
        fn shown(&self) -> String {
            let Ok(l) = read_window(&self.open["calculator"], true) else { return String::new() };
            l.raw.iter().filter(|r| r.kind == "Text").filter_map(|r| { let v = r.value.clone().filter(|v: &String| !v.is_empty()).unwrap_or(r.name.clone()); let v: String = v.trim_start_matches("Display is ").replace([',', ' '], ""); v.parse::<f64>().is_ok().then_some(v) }).max_by_key(String::len).unwrap_or_default()
        }
    }

    /// Steps for all four programs, mixed, and what each program must say afterwards, step by step.
    fn plan(p: &Place, rng: &mut Rng, each: usize) -> (Vec<Step>, BTreeMap<u32, String>) {
        let mut order: Vec<&str> = ["order form", "second form", "calculator", "page"].into_iter().flat_map(|n| std::iter::repeat(n).take(each)).collect();
        for i in (1..order.len()).rev() { order.swap(i, rng.below(i + 1)); }
        let (mut steps, mut says) = (Vec::new(), BTreeMap::new());
        let mut cleared = false;
        for (i, program) in order.into_iter().enumerate() {
            let id = i as u32 + 1;
            let (target, action, tells) = match program {
                "calculator" if !cleared => { cleared = true; ("clear".to_string(), Act::Press, "clear".to_string()) }
                "calculator" => { let d = 1 + rng.below(9); (DIGITS[d].to_string(), Act::Press, d.to_string()) }
                "page" => { let b = rng.pick(&p.page); (b.name.to_lowercase(), Act::Press, b.k.clone()) }
                _ => match rng.below(4) {
                    0 => { let b = *rng.pick(&["First name", "Last name", "Street", "City", "Phone"]); let v = format!("text {}", rng.next() % 1_000_000); (format!("the {} box", b.to_lowercase()), Act::Fill { text: v.clone() }, format!("{b}\ttext\t{v}")) }
                    1 => { let b = *rng.pick(&["Gift wrap", "Express delivery", "Keep me informed", "Fragile"]); (format!("the {} checkbox", b.to_lowercase()), Act::Press, format!("{b}\tcheck\t")) }
                    _ => { let b = *rng.pick(&BUTTONS); (format!("the {} button", b.to_lowercase()), Act::Press, format!("{b}\tclick\t")) }
                },
            };
            let after = if i > 0 && rng.chance(25) { vec![1 + rng.below(i) as u32] } else { vec![] };
            steps.push(Step { id, program: program.into(), target, action, after, risky: false });
            says.insert(id, tells);
        }
        (steps, says)
    }

    struct Ran { end: End, took: Duration, log: Vec<Press>, desk: Arc<Watched> }
    fn run(p: &Place, hands: Hands, first: Event, desk: Option<Arc<Watched>>, own: &Arc<AtomicBool>, stop: &dyn Fn() -> Option<String>) -> Ran {
        let open = p.open.clone();
        let desk = desk.unwrap_or_else(|| Arc::new(Watched {
            desk: WindowsDesk {
                window: Box::new(move |n| open.get(n).cloned()),
                to_front: Box::new(|w| { to_front(w.hwnd); nexus_clicking::desktop_native::foreground().is_some_and(|f| f.hwnd == w.hwnd) }),
                type_text: Box::new(|_| Err("nothing is typed here".into())),
                ask: Box::new(|_, _, _| Ok(None)),
                own_input: own.clone(),
            },
            log: Mutex::default(),
            looks: Mutex::default(),
        }));
        let from = Instant::now();
        let end = carry_out(desk.clone(), hands, first, stop, &mut |_, _| {});
        Ran { end, took: from.elapsed(), log: Vec::new(), desk }
    }
    fn logged(mut r: Ran) -> Ran {
        r.log = std::mem::take(&mut *r.desk.log.lock().unwrap());
        r
    }

    /// Each step pressed once, after all it waits for.
    fn in_order(steps: &[Step], log: &[Press], all: bool) -> Result<(), String> {
        for (i, s) in steps.iter().enumerate() {
            let mine: Vec<&Press> = log.iter().filter(|p| p.id == s.id && !matches!(p.how, Pressed::NeedsFront | Pressed::Moved | Pressed::Stopped)).collect();
            if mine.len() > 1 { return Err(format!("step {} pressed {} times", s.id, mine.len())) }
            let Some(me) = mine.first() else { if all { return Err(format!("step {} never pressed: {:?} in {}", s.id, s.target, s.program)) } else { continue } };
            if all && me.how != Pressed::Worked { return Err(format!("step {} {:?} in {}: {:?}", s.id, s.target, s.program, me.how)) }
            for b in steps[..i].iter().filter(|b| s.after.contains(&b.id) || b.program == s.program) {
                if !log.iter().any(|p| p.id == b.id && p.how == Pressed::Worked && p.to <= me.from) { return Err(format!("step {} pressed before step {}", s.id, b.id)) }
            }
        }
        Ok(())
    }

    /// What the programs themselves say.
    fn arrived(p: &Place, steps: &[Step], says: &BTreeMap<u32, String>, before: [usize; 2]) -> Result<(), String> {
        let end = Instant::now() + Duration::from_millis(1500);
        loop {
            let mut missing = None;
            for (n, name) in ["order form", "second form"].iter().enumerate() {
                let got: Vec<String> = p.lines(n)[before[n]..].iter().filter(|l| !l.contains("\tfocus\t")).cloned().collect();
                let want: Vec<&String> = steps.iter().filter(|s| s.program == *name).map(|s| &says[&s.id]).collect();
                if got.len() != want.len() || !got.iter().zip(&want).all(|(g, w)| g.starts_with(w.as_str())) { missing = Some(format!("{name} says {got:?}, wanted {want:?}")) }
            }
            let want: Vec<&String> = steps.iter().filter(|s| s.program == "page").map(|s| &says[&s.id]).collect();
            let got: Vec<String> = p.told.lock().unwrap().hits.iter().filter(|h| h.how == "click").map(|h| h.k.clone()).collect();
            // the page tells each click on a line of its own, so two may change places
            let sorted = |mut v: Vec<String>| { v.sort(); v };
            if sorted(got.clone()) != sorted(want.iter().map(|w| w.to_string()).collect()) { missing = Some(format!("page says {got:?}, wanted {want:?}")) }
            let digits: String = steps.iter().filter(|s| s.program == "calculator").map(|s| says[&s.id].replace("clear", "")).collect();
            let digits = if digits.is_empty() { "0".to_string() } else { digits };
            if missing.is_none() { let shown = p.shown(); if shown != digits { missing = Some(format!("calculator shows {shown}, wanted {digits}")) } }
            match missing { None => return Ok(()), Some(m) if Instant::now() > end => return Err(m), _ => sleep(40) }
        }
    }

    static WHY: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());
    /// Counts what NEXUS says about reading again.
    struct Reasons;
    impl tracing::Subscriber for Reasons {
        fn enabled(&self, m: &tracing::Metadata<'_>) -> bool { m.target().contains("hands_desk") }
        fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id { tracing::span::Id::from_u64(1) }
        fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
        fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
        fn event(&self, e: &tracing::Event<'_>) {
            struct Text(String);
            impl tracing::field::Visit for Text {
                fn record_debug(&mut self, _: &tracing::field::Field, v: &dyn std::fmt::Debug) { self.0 += &format!("{v:?}"); }
            }
            let mut t = Text(String::new());
            e.record(&mut t);
            *WHY.lock().unwrap().entry(t.0).or_default() += 1;
        }
        fn enter(&self, _: &tracing::span::Id) {}
        fn exit(&self, _: &tracing::span::Id) {}
    }

    /// Which property makes reading an older window slow?
    fn cost(w: &WindowIdentity, name: &str) {
        use nexus_clicking::desktop_hands::PROPERTIES;
        use uiautomation::types::{Handle, TreeScope, UIProperty};
        let Ok(a) = nexus_clicking::desktop_native::ui_automation() else { return };
        let time = |ps: &[UIProperty], filter: bool| {
            let mut all: Vec<u64> = (0..3).map(|_| {
                let t = Instant::now();
                let Ok(r) = a.create_cache_request() else { return 0 };
                for p in ps { let _ = r.add_property(*p); }
                let _ = r.set_tree_scope(TreeScope::Subtree);
                if filter {
                    if let (Ok(c), Ok(s)) = (a.get_control_view_condition(), a.create_property_condition(UIProperty::IsOffscreen, uiautomation::variants::Variant::from(false), None)) {
                        if let Ok(f) = a.create_and_condition(c, s) { let _ = r.set_tree_filter(f); }
                    }
                }
                let _ = a.element_from_handle_build_cache(Handle::from(w.hwnd), &r);
                t.elapsed().as_millis() as u64
            }).collect();
            all.sort();
            all[1]
        };
        println!("FOUR cost {name}: everything {} ms, without the filter {} ms, only the filter {} ms, nothing {} ms", time(&PROPERTIES, true), time(&PROPERTIES, false), time(&[], true), time(&[], false));
        let base = time(&[UIProperty::ControlType], false);
        let each: Vec<String> = PROPERTIES.iter().map(|p| format!("{p:?} {}", time(&[UIProperty::ControlType, *p], false) as i64 - base as i64)).collect();
        println!("FOUR cost {name}: each property more than {base} ms: {}", each.join(", "));
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().collect();
        let dir = std::path::PathBuf::from(&args[1]);
        let runs: usize = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(300);
        let slow: u32 = args.get(4).and_then(|v| v.parse().ok()).unwrap_or(0);
        let mut rng = Rng::new(args.get(3).and_then(|v| v.parse().ok()).unwrap_or(1));
        let told = Arc::new(Mutex::new(Page::default()));
        let port = serve(dir, told.clone());
        let mut open = HashMap::new();
        let forms = [0, 1].map(|n| std::env::temp_dir().join(format!("nexus-four-{n}.txt")));
        for (n, (name, x, y)) in [("order form", 0, 0), ("second form", 150, 200)].into_iter().enumerate() {
            let _ = std::fs::remove_file(&forms[n]);
            let script = concat!(env!("CARGO_MANIFEST_DIR"), "\\form.ps1");
            let w = start(&format!("powershell.exe|-NoProfile|-ExecutionPolicy|Bypass|-WindowStyle|Hidden|-File|{script}|-log|{}|-x|{x}|-y|{y}|-title|{name}|-slow|{slow}", forms[n].display()), 40_000).expect("a form");
            open.insert(name.to_string(), w);
        }
        open.insert("calculator".into(), start("calc.exe", 15_000).expect("calculator"));
        let data = std::env::temp_dir().join("nexus-edge-four");
        let edge = start(&format!("msedge.exe|--no-first-run|--no-default-browser-check|--disable-sync|--user-data-dir={}|--app=http://127.0.0.1:{port}/files-1.html", data.display()), 25_000).expect("edge");
        place(edge.hwnd, 400, 0, 620, 700);
        open.insert("page".into(), edge);
        for _ in 0..100 { if !told.lock().unwrap().list.is_empty() { break } sleep(100) }
        let list = told.lock().unwrap().list.clone();
        let low = |s: &str| s.to_lowercase();
        let page: Vec<Part> = list.iter().filter(|p| p.kind == "button" && !p.off && !p.covered && p.name.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') && p.name.len() > 2 && list.iter().filter(|o| low(&o.name).contains(&low(&p.name))).count() == 1).cloned().collect();
        assert!(!page.is_empty(), "no button to press on the page: {list:?}");
        println!("page buttons: {:?}", page.iter().map(|p| &p.name).collect::<Vec<_>>());
        let p = Place { forms, told, page, open: Arc::new(open) };
        sleep(1500);

        // does reading four windows at once take less time than one after another?
        let (mut row, mut once) = (Vec::new(), Vec::new());
        for _ in 0..12 {
            let t = Instant::now();
            for w in p.open.values() { let _ = read_window(w, false); }
            row.push(t.elapsed().as_millis() as u64);
            let t = Instant::now();
            let all: Vec<_> = p.open.values().cloned().map(|w| std::thread::spawn(move || { let _ = read_window(&w, false); })).collect();
            for a in all { let _ = a.join(); }
            once.push(t.elapsed().as_millis() as u64);
        }
        for (n, w) in p.open.iter() { let t = Instant::now(); let l = read_window(w, false); println!("FOUR reading {n}: {} ms, {} parts", t.elapsed().as_millis(), l.map_or(0, |l| l.raw.len())); }
        row.sort(); once.sort();
        for name in ["order form", "calculator"] { cost(&p.open[name], name); }
        let _ = tracing::subscriber::set_global_default(Reasons);
        println!("FOUR reading all four: one after another {} ms, together {} ms", row[6], once[6]);

        let own = Arc::new(AtomicBool::new(false));
        let mut by: BTreeMap<String, (Vec<u64>, Vec<u64>)> = BTreeMap::new();
        let mut by1 = by.clone();
        let (mut looks4, mut looks1, mut press1, mut n4) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut good, mut faults, mut stops, mut halves) = (0, 0, Vec::new(), Vec::new());
        let (mut fours, mut ones, mut each_ms) = (Vec::new(), Vec::new(), Vec::new());
        let mut kinds: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
        for n in 0..runs {
            let kind = match n % 10 { 0 | 5 => "stopped by the mouse", 3 => "asks first", 7 if n % 20 == 7 => "a button that is not there", 1 | 6 => "against one cursor", _ => "plain" };
            let each = if kind == "stopped by the mouse" { 4 } else { 2 + rng.below(2) };
            let (mut steps, mut says) = plan(&p, &mut rng, each);
            let before = [p.lines(0).len(), p.lines(1).len()];
            p.told.lock().unwrap().hits.clear();
            let owner = Mutex::new(Owner::new(own.clone()));
            let stop = || owner.lock().unwrap().acts().then(|| "you took over".to_string());
            let result: Result<(), String> = (|| match kind {
                "stopped by the mouse" => {
                    let moved = Arc::new(Mutex::new(None));
                    let (at, note) = (40 + rng.below(500) as u64, moved.clone());
                    let hand = std::thread::spawn(move || { sleep(at); *note.lock().unwrap() = Some(Instant::now()); owner_moves_mouse(if at % 2 == 0 { 40 } else { -40 }, 25); });
                    let r = run(&p, Hands::new(steps.clone(), 4)?, Event::Tick, None, &own, &stop);
                    let over = Instant::now();
                    hand.join().ok();
                    sleep(700);
                    let r = logged(r);
                    let moved = moved.lock().unwrap().expect("moved");
                    let End::Told(line) = &r.end else { return Err("asked".into()) };
                    in_order(&steps, &r.log, false)?;
                    if !line.starts_with("Stopped") { return if over < moved { Ok(()) } else { Err(format!("not stopped: {line}")) } }
                    stops.push(over.saturating_duration_since(moved).as_millis() as u64);
                    if let Some(late) = r.log.iter().find(|p| p.from > moved + Duration::from_millis(100) && p.how != Pressed::Stopped) { return Err(format!("step {} pressed {} ms after the stop", late.id, late.from.duration_since(moved).as_millis())) }
                    if over.saturating_duration_since(moved) > Duration::from_millis(100) { return Err(format!("stopped only after {:?}", over.duration_since(moved))) }
                    Ok(())
                }
                "asks first" => {
                    let risky = rng.below(steps.len());
                    steps[risky].risky = true;
                    let r = run(&p, Hands::new(steps.clone(), 4)?, Event::Tick, None, &own, &stop);
                    let End::Asks { hands, .. } = r.end else { return Err("did not ask".into()) };
                    let asked = r.desk.log.lock().unwrap().len();
                    sleep(300);
                    if r.desk.log.lock().unwrap().len() != asked { return Err("pressed while the question was open".into()) }
                    if r.desk.log.lock().unwrap().iter().any(|p| p.id == steps[risky].id) { return Err("pressed without a yes".into()) }
                    let r = logged(run(&p, *hands, Event::Yes, Some(r.desk), &own, &stop));
                    let End::Told(line) = &r.end else { return Err("asked twice".into()) };
                    if !line.starts_with("Done") { return Err(line.clone()) }
                    in_order(&steps, &r.log, true)?;
                    arrived(&p, &steps, &says, before)
                }
                "a button that is not there" => {
                    let gone = rng.below(steps.len());
                    steps[gone].target = "the zebra button".into();
                    let r = logged(run(&p, Hands::new(steps.clone(), 4)?, Event::Tick, None, &own, &stop));
                    let End::Told(line) = &r.end else { return Err("asked".into()) };
                    if line.starts_with("Done") || !line.contains("zebra") { return Err(format!("said {line}")) }
                    in_order(&steps, &r.log, false)?;
                    let pressed: Vec<Step> = steps.iter().filter(|s| r.log.iter().any(|p| p.id == s.id && p.how == Pressed::Worked)).cloned().collect();
                    if pressed.iter().any(|s| s.id == steps[gone].id) { return Err("pressed something else instead".into()) }
                    says.retain(|id, _| pressed.iter().any(|s| s.id == *id));
                    if !pressed.iter().any(|s| s.program == "calculator") { return Ok(()) }
                    if pressed.iter().find(|s| s.program == "calculator").is_some_and(|s| s.target != "clear") { return Ok(()) }
                    arrived(&p, &pressed, &says, before)
                }
                _ => {
                    let r = logged(run(&p, Hands::new(steps.clone(), 4)?, Event::Tick, None, &own, &stop));
                    let End::Told(line) = &r.end else { return Err("asked".into()) };
                    if !line.starts_with("Done") { return Err(line.clone()) }
                    in_order(&steps, &r.log, true)?;
                    arrived(&p, &steps, &says, before)?;
                    fours.push(r.took.as_millis() as u64);
                    for (p, ms) in r.desk.looks.lock().unwrap().drain(..) { looks4.push(ms); by.entry(p).or_default().0.push(ms); }
                    for p in &r.log { by.entry(p.program.clone()).or_default().1.push(p.to.duration_since(p.from).as_millis() as u64); }
                    n4.push(steps.len() as u64);
                    each_ms.extend(r.log.iter().map(|p| p.to.duration_since(p.from).as_millis() as u64));
                    if kind == "against one cursor" {
                        // the same plan again; a box needs new text, or nothing changes
                        for s in steps.iter_mut() { if let Act::Fill { text } = &mut s.action { let new = format!("{text}7"); *says.get_mut(&s.id).unwrap() = says[&s.id].replace(text.as_str(), &new); *text = new; } }
                        let before = [p.lines(0).len(), p.lines(1).len()];
                        p.told.lock().unwrap().hits.clear();
                        let one = logged(run(&p, Hands::new(steps.clone(), 1)?, Event::Tick, None, &own, &stop));
                        let End::Told(line) = &one.end else { return Err("asked".into()) };
                        if !line.starts_with("Done") { return Err(format!("one cursor: {line}")) }
                        arrived(&p, &steps, &says, before).map_err(|e| format!("one cursor: {e}"))?;
                        for (p, ms) in one.desk.looks.lock().unwrap().drain(..) { looks1.push(ms); by1.entry(p).or_default().0.push(ms); }
                        for p in &one.log { by1.entry(p.program.clone()).or_default().1.push(p.to.duration_since(p.from).as_millis() as u64); }
                        press1.extend(one.log.iter().map(|p| p.to.duration_since(p.from).as_millis() as u64));
                        ones.push(one.took.as_millis() as u64);
                        halves.push(r.took.as_millis() as f64 / one.took.as_millis().max(1) as f64);
                    }
                    Ok(())
                }
            })();
            let k = kinds.entry(kind).or_default();
            k.0 += 1;
            match result { Ok(()) => { good += 1; k.1 += 1 } Err(why) => { faults += 1; println!("  WRONG {kind}: {} | {}", why.chars().take(260).collect::<String>(), steps.iter().map(|s| format!("{}:{}/{}{:?}", s.id, s.program, s.target, s.after)).collect::<Vec<_>>().join(", ").chars().take(300).collect::<String>()) } }
            sleep(60);
        }
        for w in p.open.values() { close(w.hwnd) }
        let mid = |v: &mut Vec<u64>| { v.sort(); v.get(v.len() / 2).copied().unwrap_or(0) };
        halves.sort_by(f64::total_cmp);
        println!("FOUR {runs} runs, right {good}, wrong {faults}; {kinds:?}");
        println!("FOUR a plan takes {} ms, the same with one cursor {} ms; share of the time: middle {:.2}, best {:.2}, worst {:.2}; at most half in {} of {}", mid(&mut fours), mid(&mut ones), halves.get(halves.len() / 2).unwrap_or(&0.0), halves.first().unwrap_or(&0.0), halves.last().unwrap_or(&0.0), halves.iter().filter(|h| **h <= 0.5).count(), halves.len());
        println!("FOUR one press with its check {} ms; {} stops, middle {} ms, slowest {} ms", mid(&mut each_ms), stops.len(), mid(&mut stops), stops.last().unwrap_or(&0));
        println!("FOUR {} steps a plan; looking: with four {} ms ({} times), with one {} ms ({} times); a press with one {} ms", mid(&mut n4), mid(&mut looks4), looks4.len(), mid(&mut looks1), looks1.len(), mid(&mut press1));
        for (why, n) in WHY.lock().unwrap().iter() { println!("FOUR {n} x {why}"); }
        for (what, by) in [("four", &mut by), ("one", &mut by1)] {
            for (n, (l, p)) in by.iter_mut() { println!("FOUR with {what}, {n}: a look {} ms, a press {} ms ({} and {} times)", mid(l), mid(p), l.len(), p.len()); }
        }
        if faults * 100 > runs * 3 { std::process::exit(1) }
    }
}
