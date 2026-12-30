//! The Windows side of clicking: reads a window into `control_tree::Raw`, presses what `click_target` chose, and looks
//! whether the press did anything.
//!
//! Pressing goes the program's own way first (UI Automation): no mouse moves, and the window need not be in front. The
//! mouse is the second way, for what a program cannot press itself and for dragging. Every mouse event carries
//! `NEXUS_INPUT_TAG`.
//!
//! What is asked of a program in one call, and which way to press which control, is translated from Benson
//! (`kenveroworks/benson` at `164366f`, `windows/src/Benson.Windows/Hands/Uia.cs` and
//! `WindowsAccessibilityEngine.Acting.cs`, MIT, Copyright (c) 2026 Kenvero; see THIRD_PARTY_NOTICES.md).
//!
//! All of this blocks: call it off the UI and audio threads.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use uiautomation::patterns::{
    UIExpandCollapsePattern, UIInvokePattern, UILegacyIAccessiblePattern, UIRangeValuePattern, UIScrollItemPattern, UIScrollPattern, UISelectionItemPattern, UITogglePattern, UIValuePattern,
};
use uiautomation::types::{ControlType, Handle, Point, ScrollAmount, TreeScope, UIProperty};
use uiautomation::variants::{Value, Variant};
use uiautomation::{UIAutomation, UIElement};
use windows::Win32::Foundation::{BOOL, HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetDlgCtrlID, GetMessageW, GetParent, GetWindowLongW, PostMessageW, PostThreadMessageW, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LIVEREGIONCHANGED,
    EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_REORDER, EVENT_OBJECT_SELECTION, EVENT_OBJECT_SELECTIONWITHIN, EVENT_OBJECT_SHOW, EVENT_OBJECT_VALUECHANGE, GWL_STYLE, MSG, WINEVENT_OUTOFCONTEXT, WM_COMMAND, WM_QUIT,
    EnumChildWindows, EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, GW_CHILD, GW_OWNER,
};

use crate::click_target::{choose, Act, Before, Choice, Hit, Request};
use crate::control_tree::{Area, Raw, Reading, Role};
use crate::desktop_control::WindowIdentity;

/// How long a program may take to tell what is in its window.
const READ_MS: u64 = 1_500;
/// How long NEXUS waits for a press to show.
const EFFECT_MS: u64 = 700;
/// A press that arrived, but changed nothing that can be seen for so long, counts as done.
const ARRIVED_MS: u64 = 180;

const PROPERTIES: [UIProperty; 27] = [
    UIProperty::Name,
    UIProperty::ControlType,
    UIProperty::LocalizedControlType,
    UIProperty::AutomationId,
    UIProperty::HelpText,
    UIProperty::BoundingRectangle,
    UIProperty::IsEnabled,
    UIProperty::IsOffscreen,
    UIProperty::IsPassword,
    UIProperty::HasKeyboardFocus,
    UIProperty::IsKeyboardFocusable,
    UIProperty::NativeWindowHandle,
    UIProperty::IsInvokePatternAvailable,
    UIProperty::IsTogglePatternAvailable,
    UIProperty::ToggleToggleState,
    UIProperty::IsSelectionItemPatternAvailable,
    UIProperty::SelectionItemIsSelected,
    UIProperty::IsExpandCollapsePatternAvailable,
    UIProperty::ExpandCollapseExpandCollapseState,
    UIProperty::IsValuePatternAvailable,
    UIProperty::ValueValue,
    UIProperty::ValueIsReadOnly,
    UIProperty::IsRangeValuePatternAvailable,
    UIProperty::RangeValueValue,
    UIProperty::WindowIsModal,
    UIProperty::HeadingLevel,
    UIProperty::IsDialog,
];

/// A window as it was read, with the handles needed to press something in it.
pub struct Live {
    pub window: WindowIdentity,
    pub raw: Vec<Raw>,
    parts: Vec<UIElement>,
    pub area: Area,
    /// A dialog, a menu or a list was open beside it.
    with_others: bool,
    news: Option<News>,
}

// ── what a program says by itself ───────────────────────────────────────────

/// How often a program said that something changed in it (names, values, what is chosen), and how often that parts came
/// or went.
#[derive(Default)]
struct Counts {
    changed: AtomicU32,
    shape: AtomicU32,
    /// The last event and object that counted for `shape`, for the log.
    last: AtomicU32,
}
struct News {
    /// From just before the reading: a change in between shows as a difference.
    children: Vec<Child>,
    counts: Arc<Counts>,
    changed: u32,
    shape: u32,
}

/// Listens to a program while it lives. Reading an older program's window takes 100 to 300 ms, and Windows lets one
/// process read only one such window at a time; what the program says by itself costs nothing.
pub struct Watch {
    counts: Arc<Counts>,
    thread: u32,
}

impl Watch {
    pub fn new(pid: u32) -> Option<Self> {
        thread_local! {
            static HERE: std::cell::RefCell<Option<Arc<Counts>>> = const { std::cell::RefCell::new(None) };
        }
        unsafe extern "system" fn heard(_: HWINEVENTHOOK, event: u32, from: HWND, object: i32, child: i32, _: u32, _: u32) {
            // the mouse pointer and the typing cursor are objects too
            if matches!(object, -8 | -9) {
                return;
            }
            HERE.with(|h| {
                let h = h.borrow();
                let Some(c) = h.as_ref() else { return };
                let shape = matches!(event, 4..=7 | EVENT_OBJECT_CREATE | EVENT_OBJECT_DESTROY | EVENT_OBJECT_SHOW | EVENT_OBJECT_HIDE | EVENT_OBJECT_REORDER);
                // new words in a row or a menu that is no window of its own: only a new reading sees them
                let shape = shape || event == EVENT_OBJECT_NAMECHANGE && child != 0;
                // 0 is a whole window: those are compared one by one (`children`, `floating`), and so is their order
                let windows = object == 0 || event == EVENT_OBJECT_REORDER && GetWindow(from, GW_CHILD).0 != 0;
                if shape && !windows {
                    c.shape.fetch_add(1, Ordering::SeqCst);
                    c.last.store(event << 16 | object as u32 & 0xFFFF, Ordering::SeqCst);
                }
                // not the focus and not the state: a button lights up under a press that is then lost
                if shape || matches!(event, EVENT_OBJECT_SELECTION..=EVENT_OBJECT_SELECTIONWITHIN | EVENT_OBJECT_NAMECHANGE | EVENT_OBJECT_VALUECHANGE | EVENT_OBJECT_LIVEREGIONCHANGED) {
                    c.changed.fetch_add(1, Ordering::SeqCst);
                }
            });
        }
        let counts = Arc::new(Counts::default());
        let mine = counts.clone();
        let (tell, ready) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            HERE.with(|h| *h.borrow_mut() = Some(mine));
            let hook = |from, to| SetWinEventHook(from, to, HINSTANCE(0), Some(heard), pid, 0, WINEVENT_OUTOFCONTEXT);
            let (menus, objects) = (hook(4, 7), hook(EVENT_OBJECT_CREATE, EVENT_OBJECT_LIVEREGIONCHANGED));
            let _ = tell.send((objects.0 != 0).then(|| GetCurrentThreadId()));
            let mut m = MSG::default();
            while GetMessageW(&mut m, HWND(0), 0, 0).0 > 0 {
                DispatchMessageW(&m);
            }
            UnhookWinEvent(menus);
            UnhookWinEvent(objects);
        });
        let thread = ready.recv_timeout(Duration::from_millis(500)).ok().flatten()?;
        Some(Self { counts, thread })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

