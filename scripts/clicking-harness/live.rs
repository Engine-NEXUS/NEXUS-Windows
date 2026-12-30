//! Real windows on GitHub's Windows machine: find one, start a program, read it, press in it.
use crate::desktop_control::WindowIdentity;
use crate::desktop_hands::{read_window, Live};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms))
}
pub fn title(hwnd: isize) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(HWND(hwnd), &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
pub fn class(hwnd: isize) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(HWND(hwnd), &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
/// Every visible top-level window with a title, from the top.
pub fn windows() -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, arg: LPARAM) -> BOOL {
        let mut r = RECT::default();
        if IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).as_bool() && r.right - r.left > 60 && r.bottom - r.top > 40 {
            (*(arg.0 as *mut Vec<isize>)).push(h.0);
        }
        BOOL(1)
    }
    let mut all: Vec<isize> = Vec::new();
    unsafe { EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)) };
    all.retain(|h| !title(*h).is_empty() && !matches!(class(*h).as_str(), "Progman" | "Shell_TrayWnd" | "WorkerW" | "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS" | "PseudoConsoleWindow"));
    all
}
/// Runs `cmd /c start` and waits for a window that was not there before.
pub fn start(line: &str, wait_ms: u64) -> Option<WindowIdentity> {
    let before = windows();
    let _ = std::process::Command::new("cmd").args(["/c", "start", ""]).args(split(line)).spawn();
    let end = Instant::now() + Duration::from_millis(wait_ms);
    while Instant::now() < end {
        sleep(150);
        if let Some(h) = windows().into_iter().find(|h| !before.contains(h)) {
            sleep(700);
            return crate::desktop_native::window_identity(h);
        }
    }
    None
}
fn split(line: &str) -> Vec<String> {
    line.split('|').map(str::to_string).collect()
}
pub fn to_front(hwnd: isize) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    unsafe {
        if IsIconic(HWND(hwnd)).as_bool() {
            ShowWindow(HWND(hwnd), SW_RESTORE);
        }
        // an Alt tap lifts the foreground lock
        let key = |up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: crate::ghost_guard::NEXUS_INPUT_TAG } } };
        SendInput(&[key(false), key(true)], std::mem::size_of::<INPUT>() as i32);
        BringWindowToTop(HWND(hwnd));
        SetForegroundWindow(HWND(hwnd));
    }
    let end = Instant::now() + Duration::from_millis(1500);
    while unsafe { GetForegroundWindow() }.0 != hwnd && Instant::now() < end {
        sleep(20);
    }
}
pub fn key(vk: u16) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let key = |up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: crate::ghost_guard::NEXUS_INPUT_TAG } } };
    unsafe { SendInput(&[key(false), key(true)], std::mem::size_of::<INPUT>() as i32) };
    sleep(40);
}
pub fn place(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        ShowWindow(HWND(hwnd), SW_RESTORE);
        MoveWindow(HWND(hwnd), x, y, w, h, true);
    }
}
pub fn close(hwnd: isize) {
    unsafe { PostMessageW(HWND(hwnd), WM_CLOSE, None, None) };
}
/// Reads until the tree has stopped growing.
pub fn settled(w: &WindowIdentity, whole: bool, ms: u64) -> Result<Live, String> {
    let end = Instant::now() + Duration::from_millis(ms);
    let mut last = 0;
    loop {
        let live = read_window(w, whole)?;
        if (live.raw.len() == last && last > 3) || Instant::now() > end {
            return Ok(live);
        }
        last = live.raw.len();
        sleep(350);
    }
}
pub fn dump(w: &WindowIdentity, name: &str, out: &std::path::Path) -> Result<(usize, u64), String> {
    let live = settled(w, true, 6000)?;
    let t = Instant::now();
    let _ = read_window(w, false)?;
    let ms = t.elapsed().as_millis() as u64;
    let line = serde_json::json!({ "name": name, "window": live.area, "raw": live.raw });
    std::fs::write(out.join(format!("{name}.json")), line.to_string()).map_err(|e| e.to_string())?;
    Ok((live.raw.len(), ms))
}

#[derive(serde::Deserialize, Clone, Debug)]
pub struct Part { pub k: String, pub kind: String, pub name: String, pub off: bool, pub covered: bool, pub options: Vec<String> }
#[derive(Clone, Debug, PartialEq)]
pub struct Used { pub k: String, pub how: String, pub v: String }
#[derive(Default)]
pub struct Page { pub list: Vec<Part>, pub hits: Vec<Used> }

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
pub fn serve(dir: std::path::PathBuf, told: Arc<Mutex<Page>>) -> u16 {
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

/// How a button looks: some programs show only in the picture which tool is chosen.
pub fn picture(a: &crate::control_tree::Area) -> Vec<u8> {
    crate::screen::capture_bgra(a.x, a.y, a.w, a.h).unwrap_or_default()
}
/// A hand on the mouse: without the mark that NEXUS's own input carries.
pub fn owner_moves_mouse(dx: i32, dy: i32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } };
    unsafe { SendInput(&[i], std::mem::size_of::<INPUT>() as i32) };
}
