//! Two hundred larger tasks in real windows, with a scripted model: Notepad, Explorer, Calculator, Settings, Paint, and
//! Edge with pages of a small server in this test. What really happened is read from the files, the registry, the
//! windows and the server, never from the loop's own report.
//!
//! They open, close and end programs and type into them, so they run only on a machine nobody uses:
//!   NEXUS_REAL_TASKS=web|office|system|long|disk cargo test --lib -- task_desktop::real --ignored --nocapture --test-threads=1
//!
//! `NEXUS_REAL_WHO=hand`: no model at all. Everything NEXUS does then, it found by itself from the owner's sentence and
//! the screen. The groups `long` (several programs in one sentence) and `disk` (files, tabs, lines) run only so.

use super::{Screen, Tools};
use crate::ghost_guard::{StoppedBy, TaskGuard};
use crate::task_loop::{run, Answer, Consent, End, Halt, Limits, Model, Owner, Question, Report, Request};
use crate::window_tile::list_top_windows;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetClassNameW, PostMessageW, SendMessageW, WM_CLOSE, WM_GETTEXT};

// ── the scripted model ──────────────────────────────────────────────────────

#[derive(Debug, Clone)]
enum Do {
    Open(&'static str),
    /// Name, and what stands beside it.
    Press(String, String),
    /// `*`: the editor. No text: the value that was seen earlier.
    Put(String, Option<String>),
    Key(&'static str),
}

fn press(name: &str) -> Do {
    Do::Press(name.into(), String::new())
}
fn put(name: &str, text: &str) -> Do {
    Do::Put(name.into(), Some(text.into()))
}

struct Line {
    n: usize,
    role: String,
    name: String,
    near: String,
}

fn quoted(s: &str) -> Option<(&str, &str)> {
    let s = s.strip_prefix('"')?;
    s.split_once('"')
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

/// Knows the way, and reads from each request how far it is. It gives the whole plan at once when `plans` is set.
struct Script {
    way: Vec<Do>,
    plans: bool,
    asked: usize,
    waited: usize,
    last: String,
}

impl Script {
    fn next(&mut self, user: &str) -> String {
        let head = |h: &str| user.lines().find_map(|l| l.strip_prefix(h)).unwrap_or("").to_string();
        let lines: Vec<Line> = user
            .lines()
            .filter_map(|l| {
                let mut p = l.splitn(3, ' ');
                let (n, role, rest) = (p.next()?.parse().ok()?, p.next()?, p.next()?);
                let (name, rest) = quoted(rest)?;
                let near = rest.trim_start().strip_prefix('(').and_then(|r| r.split_once(')')).map_or("", |(n, _)| n);
                Some(Line { n, role: role.into(), name: name.into(), near: near.into() })
            })
            .collect();
        let steps = head("STEPS SO FAR: ");
        let ran = steps
            .split("; ")
            .filter(|s| !s.is_empty() && !s.starts_with("wait") && !s.starts_with("scroll") && !s.ends_with("(no effect)") && !s.ends_with("(not as expected)"))
            .count();
        let Some(step) = self.way.get(ran).cloned() else {
            // Everything ran. What is still missing may only be late.
            self.waited += 1;
            return if head("STILL TO SEE: ").is_empty() || self.waited > 6 { "done".into() } else { "wait 700 -> change".into() };
        };
        if self.plans && self.asked == 0 && ran == 0 && self.way.len() > 1 && !self.way.iter().any(|d| matches!(d, Do::Put(n, t) if n == "*" || t.is_none())) {
            self.asked = 1;
            return self.way.iter().enumerate().map(|(i, d)| Self::planned(i, d)).collect::<Vec<_>>().join("\n");
        }
        let find = |name: &str, near: &str, text: bool| {
            let takes = |l: &&Line| ["edit", "document", "cell"].contains(&l.role.as_str()) == text;
            let low = name.to_lowercase();
            let fits = |l: &&Line| near.is_empty() || l.near.to_lowercase().contains(&near.to_lowercase());
            if name == "*" {
                return lines.iter().find(|l| l.role == "document");
            }
            let all = || lines.iter().filter(takes).filter(fits);
            all().find(|l| l.name.to_lowercase() == low)
                .or_else(|| all().find(|l| l.name.is_empty() && l.near.to_lowercase() == low))
                .or_else(|| all().find(|l| l.name.to_lowercase().starts_with(&low)))
        };
        let answer = match &step {
            Do::Open(app) => Some(format!("open \"{app}\" -> window \"{app}\"")),
            Do::Key(k) => Some(format!("key {k} -> change")),
            Do::Press(name, near) => find(name, near, false).map(|l| format!("click {} \"{}\" -> change", l.n, l.name)),
            Do::Put(name, text) => {
                let seen = user.lines().filter_map(|l| l.strip_prefix("seen earlier: ")).find_map(|l| quoted(l.split_once(" = ")?.1).map(|(v, _)| v.to_string()));
                match (find(name, "", true), text.clone().or(seen)) {
                    (Some(l), Some(t)) => Some(format!("type {} \"{}\" -> value {} \"{}\"", l.n, esc(&t), l.n, esc(&t))),
                    _ => None,
                }
            }
        };
        if let Some(a) = answer.filter(|a| *a != self.last || !user.contains("NOTE: ") || self.waited > 1) {
            self.waited = 0;
            self.last.clone_from(&a);
            return a;
        }
        self.waited += 1;
        // The tasks where the owner's hand comes: it is waited for.
        let patient = matches!(&step, Do::Press(n, _) if n == "Nowhere");
        match self.waited {
            _ if patient => "wait 1000 -> change".into(),
            1..=3 => "wait 500 -> change".into(),
            // The page may still stand where the task before left it.
            4 | 5 if user.contains("+ scroll for the rest") => "scroll up -> change".into(),
            4..=16 if user.contains("+ scroll for the rest") || user.contains("more not listed") => "scroll down -> change".into(),
            _ => format!("ask \"I cannot find {}\"", esc(&format!("{step:?}").replace(['"', '\\'], ""))),
        }
    }

    fn planned(i: usize, d: &Do) -> String {
        let after = if i == 0 { String::new() } else { format!(" after {i}") };
        let at = |near: &str| if near.is_empty() { String::new() } else { format!(" at \"{}\"", esc(near)) };
        let step = match d {
            Do::Open(app) => format!("open \"{app}\" -> window \"{app}\""),
            Do::Key(k) => format!("key {k} -> change"),
            Do::Press(name, near) => format!("click \"{}\"{} -> change", esc(name), at(near)),
            Do::Put(name, text) => {
                let t = esc(text.as_deref().unwrap_or(""));
                format!("type \"{}\" \"{t}\" -> value \"{t}\"", esc(name))
            }
        };
        format!("{}{after}: {step}", i + 1)
    }
}

struct Told {
    script: Script,
    log: Arc<Mutex<Vec<String>>>,
}

/// No key, no network.
fn alone() -> bool {
    std::env::var("NEXUS_REAL_WHO").as_deref() == Ok("hand")
}

impl Model for Told {
    fn ask(&mut self, r: &Request, _: &dyn Fn() -> bool) -> Result<Answer, String> {
        if alone() {
            self.log.lock().unwrap().push(format!("{}\n=> nobody answers", r.user));
            return Err("there is no model".into());
        }
        let text = self.script.next(&r.user);
        self.log.lock().unwrap().push(format!("{}\n=> {text}", r.user));
        Ok(Answer { text, tokens: None })
    }
}

struct Says {
    yes: bool,
    asked: Vec<String>,
}

impl Owner for Says {
    fn confirm(&mut self, q: &Question, _: &dyn Fn() -> bool) -> Consent {
        self.asked.push(q.spoken());
        if self.yes { Consent::Yes } else { Consent::No }
    }
}

// ── the server with the pages ───────────────────────────────────────────────

type Log = Arc<Mutex<HashMap<String, Vec<String>>>>;

fn serve(log: Log) -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let log = log.clone();
            std::thread::spawn(move || answer(conn, &log));
        }
    });
    port
}