fn err(e: uiautomation::Error) -> String {
    e.to_string()
}

fn prop(e: &UIElement, p: UIProperty) -> Option<Value> {
    e.get_cached_property_value(p).ok()?.get_value().ok()
}
fn yes(e: &UIElement, p: UIProperty) -> bool {
    matches!(prop(e, p), Some(Value::BOOL(true)))
}
fn number(e: &UIElement, p: UIProperty) -> Option<i32> {
    match prop(e, p)? {
        Value::I4(n) | Value::INT(n) => Some(n),
        _ => None,
    }
}

fn describe(e: &UIElement, parent: Option<u32>) -> Raw {
    let kind = e.get_cached_control_type().map(|k| format!("{k:?}")).unwrap_or_default();
    let area = e.get_cached_bounding_rectangle().map(|r| (r.get_left(), r.get_top(), r.get_width(), r.get_height())).unwrap_or_default();
    let word = match kind.as_str() {
        "Custom" | "Group" | "Pane" | "Window" | "Button" | "CheckBox" | "Text" => e.get_cached_localized_control_type().unwrap_or_default(),
        _ => String::new(),
    };
    let has_value = yes(e, UIProperty::IsValuePatternAvailable);
    let password = e.is_cached_password().unwrap_or(kind == "Edit");
    let value = if password {
        None
    } else if has_value {
        prop(e, UIProperty::ValueValue).and_then(|v| if let Value::STRING(s) = v { Some(s) } else { None })
    } else if yes(e, UIProperty::IsRangeValuePatternAvailable) {
        prop(e, UIProperty::RangeValueValue).and_then(|v| if let Value::R8(n) = v { Some(format!("{n}")) } else { None })
    } else {
        None
    };
    Raw {
        parent,
        name: e.get_cached_name().unwrap_or_default().chars().take(400).collect(),
        id: e.get_cached_automation_id().unwrap_or_default(),
        help: e.get_cached_help_text().unwrap_or_default().chars().take(200).collect(),
        word,
        value: value.map(|v| v.chars().take(400).collect()),
        x: area.0,
        y: area.1,
        w: area.2,
        h: area.3,
        disabled: !e.is_cached_enabled().unwrap_or(true),
        hidden: e.is_cached_offscreen().unwrap_or(false),
        password,
        focused: e.has_cached_keyboard_focus().unwrap_or(false),
        focusable: e.is_cached_keyboard_focusable().unwrap_or(false),
        invoke: yes(e, UIProperty::IsInvokePatternAvailable),
        read_only: has_value.then(|| yes(e, UIProperty::ValueIsReadOnly)),
        on: if yes(e, UIProperty::IsTogglePatternAvailable) { number(e, UIProperty::ToggleToggleState).filter(|n| *n < 2).map(|n| n == 1) } else { None },
        selected: yes(e, UIProperty::IsSelectionItemPatternAvailable).then(|| yes(e, UIProperty::SelectionItemIsSelected)),
        expanded: if yes(e, UIProperty::IsExpandCollapsePatternAvailable) { number(e, UIProperty::ExpandCollapseExpandCollapseState).filter(|n| *n < 3).map(|n| n != 0) } else { None },
        window: e.get_cached_native_window_handle().map(Into::<isize>::into).unwrap_or(0),
        modal: kind == "Window" && yes(e, UIProperty::WindowIsModal),
        dialog: yes(e, UIProperty::IsDialog),
        heading: number(e, UIProperty::HeadingLevel).filter(|n| (80_051..=80_059).contains(n)).map_or(0, |n| (n - 80_050) as u8),
        kind,
    }
}

/// The program's other windows that lie over this one: open menus, lists and dialogs that are windows of their own.
fn floating(window: &WindowIdentity) -> Vec<isize> {
    struct Look {
        main: isize,
        pid: u32,
        found: Vec<isize>,
    }
    unsafe extern "system" fn each(hwnd: HWND, arg: LPARAM) -> BOOL {
        let look = &mut *(arg.0 as *mut Look);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if hwnd.0 != look.main && IsWindowVisible(hwnd).as_bool() {
            let mut class = [0u16; 64];
            let n = GetClassNameW(hwnd, &mut class).max(0) as usize;
            let class = String::from_utf16_lossy(&class[..n]);
            let owned = GetWindow(hwnd, GW_OWNER).0 == look.main;
            // menus belong to nobody; a modern program's lists sit in a window of their own
            let menu = pid == look.pid && matches!(class.as_str(), "#32768" | "Xaml_WindowedPopupClass" | "ComboLBox" | "Microsoft.UI.Content.PopupWindowSiteBridge");
            let mut r = RECT::default();
            let big = GetWindowRect(hwnd, &mut r).as_bool() && r.right - r.left > 8 && r.bottom - r.top > 8;
            if (owned || menu) && big && look.found.len() < 6 && !matches!(class.as_str(), "tooltips_class32" | "IME" | "MSCTFIME UI") {
                look.found.push(hwnd.0);
            }
        }
        BOOL(1)
    }
    let mut look = Look { main: window.hwnd, pid: window.pid, found: Vec::new() };
    unsafe { EnumWindows(Some(each), LPARAM(&mut look as *mut Look as isize)) };
    look.found
}

