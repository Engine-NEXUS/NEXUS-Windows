//! The Windows side of a larger task: reads the window in front as a list of named controls, does one step in it, and
//! says when the owner stopped it.
//!
//! - One call to UI Automation brings the whole window (names, states, values), so a look costs little and all of it is
//!   from the same moment. `read` turns that tree into the short list the loop works with; it is pure and tested
//!   without Windows.
//! - A step goes to a named control and never to a point the model gave. Right before the first input the window must
//!   be in front and the control must still have its name.
//! - Everything sent carries NEXUS's tag, so `ghost_guard` can tell it from the owner's own hand.
//! - Text is read back only after the last key has arrived: the new Notepad loses letters that come while it is read.

use crate::task_loop::{Control, Role};

/// One element of the window, as UI Automation says it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Node {
    pub id: u64,
    pub kind: Kind,
    pub name: String,
    /// The text of a box. `None` when it cannot be read.
    pub value: Option<String>,
    pub on: Option<bool>,
    pub enabled: bool,
    pub read_only: bool,
    pub secure: bool,
    pub focused: bool,
    /// Not on the screen: scrolled away or folded in.
    pub hidden: bool,
    /// Higher than one line of text.
    pub tall: bool,
    pub children: Vec<Node>,
}

/// The kinds of UI Automation that matter here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Kind {
    Button,
    Link,
    Menu,
    Tab,
    Check,
    Choice,
    Edit,
    /// An editor, or a whole web page.
    Document,
    /// A row of a list, a table or a tree.
    Row,
    Text,
    Group,
    TitleBar,
    ScrollBar,
    #[default]
    Other,
}

/// More than this is not listed; the loop is told that something is missing.
const MOST_CONTROLS: usize = 400;
const MOST_TEXTS: usize = 120;
const LONGEST: usize = 4_000;

#[derive(Debug, Default)]
pub(crate) struct Read {
    pub controls: Vec<Control>,
    pub texts: Vec<String>,
    pub cut: bool,
}

/// The controls and texts that can be seen, in reading order.
pub(crate) fn read(root: &Node) -> Read {
    let mut out = Read::default();
    walk(root, &mut Around::default(), &mut out);
    out
}

/// What stands around an element.
#[derive(Default, Clone)]
struct Around {
    /// The row or the group it is in.
    group: String,
    /// The text just before it: the caption of a box without a name.
    caption: String,
}

fn cell(name: &str) -> bool {
    let letters = name.chars().take_while(char::is_ascii_uppercase).count();
    (1..=3).contains(&letters) && name.len() > letters && name[letters..].chars().all(|c| c.is_ascii_digit())
}

fn role(n: &Node) -> Option<Role> {
    Some(match n.kind {
        // The switches of the Settings app are buttons that can be on or off.
        Kind::Button if n.on.is_some() => Role::Check,
        Kind::Button | Kind::Choice => Role::Button,
        Kind::Link => Role::Link,
        Kind::Menu => Role::Menu,
        Kind::Tab => Role::Tab,
        Kind::Check => Role::Check,
        Kind::Edit if n.tall => Role::Document,
        Kind::Edit => Role::Edit,
        // A web page is a document too, but nobody types into it.
        Kind::Document if !n.read_only && n.value.is_some() => Role::Document,
        Kind::Row if n.value.is_some() && cell(&n.name) => Role::Cell,
        Kind::Row => Role::Item,
        _ => return None,
    })
}