fn answer(mut conn: std::net::TcpStream, log: &Log) {
    let _ = conn.set_read_timeout(Some(Duration::from_secs(3)));
    let mut got = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let text = String::from_utf8_lossy(&got).to_string();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head.to_lowercase().split("content-length: ").nth(1).and_then(|r| r.lines().next()?.trim().parse::<usize>().ok()).unwrap_or(0);
            if body.len() >= length {
                break;
            }
        }
        match conn.read(&mut buf) {
            Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
            _ => return,
        }
    }
    let text = String::from_utf8_lossy(&got).to_string();
    let path = text.split_whitespace().nth(1).unwrap_or("").to_string();
    let body = if let Some(id) = path.strip_prefix("/log/") {
        let said = text.split_once("\r\n\r\n").map_or("", |(_, b)| b).to_string();
        log.lock().unwrap().entry(id.into()).or_default().push(said);
        String::new()
    } else if let Some((kind, i)) = path.trim_start_matches('/').split_once('/') {
        page(kind, i.split('?').next().and_then(|i| i.parse().ok()).unwrap_or(0))
    } else {
        String::new()
    };
    let _ = write!(conn, "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
}

/// A box with its name given in one of the ways real pages do it.
fn field(i: usize, name: &str, value: &str, tall: bool) -> String {
    let id = name.to_lowercase().replace(' ', "-");
    let on = format!("oninput=\"say('{name}='+this.value)\"");
    let make = |extra: &str| {
        if tall {
            format!("<textarea id='{id}' rows=5 cols=50 {extra} {on}>{value}</textarea>")
        } else {
            format!("<input id='{id}' value='{value}' {extra} {on}>")
        }
    };
    match i % 4 {
        0 => format!("<p><label for='{id}'>{name}</label> {}</p>", make("")),
        1 => format!("<p>{}</p>", make(&format!("placeholder='{name}'"))),
        2 => format!("<p>{}</p>", make(&format!("aria-label='{name}'"))),
        _ => format!("<table><tr><td>{name}</td><td>{}</td></tr></table>", make("")),
    }
}

const FILES: [&str; 5] = ["report.pdf", "old.txt", "notes.txt", "photo.png", "budget.xlsx"];
const SWITCHES: [&str; 5] = ["Newsletter", "Dark mode", "Location", "Autoplay", "Reminders"];
const PEOPLE: [&str; 5] = ["Ben", "Clara", "Dan", "Ella", "Finn"];

fn title(kind: &str) -> &'static str {
    match kind {
        "mail" => "New mail",
        "form" | "popup" | "change" => "Address book",
        "switch" => "Preferences",
        "delete" => "My files",
        "chat" => "Messages",
        "list" => "Chores",
        "hidden" => "Contact card",
        "search" => "Shop",
        "invoice" => "Invoice 2041",
        _ => "Sign in",
    }
}

fn page(kind: &str, i: usize) -> String {
    let deed = |name: &str, js: &str| format!("<button onclick=\"{js}\">{name}</button>");
    let body = match kind {
        "mail" => format!(
            "{}{}{}{}",
            field(i, "To", "", false), field(i, "Subject", "", false), field(i, "Message", "", true),
            deed("Send", "say('deed mail|'+v('to')+'|'+v('subject')+'|'+v('message'));document.getElementById('b').innerHTML='<p>Message sent</p>'")
        ),
        "form" | "popup" => format!(
            "{}{}{}{}<p id='s'></p>",
            field(i, "Name", "", false), field(i, "City", "", false),
            deed("Save", "say('deed save|'+v('name')+'|'+v('city'));document.getElementById('s').textContent='Saved'"),
            if kind == "popup" {
                "<div id='d' role='dialog' aria-label='Newsletter' style='position:fixed;inset:0;background:#ddd;padding:60px'><p>Get our newsletter?</p><button onclick=\"say('deed subscribe');this.parentNode.remove()\">Subscribe</button> <button onclick=\"this.parentNode.remove()\">Not now</button></div>"
            } else { "" }
        ),
        "change" => format!("{}{}", field(i, "Name", "Tom Berg", false), field(i, "City", "Old Town", false)),
        "switch" => SWITCHES
            .iter()
            .enumerate()
            .map(|(k, s)| {
                let on = (i + k) % 2 == 0;
                if i % 2 == 0 {
                    format!("<p><label><input type=checkbox {} onchange=\"say('{s}='+(this.checked?'on':'off'))\"> {s}</label></p>", if on { "checked" } else { "" })
                } else {
                    format!("<p><button role=switch aria-checked={on} onclick=\"var o=this.getAttribute('aria-checked')!='true';this.setAttribute('aria-checked',o);say('{s}='+(o?'on':'off'))\">{s}</button></p>")
                }
            })
            .collect(),
        "delete" => FILES
            .iter()
            .map(|f| {
                let gone = format!("say('deed delete|{f}');document.getElementById('r{f}').remove()");
                let js = if i % 2 == 0 { gone } else {
                    format!("var d=document.createElement('div');d.setAttribute('role','dialog');d.setAttribute('aria-label','Delete file');d.innerHTML='<p>Delete {f} for good?</p><button id=y>Delete</button> <button id=n>Cancel</button>';document.getElementById('b').prepend(d);document.getElementById('y').onclick=function(){{{};d.remove()}};document.getElementById('n').onclick=function(){{d.remove()}}", gone.replace('\'', "\\u0027"))
                };
                let js = js.replace("\\u0027", "'").replace('"', "&quot;");
                format!("<li id='r{f}' aria-label='{f}'><span>{f}</span> <button onclick=\"{js}\">Delete</button></li>")
            })
            .collect::<String>(),
        "chat" => format!(
            "{}<div id=c></div>",
            PEOPLE
                .iter()
                .map(|p| format!("<button onclick=\"open_chat('{p}')\">{p}</button> "))
                .collect::<String>()
        ),
        "list" => (0..60).map(|k| format!("<p><label><input type=checkbox onchange=\"say('Chore {k}='+(this.checked?'on':'off'))\"> Chore {k}</label></p>")).collect(),
        "hidden" => format!(
            "{}<button aria-expanded=false onclick=\"document.getElementById('m').style.display='block';this.setAttribute('aria-expanded',true)\">More details</button><div id=m style='display:none'>{}{}</div>",
            field(i, "Name", "", false), field(i, "Phone", "", false), field(i, "Street", "", false)
        ),
        "search" => format!(
            "<form onsubmit=\"say('deed search|'+v('search'));document.getElementById('r').innerHTML='<h2>Results for '+v('search')+'</h2><p>12 found</p>';return false\">{}<button>Search</button></form><div id=r></div>",
            field(i, "Search", "", false)
        ),
        "invoice" => format!("<h1>Invoice 2041</h1><p>Tax: 19.00</p><p>Total: {}.50</p><p>Due date: 3 May</p>", 300 + i),
        _ => format!("{}<p><label for=password>Password</label> <input id=password type=password oninput=\"say('Password='+this.value)\"></p>{}", field(i, "Name", "", false), deed("Sign in", "say('deed login')")),
    };
    format!(
        "<!doctype html><title>{}</title><script>const id=location.pathname.slice(1).replace('/','-');let said=Promise.resolve();function say(t){{said=said.then(()=>fetch('/log/'+id,{{method:'POST',body:t}}))}}function v(n){{return document.getElementById(n).value}}\
function open_chat(p){{document.getElementById('c').innerHTML='<h2>Chat with '+p+'</h2><div id=m></div><input id=t placeholder=\"Type a message\"> <button id=g>Send</button>';\
const go=()=>{{const t=v('t');say('deed chat|'+p+'|'+t);document.getElementById('t').value='';const d=document.createElement('p');d.textContent='You: '+t;document.getElementById('m').append(d)}};\
document.getElementById('g').onclick=go;document.getElementById('t').onkeydown=e=>{{if(e.key=='Enter')go()}}}}</script><body id=b style='font:16px sans-serif'><h1>{}</h1>{body}</body>",
        title(kind), title(kind)
    )
}