fn window_area(hwnd: isize) -> Area {
    let mut r = RECT::default();
    unsafe { GetWindowRect(HWND(hwnd), &mut r) };
    Area::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

/// A window inside a window: in older programs every button and label is one.
#[derive(Debug, Clone, PartialEq)]
struct Child {
    hwnd: isize,
    shown: bool,
    enabled: bool,
    area: Area,
    text: String,
}

/// All of them with their words. Windows keeps these itself: the program is not asked, so it takes no time.
fn children(window: &WindowIdentity) -> Vec<Child> {
    unsafe extern "system" fn each(hwnd: HWND, all: LPARAM) -> BOOL {
        unsafe {
            let all = &mut *(all.0 as *mut Vec<Child>);
            let mut text = [0u16; 256];
            let n = GetWindowTextW(hwnd, &mut text).max(0) as usize;
            all.push(Child { hwnd: hwnd.0, shown: IsWindowVisible(hwnd).as_bool(), enabled: IsWindowEnabled(hwnd).as_bool(), area: window_area(hwnd.0), text: String::from_utf16_lossy(&text[..n]) });
        }
        BOOL(1)
    }
    let mut all: Vec<Child> = Vec::new();
    unsafe { EnumChildWindows(HWND(window.hwnd), Some(each), LPARAM(&mut all as *mut Vec<Child> as isize)) };
    all
}

/// Reads a window that is listened to.
pub fn read_watched(window: &WindowIdentity, watch: &Watch) -> Result<Live, String> {
    let news = News { children: children(window), counts: watch.counts.clone(), changed: watch.counts.changed.load(Ordering::SeqCst), shape: watch.counts.shape.load(Ordering::SeqCst) };
    let mut live = read_window(window, false)?;
    live.news = Some(news);
    Ok(live)
}

/// Reads a window. `whole` also takes what is scrolled away or folded in, which is slower on long pages.
pub fn read_window(window: &WindowIdentity, whole: bool) -> Result<Live, String> {
    let a = crate::desktop_native::ui_automation().map_err(err)?;
    let request = a.create_cache_request().map_err(err)?;
    for p in PROPERTIES {
        request.add_property(p).map_err(err)?;
    }
    request.set_tree_scope(TreeScope::Subtree).map_err(err)?;
    let mut filter = a.get_control_view_condition().map_err(err)?;
    if !whole {
        let on_screen = a.create_property_condition(UIProperty::IsOffscreen, Variant::from(false), None).map_err(err)?;
        filter = a.create_and_condition(filter, on_screen).map_err(err)?;
    }
    request.set_tree_filter(filter).map_err(err)?;
    let started = Instant::now();
    let mut live = Live { window: window.clone(), raw: Vec::new(), parts: Vec::new(), area: window_area(window.hwnd), with_others: false, news: None };
    let top = a.element_from_handle_build_cache(Handle::from(window.hwnd), &request).map_err(err)?;
    live.add(top, None, 0, started);
    for other in floating(window) {
        live.with_others = true;
        if live.raw.iter().any(|r| r.window == other) {
            continue;
        }
        if let Ok(e) = a.element_from_handle_build_cache(Handle::from(other), &request) {
            live.add(e, Some(0), 1, started);
        }
    }
    if live.raw.len() < 2 && started.elapsed().as_millis() as u64 > READ_MS {
        return Err("That window did not answer in time.".into());
    }
    Ok(live)
}

impl Live {
    fn add(&mut self, e: UIElement, parent: Option<u32>, depth: usize, started: Instant) {
        if depth > 90 || self.raw.len() >= 20_000 || started.elapsed().as_millis() as u64 > READ_MS * 3 {
            return;
        }
        let me = self.raw.len() as u32;
        let raw = describe(&e, parent);
        // a password box tells nothing more
        let closed = raw.password;
        self.raw.push(raw);
        let children = if closed { Vec::new() } else { e.get_cached_children().unwrap_or_default() };
        self.parts.push(e);
        for c in children {
            self.add(c, Some(me), depth + 1, started);
        }
    }

    /// Is this reading still good for `hit`? Only programs of the older kinds say reliably when parts come and go; the
    /// newer ones are read again, which is quick.
    pub fn still_good(&self, window: &WindowIdentity, reading: &Reading, hit: Hit) -> bool {
        let Hit::Control(n) = hit else { return false };
        let c = &reading.controls[n];
        self.good_for(window).is_ok() && self.same(&self.parts[c.at], &self.raw[c.at]).is_ok() && self.parts[c.at].get_bounding_rectangle().is_ok_and(|r| (r.get_left(), r.get_top()) == (self.raw[c.at].x, self.raw[c.at].y))
    }

    fn good_for(&self, window: &WindowIdentity) -> Result<(), String> {
        let Some(news) = &self.news else { return Err("it is not listened to".into()) };
        let why = if self.window != *window || self.area != window_area(window.hwnd) {
            "another window or another place"
        } else if news.counts.shape.load(Ordering::SeqCst) != news.shape {
            return Err(format!("parts came or went ({:x})", news.counts.last.load(Ordering::SeqCst)));
        } else if !self.parts[0].get_framework_id().is_ok_and(|f| matches!(f.as_str(), "Win32" | "WinForm")) {
            "a program of a newer kind"
        } else if self.with_others || !floating(window).is_empty() {
            // with a dialog or a menu open it is always read
            "a dialog or a menu is open"
        } else {
            return Ok(());
        };
        Err(why.into())
    }

    /// The same reading with the words that changed since, or `None` when it has to be read again. The words matter: the
    /// question above a button says whether pressing it costs something.
    pub fn refreshed(mut self, window: &WindowIdentity) -> Result<(Self, Reading), String> {
        self.good_for(window)?;
        let now = children(window);
        let was = self.news.as_mut().map(|n| std::mem::take(&mut n.children)).unwrap_or_default();
        if was.len() != now.len() {
            return Err(format!("{} windows inside it, not {}", now.len(), was.len()));
        }
        for (a, b) in was.iter().zip(&now) {
            if (a.hwnd, a.shown, a.enabled, a.area.x, a.area.y) != (b.hwnd, b.shown, b.enabled, b.area.x, b.area.y) || a.text == b.text && a.area != b.area {
                return Err("a part moved or was switched".into());
            }
            if a.text != b.text && a.shown {
                match self.raw.iter().position(|r| r.window == a.hwnd) {
                    // only this one part is asked again
                    Some(n) => {
                        let (now, e) = (state(&self.parts[n]), &self.parts[n]);
                        let name = e.get_name().map_err(|_| "a part does not answer")?;
                        let r = &mut self.raw[n];
                        (r.name, r.w, r.h) = (name.chars().take(400).collect(), b.area.w, b.area.h);
                        r.value = r.value.is_some().then_some(now.value).flatten().map(|v| v.chars().take(400).collect());
                    }
                    None if a.text.trim().is_empty() => return Err("words in a part that was empty".into()),
                    // the program keeps this part to itself; it was not in the reading before either
                    None => {}
                }
            }
        }
        if let Some(n) = self.news.as_mut() {
            n.children = now;
        }
        let r = self.reading();
        Ok((self, r))
    }

    fn before(&self) -> Start {
        let heard = self.news.as_ref().map(|n| n.counts.changed.load(Ordering::SeqCst));
        // an old reading differs from now anyway
        let inside = self.news.as_ref().is_none_or(|n| Some(n.changed) == heard).then(|| inside(&self.raw));
        Start { outside: outside(&self.window), inside, heard: heard.unwrap_or(0) }
    }

    pub fn reading(&self) -> Reading {
        crate::control_tree::read(&self.raw, self.area)
    }
}

/// The colour of every control in view, from one picture of the window.
pub fn see_colors(reading: &mut Reading) {
    let win = reading.window;
    let Some(bgra) = crate::screen::capture_bgra(win.x, win.y, win.w, win.h) else { return };
    for c in reading.controls.iter_mut().filter(|c| c.in_view) {
        let a = Area::new(c.area.x - win.x, c.area.y - win.y, c.area.w, c.area.h);
        c.color = crate::control_tree::color_in(&bgra, win.w as usize, a);
    }
}

/// The drop-down list of older programs. Setting its row changes what it shows, but its program is told only when a
/// person does it; so it gets the same three messages as then.
mod older_list {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, CBN_CLOSEUP, CBN_SELCHANGE, CBN_SELENDOK, CB_FINDSTRINGEXACT, CB_GETCURSEL, CB_SETCURSEL, CB_SHOWDROPDOWN, SMTO_ABORTIFHUNG,
    };

    fn say(to: HWND, message: u32, w: usize, l: isize) -> Option<isize> {
        let mut answer = 0usize;
        let sent = unsafe { SendMessageTimeoutW(to, message, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 1_000, &mut answer) };
        // the answer is a 32-bit number, -1 for "no"
        (sent.0 != 0).then_some(answer as i32 as isize)
    }

    /// `None`: it is another kind of list, or it has no row with exactly this name.
    pub fn choose(list: &UIElement, option: &str, may: &dyn Fn(&str) -> Result<(), String>) -> Result<Option<bool>, String> {
        let Ok(hwnd) = list.get_native_window_handle().map(Into::<isize>::into).map(HWND) else { return Ok(None) };
        let mut class = [0u16; 64];
        let n = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]).to_lowercase();
        if hwnd.0 == 0 || !(class == "combobox" || class.starts_with("windowsforms") && class.contains(".combobox.")) {
            return Ok(None);
        }
        let name: Vec<u16> = option.trim().encode_utf16().chain([0]).collect();
        let Some(row) = say(hwnd, CB_FINDSTRINGEXACT, usize::MAX, name.as_ptr() as isize).filter(|r| *r >= 0) else { return Ok(None) };
        may(option.trim())?;
        let was = say(hwnd, CB_GETCURSEL, 0, 0);
        say(hwnd, CB_SHOWDROPDOWN, 0, 0);
        if was == Some(row) {
            return Ok(Some(true));
        }
        say(hwnd, CB_SETCURSEL, row as usize, 0);
        let (id, parent) = unsafe { (GetDlgCtrlID(hwnd), GetParent(hwnd)) };
        for what in [CBN_SELENDOK, CBN_CLOSEUP, CBN_SELCHANGE] {
            say(parent, WM_COMMAND, id as usize & 0xFFFF | (what as usize) << 16, hwnd.0);
        }
        Ok(Some(say(hwnd, CB_GETCURSEL, 0, 0) == Some(row)))
    }
}

