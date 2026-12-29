//! Real clicks on GitHub's Windows machine, from the spoken sentence to what the program says happened.
//! `clicks <folder with pages> [count] [seed]`
//!
//! The pages in Edge and the form tell by themselves which control was used and how, so a click counts only when the right
//! one was really pressed. Calculator, Explorer, Settings and Paint are judged by what they show afterwards.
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
    use nexus_clicking::click_target::{choose, choose_place, names_a_color, parse, Act, Before, Choice, Hit};
    use nexus_clicking::control_tree::Role;
    use nexus_clicking::desktop_control::WindowIdentity;
    use nexus_clicking::desktop_hands::{read_window, see_colors};
    use nexus_clicking::live::*;
    use nexus_clicking::Rng;
    use serde::Deserialize;
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    #[derive(Deserialize, Clone, Debug)]
    struct Part { k: String, kind: String, name: String, off: bool, view: bool, options: Vec<String> }
    #[derive(Clone, Debug, PartialEq)]
    struct Used { k: String, how: String, v: String }
    #[derive(Default)]
    struct Page { list: Vec<Part>, hits: Vec<Used> }

    fn unescape(s: &str) -> String {
        let mut out = Vec::new();
        let b = s.as_bytes();
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'%' if i + 2 < b.len() => { out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(b'?')); i += 2 }
                b'+' => out.push(b' '),
                c => out.push(c),
            }
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    /// Gives out the pages and takes in what they tell.
    fn serve(dir: std::path::PathBuf, told: Arc<Mutex<Page>>) -> u16 {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
        let port = l.local_addr().expect("address").port();
        std::thread::spawn(move || for s in l.incoming().flatten() {
            let (dir, told) = (dir.clone(), told.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
                let mut got = Vec::new();
                let mut b = [0u8; 65536];
                let (head, len) = loop {
                    let Ok(n) = s.read(&mut b) else { return };
                    if n == 0 { return }
                    got.extend_from_slice(&b[..n]);
                    if let Some(i) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                        let h = String::from_utf8_lossy(&got[..i]).into_owned();
                        let len = h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                        break (h, i + 4 + len);
                    }
                };
                while got.len() < len { match s.read(&mut b) { Ok(n) if n > 0 => got.extend_from_slice(&b[..n]), _ => break } }
                let path = head.split(' ').nth(1).unwrap_or("/").to_string();
                let mut body = Vec::new();
                if let Some(q) = path.strip_prefix("/hit?") {
                    let get = |k: &str| q.split('&').find_map(|p| p.strip_prefix(k)).map(unescape).unwrap_or_default();
                    told.lock().unwrap().hits.push(Used { k: get("k="), how: get("how="), v: get("v=") });
                } else if path == "/list" {
                    let at = head.len() + 4;
                    told.lock().unwrap().list = serde_json::from_slice(&got[at..]).unwrap_or_default();
                } else {
                    body = std::fs::read(dir.join(path.trim_start_matches('/'))).unwrap_or_default();
                }
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let _ = s.write_all(&body);
            });
        });
        port
    }

    #[derive(Default)]
    struct Sum { by: BTreeMap<String, (u32, u32)>, ms: Vec<u64>, mouse: u32, faults: Vec<String>, unseen: u32 }
    impl Sum {
        fn note(&mut self, place: &str, said: &str, got: Result<(), String>) {
            let e = self.by.entry(place.into()).or_default();
            e.0 += 1;
            match got { Ok(()) => e.1 += 1, Err(why) => { println!("  WRONG {place}: \"{said}\" {why}"); self.faults.push(format!("{place}: \"{said}\" {why}")); } }
        }
        fn all(&self) -> u32 { self.by.values().map(|v| v.0).sum() }
    }

    /// The sentence, through the real modules, to the press. Says what was pressed.
    fn say(w: &WindowIdentity, said: &str, sum: &mut Sum) -> Result<String, String> {
        let started = Instant::now();
        let q = parse(said).ok_or("not understood")?;
        let mut live = read_window(w, false)?;
        let mut r = live.reading();
        if names_a_color(&q.target) { see_colors(&mut r); }
        let mut c = choose(&q, &r, &Before::default());
        if matches!(c, Choice::Nothing(_) | Choice::Unsure(_)) {
            live = read_window(w, true)?;
            r = live.reading();
            c = choose(&q, &r, &Before::default());
        }
        if let Choice::Away(i) = c {
            live.act(&r, Hit::Control(i), &Act::Show, None, true, &|| false)?;
            if q.act == Act::Show { return Ok(r.controls[i].name.clone()) }
            sleep(120);
            live = read_window(w, false)?;
            r = live.reading();
            c = choose(&q, &r, &Before::default());
        }
        let hit = match c { Choice::One(h) => h, other => return Err(format!("chose {other:?}").chars().take(160).collect()) };
        let to = match &q.act { Act::Drag { to } => match choose_place(to, &r, &Before::default()) { Choice::One(h) => Some(r.area_of(h)), _ => return Err("no end for the drag".into()) }, _ => None };
        let name = r.name_of(hit).to_string();
        let d = live.act(&r, hit, &q.act, to, true, &|| false).map_err(|e| format!("{name}: {e}"))?;
        // to the press; what is looked at afterwards does not count
        sum.ms.push((started.elapsed().as_millis() as u64).min(5000));
        if format!("{:?}", d.way) == "Mouse" { sum.mouse += 1; }
        if !d.seen { sum.unseen += 1; }
        if let Act::Choose { option } = &q.act {
            for _ in 0..12 {
                sleep(60);
                let now = read_window(w, true)?;
                let mut o = now.reading();
                o.words.clear();
                o.controls.retain(|c| matches!(c.role, Role::Item | Role::Menu | Role::Radio) && c.enabled);
                let pick = nexus_clicking::click_target::Request { act: Act::Press, target: option.clone() };
                let h = match choose(&pick, &o, &Before::default()) { Choice::One(h) => h, Choice::Away(i) => Hit::Control(i), _ => continue };
                now.act(&o, h, &Act::Press, None, true, &|| false)?;
                return Ok(option.clone());
            }
            return Err("the option did not show".into());
        }
        Ok(name)
    }

    fn plain(s: &str) -> String {
        s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
    }
    fn wait<T>(ms: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
        let end = Instant::now() + Duration::from_millis(ms);
        loop { if let Some(x) = f() { return Some(x) } if Instant::now() > end { return None } sleep(25) }
    }

    fn pages(dir: &std::path::Path, want: u32, rng: &mut Rng, sum: &mut Sum) {
        let told = Arc::new(Mutex::new(Page::default()));
        let port = serve(dir.to_path_buf(), told.clone());
        let mut files: Vec<String> = std::fs::read_dir(dir).expect("pages").flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|f| f.ends_with(".html")).collect();
        files.sort();
        for i in (1..files.len()).rev() { files.swap(i, rng.below(i + 1)); }
        let data = std::env::temp_dir().join("nexus-edge");
        let open = |f: &str| format!(r"msedge.exe|--no-first-run|--no-default-browser-check|--disable-sync|--disable-features=msEdgeSidebarV2|--user-data-dir={}|--window-size=1200,760|--app=http://127.0.0.1:{port}/{f}", data.display());
        let goal = sum.all() + want;
        for f in files {
            if sum.all() >= goal { break }
            *told.lock().unwrap() = Page::default();
            let Some(w) = start(&open(&f), 20_000) else { println!("{f}: no window"); continue };
            place(w.hwnd, 10, 10, 1200, 720);
            to_front(w.hwnd);
            let Some(list) = wait(8000, || { let l = told.lock().unwrap().list.clone(); (!l.is_empty()).then_some(l) }) else { println!("{f}: the page said nothing"); close(w.hwnd); continue };
            let _ = settled(&w, false, 5000);
            let usable: Vec<&Part> = list.iter().filter(|p| { let n = plain(&p.name); !p.off && !n.is_empty() && n.split(' ').count() <= 7 && list.iter().filter(|o| plain(&o.name).starts_with(&n) || plain(&o.name).ends_with(&n)).count() == 1 }).collect();
            for _ in 0..14.min(usable.len()) {
                let p = *rng.pick(&usable);
                let n = plain(&p.name);
                let (said, how, value) = match p.kind.as_str() {
                    "button" | "link" | "tab" | "menu item" => match rng.below(12) {
                        0 if p.kind == "button" => (format!("double click the {n} button"), "double", None),
                        1 => (format!("right click on {n}"), "right", None),
                        2..=5 => (format!("click {n}"), "click", None),
                        6 => (format!("press the {} that says {n}", p.kind), "click", None),
                        _ => (format!("click the {n} {}", p.kind), "click", None),
                    },
                    "checkbox" => (format!("{} {n}", if rng.chance(50) { "tick" } else { "click" }), "any", None),
                    "switch" => (format!("click the {n} switch"), "click", None),
                    "option" => (format!("select the {n} option"), "any", None),
                    "box" => { let v = *rng.pick(&["hello there", "anna weber", "42 blue shoes"]); (format!("put {v} in the {n} {}", rng.pick(&["box", "field"])), "input", Some(v.to_string())) }
                    "list" if p.options.len() > 1 => { let v = rng.pick(&p.options[1..]).clone(); (format!("choose {} from the {n} list", v.to_lowercase()), "change", Some(v)) }
                    _ => continue,
                };
                // an email box takes no other text, a box for digits neither
                if value.is_some() && p.kind == "box" && (n.contains("email address") || n.contains("password")) { continue }
                told.lock().unwrap().hits.clear();
                let got = say(&w, &said, sum);
                let ok = match &got {
                    Err(e) => Err(e.clone()),
                    Ok(name) => {
                        let right = |u: &Used| u.k == p.k && (how == "any" && matches!(u.how.as_str(), "click" | "change") || u.how == how && value.as_ref().is_none_or(|v| u.v.eq_ignore_ascii_case(v)));
                        match wait(1500, || told.lock().unwrap().hits.iter().any(&right).then_some(())) {
                            Some(()) => match told.lock().unwrap().hits.iter().find(|u| u.k != p.k && u.how != "focus" && u.how != "input") { Some(other) => Err(format!("also pressed {other:?}")), None => Ok(()) },
                            // it was on already
                            None if said.starts_with("tick") && told.lock().unwrap().hits.is_empty() => Ok(()),
                            None => Err(format!("wanted {} {:?}, pressed {name:?}, the page saw {:?}", p.k, p.kind, told.lock().unwrap().hits.iter().take(4).collect::<Vec<_>>())),
                        }
                    }
                };
                sum.note("edge", &format!("{f}: {said}"), ok);
                sleep(40);
            }
            close(w.hwnd);
            sleep(250);
        }
    }

    fn form(want: u32, rng: &mut Rng, sum: &mut Sum) {
        let log = std::env::temp_dir().join("nexus-form.txt");
        let _ = std::fs::remove_file(&log);
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "\\form.ps1");
        let Some(w) = start(&format!("powershell.exe|-NoProfile|-ExecutionPolicy|Bypass|-WindowStyle|Hidden|-File|{script}|-log|{}", log.display()), 25_000) else { println!("form: no window"); return };
        to_front(w.hwnd);
        sleep(600);
        let lines = || std::fs::read_to_string(&log).unwrap_or_default().lines().map(str::to_string).collect::<Vec<_>>();
        let buttons = ["Calculate", "Preview", "Print label", "Refresh list", "Clear form", "Search customer", "Add line", "Copy address", "Next page", "Previous page"];
        for _ in 0..want {
            let (said, right): (String, Vec<String>) = match rng.below(10) {
                0..=2 => { let b = *rng.pick(&buttons); (format!("{} {}", rng.pick(&["click", "click the", "press the"]), b.to_lowercase()) + if rng.chance(50) { " button" } else { "" }, vec![format!("{b}\tclick\t")]) }
                3 => { let c = *rng.pick(&["Red", "Green", "Blue"]); (format!("click the {} button", c.to_lowercase()), vec![format!("{c}\tclick\t")]) }
                4 => { let b = *rng.pick(&["First name", "Last name", "Street", "City", "Phone"]); let v = format!("{} {}", rng.pick(&["Hill", "Lake", "Long"]), rng.below(900)).to_lowercase(); (format!("put {v} in the {} field", b.to_lowercase()), vec![format!("{b}\ttext\t{v}")]) }
                5 => { let b = *rng.pick(&["Gift wrap", "Express delivery", "Keep me informed", "Invoice by post", "Fragile"]); (format!("click the {} checkbox", b.to_lowercase()), vec![format!("{b}\tcheck\tTrue"), format!("{b}\tcheck\tFalse")]) }
                6 => { let i = rng.below(5); let b = ["Gift wrap", "Express delivery", "Keep me informed", "Invoice by post", "Fragile"][i]; (format!("click the {} checkbox", ["first", "second", "third", "fourth", "fifth"][i]), vec![format!("{b}\tcheck\tTrue"), format!("{b}\tcheck\tFalse")]) }
                7 => { let (l, o) = *rng.pick(&[("Country", "Austria"), ("Country", "India"), ("Country", "Italy"), ("Payment", "Cash"), ("Payment", "Card"), ("Colour", "White"), ("Colour", "Silver")]); (format!("choose {} from the {} list", o.to_lowercase(), l.to_lowercase()), vec![format!("{l}\tchoose\t{o}")]) }
                8 => { let b = *rng.pick(&["Small", "Medium", "Large", "Extra large"]); (format!("select the {} option", b.to_lowercase()), vec![format!("{b}\tcheck\tTrue")]) }
                _ => { let b = *rng.pick(&["Overview", "History", "Notes"]); (format!("click the {} tab", b.to_lowercase()), vec![format!("{b}\ttab\t")]) }
            };
            let before = lines().len();
            let all = lines();
            let got = say(&w, &said, sum);
            let ok = match got {
                Err(e) => Err(e),
                Ok(name) => match wait(1200, || lines()[before..].iter().any(|l| right.iter().any(|r| l.eq_ignore_ascii_case(r))).then_some(())) {
                    Some(()) => Ok(()),
                    // already chosen: nothing changes
                    None if matches!(said.split(' ').next(), Some("select" | "choose")) || said.ends_with("tab") => if lines().len() == before && all.iter().any(|l| right.iter().any(|r| l.eq_ignore_ascii_case(r))) || said.contains("overview") { Ok(()) } else { Err(format!("wanted {right:?}, pressed {name:?}, saw {:?}", &lines()[before..])) },
                    None => Err(format!("wanted {right:?}, pressed {name:?}, saw {:?}", &lines()[before..])),
                },
            };
            sum.note("form", &said, ok);
        }
        close(w.hwnd);
    }

    fn calculator(want: u32, rng: &mut Rng, sum: &mut Sum) {
        let Some(w) = start("calc.exe", 12_000) else { println!("calculator: no window"); return };
        to_front(w.hwnd);
        sleep(500);
        let shown = || -> String {
            let Ok(l) = read_window(&w, true) else { return String::new() };
            // the old program names its result as the text; the new one says "Display is 7"
            l.raw.iter().filter(|r| r.kind == "Text").filter_map(|r| { let v = r.value.clone().filter(|v: &String| !v.is_empty()).unwrap_or(r.name.clone()); let v: String = v.trim_start_matches("Display is ").replace([',', ' '], ""); v.parse::<f64>().is_ok().then_some(v) }).max_by_key(String::len).unwrap_or_default()
        };
        const WORDS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
        let mut digits = String::new();
        for _ in 0..want {
            if digits.len() >= 6 {
                let got = say(&w, "click clear", sum);
                let ok = got.and_then(|n| wait(900, || (shown() == "0").then_some(())).ok_or(format!("pressed {n:?}, shows {:?}", shown())));
                sum.note("calculator", "click clear", ok);
                digits.clear();
                continue;
            }
            let d = if digits.is_empty() { 1 + rng.below(9) } else { rng.below(10) };
            let said = match rng.below(3) { 0 => format!("press the {d} button"), 1 => format!("click {}", WORDS[d]), _ => format!("click the {} button", WORDS[d]) };
            digits.push_str(&d.to_string());
            let got = say(&w, &said, sum);
            let ok = got.and_then(|n| wait(900, || (shown() == digits).then_some(())).ok_or(format!("pressed {n:?}, wanted {digits}, shows {:?}", shown())));
            if ok.is_err() { let _ = say(&w, "click clear", sum); digits.clear(); }
            sum.note("calculator", &said, ok);
        }
        close(w.hwnd);
    }

    /// Opens folders, and goes to pages of Settings: the window says where it is.
    fn places(sum: &mut Sum) {
        for (folder, names) in [(r"C:\Windows", ["Fonts", "Help", "Media", "Cursors"]), (r"C:\", ["Users", "Windows", "Program Files", "Windows"])] {
            for name in names {
                let Some(w) = start(&format!("explorer.exe|{folder}"), 9000) else { println!("explorer: no window"); continue };
                place(w.hwnd, 20, 20, 1150, 700);
                to_front(w.hwnd);
                sleep(900);
                let said = format!("double click the {} folder", name.to_lowercase());
                let got = say(&w, &said, sum);
                let ok = got.and_then(|n| wait(2500, || title(w.hwnd).to_lowercase().starts_with(&name.to_lowercase()).then_some(())).ok_or(format!("pressed {n:?}, the window is {:?}", title(w.hwnd))));
                sum.note("explorer", &said, ok);
                close(w.hwnd);
                sleep(300);
            }
        }
        if let Some(w) = start("ms-settings:display", 12_000) {
            place(w.hwnd, 20, 20, 1150, 700);
            to_front(w.hwnd);
            let _ = settled(&w, false, 4000);
            for name in ["Sound", "Notifications", "Power", "Storage", "Multitasking", "Clipboard", "Display", "Sound", "About", "Storage"] {
                let said = format!("click {}", name.to_lowercase());
                let got = say(&w, &said, sum);
                let ok = got.and_then(|n| wait(2500, || read_window(&w, false).ok().filter(|l| l.raw.iter().any(|r| r.kind == "ListItem" && r.selected == Some(true) && r.name.to_lowercase().starts_with(&name.to_lowercase()) || (r.heading > 0 || r.kind == "Text") && r.h > 24 && r.name.to_lowercase().starts_with(&name.to_lowercase()))).map(|_| ())).ok_or(format!("pressed {n:?}")));
                sum.note("settings", &said, ok);
            }
            close(w.hwnd);
        } else { println!("settings: no window") }
        if let Some(w) = start("notepad.exe", 9000) {
            to_front(w.hwnd);
            for (said, sees) in [("click file", "save as"), ("click edit", "find"), ("click format", "font"), ("click view", "zoom"), ("click help", "about notepad"), ("click the file menu", "print")] {
                let got = say(&w, said, sum);
                let ok = got.and_then(|n| wait(1500, || read_window(&w, true).ok().filter(|l| l.raw.iter().any(|r| r.kind == "MenuItem" && r.name.to_lowercase().contains(sees))).map(|_| ())).ok_or(format!("pressed {n:?}, no {sees:?}")));
                sum.note("notepad", said, ok);
                key(0x1B);
                key(0x1B);
                sleep(150);
            }
            close(w.hwnd);
        } else { println!("notepad: no window") }
        if let Some(w) = start("mspaint.exe", 12_000) {
            place(w.hwnd, 20, 20, 1150, 700);
            to_front(w.hwnd);
            let _ = settled(&w, false, 3000);
            for name in ["Pencil", "Eraser", "Magnifier", "Text", "Pencil", "Fill with color", "Color picker", "Eraser", "Pencil"] {
                let said = format!("click the {} button", name.to_lowercase());
                let got = say(&w, &said, sum);
                let ok = got.and_then(|n| wait(1500, || read_window(&w, false).ok().filter(|l| l.raw.iter().any(|r| r.name == name && (r.on == Some(true) || r.selected == Some(true)))).map(|_| ())).ok_or(format!("pressed {n:?}")));
                sum.note("paint", &said, ok);
            }
            close(w.hwnd);
        } else { println!("paint: no window") }
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().collect();
        let dir = std::path::PathBuf::from(&args[1]);
        let count: u32 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(1000);
        let mut rng = Rng::new(args.get(3).and_then(|v| v.parse().ok()).unwrap_or(1));
        let mut sum = Sum::default();
        places(&mut sum);
        calculator(count / 10, &mut rng, &mut sum);
        form(count / 4, &mut rng, &mut sum);
        let left = count.saturating_sub(sum.all());
        pages(&dir, left, &mut rng, &mut sum);
        sum.ms.sort();
        let ok: u32 = sum.by.values().map(|v| v.1).sum();
        let at = |p: usize| sum.ms.get(sum.ms.len() * p / 100).copied().unwrap_or(0);
        println!("LIVE {} real clicks, right {ok}, middle {} ms, 90 of 100 under {} ms, with the mouse {}, no effect seen {}", sum.all(), at(50), at(90), sum.mouse, sum.unseen);
        println!("LIVE {:?}", sum.by);
        if ok * 100 < sum.all() * 97 { std::process::exit(1) }
    }
}