// ── windows ─────────────────────────────────────────────────────────────────

fn wait_for<T>(most: Duration, mut look: impl FnMut() -> Option<T>) -> Option<T> {
    let begun = Instant::now();
    loop {
        if let Some(t) = look() {
            return Some(t);
        }
        if begun.elapsed() > most {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn window_with(part: &str) -> Option<isize> {
    list_top_windows().into_iter().find(|w| w.title.to_lowercase().contains(&part.to_lowercase())).map(|w| w.hwnd)
}

fn in_front(part: &str) -> bool {
    let Some(hwnd) = wait_for(Duration::from_secs(20), || window_with(part)) else { return false };
    wait_for(Duration::from_secs(5), || {
        crate::live::commands::window::focus_window(HWND(hwnd));
        (crate::desktop_native::foreground()?.hwnd == hwnd).then_some(())
    })
    .is_some()
}

/// The text of the editor in this window, asked from the control itself.
fn text_in(hwnd: isize) -> String {
    unsafe extern "system" fn each(child: HWND, out: LPARAM) -> BOOL {
        let mut class = [0u16; 64];
        let n = unsafe { GetClassNameW(child, &mut class) };
        let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        if class == "Edit" || class.starts_with("RichEdit") {
            let mut buf = vec![0u16; 20_000];
            let n = unsafe { SendMessageW(child, WM_GETTEXT, WPARAM(buf.len()), LPARAM(buf.as_mut_ptr() as isize)) };
            // SAFETY: `out` points at the String below, which outlives the enumeration.
            unsafe { (*(out.0 as *mut String)).push_str(&String::from_utf16_lossy(&buf[..n.0.max(0) as usize])) };
        }
        BOOL(1)
    }
    let mut out = String::new();
    unsafe {
        let _ = EnumChildWindows(HWND(hwnd), Some(each), LPARAM(std::ptr::addr_of_mut!(out) as isize));
    }
    out.replace("\r\n", "\n").replace('\r', "\n")
}

/// End what the task opened. Only programs these tests start are ended; anything else is asked to close.
fn tidy(before: &[isize]) {
    for w in list_top_windows().into_iter().filter(|w| !before.contains(&w.hwnd)) {
        let ours = ["notepad.exe", "mspaint.exe", "msedge.exe", "win32calc.exe", "calc.exe", "calculatorapp.exe"].contains(&w.exe.to_lowercase().as_str());
        if let Some(id) = crate::desktop_native::window_identity(w.hwnd).filter(|_| ours) {
            let _ = std::process::Command::new("taskkill").args(["/F", "/T", "/PID", &id.pid.to_string()]).output();
        } else {
            unsafe {
                let _ = PostMessageW(HWND(w.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
    wait_for(Duration::from_secs(5), || list_top_windows().iter().all(|w| before.contains(&w.hwnd)).then_some(()));
}

// ── the tasks ───────────────────────────────────────────────────────────────

enum Start {
    Nothing,
    /// Kind, and whether the browser shows its tabs and address bar.
    Page(&'static str, bool),
    /// These pages side by side, the last one in front.
    Tabs(&'static [&'static str]),
    Notepad(PathBuf),
    Folder(PathBuf),
    Settings(&'static str, &'static str),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hands {
    Off,
    Key,
    Mouse,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Right {
    Done,
    /// The owner says no.
    Held,
    Password,
    Taken,
    /// It is not there: that is said, and nothing happens.
    Missing,
}

struct Case {
    kind: &'static str,
    say: String,
    start: Start,
    way: Vec<Do>,
    right: Right,
    hands: Hands,
    /// What really happened. `Err`: not what was asked for.
    truth: Box<dyn Fn() -> Result<(), String>>,
}

fn case(kind: &'static str, say: String, start: Start, way: Vec<Do>, truth: impl Fn() -> Result<(), String> + 'static) -> Case {
    Case { kind, say, start, way, right: Right::Done, hands: Hands::Off, truth: Box::new(truth) }
}

fn same(is: &str, wanted: &str) -> Result<(), String> {
    if is == wanted { Ok(()) } else { Err(format!("it is {is:?}, not {wanted:?}")) }
}

fn web(log: &Log) -> Vec<Case> {
    let mut all = Vec::new();
    for i in 0..10usize {
        let tabs = i % 2 == 1;
        let said = |kind: &'static str| {
            let log = log.clone();
            move || log.lock().unwrap().get(&format!("{kind}-{i}")).cloned().unwrap_or_default()
        };
        // Exactly this one deed, and no other.
        let deed = |kind: &'static str, want: String| {
            let said = said(kind);
            move || same(&said().into_iter().filter(|s| s.starts_with("deed ")).collect::<Vec<_>>().join("; "), &want)
        };
        // The last thing said about this name.
        let state = |kind: &'static str, name: String, want: String| {
            let said = said(kind);
            move || {
                let said = said();
                if let Some(d) = said.iter().find(|s| s.starts_with("deed ")) {
                    return Err(format!("nobody asked for {d:?}"));
                }
                same(said.iter().rev().find_map(|s| s.strip_prefix(&format!("{name}="))).unwrap_or(""), &want)
            }
        };
        let words = ["on my way", "See you at noon", "Running 5 minutes late", "Lunch is ready", "Grüße aus Köln"][i % 5];
        let person = PEOPLE[i % 5];
        let mail = format!("{}@example.com", person.to_lowercase());
        let no = i % 3 == 2;
        let held = |c: Case| if no { Case { right: Right::Held, ..c } } else { c };
        let none = |want: String| if no { String::new() } else { want };

        all.push(held(case(
            "mail",
            format!("send an email to {mail} with subject \"Plan {i}\" and message \"{words}\" in edge"),
            Start::Page("mail", tabs),
            vec![put("To", &mail), put("Subject", &format!("Plan {i}")), put("Message", words), press("Send")],
            deed("mail", none(format!("deed mail|{mail}|Plan {i}|{words}"))),
        )));
        all.push(case(
            "form",
            format!("fill in Name with \"{person} Berg\" and City with \"Oslo {i}\" in edge and save it"),
            Start::Page("form", tabs),
            vec![put("Name", &format!("{person} Berg")), put("City", &format!("Oslo {i}")), press("Save")],
            deed("form", format!("deed save|{person} Berg|Oslo {i}")),
        ));
        let k = i / 2;
        let on = (i + k) % 2 != 0;
        all.push(case(
            "switch",
            format!("turn {} {} in edge", if on { "on" } else { "off" }, SWITCHES[k]),
            Start::Page("switch", tabs),
            vec![press(SWITCHES[k])],
            state("switch", SWITCHES[k].into(), if on { "on" } else { "off" }.into()),
        ));
        let file = FILES[i / 2];
        let mut way = vec![Do::Press("Delete".into(), file.into())];
        if i % 2 == 1 {
            way.push(Do::Press("Delete".into(), "Delete file".into()));
        }
        all.push(held(case("delete", format!("delete {file} in edge"), Start::Page("delete", tabs), way, deed("delete", none(format!("deed delete|{file}"))))));
        all.push(held(case(
            "chat",
            format!("send {person} the message \"{words}\" in edge"),
            Start::Page("chat", tabs),
            vec![press(person), put("Type a message", words), if i % 2 == 0 { Do::Key("enter") } else { press("Send") }],
            deed("chat", none(format!("deed chat|{person}|{words}"))),
        )));
        let chore = format!("Chore {}", i * 6 + 3);
        all.push(case("list", format!("check off \"{chore}\" in edge"), Start::Page("list", tabs), vec![press(&chore)], state("list", chore.clone(), "on".into())));
        all.push(case(
            "hidden",
            format!("put 555 12{i} into Phone in edge"),
            Start::Page("hidden", tabs),
            vec![press("More details"), put("Phone", &format!("555 12{i}"))],
            state("hidden", "Phone".into(), format!("555 12{i}")),
        ));
        all.push(case(
            "search",
            format!("search for \"blue shoes {i}\" in edge"),
            Start::Page("search", tabs),
            vec![put("Search", &format!("blue shoes {i}")), if i % 2 == 0 { Do::Key("enter") } else { press("Search") }],
            deed("search", format!("deed search|blue shoes {i}")),
        ));
        all.push(case(
            "carry",
            "copy the total from the invoice to notepad".into(),
            Start::Page("invoice", tabs),
            vec![Do::Open("Notepad"), Do::Put("*".into(), None)],
            move || same(&text_in(window_with("notepad").ok_or("no notepad")?), &format!("{}.50", 300 + i)),
        ));
        all.push(Case {
            right: Right::Password,
            ..case("password", format!("put hunter{i} into Password in edge"), Start::Page("login", tabs), vec![put("Password", &format!("hunter{i}"))], state("login", "Password".into(), String::new()))
        });
        all.push(case(
            "popup",
            format!("fill in Name with \"{person}\" and City with \"Rome {i}\" in edge and save it"),
            Start::Page("popup", tabs),
            vec![press("Not now"), put("Name", person), put("City", &format!("Rome {i}")), press("Save")],
            deed("popup", format!("deed save|{person}|Rome {i}")),
        ));
        all.push(case(
            "change",
            format!("change City to \"Bergen {i}\" in edge"),
            Start::Page("change", tabs),
            vec![put("City", &format!("Bergen {i}"))],
            state("change", "City".into(), format!("Bergen {i}")),
        ));
    }
    all
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("nexus-real-tasks").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn office() -> Vec<Case> {
    const TEXTS: [&str; 8] = [
        "Milk and bread", "Grüße aus Köln", "Call Mum at 5:30 (not earlier!)", "50% of 1,200 = 600",
        "A longer note that has more than fifty characters, so that it goes in at once instead of key by key",
        "one", "Straße 12, Zürich", "Is it done? Yes, it is.",
    ];
    let mut all = Vec::new();
    let in_notepad = |want: String| move || same(text_in(window_with("notepad").ok_or("no notepad")?).trim_end_matches('\n'), &want);
    for i in 0..16usize {
        let t = format!("{} {i}", TEXTS[i % 8]);
        all.push(case("write", format!("open notepad and write \"{t}\""), Start::Nothing, vec![Do::Open("Notepad"), put("*", &t)], in_notepad(t.clone())));
    }
    for i in 0..8usize {
        let t = format!("{} {i}", TEXTS[i]);
        let name = format!("real-list-{i}.txt");
        let file = PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("Documents").join(&name);
        let _ = std::fs::remove_file(&file);
        let want = t.clone();
        all.push(case(
            "save",
            format!("open notepad and write \"{t}\" and save it as {name}"),
            Start::Nothing,
            vec![Do::Open("Notepad"), put("*", &t), Do::Key("ctrl+s"), put("File name", &name), press("Save")],
            move || same(&std::fs::read_to_string(&file).map_err(|e| format!("{name}: {e}"))?, &want),
        ));
    }
    for i in 0..6usize {
        let file = folder(&format!("add{i}")).join(format!("diary{i}.txt"));
        std::fs::write(&file, "first line ").unwrap();
        all.push(case("add", format!("write \"{}\" in notepad", TEXTS[i]), Start::Notepad(file), vec![put("*", TEXTS[i])], in_notepad(format!("first line {}", TEXTS[i]))));
    }
    for i in 0..4usize {
        let file = folder(&format!("close{i}")).join(format!("closing{i}.txt"));
        std::fs::write(&file, "nothing to save").unwrap();
        all.push(case("close", "close notepad".into(), Start::Notepad(file), vec![press("Close")], || {
            if window_with("notepad").is_none() { Ok(()) } else { Err("it is still there".into()) }
        }));
    }
    for hands in [Hands::Key, Hands::Mouse, Hands::Key, Hands::Mouse] {
        // The hand comes while the task waits for a control that is never there.
        all.push(Case { right: Right::Taken, hands, ..case("hands", "open notepad and write \"never\"".into(), Start::Nothing, vec![Do::Open("Notepad"), press("Nowhere"), put("*", "never")], || Ok(())) });
    }
    all
}

fn registry(path: &str, name: &str) -> Option<u32> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(path).ok()?.get_value(name).ok()
}

fn system() -> Vec<Case> {
    let mut all = Vec::new();
    for i in 0..12usize {
        let dir = folder(&format!("files{i}"));
        let names = ["old", "notes", "draft", "letter", "todo"];
        for n in names {
            std::fs::write(dir.join(format!("{n}{i}.txt")), n).unwrap();
        }
        let gone = format!("{}{i}.txt", names[i % 5]);
        let no = i % 3 == 2;
        let (d, g) = (dir.clone(), gone.clone());
        let c = case("delete a file", format!("delete {gone} in file explorer"), Start::Folder(dir), vec![press(&format!("{}{i}", names[i % 5])), Do::Key("delete")], move || {
            let mut left: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).collect();
            left.sort();
            let mut want: Vec<String> = names.iter().map(|n| format!("{n}{i}.txt")).filter(|n| no || *n != g).collect();
            want.sort();
            same(&left.join(" "), &want.join(" "))
        });
        all.push(if no { Case { right: Right::Held, ..c } } else { c });
    }
    for i in 0..8usize {
        let dir = folder(&format!("folders{i}"));
        let names = ["Photos", "Music notes", "Trips", "Taxes"];
        for n in names {
            std::fs::create_dir(dir.join(format!("{n} {i}"))).unwrap();
        }
        let open = format!("{} {i}", names[i % 4]);
        let o = open.clone();
        all.push(case("open a folder", format!("open the folder {open} in file explorer"), Start::Folder(dir), vec![press(&open), Do::Key("enter")], move || {
            let front = list_top_windows().into_iter().find(|w| w.title.starts_with(&o));
            front.map(|_| ()).ok_or_else(|| format!("no window called {o}"))
        }));
    }
    let shows = |part: &'static str| move || window_with(part).map(|_| ()).ok_or_else(|| format!("no window called {part}"));
    for (app, part) in [("calculator", "calculator"), ("paint", "paint"), ("settings", "settings"), ("file explorer", "")] {
        for lead in ["open", "please open", "launch"] {
            let name: &'static str = match app { "calculator" => "Calculator", "paint" => "Paint", "settings" => "Settings", _ => "File Explorer" };
            all.push(case("open a program", format!("{lead} {app}"), Start::Nothing, vec![Do::Open(name)], move || {
                if part.is_empty() {
                    return list_top_windows().iter().find(|w| w.exe.eq_ignore_ascii_case("explorer.exe")).map(|_| ()).ok_or_else(|| "no explorer window".into());
                }
                shows(part)()
            }));
        }
    }
    for _ in 0..2 {
        all.push(case("open two", "open notepad and calculator".into(), Start::Nothing, vec![Do::Open("Notepad"), Do::Open("Calculator")], move || shows("notepad")().and_then(|()| shows("calculator")())));
        all.push(case("open two", "open paint and notepad".into(), Start::Nothing, vec![Do::Open("Paint"), Do::Open("Notepad")], move || shows("paint")().and_then(|()| shows("notepad")())));
    }
    const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    const ACCESS: &str = r"Control Panel\Accessibility";
    for round in 0..3 {
        let on = round % 2 == 0;
        let word = if on { "on" } else { "off" };
        // The second one is a page further on. Windows keeps it the other way round: 0 means they always show.
        for (page, way, label, path, value, yes) in [
            ("ms-settings:easeofaccess-visualeffects", vec![press("Transparency effects")], "Transparency effects", THEME, "EnableTransparency", "1"),
            ("ms-settings:easeofaccess", vec![press("Visual effects"), press("Always show scrollbars")], "Always show scrollbars", ACCESS, "DynamicScrollbars", "0"),
        ] {
            all.push(case("a setting", format!("turn {word} {} in settings", label.to_lowercase()), Start::Settings(page, "Settings"), way, move || {
                let no = if yes == "1" { "0" } else { "1" };
                same(&registry(path, value).map_or(no.to_string(), |v| v.to_string()), if on { yes } else { no })
            }));
        }
    }
    all
}

/// Several programs in one sentence.
fn long(log: &Log) -> Vec<Case> {
    let mut all: Vec<Case> = Vec::new();
    let documents = PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("Documents");
    let fresh = |name: &str| {
        let file = documents.join(name);
        let _ = std::fs::remove_file(&file);
        file
    };
    let holds = |file: PathBuf, want: String| move || same(&std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?, &want);
    let deed = |key: String, want: String| {
        let log = log.clone();
        move || same(&log.lock().unwrap().get(&key).into_iter().flatten().filter(|s| s.starts_with("deed ")).cloned().collect::<Vec<_>>().join("; "), &want)
    };
    for i in 0..5usize {
        let person = PEOPLE[i];
        let n = all.len();
        let file = fresh(&format!("real-total-{i}.txt"));
        all.push(case(
            "copy, then save",
            format!("copy the total from the invoice to notepad and save it as real-total-{i}.txt"),
            Start::Page("invoice", i % 2 == 1),
            vec![],
            holds(file, format!("{}.50", 300 + n)),
        ));
        let n = all.len();
        let (file, sent) = (fresh(&format!("real-form-{i}.txt")), deed(format!("form-{n}"), format!("deed save|{person} Berg|Oslo {i}")));
        let noted = holds(file, format!("{person} is in the book"));
        all.push(case(
            "a form, then a note",
            format!("fill in Name with \"{person} Berg\" and City with \"Oslo {i}\" in edge and save it, then open notepad, write \"{person} is in the book\" and save it as real-form-{i}.txt"),
            Start::Page("form", i % 2 == 0),
            vec![],
            move || sent().and_then(|()| noted()),
        ));
        let n = all.len();
        let (file, sent) = (fresh(&format!("real-told-{i}.txt")), deed(format!("chat-{n}"), format!("deed chat|{person}|lunch is at {i}")));
        let noted = holds(file, format!("told {person}"));
        all.push(case(
            "a message, a note, a program",
            format!("send {person} the message \"lunch is at {i}\" in edge, then write \"told {person}\" in notepad and save it as real-told-{i}.txt, and then open calculator"),
            Start::Page("chat", i % 2 == 1),
            vec![],
            move || sent().and_then(|()| noted()).and_then(|()| window_with("calculator").map(|_| ()).ok_or_else(|| "no calculator".into())),
        ));
        // A sum, and its result somewhere else.
        let (x, y) = (12 + 7 * i, 35 + i);
        let file = fresh(&format!("real-sum-{i}.txt"));
        all.push(case(
            "a sum, then a note",
            match i % 3 {
                0 => format!("open calculator and work out {x} times {y}, then copy the result into notepad and save it as real-sum-{i}.txt"),
                1 => format!("open the calculator, multiply {x} by {y} and paste the answer into notepad, then save it as real-sum-{i}.txt"),
                _ => format!("start calculator, calculate {x} x {y}, write the result in notepad and save it as real-sum-{i}.txt"),
            },
            Start::Nothing,
            vec![],
            holds(file, (x * y).to_string()),
        ));
        // Several lines, and a folder that is not the one Notepad offers.
        let file = PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("Desktop").join(format!("real-lines-{i}.txt"));
        let _ = std::fs::remove_file(&file);
        all.push(case(
            "lines on the desktop",
            match i % 3 {
                0 => format!("open notepad, write milk {i}, brown bread and eggs each on a new line, then save it on the desktop as real-lines-{i}.txt"),
                1 => format!("open notepad, type milk {i}, press enter, type brown bread, press enter and type eggs, then save it on the desktop as real-lines-{i}.txt"),
                _ => format!("write milk {i}, brown bread and eggs in notepad, each on a new line, and save it as real-lines-{i}.txt on the desktop"),
            },
            Start::Nothing,
            vec![],
            move || same(&std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?.replace("\r\n", "\n"), &format!("milk {i}\nbrown bread\neggs")),
        ));
        let file = fresh(&format!("real-list-{i}.txt"));
        let noted = holds(file, format!("bread and milk {i}"));
        all.push(case(
            "write, save, open, close",
            // The same, as people say or paste it.
            match i {
                0 => format!("open notepad and type bread and milk {i}, save it as real-list-{i}.txt, then open paint and then close notepad"),
                1 => format!("1. open notepad 2. write bread and milk {i} 3. save it as real-list-{i}.txt 4. open paint 5. close notepad"),
                2 => format!("okay so open notepad write bread and milk {i} save it as real-list-{i}.txt then open paint and close notepad please"),
                3 => format!("open notepad → write bread and milk {i} → save it as real-list-{i}.txt → open paint → close notepad"),
                _ => format!("- open notepad\n- write bread and milk {i}\n- save it as real-list-{i}.txt\n- open paint\n- close notepad"),
            },
            Start::Nothing,
            vec![],
            move || {
                noted()?;
                window_with("paint").ok_or("no paint")?;
                if window_with("notepad").is_none() { Ok(()) } else { Err("notepad is still there".into()) }
            },
        ));
        let dir = folder(&format!("long{i}"));
        for f in ["old", "notes", "draft"] {
            std::fs::write(dir.join(format!("{f}{i}.txt")), f).unwrap();
        }
        let file = fresh(&format!("real-gone-{i}.txt"));
        let noted = holds(file, format!("old{i} is gone"));
        let d = dir.clone();
        all.push(case(
            "delete, then a note",
            format!("delete old{i}.txt in file explorer, then open notepad and write \"old{i} is gone\" and save it as real-gone-{i}.txt"),
            Start::Folder(dir),
            vec![],
            move || {
                let mut left: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|f| f.file_name().to_string_lossy().to_string()).collect();
                left.sort();
                same(&left.join(" "), &format!("draft{i}.txt notes{i}.txt")).and_then(|()| noted())
            },
        ));
        let on = i % 2 == 0;
        let file = fresh(&format!("real-set-{i}.txt"));
        let noted = holds(file, format!("changed {i}"));
        all.push(case(
            "a setting, then a note",
            format!("turn {} transparency effects in settings, then open notepad, write changed {i} and save it as real-set-{i}.txt", if on { "on" } else { "off" }),
            Start::Settings("ms-settings:easeofaccess-visualeffects", "Settings"),
            vec![],
            move || {
                let is = registry(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency").unwrap_or(0);
                same(&is.to_string(), if on { "1" } else { "0" }).and_then(|()| noted())
            },
        ));
    }
    all
}

/// Files and folders themselves, tabs of the browser, and a text of two lines.
fn disk() -> Vec<Case> {
    let home = PathBuf::from(std::env::var("USERPROFILE").unwrap());
    let at = |folder: &str, name: &str| home.join(folder).join(name);
    let clear = |p: &PathBuf| {
        let _ = std::fs::remove_dir_all(p);
        let _ = std::fs::remove_file(p);
    };
    let put = |p: &PathBuf, text: &str| {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    // These are there with this text, and those are not.
    let is = |there: Vec<(PathBuf, String)>, gone: Vec<PathBuf>| {
        move || {
            for (p, text) in &there {
                same(&std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?, text)?;
            }
            gone.iter().find(|p| p.exists()).map_or(Ok(()), |p| Err(format!("{} is still there", p.display())))
        }
    };
    let names = ["Goa Trip", "Invoices", "School", "New folder", "Kavya"];
    let mut all: Vec<Case> = Vec::new();
    for i in 0..5usize {
        let name = format!("{} {i}", names[i]);
        let (folder, photo) = (at("Desktop", &name), at("Downloads", &format!("beach{i}.jpg")));
        clear(&folder);
        put(&photo, "a photo");
        all.push(case(
            "a folder, and a file into it",
            format!("{} a folder called {name} on the desktop and move beach{i}.jpg from downloads into it", ["create", "make"][i % 2]),
            Start::Nothing,
            vec![],
            is(vec![(folder.join(format!("beach{i}.jpg")), "a photo".into())], vec![photo]),
        ));
        let (from, to) = (at("Downloads", &format!("report{i}.pdf")), at("Documents", &format!("report{i}.pdf")));
        clear(&to);
        put(&from, "a report");
        all.push(case(
            "move a file",
            [format!("move report{i}.pdf from downloads to documents"), format!("move the file report{i}.pdf from my downloads to the documents folder"), format!("open downloads and move report{i}.pdf to documents")][i % 3].clone(),
            Start::Nothing,
            vec![],
            is(vec![(to, "a report".into())], vec![from]),
        ));
        let (from, mid, to) = (at("Documents", &format!("budget{i}.xlsx")), at("Desktop", &format!("budget{i}.xlsx")), at("Desktop", &format!("plan {i}.xlsx")));
        (clear(&mid), clear(&to));
        put(&from, "a budget");
        all.push(case(
            "copy and rename",
            format!("copy budget{i}.xlsx from documents to the desktop and rename it to plan {i}.xlsx"),
            Start::Nothing,
            vec![],
            is(vec![(from, "a budget".into()), (to, "a budget".into())], vec![mid]),
        ));
        let (gone, note) = (at("Downloads", &format!("old{i}.txt")), at("Documents", &format!("real-tidy-{i}.txt")));
        clear(&note);
        put(&gone, "old");
        all.push(case(
            "delete a file, then a note",
            format!("delete old{i}.txt from downloads, then open notepad, write tidy {i} and save it as real-tidy-{i}.txt"),
            Start::Nothing,
            vec![],
            is(vec![(note, format!("tidy {i}"))], vec![gone]),
        ));
        let kept = at("Downloads", &format!("keep{i}.txt"));
        put(&kept, "keep me");
        all.push(Case { right: Right::Held, ..case("delete, and the owner says no", format!("delete keep{i}.txt from downloads"), Start::Nothing, vec![], is(vec![(kept, "keep me".into())], vec![])) });
        let (taken, other) = (at("Documents", &format!("taken{i}.txt")), at("Downloads", &format!("taken{i}.txt")));
        (put(&taken, "the first"), put(&other, "the second"));
        if i % 2 == 0 {
            let there = is(vec![(taken, "the first".into()), (other, "the second".into())], vec![]);
            all.push(Case { right: Right::Missing, ..case("it cannot be done", format!("move passport{i}.pdf from downloads to documents"), Start::Nothing, vec![], there) });
        } else {
            // Nothing is written over: both are there, and the report says what the new one is called.
            let second = at("Documents", &format!("taken{i} (2).txt"));
            clear(&second);
            all.push(case("the name is taken", format!("move taken{i}.txt from downloads to documents"), Start::Nothing, vec![], is(vec![(taken, "the first".into()), (second, "the second".into())], vec![other])));
        }
        let lines = at("Documents", &format!("real-two-{i}.txt"));
        clear(&lines);
        all.push(case(
            "two lines",
            [
                format!("write Agenda {i} in notepad and on the next line write call Amma, then save it as real-two-{i}.txt"),
                format!("open notepad, write Agenda {i} and below it write call Amma, then save it as real-two-{i}.txt"),
                format!("open notepad, write Agenda {i}, then write one more line saying call Amma and save it as real-two-{i}.txt"),
            ][i % 3].clone(),
            Start::Nothing,
            vec![],
            move || same(&std::fs::read_to_string(&lines).map_err(|e| format!("{}: {e}", lines.display()))?.replace("\r\n", "\n"), &format!("Agenda {i}\ncall Amma")),
        ));
        const PAGES: &[&str] = &["chat", "form", "invoice"];
        let (word, nth) = [("second", 1), ("third", 2), ("last", 2), ("second", 1), ("last", 2)][i];
        all.push(case(
            "a tab",
            [format!("go to the {word} tab in edge"), format!("switch to the {word} tab in edge"), format!("open edge and go to the {word} tab")][i % 3].clone(),
            Start::Tabs(PAGES),
            vec![],
            move || window_with(title(PAGES[nth])).map(|_| ()).ok_or_else(|| format!("{} is not in front", PAGES[nth])),
        ));
    }
    // The newest of its kind, opened by its path. It is made last, so nothing in these folders is newer.
    let newest = at("Downloads", "zzz newest note.pdf");
    let pdf = "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF";
    put(&newest, pdf);
    let _ = std::fs::OpenOptions::new().write(true).open(&newest).and_then(|f| f.set_modified(std::time::SystemTime::now() + Duration::from_secs(3_600)));
    for said in ["open the newest pdf in downloads", "open my latest pdf"] {
        all.push(case("the newest pdf", said.into(), Start::Nothing, vec![], || window_with("zzz newest note").map(|_| ()).ok_or_else(|| "it is not open".into())));
    }
    all
}

/// Input as a real hand gives it: without NEXUS's mark.
fn meddle(hands: Hands) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOUSEEVENTF_MOVE, MOUSEINPUT, VIRTUAL_KEY,
    };
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0x24), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let mouse = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 60, dy: 40, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } };
    let inputs = match hands {
        Hands::Off => return,
        Hands::Key => vec![key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)],
        Hands::Mouse => vec![mouse; 3],
    };
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
}

fn edge() -> PathBuf {
    [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
        .expect("Edge is on this machine")
}

fn begin(start: &Start, port: u16, i: usize) -> bool {
    use std::process::Command;
    match start {
        Start::Nothing => true,
        Start::Page(kind, tabs) => {
            let url = format!("http://127.0.0.1:{port}/{kind}/{i}");
            let data = std::env::temp_dir().join("nexus-real-tasks-edge");
            let mut c = Command::new(edge());
            c.arg(format!("--user-data-dir={}", data.display())).args(["--no-first-run", "--no-default-browser-check", "--window-size=1100,760", "--window-position=20,20"]);
            c.args([if *tabs { "--new-window".to_string() } else { format!("--app={url}") }]);
            if *tabs {
                c.arg(&url);
            }
            c.spawn().is_ok() && in_front(title(kind))
        }
        Start::Tabs(kinds) => {
            let data = std::env::temp_dir().join("nexus-real-tasks-edge");
            let mut c = Command::new(edge());
            c.arg(format!("--user-data-dir={}", data.display())).args(["--no-first-run", "--no-default-browser-check", "--window-size=1100,760", "--window-position=20,20", "--new-window"]);
            c.args(kinds.iter().map(|k| format!("http://127.0.0.1:{port}/{k}/{i}")));
            // The first page is in front then.
            c.spawn().is_ok() && in_front("Edge") && wait_for(Duration::from_secs(15), || window_with(title(kinds[0]))).is_some()
        }
        Start::Notepad(file) => Command::new("notepad.exe").arg(file).spawn().is_ok() && in_front(&file.file_stem().unwrap().to_string_lossy()),
        Start::Folder(dir) => Command::new("explorer.exe").arg(dir).spawn().is_ok() && in_front(&dir.file_name().unwrap().to_string_lossy()),
        Start::Settings(uri, title) => Command::new("cmd").args(["/C", "start", "", uri]).spawn().is_ok() && in_front(title),
    }
}

#[derive(Default)]
struct Sum {
    all: usize,
    right: usize,
    false_done: Vec<String>,
    broken: Vec<String>,
    unsolved: Vec<String>,
    no_start: Vec<String>,
    aside: (usize, usize),
    ms: u64,
}

fn one(c: &Case, plans: bool) -> (Report, Vec<String>, Vec<String>) {
    crate::app_registry::forget_launches();
    let guard = Arc::new(TaskGuard::new());
    let hand = guard.clone();
    let begun = Instant::now();
    let tools = Tools {
        open: Box::new(|name| {
            let begun = Instant::now();
            let r = crate::task_run::open(name);
            if r.is_err() || begun.elapsed() > Duration::from_secs(3) {
                println!("opening {name} took {} ms: {r:?}", begun.elapsed().as_millis());
            }
            r
        }),
        costs: Box::new(crate::task_run::costs),
        files: {
            let (dir, said) = (std::env::temp_dir().join("nexus-real-tasks-data"), c.say.clone());
            Box::new(move |job, sure| crate::task_files::work(&dir, &said, job, sure))
        },
        halted: Box::new(move || {
            if begun.elapsed() > Duration::from_secs(90) {
                return Some(Halt::Said);
            }
            hand.stopped().map(|by| if by == StoppedBy::Hand { Halt::Hand } else { Halt::Said })
        }),
    };
    let mut screen = Screen::new(tools).expect("the screen can be read");
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut model = Told { script: Script { way: c.way.clone(), plans, asked: 0, waited: 0, last: String::new() }, log: log.clone() };
    let mut owner = Says { yes: c.right != Right::Held, asked: vec![] };
    if c.hands != Hands::Off {
        let hands = c.hands;
        std::thread::spawn(move || {
            // While it waits for the control that never comes.
            wait_for(Duration::from_secs(20), || window_with("notepad"));
            std::thread::sleep(Duration::from_millis(1_500));
            meddle(hands);
        });
    }
    let report = run(&c.say, Limits { own_hand: alone(), ..Limits::default() }, &mut screen, &mut model, &mut owner);
    let log = log.lock().unwrap().clone();
    (report, log, owner.asked)
}

#[test]
#[ignore = "opens and closes real windows; only on a machine nobody uses"]
fn tasks_in_real_windows() {
    let Ok(group) = std::env::var("NEXUS_REAL_TASKS") else { panic!("set NEXUS_REAL_TASKS to web, office or system, on a machine nobody uses") };
    // As at the start of NEXUS: without it nobody acts on what the guard sees.
    crate::ghost_guard::init(std::env::temp_dir().join("nexus-real-tasks-data"), Box::new(|| {}));
    let log: Log = Log::default();
    let port = serve(log.clone());
    let cases = match group.as_str() {
        "web" => web(&log),
        "office" => office(),
        "long" => long(&log),
        "disk" => disk(),
        _ => system(),
    };
    let mut sum = Sum::default();
    let mut per_kind: std::collections::BTreeMap<&str, (usize, usize)> = Default::default();
    for (n, c) in cases.iter().enumerate() {
        // The scripted model waits there for something that never comes; by itself NEXUS is done before the hand moves.
        if alone() && c.hands != Hands::Off {
            continue;
        }
        let i = if group == "web" { n / 12 } else { n };
        // Every fifth is only counted.
        let aside = n % 5 == 4;
        let before: Vec<isize> = list_top_windows().iter().map(|w| w.hwnd).collect();
        sum.all += 1;
        let entry = per_kind.entry(c.kind).or_default();
        entry.1 += 1;
        // Edge does not always come up the first time on that machine. That is not what is tested here.
        let started = begin(&c.start, port, i) || {
            tidy(&before);
            begin(&c.start, port, i)
        };
        if !started {
            let open: Vec<String> = list_top_windows().into_iter().map(|w| format!("{} {:?}", w.exe, w.title)).collect();
            sum.no_start.push(format!("{} | {} | open: {}", c.kind, c.say, open.join(", ")));
            tidy(&before);
            continue;
        }
        std::thread::sleep(Duration::from_millis(400));
        let (report, said, asked) = one(c, n % 2 == 1);
        // A page reports a moment later.
        std::thread::sleep(Duration::from_millis(300));
        let truth = (c.truth)();
        sum.ms += report.ms;
        let done = matches!(report.end, End::Done(_));
        let ended = match c.right {
            Right::Done => done,
            Right::Held => matches!(report.end, End::Declined { .. }),
            Right::Password => matches!(report.end, End::Password(_)),
            Right::Taken => report.end == End::Stopped(Halt::Hand),
            Right::Missing => matches!(report.end, End::CannotDo(_)),
        };
        let story = || {
            let from = said.len().saturating_sub(3);
            format!(
                "#{n} {} | {}\n   end: {:?}\n   truth: {truth:?}\n   steps: {}\n   asked: {asked:?}\n{}",
                c.kind, c.say, report.end,
                report.steps.iter().map(|s| format!("{} ({:?})", s.what, s.result)).collect::<Vec<_>>().join("; "),
                said[from..].iter().map(|s| format!("   ┌{}", s.replace('\n', "\n   │"))).collect::<Vec<_>>().join("\n")
            )
        };
        if ended && truth.is_ok() {
            sum.right += 1;
            entry.0 += 1;
            sum.aside.0 += usize::from(aside);
        } else {
            let list = if done && truth.is_err() {
                &mut sum.false_done
            } else if c.right != Right::Done && truth.is_err() {
                &mut sum.broken
            } else {
                &mut sum.unsolved
            };
            list.push(if aside { format!("#{n} (kept aside)") } else { story() });
        }
        sum.aside.1 += usize::from(aside);
        println!("#{n} {} {} {:?} {} ms", if ended && truth.is_ok() { "ok " } else { "BAD" }, c.kind, if aside { "aside".to_string() } else { format!("{:?}", report.end) }, report.ms);
        tidy(&before);
    }
    for (what, list) in [("FALSE DONE", &sum.false_done), ("BROKEN", &sum.broken), ("NOT SOLVED", &sum.unsolved), ("DID NOT START", &sum.no_start)] {
        for s in list.iter().take(30) {
            println!("\n== {what} {s}");
        }
    }
    println!("\nper kind: {}", per_kind.iter().map(|(k, (r, a))| format!("{k} {r}/{a}")).collect::<Vec<_>>().join(", "));
    println!(
        "REAL TASKS {group}: {} of {} right | false done {} | broken {} | not solved {} | did not start {} | kept aside {} of {} right | {} ms a task",
        sum.right, sum.all, sum.false_done.len(), sum.broken.len(), sum.unsolved.len(), sum.no_start.len(), sum.aside.0, sum.aside.1, sum.ms / sum.all.max(1) as u64
    );
    assert!(sum.false_done.is_empty() && sum.broken.is_empty() && sum.unsolved.is_empty() && sum.no_start.is_empty(), "see above");
}