// ── looking whether it did something ────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
struct State {
    on: Option<i32>,
    selected: Option<bool>,
    expanded: Option<i32>,
    value: Option<String>,
    focus: bool,
    gone: bool,
}

fn state(e: &UIElement) -> State {
    let gone = e.get_control_type().is_err();
    State {
        on: e.get_pattern::<UITogglePattern>().ok().and_then(|p| p.get_toggle_state().ok()).map(|v| v as i32),
        selected: e.get_pattern::<UISelectionItemPattern>().ok().and_then(|p| p.is_selected().ok()),
        expanded: e.get_pattern::<UIExpandCollapsePattern>().ok().and_then(|p| p.get_state().ok()).map(|v| v as i32),
        value: if e.is_password().unwrap_or(true) { None } else { e.get_pattern::<UIValuePattern>().ok().and_then(|p| p.get_value().ok()) },
        focus: e.has_keyboard_focus().unwrap_or(false),
        gone,
    }
}

/// The outside of a window: what is in front, its title, and which windows of the program are open.
#[derive(Debug, Clone, PartialEq)]
struct Outside {
    front: isize,
    title: String,
    floats: Vec<isize>,
    there: bool,
}

fn outside(w: &WindowIdentity) -> Outside {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(HWND(w.hwnd), &mut buf) }.max(0) as usize;
    Outside {
        front: unsafe { GetForegroundWindow() }.0,
        title: String::from_utf16_lossy(&buf[..n]),
        floats: floating(w),
        there: unsafe { IsWindowVisible(HWND(w.hwnd)) }.as_bool(),
    }
}

/// How it was right before a press.
struct Start {
    outside: Outside,
    /// `None` when the reading is older than that.
    inside: Option<u64>,
    heard: u32,
}