/// The columns of a row in Explorer: boxes that only repeat its name or that nobody can type into. They are one thing
/// with the row, not controls of their own: "Text Document, 1 KB".
fn columns(row: &Node, name: &str) -> Option<String> {
    let says = |n: &Node| one_line(n.value.as_deref().filter(|v| !v.is_empty()).unwrap_or(""));
    let plain = |n: &Node| match n.kind {
        Kind::Edit => !n.enabled || n.read_only || says(n) == name,
        Kind::Other | Kind::Text => n.children.is_empty(),
        _ => false,
    };
    if !row.children.iter().any(|c| c.kind == Kind::Edit) || !row.children.iter().all(plain) {
        return None;
    }
    let all: Vec<String> = row.children.iter().filter(|c| c.kind == Kind::Edit && !c.hidden).map(says).filter(|s| !s.is_empty() && s != name).collect();
    Some(all.join(", "))
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn walk(n: &Node, around: &mut Around, out: &mut Read) {
    match n.kind {
        // "Line up", "Page down": the loop scrolls by itself.
        Kind::ScrollBar => return,
        Kind::Text => {
            let text = one_line(n.value.as_deref().filter(|v| !v.is_empty()).unwrap_or(&n.name));
            if n.hidden || text.is_empty() {
                return;
            }
            around.caption.clone_from(&text);
            if text != around.group && out.texts.last() != Some(&text) {
                if out.texts.len() < MOST_TEXTS {
                    out.texts.push(text.chars().take(LONGEST).collect());
                } else {
                    out.cut = true;
                }
            }
            return;
        }
        _ => {}
    }
    let name = one_line(&n.name);
    let columns = if n.kind == Kind::Row && !n.hidden { columns(n, &name) } else { None };
    let role = role(n).filter(|_| !(n.kind == Kind::Row && name.is_empty()));
    if let Some(role) = role {
        if n.hidden {
            // Scrolled away. What is folded into it is no closer.
            out.cut |= !name.is_empty();
            return;
        }
        // A box without a name goes by the text in front of it.
        let near = if name.is_empty() && role.takes_text() && !around.caption.is_empty() {
            around.caption.clone()
        } else if around.group == name {
            String::new()
        } else {
            around.group.clone()
        };
        if out.controls.len() >= MOST_CONTROLS {
            out.cut = true;
            return;
        }
        if !(name.is_empty() && near.is_empty() && !role.takes_text()) {
            out.controls.push(Control {
                id: n.id,
                role,
                name: name.clone(),
                near,
                value: if n.secure {
                    None
                } else if role == Role::Item {
                    columns.clone().or_else(|| n.value.as_deref().map(one_line)).filter(|v| !v.is_empty() && *v != name)
                } else {
                    n.value.as_ref().map(|v| v.chars().take(LONGEST).collect())
                },
                on: n.on,
                enabled: n.enabled && !(role.takes_text() && n.read_only),
                secure: n.secure,
                focused: n.focused,
            });
        }
        if columns.is_some() {
            return;
        }
        // The lines of an editor and the picture on a button are part of it.
        if role != Role::Item && n.kind != Kind::Choice {
            around.caption.clear();
            return;
        }
    }
    if n.hidden && n.kind != Kind::Other && n.kind != Kind::Group {
        return;
    }
    let mut inside = around.clone();
    if matches!(n.kind, Kind::Row | Kind::Group) && !name.is_empty() {
        inside.group = name;
    }
    for child in &n.children {
        if n.kind == Kind::TitleBar && ["minimize", "minimise", "maximize", "maximise", "restore", "system"].iter().any(|w| child.name.to_lowercase().starts_with(w)) {
            continue;
        }
        walk(child, &mut inside, out);
    }
    around.caption = inside.caption;
}

/// What people call the program behind this file. `title` helps where one file hosts many programs.
pub(crate) fn program(exe: &str, title: &str) -> String {
    const NAMES: &[(&str, &str)] = &[
        ("explorer", "File Explorer"),
        ("systemsettings", "Settings"),
        ("msedge", "Microsoft Edge"),
        ("chrome", "Google Chrome"),
        ("calc", "Calculator"),
        ("win32calc", "Calculator"),
        ("calculatorapp", "Calculator"),
        ("mspaint", "Paint"),
        ("winword", "Word"),
        ("powerpnt", "PowerPoint"),
        ("onenote", "OneNote"),
        ("olk", "Outlook"),
        ("ms-teams", "Microsoft Teams"),
        ("whatsapp.root", "WhatsApp"),
        ("code", "Visual Studio Code"),
        ("cmd", "Command Prompt"),
        ("windowsterminal", "Terminal"),
        ("taskmgr", "Task Manager"),
        ("photos", "Photos"),
    ];
    let stem = exe.to_lowercase();
    let stem = stem.strip_suffix(".exe").unwrap_or(&stem);
    // The empty desktop and the taskbar belong to Explorer too, but no folder is open there.
    if stem == "explorer" && matches!(title.trim(), "" | "Program Manager") {
        return "Desktop".into();
    }
    if let Some((_, name)) = NAMES.iter().find(|(s, _)| *s == stem) {
        return name.to_string();
    }
    if matches!(stem, "applicationframehost" | "msedgewebview2") {
        let last = title.rsplit(" - ").next().unwrap_or(title).trim();
        return if last.is_empty() { "Windows".into() } else { last.into() };
    }
    let mut letters = stem.chars();
    letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// The keys the model may name (`task_loop::KEYS`), as `shortcuts::keys` writes them. Pure.
pub(crate) fn chord(key: &str) -> String {
    key.split('+')
        .map(|k| match k {
            "escape" => "Esc".to_string(),
            "pageup" => "PageUp".into(),
            "pagedown" => "PageDown".into(),
            k => {
                let mut c = k.chars();
                c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Text in pieces that are typed without a look at the owner's hand in between. Pure.
pub(crate) fn pieces(text: &str) -> Vec<String> {
    const PIECE: usize = 16;
    if crate::live::commands::keyboard::by_paste(text) {
        return vec![text.to_string()]; // one paste: all or nothing
    }
    text.chars().collect::<Vec<_>>().chunks(PIECE).map(|c| c.iter().collect()).collect()
}

#[cfg(windows)]
pub(crate) use on_windows::{open_windows, Screen, Tools};

#[cfg(windows)]
mod on_windows {
    use super::{chord, pieces, program, read, Kind, Node};
    use crate::desktop_native::{check_identity, foreground, ui_automation, window_identity};
    use crate::desktop_control::WindowIdentity;
    use crate::task_loop::{Act, Blocked, Desktop, FileJob, FileReply, Halt, Risk, Role, View, Window};
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};
    use std::time::{Duration, Instant};
    use uiautomation::controls::ControlType;
    use uiautomation::patterns::{UIExpandCollapsePattern, UIInvokePattern, UIScrollPattern, UISelectionItemPattern, UITextPattern, UITogglePattern};
    use uiautomation::types::{ExpandCollapseState, Handle, ScrollAmount, TreeScope, UIProperty};
    use uiautomation::core::UICacheRequest;
    use uiautomation::{UIAutomation, UIElement};
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow,
        IsIconic, IsWindow, IsWindowVisible, GW_HWNDNEXT, GW_OWNER,
    };

    /// The last keys may still be on their way when the sending call returns (`desktop_native::SETTLE`).
    const SETTLE: Duration = Duration::from_millis(150);
    const SLICE: Duration = Duration::from_millis(20);
    /// Between two programs no window is in front for a moment.
    const NO_WINDOW: Duration = Duration::from_millis(1_500);
    const MOST_NODES: usize = 6_000;
    /// One line of text is lower than this on a screen without scaling.
    const ONE_LINE_PX: f64 = 48.0;

    /// What the desktop needs from the rest of NEXUS.
    pub(crate) struct Tools {
        /// Open a program or bring it to the front.
        pub open: Box<dyn Fn(&str) -> Result<(), String> + Send>,
        /// What pressing something with this name costs, in all languages NEXUS knows (`needs_yes`).
        pub costs: Box<dyn Fn(&str) -> Option<Risk> + Send>,
        pub halted: Box<dyn Fn() -> Option<Halt> + Send>,
        /// Files themselves (`task_files`).
        pub files: Box<dyn Fn(&FileJob, bool) -> FileReply + Send>,
    }

    pub(crate) struct Screen {
        automation: UIAutomation,
        request: UICacheRequest,
        tools: Tools,
        began: Instant,
        /// The elements of the last look at the window in front.
        elements: HashMap<u64, UIElement>,
        /// Which program a window number belonged to: Windows gives a number out again.
        known: HashMap<u64, WindowIdentity>,
    }

    /// The windows of other programs, the topmost first. Private ones are left out.
    pub(crate) fn open_windows() -> Vec<Window> {
        let own = std::process::id();
        crate::window_tile::list_top_windows()
            .into_iter()
            .filter(|w| w.pid != own && !crate::screen_context::is_sensitive(&w.exe, &w.title, None))
            .map(|w| {
                let pid = owner_pid(HWND(w.hwnd), w.pid);
                let exe = if pid == w.pid { w.exe } else { "applicationframehost.exe".into() };
                Window { id: w.hwnd as u64, pid, app: program(&exe, &w.title), title: w.title }
            })
            .collect()
    }

    const WANTED: &[UIProperty] = &[
        UIProperty::Name,
        UIProperty::ControlType,
        UIProperty::LocalizedControlType,
        UIProperty::IsEnabled,
        UIProperty::IsOffscreen,
        UIProperty::IsPassword,
        UIProperty::HasKeyboardFocus,
        UIProperty::BoundingRectangle,
        UIProperty::FrameworkId,
        UIProperty::IsValuePatternAvailable,
        UIProperty::ValueValue,
        UIProperty::ValueIsReadOnly,
        UIProperty::IsTogglePatternAvailable,
        UIProperty::ToggleToggleState,
        UIProperty::IsSelectionItemPatternAvailable,
        UIProperty::SelectionItemIsSelected,
        UIProperty::IsTextPatternAvailable,
    ];

    fn yes(e: &UIElement, p: UIProperty) -> bool {
        e.get_cached_property_value(p).ok().and_then(|v| TryInto::<bool>::try_into(v).ok()).unwrap_or(false)
    }

    fn text(e: &UIElement, p: UIProperty) -> String {
        e.get_cached_property_value(p).ok().and_then(|v| v.get_string().ok()).unwrap_or_default()
    }

    fn id_of(e: &UIElement) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        e.get_runtime_id().unwrap_or_default().hash(&mut h);
        h.finish()
    }

    fn kind_of(t: ControlType) -> Kind {
        match t {
            ControlType::Button | ControlType::SplitButton => Kind::Button,
            ControlType::Hyperlink => Kind::Link,
            ControlType::MenuItem => Kind::Menu,
            ControlType::TabItem => Kind::Tab,
            ControlType::CheckBox | ControlType::RadioButton => Kind::Check,
            ControlType::ComboBox => Kind::Choice,
            ControlType::Edit => Kind::Edit,
            ControlType::Document => Kind::Document,
            ControlType::ListItem | ControlType::DataItem | ControlType::TreeItem => Kind::Row,
            ControlType::Text => Kind::Text,
            ControlType::Group => Kind::Group,
            ControlType::TitleBar => Kind::TitleBar,
            ControlType::ScrollBar => Kind::ScrollBar,
            _ => Kind::Other,
        }
    }

    fn title_of(hwnd: HWND) -> String {
        let mut buf = [0u16; 1024];
        let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
        // Edge writes its own name with an invisible space in it.
        String::from_utf16_lossy(&buf[..n.max(0) as usize]).replace('\u{200b}', "")
    }

    fn class_of(hwnd: HWND) -> String {
        let mut buf = [0u16; 128];
        let n = unsafe { GetClassNameW(hwnd, &mut buf) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    /// Store apps all sit in windows of one host program; the program itself is one level down.
    fn owner_pid(hwnd: HWND, pid: u32) -> u32 {
        unsafe extern "system" fn find(child: HWND, out: LPARAM) -> BOOL {
            // SAFETY: `out` points at the variable below, which outlives the enumeration.
            let out = unsafe { &mut *(out.0 as *mut u32) };
            if class_of(child) == "Windows.UI.Core.CoreWindow" {
                unsafe { GetWindowThreadProcessId(child, out) };
                return BOOL(0);
            }
            BOOL(1)
        }
        if class_of(hwnd) != "ApplicationFrameWindow" {
            return pid;
        }
        let mut inner = 0u32;
        unsafe {
            let _ = EnumChildWindows(hwnd, Some(find), LPARAM(std::ptr::addr_of_mut!(inner) as isize));
        }
        if inner == 0 { pid } else { inner }
    }

    /// Hidden by Windows although it says it is visible: a Store app that was closed.
    fn cloaked(hwnd: HWND) -> bool {
        let mut cloaked = 0u32;
        unsafe {
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        }
        cloaked != 0
    }

    fn shown(hwnd: HWND) -> bool {
        let visible = unsafe { IsWindow(hwnd).as_bool() && IsWindowVisible(hwnd).as_bool() };
        visible && !cloaked(hwnd)
    }

    /// The window the owner sees in front. NEXUS's own windows (the orb, a question) lie on top and are looked through.
    fn front() -> Option<WindowIdentity> {
        let own = std::process::id();
        let mut hwnd = unsafe { GetForegroundWindow() };
        for _ in 0..200 {
            if hwnd.0 == 0 {
                return None;
            }
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid != own && shown(hwnd) && !unsafe { IsIconic(hwnd) }.as_bool() {
                return window_identity(hwnd.0);
            }
            hwnd = unsafe { GetWindow(hwnd, GW_HWNDNEXT) };
        }
        None
    }

    impl Screen {
        pub(crate) fn new(tools: Tools) -> Result<Self, String> {
            let automation = ui_automation().map_err(|e| e.to_string())?;
            let request = automation.create_cache_request().map_err(|e| e.to_string())?;
            for p in WANTED {
                request.add_property(*p).map_err(|e| e.to_string())?;
            }
            request.set_tree_scope(TreeScope::Subtree).map_err(|e| e.to_string())?;
            Ok(Self { automation, request, tools, began: Instant::now(), elements: HashMap::new(), known: HashMap::new() })
        }

        fn node(&self, e: &UIElement, scale: f64, left: &mut usize, keep: &mut HashMap<u64, UIElement>) -> Node {
            let kind = match e.get_cached_control_type() {
                // A question inside a web page: its "Delete" is not the one beside the file.
                Ok(ControlType::Window) => Kind::Group,
                Ok(ControlType::Pane) if text(e, UIProperty::LocalizedControlType).to_lowercase().contains("dialog") => Kind::Group,
                t => t.map(kind_of).unwrap_or_default(),
            };
            let secure = e.is_cached_password().unwrap_or(false);
            let has_value = yes(e, UIProperty::IsValuePatternAvailable);
            let hidden = e.is_cached_offscreen().unwrap_or(false);
            let web = ["Chrome", "Gecko"].contains(&text(e, UIProperty::FrameworkId).as_str());
            let mut read_only = has_value && yes(e, UIProperty::ValueIsReadOnly);
            let children = e.get_cached_children().unwrap_or_default();
            let mut value = (has_value && !secure).then(|| text(e, UIProperty::ValueValue));
            if kind == Kind::Document {
                if web {
                    read_only = true; // the page itself
                } else if !has_value && !secure && !hidden && yes(e, UIProperty::IsTextPatternAvailable) {
                    value = e.get_pattern::<UITextPattern>().and_then(|p| p.get_document_range()).and_then(|r| r.get_text(65_537)).ok();
                }
            }
            // Editors end their text with a line of their own.
            let value = value.map(|v| v.replace("\r\n", "\n").replace('\r', "\n").trim_end_matches('\n').to_string());
            let on = if yes(e, UIProperty::IsTogglePatternAvailable) {
                match e.get_cached_property_value(UIProperty::ToggleToggleState).ok().and_then(|v| TryInto::<i32>::try_into(v).ok()) {
                    Some(0) => Some(false),
                    Some(1) => Some(true),
                    _ => None,
                }
            } else if matches!(e.get_cached_control_type(), Ok(ControlType::TreeItem)) {
                // The folder that is open, in the tree beside the files. It is not what "delete" would delete.
                None
            } else if matches!(kind, Kind::Check | Kind::Row | Kind::Tab) && yes(e, UIProperty::IsSelectionItemPatternAvailable) {
                Some(yes(e, UIProperty::SelectionItemIsSelected))
            } else {
                None
            };
            let id = id_of(e);
            if !matches!(kind, Kind::Text | Kind::Group | Kind::Other) {
                keep.insert(id, e.clone());
            }
            let mut n = Node {
                id,
                kind,
                name: e.get_cached_name().unwrap_or_default(),
                value,
                on,
                enabled: e.is_cached_enabled().unwrap_or(false),
                read_only,
                secure,
                focused: e.has_cached_keyboard_focus().unwrap_or(false),
                hidden,
                tall: e.get_cached_bounding_rectangle().is_ok_and(|r| f64::from(r.get_height()) > ONE_LINE_PX * scale),
                children: vec![],
            };
            for c in children {
                if *left == 0 {
                    break;
                }
                *left -= 1;
                n.children.push(self.node(&c, scale, left, keep));
            }
            n
        }

        fn view(&mut self, w: &WindowIdentity, keep: bool) -> Result<View, String> {
            check_identity(w)?;
            let hwnd = HWND(w.hwnd);
            if crate::screen_context::is_sensitive(&w.exe, &title_of(hwnd), None) {
                return Err("this window is private".into());
            }
            let root = self.automation.element_from_handle_build_cache(Handle::from(w.hwnd), &self.request).map_err(|e| e.to_string())?;
            let scale = f64::from(unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) }.max(96)) / 96.0;
            let mut left = MOST_NODES;
            let mut elements = HashMap::new();
            let tree = self.node(&root, scale, &mut left, &mut elements);
            let seen = read(&tree);
            if keep {
                self.elements = elements;
            }
            let title = title_of(hwnd);
            let pid = owner_pid(hwnd, w.pid);
            let exe = if pid == w.pid { w.exe.clone() } else { "applicationframehost.exe".into() };
            self.known.insert(w.hwnd as u64, w.clone());
            Ok(View {
                window: Window { id: w.hwnd as u64, pid, app: program(&exe, &title), title },
                busy: unsafe { IsHungAppWindow(hwnd) }.as_bool() || (seen.controls.iter().all(|c| c.role == Role::Button) && seen.controls.len() < 2 && seen.texts.is_empty()),
                controls: seen.controls,
                texts: seen.texts,
                cut: seen.cut || left == 0,
                dialog: unsafe { GetWindow(hwnd, GW_OWNER) }.0 != 0,
            })
        }

        /// The window must be in front now. If one of NEXUS's own lies on top, it is brought back first.
        fn in_front(&self, window: &Window) -> Result<WindowIdentity, Blocked> {
            let known = self.known.get(&window.id).cloned().ok_or(Blocked::Moved)?;
            check_identity(&known).map_err(|_| Blocked::Moved)?;
            if foreground().as_ref() == Some(&known) {
                return Ok(known);
            }
            if front().as_ref() == Some(&known) && crate::live::commands::window::focus_window(HWND(known.hwnd)) && foreground().as_ref() == Some(&known) {
                return Ok(known);
            }
            Err(Blocked::Moved)
        }

        /// The control, if it is still the one that was shown.
        fn element(&self, id: u64) -> Result<UIElement, Blocked> {
            let e = self.elements.get(&id).cloned().ok_or(Blocked::Moved)?;
            let same = e.get_name().is_ok_and(|n| Some(n) == e.get_cached_name().ok());
            if !same || !e.is_enabled().unwrap_or(false) {
                return Err(Blocked::Moved);
            }
            Ok(e)
        }

        fn stopped(&self) -> Result<(), Blocked> {
            if (self.tools.halted)().is_some() { Err(Blocked::Halted) } else { Ok(()) }
        }

        fn click_point(&self, e: &UIElement, window: &WindowIdentity) -> Result<(), Blocked> {
            let point = e.get_clickable_point().ok().flatten().map(|p| (p.get_x(), p.get_y())).or_else(|| {
                let r = e.get_bounding_rectangle().ok()?;
                (r.get_width() > 0 && r.get_height() > 0).then(|| (r.get_left() + r.get_width() / 2, r.get_top() + r.get_height() / 2))
            });
            let Some((x, y)) = point else { return Err(Blocked::Failed("it has no place on the screen".into())) };
            let want = e.get_runtime_id().map_err(|_| Blocked::Moved)?;
            let halted = || (self.tools.halted)().is_some();
            let covered = std::cell::Cell::new(false);
            let sure = || {
                if foreground().as_ref() != Some(window) {
                    return Err("the window changed".to_string());
                }
                // What lies under the pointer must be the control or a part of it.
                let walker = self.automation.get_raw_view_walker().map_err(|e| e.to_string())?;
                let mut hit = self.automation.element_from_point(uiautomation::types::Point::new(x, y)).ok();
                for _ in 0..8 {
                    let Some(h) = hit else { break };
                    if h.get_runtime_id().is_ok_and(|id| id == want) {
                        return Ok(());
                    }
                    hit = walker.get_parent(&h).ok();
                }
                covered.set(true);
                Err("something covers it".to_string())
            };
            crate::live::commands::mouse::click_at_checked(x, y, halted, sure).map_err(|why| {
                if (self.tools.halted)().is_some() {
                    Blocked::Halted
                } else if covered.get() {
                    Blocked::Failed(why)
                } else {
                    Blocked::Moved
                }
            })
        }

        fn click(&self, id: u64, window: &WindowIdentity) -> Result<(), Blocked> {
            let e = self.element(id)?;
            let kind = e.get_cached_control_type().map(kind_of).unwrap_or_default();
            let classic = text(&e, UIProperty::FrameworkId) == "Win32";
            let failed = |e: uiautomation::Error| Blocked::Failed(e.to_string());
            if e.is_offscreen().unwrap_or(false) {
                return Err(Blocked::Moved);
            }
            match kind {
                Kind::Edit | Kind::Document => {
                    if e.set_focus().is_ok() && e.has_keyboard_focus().unwrap_or(false) {
                        return Ok(());
                    }
                }
                // The classic programs answer an "invoke" only when the question it opened is closed again.
                _ if classic => {}
                Kind::Choice => {
                    if let Ok(p) = e.get_pattern::<UIExpandCollapsePattern>() {
                        return p.expand().map_err(failed);
                    }
                }
                Kind::Row | Kind::Tab => {
                    if let Ok(p) = e.get_pattern::<UISelectionItemPattern>() {
                        return p.select().map_err(failed);
                    }
                }
                Kind::Menu if e.get_pattern::<UIExpandCollapsePattern>().and_then(|p| p.get_state()).is_ok_and(|s| s == ExpandCollapseState::Collapsed) => {
                    return e.get_pattern::<UIExpandCollapsePattern>().and_then(|p| p.expand()).map_err(failed);
                }
                _ => {
                    if let Ok(p) = e.get_pattern::<UITogglePattern>() {
                        return p.toggle().map_err(failed);
                    }
                    if let Ok(p) = e.get_pattern::<UISelectionItemPattern>() {
                        return p.select().map_err(failed);
                    }
                    if let Ok(p) = e.get_pattern::<UIInvokePattern>() {
                        return p.invoke().map_err(failed);
                    }
                }
            }
            self.click_point(&e, window)
        }

        fn press(&self, key: &str) -> Result<(), Blocked> {
            let chord = crate::shortcuts::keys::parse_chord(&chord(key)).map_err(Blocked::Failed)?;
            crate::shortcuts::exec::send_events(&crate::shortcuts::keys::key_events(&chord)).map_err(Blocked::Failed)
        }

        fn write(&self, id: u64, new: &str, window: &WindowIdentity) -> Result<(), Blocked> {
            let e = self.element(id)?;
            if e.is_password().unwrap_or(true) {
                return Err(Blocked::Failed("it is a password".into()));
            }
            self.click(id, window)?;
            std::thread::sleep(SLICE);
            let mut in_it = e.has_keyboard_focus().unwrap_or(false);
            if !in_it {
                // Some boxes hand the cursor on to a part of themselves; a real click tells them apart from the rest.
                self.click_point(&e, window)?;
                std::thread::sleep(SETTLE);
                in_it = e.has_keyboard_focus().unwrap_or(false) || self.holds_focus(&e);
            }
            if !in_it {
                return Err(Blocked::Failed("the cursor does not go into it".into()));
            }
            let adds = e.get_cached_control_type().is_ok_and(|t| {
                let tall = e.get_cached_bounding_rectangle().is_ok_and(|r| {
                    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(HWND(window.hwnd)) }.max(96);
                    f64::from(r.get_height()) > ONE_LINE_PX * f64::from(dpi) / 96.0
                });
                t == ControlType::Document || (t == ControlType::Edit && tall)
            });
            let ready = || {
                self.stopped()?;
                if foreground().as_ref() == Some(window) { Ok(()) } else { Err(Blocked::Moved) }
            };
            ready()?;
            self.press(if adds { "ctrl+end" } else { "ctrl+a" })?;
            if new.is_empty() && !adds {
                ready()?;
                self.press("delete")?;
            }
            let mut begun = false;
            for piece in pieces(new) {
                // Once letters have arrived, a window in between is no "nothing was sent".
                ready().map_err(|b| if begun && b == Blocked::Moved { Blocked::Failed("another window came up while I was typing".into()) } else { b })?;
                crate::live::commands::keyboard::type_text(&piece).map_err(Blocked::Failed)?;
                begun = true;
            }
            std::thread::sleep(SETTLE);
            Ok(())
        }

        /// Is the cursor in a part of this element?
        fn holds_focus(&self, e: &UIElement) -> bool {
            let (Ok(want), Ok(walker), Ok(mut at)) = (e.get_runtime_id(), self.automation.get_raw_view_walker(), self.automation.get_focused_element()) else { return false };
            for _ in 0..6 {
                if at.get_runtime_id().is_ok_and(|id| id == want) {
                    return true;
                }
                match walker.get_parent(&at) {
                    Ok(p) => at = p,
                    Err(_) => return false,
                }
            }
            false
        }

        fn scroll(&self, down: bool, window: &WindowIdentity) -> Result<(), Blocked> {
            let root = self.automation.element_from_handle(Handle::from(window.hwnd)).map_err(|e| Blocked::Failed(e.to_string()))?;
            let all = self
                .automation
                .create_property_condition(UIProperty::ScrollVerticallyScrollable, true.into(), None)
                .and_then(|c| root.find_all(TreeScope::Subtree, &c))
                .unwrap_or_default();
            // The largest part of the window that can be scrolled.
            let area = |e: &UIElement| e.get_bounding_rectangle().map(|r| i64::from(r.get_width()) * i64::from(r.get_height())).unwrap_or(0);
            let biggest = all.into_iter().filter(|e| !e.is_offscreen().unwrap_or(true)).max_by_key(area);
            if let Some(p) = biggest.and_then(|e| e.get_pattern::<UIScrollPattern>().ok()) {
                let by = if down { ScrollAmount::LargeIncrement } else { ScrollAmount::LargeDecrement };
                if p.scroll(ScrollAmount::NoAmount, by).is_ok() {
                    return Ok(());
                }
            }
            self.press(if down { "pagedown" } else { "pageup" })
        }
    }

    impl Desktop for Screen {
        fn folder(&self, name: &str) -> Option<String> {
            let path = match name {
                "desktop" => dirs_next::desktop_dir(),
                "documents" => dirs_next::document_dir(),
                "downloads" => dirs_next::download_dir(),
                "pictures" => dirs_next::picture_dir(),
                "music" => dirs_next::audio_dir(),
                "videos" => dirs_next::video_dir(),
                _ => None,
            };
            path.map(|p| p.to_string_lossy().into_owned())
        }
        fn look(&mut self) -> Result<View, String> {
            let begun = Instant::now();
            let mut why = "no window is in front".to_string();
            while begun.elapsed() < NO_WINDOW {
                if let Some(w) = front() {
                    match self.view(&w, true) {
                        Ok(v) => return Ok(v),
                        // It went away while it was read.
                        Err(e) if !shown(HWND(w.hwnd)) => why = e,
                        Err(e) => return Err(e),
                    }
                }
                std::thread::sleep(SLICE);
            }
            Err(why)
        }

        fn look_at(&mut self, window: u64) -> Result<Option<View>, String> {
            let hwnd = HWND(window as isize);
            if !shown(hwnd) {
                return Ok(None);
            }
            let Some(now) = window_identity(hwnd.0) else { return Err("it cannot be read".into()) };
            if self.known.get(&window).is_some_and(|k| *k != now) {
                return Ok(None); // the number belongs to another window now
            }
            if unsafe { IsIconic(hwnd) }.as_bool() {
                return Err("it is minimised".into());
            }
            self.view(&now, false).map(Some)
        }

        fn windows(&self) -> Vec<Window> {
            open_windows()
        }

        fn act(&mut self, window: &Window, act: &Act) -> Result<(), Blocked> {
            self.stopped()?;
            if let Act::Open { app } = act {
                return (self.tools.open)(app).map_err(Blocked::Failed);
            }
            let w = self.in_front(window)?;
            match act {
                Act::Click { control } => self.click(*control, &w),
                Act::Type { control, text } => self.write(*control, text, &w),
                Act::Key { key } => {
                    self.press(key)?;
                    std::thread::sleep(SLICE);
                    Ok(())
                }
                Act::Scroll { down } => self.scroll(*down, &w),
                Act::Open { .. } | Act::Wait { .. } => Ok(()),
            }
        }

        fn files(&mut self, job: &FileJob, sure: bool) -> FileReply {
            (self.tools.files)(job, sure)
        }

        fn file_there(&self, path: &str) -> Option<bool> {
            crate::task_files::there(path)
        }

        fn costs(&self, name: &str) -> Option<Risk> {
            (self.tools.costs)(name)
        }

        fn pause(&mut self, ms: u64) {
            let until = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < until && self.halted().is_none() {
                std::thread::sleep(SLICE.min(until.saturating_duration_since(Instant::now())));
            }
        }

        fn now_ms(&self) -> u64 {
            self.began.elapsed().as_millis() as u64
        }

        fn halted(&self) -> Option<Halt> {
            (self.tools.halted)()
        }
    }
}

#[cfg(all(test, windows))]
mod real;

#[cfg(test)]
mod tests {
    use super::*;

    fn node(kind: Kind, name: &str) -> Node {
        Node { kind, name: name.into(), enabled: true, id: name.len() as u64, ..Node::default() }
    }

    fn with(mut n: Node, children: Vec<Node>) -> Node {
        n.children = children;
        n
    }

    fn boxed(name: &str, value: &str) -> Node {
        Node { value: Some(value.into()), ..node(Kind::Edit, name) }
    }

    fn found<'a>(r: &'a Read, name: &str) -> &'a Control {
        r.controls.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("{name} in {:?}", r.controls))
    }

    #[test]
    fn a_button_in_a_row_says_which_row() {
        let tree = with(node(Kind::Other, "Files"), vec![
            with(node(Kind::Row, "old.txt"), vec![node(Kind::Text, "old.txt"), node(Kind::Button, "Delete")]),
            with(node(Kind::Row, "new.txt"), vec![node(Kind::Text, "new.txt"), node(Kind::Button, "Delete")]),
        ]);
        let r = read(&tree);
        assert_eq!(r.controls.iter().map(Control::label).collect::<Vec<_>>(), ["old.txt", "old.txt Delete", "new.txt", "new.txt Delete"]);
        assert!(r.texts.is_empty(), "the name of the row is not said twice: {:?}", r.texts);
    }

    #[test]
    fn a_box_without_a_name_goes_by_the_text_before_it() {
        let tree = with(node(Kind::Other, ""), vec![node(Kind::Text, "First name"), boxed("", "Ann"), node(Kind::Text, "Last name"), boxed("", "")]);
        let r = read(&tree);
        assert_eq!(r.controls.iter().map(|c| (c.near.as_str(), c.value.as_deref())).collect::<Vec<_>>(), [("First name", Some("Ann")), ("Last name", Some(""))]);
    }

    #[test]
    fn a_switch_that_calls_itself_a_button_is_a_switch() {
        let on = Node { on: Some(true), ..node(Kind::Button, "Bluetooth") };
        let r = read(&with(node(Kind::Other, ""), vec![on, node(Kind::Button, "Apply")]));
        assert_eq!((found(&r, "Bluetooth").role, found(&r, "Bluetooth").on), (Role::Check, Some(true)));
        assert_eq!(found(&r, "Apply").role, Role::Button);
    }

    #[test]
    fn a_password_is_never_read() {
        let secret = Node { secure: true, ..boxed("Password", "hunter2") };
        let r = read(&with(node(Kind::Other, ""), vec![secret]));
        assert_eq!((found(&r, "Password").value.as_deref(), found(&r, "Password").secure), (None, true));
    }

    #[test]
    fn what_is_scrolled_away_is_not_listed_but_said() {
        let away = Node { hidden: true, ..node(Kind::Row, "z.txt") };
        let r = read(&with(node(Kind::Other, ""), vec![node(Kind::Row, "a.txt"), away]));
        assert_eq!(r.controls.len(), 1);
        assert!(r.cut);
        assert!(!read(&with(node(Kind::Other, ""), vec![node(Kind::Row, "a.txt")])).cut);
    }

    #[test]
    fn a_web_page_is_no_box_and_what_is_on_it_is_read() {
        let page = Node { value: Some("http://localhost/".into()), read_only: true, ..node(Kind::Document, "Order") };
        let area = Node { tall: true, ..boxed("Message", "") };
        let r = read(&with(page, vec![node(Kind::Text, "Total 12.50"), boxed("City", ""), area]));
        assert_eq!(r.controls.iter().map(|c| (c.name.as_str(), c.role)).collect::<Vec<_>>(), [("City", Role::Edit), ("Message", Role::Document)]);
        assert_eq!(r.texts, ["Total 12.50"]);
    }

    #[test]
    fn a_box_that_cannot_be_written_to_is_not_enabled() {
        let shown = Node { read_only: true, ..boxed("Address", "Main Street") };
        assert!(!found(&read(&with(node(Kind::Other, ""), vec![shown])), "Address").enabled);
    }

    #[test]
    fn scroll_bars_and_window_buttons_are_left_out_but_close_stays() {
        let bar = with(node(Kind::ScrollBar, "Vertical"), vec![node(Kind::Button, "Line up")]);
        let top = with(node(Kind::TitleBar, ""), vec![node(Kind::Button, "Minimize"), node(Kind::Button, "Maximize"), node(Kind::Button, "Close")]);
        let r = read(&with(node(Kind::Other, "Notepad"), vec![top, bar]));
        assert_eq!(r.controls.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Close"]);
    }

    #[test]
    fn a_huge_window_is_cut_and_says_so() {
        let rows = (0..900).map(|i| node(Kind::Row, &format!("row {i}"))).collect();
        let r = read(&with(node(Kind::Other, ""), rows));
        assert_eq!((r.controls.len(), r.cut), (MOST_CONTROLS, true));
    }

    #[test]
    fn a_cell_of_a_sheet_is_a_box_and_a_row_is_not() {
        let cells = vec![Node { value: Some("12".into()), ..node(Kind::Row, "B4") }, node(Kind::Row, "Budget.xlsx")];
        let r = read(&with(node(Kind::Other, ""), cells));
        assert_eq!((found(&r, "B4").role, found(&r, "Budget.xlsx").role), (Role::Cell, Role::Item));
    }

    #[test]
    fn programs_go_by_the_name_people_use() {
        assert_eq!(program("NOTEPAD.EXE", "x"), "Notepad");
        assert_eq!(program("explorer.exe", "Documents"), "File Explorer");
        assert_eq!(program("explorer.exe", "Program Manager"), "Desktop", "nobody opened Explorer yet");
        assert_eq!(program("ApplicationFrameHost.exe", "Calculator"), "Calculator");
        assert_eq!(program("winword.exe", "plan.docx - Word"), "Word");
    }

    #[test]
    fn every_key_the_model_may_name_can_be_pressed() {
        for key in crate::task_loop::KEYS {
            assert!(crate::shortcuts::keys::parse_chord(&chord(key)).is_ok(), "{key} -> {}", chord(key));
        }
        assert!(crate::shortcuts::keys::parse_chord(&chord("ctrl+end")).is_ok());
    }

    #[test]
    fn the_columns_of_a_file_belong_to_its_row() {
        let edit = |name: &str, value: &str, enabled| Node { value: Some(value.into()), enabled, ..node(Kind::Edit, name) };
        let file = with(node(Kind::Row, "old"), vec![edit("Name", "old", true), edit("Type", "Text Document", false), edit("Size", "1 KB", false)]);
        let r = read(&with(node(Kind::Other, ""), vec![file]));
        assert_eq!(r.controls.len(), 1, "{:?}", r.controls);
        assert_eq!(r.controls[0].value.as_deref(), Some("Text Document, 1 KB"));
        // A row with a box to type into is not such a row.
        let task = with(node(Kind::Row, "Buy milk"), vec![edit("Note", "two bottles", true), edit("Due", "", false)]);
        assert_eq!(read(&with(node(Kind::Other, ""), vec![task])).controls.len(), 3);
    }

    #[test]
    fn typing_comes_in_pieces_and_loses_nothing() {
        let text = "See you at the harbour, at half past seven";
        assert!(pieces(text).len() > 1);
        assert_eq!(pieces(text).concat(), text);
        assert_eq!(pieces("two\nlines").len(), 1, "a line break is pasted, not pressed");
    }
}
