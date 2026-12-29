//! The clicking of NEXUS without the rest of it: the real modules, compiled on their own, so millions of windows can be
//! tried in minutes and real clicks can be made on GitHub's Windows machine without building the whole program.
#![allow(clippy::all)]

#[path = "../../src-tauri/src/click_target.rs"]
pub mod click_target;
#[path = "../../src-tauri/src/control_tree.rs"]
pub mod control_tree;
#[path = "../../src-tauri/src/desktop_control.rs"]
pub mod desktop_control;
#[cfg(windows)]
#[path = "../../src-tauri/src/desktop_hands.rs"]
pub mod desktop_hands;
#[path = "../../src-tauri/src/hands.rs"]
pub mod hands;
#[path = "../../src-tauri/src/hands_desk.rs"]
pub mod hands_desk;
#[path = "../../src-tauri/src/risk_words.rs"]
pub mod risk_words;
#[path = "../../src-tauri/src/sound_match.rs"]
pub mod sound_match;

#[cfg(windows)]
pub mod live;

pub mod ghost {
    pub fn note_expected(_: (i32, i32), _: u64) {}
}
pub mod ghost_guard {
    pub const NEXUS_INPUT_TAG: usize = 0x4E58_4741;
}

/// The few parts of `desktop_native` and `screen` the hands need, without the rest of NEXUS behind them.
#[cfg(windows)]
pub mod desktop_native {
    use crate::desktop_control::WindowIdentity;
    use uiautomation::UIAutomation;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IsWindow};

    pub fn ui_automation() -> Result<UIAutomation, uiautomation::Error> {
        UIAutomation::new().or_else(|_| UIAutomation::new_direct())
    }
    pub fn window_identity(hwnd: isize) -> Option<WindowIdentity> {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(HWND(hwnd), &mut pid) };
        (hwnd != 0 && unsafe { IsWindow(HWND(hwnd)) }.as_bool()).then(|| WindowIdentity { hwnd, pid, created: 0, exe: String::new() })
    }
    pub fn foreground() -> Option<WindowIdentity> {
        window_identity(unsafe { GetForegroundWindow() }.0)
    }
    pub fn check_identity(w: &WindowIdentity) -> Result<(), String> {
        if window_identity(w.hwnd).as_ref() == Some(w) { Ok(()) } else { Err("The target application changed.".into()) }
    }
    pub fn check_window(w: &WindowIdentity) -> Result<(), String> {
        check_identity(w)?;
        if foreground().as_ref() == Some(w) { Ok(()) } else { Err("The target window changed.".into()) }
    }
}
#[cfg(windows)]
pub mod screen {
    use windows::Win32::Graphics::Gdi::*;
    pub fn capture_bgra(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(dc, HGDIOBJ(bmp.0));
            let ok = BitBlt(dc, 0, 0, w, h, screen, x, y, SRCCOPY).as_bool();
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut px = vec![0u8; (w * h * 4) as usize];
            let n = GetDIBits(dc, bmp, 0, h as u32, px.as_mut_ptr() as _, &mut info, DIB_RGB_COLORS);
            SelectObject(dc, old);
            DeleteObject(HGDIOBJ(bmp.0));
            DeleteDC(dc);
            ReleaseDC(None, screen);
            (ok && n > 0).then_some(px)
        }
    }
}

/// SplitMix64: the same seed gives the same run everywhere.
#[derive(Debug, Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn range(&mut self, a: i32, b: i32) -> i32 {
        a + self.below((b - a + 1).max(1) as usize) as i32
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}