/// Names and states of everything on screen in it.
fn inside(raw: &[Raw]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for r in raw.iter().filter(|r| !r.hidden) {
        (&r.name, &r.value, r.on, r.selected, r.expanded, r.disabled, r.kind.len()).hash(&mut h);
        (r.x, r.y).hash(&mut h);
    }
    h.finish()
}

/// Only the mouse or the keyboard can do it, and the window is not in front.
pub const NEEDS_FRONT: &str = "That can only be done with the mouse or keyboard, and its window is not in front.";
pub const TYPE_IT: &str = "That box has to be typed into.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// The program did it itself.
    Program,
    Mouse,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    pub way: Way,
    /// Something changed in the window or in the control.
    pub seen: bool,
    pub ms: u64,
}

// ── the mouse ───────────────────────────────────────────────────────────────

pub(crate) mod mouse {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, MOUSE_EVENT_FLAGS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};

    fn event(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: crate::ghost_guard::NEXUS_INPUT_TAG } },
        }
    }
    fn send(events: &[INPUT]) -> Result<(), String> {
        let n = unsafe { SendInput(events, std::mem::size_of::<INPUT>() as i32) };
        if n as usize == events.len() { Ok(()) } else { Err("Windows did not accept the mouse press.".into()) }
    }
    pub fn position() -> (i32, i32) {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) };
        (p.x, p.y)
    }
    pub fn go(x: i32, y: i32) -> Result<(), String> {
        let m = |i| unsafe { GetSystemMetrics(i) };
        let (vx, vy, vw, vh) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN), m(SM_CXVIRTUALSCREEN).max(1), m(SM_CYVIRTUALSCREEN).max(1));
        // the middle of the pixel: its edge lands one pixel short on some scaled screens
        let part = |v: i32, from: i32, size: i32| ((f64::from(v - from) + 0.5) * 65_536.0 / f64::from(size)) as i32;
        crate::ghost::note_expected((x, y), 400);
        send(&[event(part(x, vx, vw), part(y, vy, vh), MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK)])
    }
    /// The button a right-handed or left-handed owner calls left.
    fn buttons(right: bool) -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS) {
        let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        if right != swapped { (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP) } else { (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP) }
    }
    /// Presses at a place and puts the pointer back where the owner had it.
    pub fn press(x: i32, y: i32, right: bool, times: u8, check: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
        let before = position();
        go(x, y)?;
        std::thread::sleep(Duration::from_millis(12));
        check()?;
        if position() != (x, y) {
            return Err("The pointer moved before I could press, so I stopped.".into());
        }
        let (down, up) = buttons(right);
        let one = [event(0, 0, down), event(0, 0, up)];
        for n in 0..times {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(40));
            }
            send(&one)?;
        }
        std::thread::sleep(Duration::from_millis(30));
        if position() == (x, y) && !right {
            let _ = go(before.0, before.1);
        }
        Ok(())
    }
    /// Holds the button from one place to the other. Lets go at once when it has to stop.
    pub fn drag(from: (i32, i32), to: (i32, i32), stop: &dyn Fn() -> bool) -> Result<(), String> {
        let (down, up) = buttons(false);
        go(from.0, from.1)?;
        std::thread::sleep(Duration::from_millis(40));
        if stop() {
            return Err("Stopped, sir.".into());
        }
        send(&[event(0, 0, down)])?;
        std::thread::sleep(Duration::from_millis(60));
        let steps = 16;
        let mut at = from;
        for n in 1..=steps {
            // the owner's own hand on the mouse ends it
            let here = position();
            if stop() || (here.0 - at.0).abs() > 3 || (here.1 - at.1).abs() > 3 {
                // back to where it came from, so nothing is dropped by accident
                let _ = go(from.0, from.1);
                send(&[event(0, 0, up)])?;
                return Err("Stopped, sir.".into());
            }
            at = (from.0 + (to.0 - from.0) * n / steps, from.1 + (to.1 - from.1) * n / steps);
            go(at.0, at.1)?;
            std::thread::sleep(Duration::from_millis(12));
        }
        std::thread::sleep(Duration::from_millis(60));
        send(&[event(0, 0, up)])
    }
}

// ── pressing ────────────────────────────────────────────────────────────────

impl Live {
    /// The place on a control where a press counts, only when nothing of another program or window lies over it.
    fn point(&self, a: &UIAutomation, e: &UIElement, area: Area) -> Result<(i32, i32), String> {
        if crate::desktop_native::foreground().as_ref() != Some(&self.window) {
            return Err(NEEDS_FRONT.into());
        }
        let own = e.get_clickable_point().ok().flatten().map(|p| (p.get_x(), p.get_y())).filter(|p| area.holds(*p));
        let p = own.unwrap_or_else(|| area.center());
        let there = a.element_from_point(Point::new(p.0, p.1)).map_err(err)?;
        let pid = there.get_process_id().map_err(err)?;
        let mine = e.get_process_id().map_err(err)?;
        if pid != mine {
            return Err("Something lies over it, so I pressed nothing.".into());
        }
        Ok(p)
    }

    /// Asks the program to press it. `Ok(false)`: it has no way to.
    fn ask(&self, e: &UIElement, raw: &Raw, role: Option<Role>) -> Result<bool, String> {
        let done = |r: Result<(), uiautomation::Error>| r.map(|()| true).map_err(err);
        // Edge and Chrome only move the keyboard to a tab or an option that is "selected"; the page sees no click
        if matches!(role, Some(Role::Radio | Role::Tab)) && e.get_framework_id().is_ok_and(|f| f == "Chrome") {
            if let Ok(p) = e.get_pattern::<UILegacyIAccessiblePattern>() {
                if p.get_default_action().is_ok_and(|a| !a.trim().is_empty()) {
                    return done(p.do_default_action());
                }
            }
        }
        match role {
            Some(Role::Field | Role::Date) => return Ok(e.set_focus().is_ok()),
            Some(Role::Check | Role::Switch) => {
                if let Ok(p) = e.get_pattern::<UITogglePattern>() {
                    return done(p.toggle());
                }
            }
            Some(Role::Radio | Role::Tab | Role::Item | Role::Row) => {
                if let Ok(p) = e.get_pattern::<UISelectionItemPattern>() {
                    if p.select().is_ok() {
                        return Ok(true);
                    }
                }
            }
            Some(Role::Drop) => {
                if let Ok(p) = e.get_pattern::<UIExpandCollapsePattern>() {
                    return done(p.expand());
                }
            }
            Some(Role::Menu) if raw.expanded.is_some() => {
                if let Ok(p) = e.get_pattern::<UIExpandCollapsePattern>() {
                    if p.expand().is_ok() {
                        return Ok(true);
                    }
                }
            }
            _ => {}
        }
        if self.order(e, role) {
            return Ok(true);
        }
        if let Ok(p) = e.get_pattern::<UIInvokePattern>() {
            return done(p.invoke());
        }
        if let Ok(p) = e.get_pattern::<UITogglePattern>() {
            return done(p.toggle());
        }
        if let Ok(p) = e.get_pattern::<UISelectionItemPattern>() {
            return done(p.select());
        }
        if let Ok(p) = e.get_pattern::<UIExpandCollapsePattern>() {
            return done(if raw.expanded == Some(true) { p.collapse() } else { p.expand() });
        }
        if let Ok(p) = e.get_pattern::<UILegacyIAccessiblePattern>() {
            if p.get_default_action().is_ok_and(|a| !a.trim().is_empty()) {
                return Ok(p.do_default_action().is_ok());
            }
        }
        Ok(false)
    }

    /// A plain button of an older program may lose its click while its window is not the active one (Windows says so of
    /// `BM_CLICK`, which `invoke` sends). Its window is then told directly that the button was used.
    fn order(&self, e: &UIElement, role: Option<Role>) -> bool {
        if role != Some(Role::Button) || crate::desktop_native::foreground().as_ref() == Some(&self.window) || !e.get_framework_id().is_ok_and(|f| f == "Win32") {
            return false;
        }
        let Ok(button) = e.get_native_window_handle().map(Into::<isize>::into).map(HWND) else { return false };
        if button.0 == 0 {
            return false;
        }
        unsafe {
            let mut class = [0u16; 16];
            let n = GetClassNameW(button, &mut class).max(0) as usize;
            let (kind, id, parent) = (GetWindowLongW(button, GWL_STYLE) & 0xF, GetDlgCtrlID(button), GetParent(button));
            // an ordinary one, the default one, or one the program paints itself
            if String::from_utf16_lossy(&class[..n]) != "Button" || !matches!(kind, 0 | 1 | 0xB) || id == 0 || parent.0 == 0 {
                return false;
            }
            PostMessageW(parent, WM_COMMAND, WPARAM(id as usize & 0xFFFF), LPARAM(button.0)).as_bool()
        }
    }

    /// Is it still the control that was chosen?
    fn same(&self, e: &UIElement, raw: &Raw) -> Result<(), String> {
        if !e.is_enabled().map_err(|_| "It is gone, so I pressed nothing.".to_string())? {
            return Err("It is greyed out now, so I pressed nothing.".into());
        }
        if e.get_name().unwrap_or_default().chars().take(400).collect::<String>() != raw.name {
            return Err("It changed while I was looking, so I pressed nothing.".into());
        }
        Ok(())
    }

    /// Does it, then looks whether it had an effect. `to` is where a drag ends. `front`: the window must be in front (a
    /// spoken click); without it the press may go to a window behind (several hands at once).
    pub fn act(&self, reading: &Reading, hit: Hit, act: &Act, to: Option<Area>, front: bool, stop: &dyn Fn() -> bool) -> Result<Done, String> {
        let started = Instant::now();
        let a = crate::desktop_native::ui_automation().map_err(err)?;
        let check = || -> Result<(), String> {
            if stop() {
                return Err("Stopped, sir.".into());
            }
            if front { crate::desktop_native::check_window(&self.window) } else { crate::desktop_native::check_identity(&self.window) }
        };
        check()?;
        let area = reading.area_of(hit);
        let Hit::Control(n) = hit else {
            // plain words: only the mouse can press them
            if crate::desktop_native::foreground().as_ref() != Some(&self.window) {
                return Err(NEEDS_FRONT.into());
            }
            let before = self.before();
            let (x, y) = area.center();
            match act {
                Act::Drag { .. } => mouse::drag((x, y), to.ok_or("No place to drag it to.")?.center(), stop)?,
                _ => mouse::press(x, y, *act == Act::Right, if *act == Act::Double { 2 } else { 1 }, &check)?,
            }
            let seen = self.wait(None, &before, stop);
            return Ok(Done { way: Way::Mouse, seen, ms: started.elapsed().as_millis() as u64 });
        };
        let control = &reading.controls[n];
        let (e, raw) = (&self.parts[control.at], &self.raw[control.at]);
        if control.secret || raw.password {
            return Err("That is a password box, sir. I never touch those.".into());
        }
        self.same(e, raw)?;
        let was = state(e);
        let before = self.before();
        check()?;
        let mut way = Way::Program;
        match act {
            Act::Press | Act::Choose { .. } => {
                let asked = self.ask(e, raw, Some(control.role));
                if !matches!(asked, Ok(true)) {
                    // the second way. After an error the press may still have happened: look first, never press twice.
                    if asked.is_err() && self.wait(Some((e, &was)), &before, stop) {
                        return Ok(Done { way, seen: true, ms: started.elapsed().as_millis() as u64 });
                    }
                    let (x, y) = self.point(&a, e, area)?;
                    mouse::press(x, y, false, 1, &check)?;
                    way = Way::Mouse;
                }
            }
            Act::Tick { on } => {
                if was.on == Some(i32::from(*on)) || was.on.is_none() && was.selected == Some(*on) {
                    return Ok(Done { way, seen: true, ms: started.elapsed().as_millis() as u64 });
                }
                if !matches!(self.ask(e, raw, Some(control.role)), Ok(true)) {
                    let (x, y) = self.point(&a, e, area)?;
                    mouse::press(x, y, false, 1, &check)?;
                    way = Way::Mouse;
                }
                let end = Instant::now() + Duration::from_millis(EFFECT_MS);
                loop {
                    let now = state(e);
                    let right = now.on == Some(i32::from(*on)) || now.on.is_none() && now.selected == Some(*on);
                    if right || Instant::now() > end || stop() {
                        return Ok(Done { way, seen: right, ms: started.elapsed().as_millis() as u64 });
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
            Act::Double => {
                // a file's or folder's own way to be opened
                let opened = matches!(control.role, Role::Item | Role::Row) && e.get_pattern::<UIInvokePattern>().is_ok_and(|p| p.invoke().is_ok());
                if !opened {
                    let (x, y) = self.point(&a, e, area)?;
                    mouse::press(x, y, false, 2, &check)?;
                    way = Way::Mouse;
                }
            }
            Act::Right => {
                let (x, y) = self.point(&a, e, area)?;
                mouse::press(x, y, true, 1, &check)?;
                way = Way::Mouse;
            }
            Act::Show => return self.show(e, started),
            Act::Fill { text } => return self.fill(e, raw, text, front, started),
            Act::Drag { .. } => {
                let end = to.ok_or("No place to drag it to.")?;
                let (x, y) = self.point(&a, e, area)?;
                mouse::drag((x, y), end.center(), stop)?;
                way = Way::Mouse;
            }
        }
        let seen = self.wait(Some((e, &was)), &before, stop);
        Ok(Done { way, seen, ms: started.elapsed().as_millis() as u64 })
    }

    fn show(&self, e: &UIElement, started: Instant) -> Result<Done, String> {
        if let Ok(p) = e.get_pattern::<UIScrollItemPattern>() {
            let _ = p.scroll_into_view();
        }
        // a page scrolls to what gets the keyboard
        if e.is_offscreen().unwrap_or(false) {
            let _ = e.set_focus();
        }
        let end = Instant::now() + Duration::from_millis(EFFECT_MS);
        while e.is_offscreen().unwrap_or(true) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(Done { way: Way::Program, seen: !e.is_offscreen().unwrap_or(true), ms: started.elapsed().as_millis() as u64 })
    }

    /// Puts text into a box the program's own way and reads it back. An error means it has to be typed.
    fn fill(&self, e: &UIElement, raw: &Raw, text: &str, front: bool, started: Instant) -> Result<Done, String> {
        if raw.read_only == Some(true) {
            return Err("That box can only be read, sir.".into());
        }
        if let (Ok(p), Ok(n)) = (e.get_pattern::<UIRangeValuePattern>(), text.trim().parse::<f64>()) {
            p.set_value(n).map_err(|_| "It does not take that number, sir.".to_string())?;
            let right = p.get_value().is_ok_and(|v| (v - n).abs() < 0.5);
            return Ok(Done { way: Way::Program, seen: right, ms: started.elapsed().as_millis() as u64 });
        }
        let p = e.get_pattern::<UIValuePattern>().map_err(|_| TYPE_IT.to_string())?;
        // Firefox shows the text, but its page is not told of it
        if e.get_framework_id().is_ok_and(|f| f == "Gecko") {
            return Err(TYPE_IT.into());
        }
        // a window behind stays behind
        if front {
            let _ = e.set_focus();
        }
        p.set_value(text).map_err(|_| TYPE_IT.to_string())?;
        let end = Instant::now() + Duration::from_millis(EFFECT_MS);
        loop {
            let right = p.get_value().is_ok_and(|v| v.trim_end() == text.trim_end());
            if right || Instant::now() > end {
                return Ok(Done { way: Way::Program, seen: right, ms: started.elapsed().as_millis() as u64 });
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    /// Waits until something is different: the control first, then the program's windows, then what is in the window. That
    /// the keyboard went there, or another window came to the front, says only that the press arrived: Calculator then
    /// still has to clear its number, and a digit pressed meanwhile is lost.
    fn wait(&self, control: Option<(&UIElement, &State)>, before: &Start, stop: &dyn Fn() -> bool) -> bool {
        let started = Instant::now();
        let end = started + Duration::from_millis(EFFECT_MS);
        let mut n = 0u32;
        let mut arrived: Option<Instant> = None;
        loop {
            let (now, out) = (control.map(|(e, _)| state(e)), outside(&self.window));
            let other = |a: &State, b: &State| State { focus: false, ..a.clone() } != State { focus: false, ..b.clone() };
            if control.zip(now.as_ref()).is_some_and(|((_, was), now)| other(now, was)) || (Outside { front: 0, ..out.clone() }) != (Outside { front: 0, ..before.outside.clone() }) {
                return true;
            }
            if self.news.as_ref().is_some_and(|n| n.counts.changed.load(Ordering::SeqCst) != before.heard) {
                return true;
            }
            if control.zip(now.as_ref()).is_some_and(|((_, was), now)| now != was) || out.front != before.outside.front {
                arrived = arrived.or_else(|| Some(Instant::now()));
            }
            // the whole window is the dear look, so not at first, and later still when the program is listened to
            if let (Some(was), true) = (before.inside, n % 3 == 1 && (self.news.is_none() || started.elapsed() > Duration::from_millis(100))) {
                if let Ok(now) = read_window(&self.window, false) {
                    if inside(&now.raw) != was {
                        return true;
                    }
                }
            }
            if arrived.is_some_and(|t| t.elapsed() > Duration::from_millis(ARRIVED_MS)) {
                return true;
            }
            if stop() || Instant::now() > end {
                return false;
            }
            n += 1;
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    /// Closes a list that was opened to choose from it.
    pub fn fold(&self, reading: &Reading, n: usize) {
        if let Ok(p) = self.parts[reading.controls[n].at].get_pattern::<UIExpandCollapsePattern>() {
            let _ = p.collapse();
        }
    }

}

impl Live {
    /// The list `list` was opened: finds the option in it and presses that. `may` looks at the name first ("Delete" in a
    /// list of actions is a press like any other). `Ok(Err(..))`: the names that are there instead.
    pub fn choose_in(&self, reading: &Reading, list: Hit, option: &str, front: bool, may: &dyn Fn(&str) -> Result<(), String>, stop: &dyn Fn() -> bool) -> Result<Result<Done, Vec<String>>, String> {
        let started = Instant::now();
        let end = started + Duration::from_millis(1200);
        let ask = Request { act: Act::Press, target: option.to_string() };
        if let Hit::Control(n) = list {
            if let Some(seen) = older_list::choose(&self.parts[reading.controls[n].at], option, may)? {
                return Ok(Ok(Done { way: Way::Program, seen, ms: started.elapsed().as_millis() as u64 }));
            }
        }
        let mut names: Vec<String> = Vec::new();
        let mut looks = 0;
        while Instant::now() < end && !stop() {
            if let Ok(now) = read_window(&self.window, true) {
                let mut open = now.reading();
                // only what the open list holds, or another button called "Large" would do
                open.words.clear();
                open.controls.retain(|c| c.enabled && matches!(c.role, Role::Item | Role::Menu | Role::Radio | Role::Check));
                names = open.controls.iter().filter(|c| c.on_top && !c.name.is_empty()).map(|c| c.name.clone()).take(5).collect();
                let found = match choose(&ask, &open, &Before::default()) {
                    Choice::One(h) => Some(h),
                    Choice::Away(n) => Some(Hit::Control(n)),
                    _ => None,
                };
                if let Some(h) = found {
                    may(open.name_of(h))?;
                    let pressed = now.act(&open, h, &Act::Press, None, front, stop)?;
                    let (Hit::Control(at), Hit::Control(l)) = (h, list) else { return Ok(Ok(pressed)) };
                    return Ok(Ok(self.taken(reading, l, &now.parts[open.controls[at].at], open.controls[at].in_view, front, stop, pressed, started)));
                }
            }
            looks += 1;
            // an older program's list may be in no window that is read here
            if looks == 2 {
                if let Hit::Control(n) = list {
                    if let Some(seen) = self.choose_straight(&self.parts[reading.controls[n].at], option, may)? {
                        self.fold(reading, n);
                        return Ok(Ok(Done { way: Way::Program, seen, ms: started.elapsed().as_millis() as u64 }));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        if let Hit::Control(n) = list {
            self.fold(reading, n);
        }
        Ok(Err(names))
    }

    /// Some programs only light up the row that is "selected" and take it when it is really pressed. The list itself says
    /// which one it has.
    fn taken(&self, reading: &Reading, l: usize, item: &UIElement, in_view: bool, front: bool, stop: &dyn Fn() -> bool, mut done: Done, started: Instant) -> Done {
        let list = &self.parts[reading.controls[l].at];
        let name = item.get_name().unwrap_or_default();
        let older = || list.get_pattern::<UILegacyIAccessiblePattern>().ok().and_then(|p| p.get_value().ok()).filter(|v| !v.trim().is_empty());
        let has = |ms: u64| {
            let end = Instant::now() + Duration::from_millis(ms);
            loop {
                if state(list).value.or_else(older).is_some_and(|v| v.trim() == name.trim()) {
                    return true;
                }
                if Instant::now() > end || stop() {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
        };
        let open = || list.get_pattern::<UIExpandCollapsePattern>().is_ok_and(|p| p.get_state().is_ok_and(|s| s as i32 == 1));
        // a list that keeps to itself what it has gets a real press
        let tells = state(list).value.or_else(older).is_some() || list.get_framework_id().is_ok_and(|f| matches!(f.as_str(), "WinForm" | "Win32"));
        if tells && !name.is_empty() {
            done.seen = has(150);
            if (!done.seen || open()) && !stop() {
                if let Ok(p) = item.get_pattern::<UILegacyIAccessiblePattern>() {
                    if p.get_default_action().is_ok_and(|a| !a.trim().is_empty()) {
                        let _ = p.do_default_action();
                    }
                }
                done.seen = has(150);
            }
            if (!done.seen || open()) && in_view && front && !stop() {
                if let (Ok(r), Ok(a)) = (item.get_bounding_rectangle(), crate::desktop_native::ui_automation()) {
                    let area = Area::new(r.get_left(), r.get_top(), r.get_width(), r.get_height());
                    if let Ok((x, y)) = self.point(&a, item, area) {
                        done.seen = mouse::press(x, y, false, 1, &|| if stop() { Err("Stopped, sir.".into()) } else { Ok(()) }).is_ok() && has(300);
                        done.way = Way::Mouse;
                    }
                }
            }
        }
        if open() {
            self.fold(reading, l);
        }
        done.ms = started.elapsed().as_millis() as u64;
        done
    }

    /// Asks the list itself for the option with exactly this name.
    fn choose_straight(&self, list: &UIElement, option: &str, may: &dyn Fn(&str) -> Result<(), String>) -> Result<Option<bool>, String> {
        let a = crate::desktop_native::ui_automation().map_err(err)?;
        let item = a.create_property_condition(UIProperty::ControlType, Variant::from(ControlType::ListItem as i32), None).map_err(err)?;
        let same = |n: &str| n.trim().eq_ignore_ascii_case(option.trim());
        let Some(e) = list.find_all(TreeScope::Descendants, &item).unwrap_or_default().into_iter().find(|e| e.get_name().is_ok_and(|n| same(&n))) else { return Ok(None) };
        may(&e.get_name().unwrap_or_default())?;
        let Ok(p) = e.get_pattern::<UISelectionItemPattern>() else { return Ok(None) };
        p.select().map_err(err)?;
        Ok(Some(p.is_selected().unwrap_or(false) || state(list).value.is_some_and(|v| same(&v))))
    }
}

/// Explorer tells only the rows in view. Turns the pages of the window's largest list until the name shows up; when it
/// does not, the list goes back to where it was.
pub fn look_further(window: &WindowIdentity, q: &Request, stop: &dyn Fn() -> bool) -> Option<(Live, Reading, Choice)> {
    let live = read_window(window, false).ok()?;
    let lists = live.raw.iter().enumerate().filter(|(_, r)| matches!(r.kind.as_str(), "List" | "DataGrid" | "Table" | "Tree") && !r.hidden);
    let (n, _) = lists.max_by_key(|(_, r)| r.w as i64 * r.h as i64)?;
    let p = live.parts[n].get_pattern::<UIScrollPattern>().ok()?;
    let at = || p.get_vertical_scroll_percent().ok().filter(|v| *v >= 0.0);
    let begin = at()?;
    let end = Instant::now() + Duration::from_millis(3500);
    p.set_scroll_percent(-1.0, 0.0).ok()?;
    let mut last = -1.0;
    while Instant::now() < end && !stop() {
        std::thread::sleep(Duration::from_millis(70));
        let now = read_window(window, false).ok()?;
        let r = now.reading();
        let c = choose(q, &r, &Before::default());
        if matches!(c, Choice::One(_) | Choice::Ask(_)) {
            return Some((now, r, c));
        }
        let here = at()?;
        if here >= 99.9 || here == last {
            break;
        }
        last = here;
        p.scroll(ScrollAmount::NoAmount, ScrollAmount::LargeIncrement).ok()?;
    }
    let _ = p.set_scroll_percent(-1.0, begin);
    None
}
