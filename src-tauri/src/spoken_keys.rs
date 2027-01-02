//! "Press control s", "hit escape", "press the left arrow key three times": the key a sentence names, and whether it may be
//! pressed where the keyboard is now. `desktop_keys` sends it through the same gates as its other keys. Pure.
//!
//! Until 2026-12-31 these sentences were understood and then answered with "I can't perform that action yet"
//! (docs/changes/319). A key can do more than the words say, so the ones that can send, delete, pay or lock look at where
//! they would land first.

use crate::shortcuts::keys::{parse_chord, Chord, Modifier};

/// The id of these commands is this and the chord: "press:Ctrl+S". `arg` is how often.
pub(crate) const PREFIX: &str = "press:";
const MOST_TIMES: u32 = 20;

/// The key and how often, or nothing when any word is not part of a key.
pub(crate) fn parse(text: &str) -> Option<(String, u32)> {
    let t = crate::desktop_keys::clean(text).replace(',', " ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if matches!(t.as_str(), "new line" | "start a new line" | "go to a new line" | "insert a new line" | "add a new line" | "insert a line break" | "add a line break") {
        // Enter alone would send a chat message
        return Some(("Shift+Enter".into(), 1));
    }
    let (verb, rest) = t.split_once(' ')?;
    if !matches!(verb, "press" | "hit" | "tap" | "push" | "strike") {
        return None;
    }
    let rest = rest.strip_prefix("on ").unwrap_or(rest);
    let (rest, times) = how_often(rest)?;
    let rest = rest.strip_prefix("the ").unwrap_or(rest);
    let (rest, said_key) = match rest.strip_suffix(" keys").or_else(|| rest.strip_suffix(" key")) {
        Some(r) => (r, true),
        None => (rest, false),
    };
    let chord = chord(rest)?;
    let bare = !chord.contains('+');
    // "press y" may be the start of a name, "hit home" and "tap up" are talk; with the word "key" they are clear
    if bare && !said_key && (chord.len() == 1 || verb != "press" && matches!(chord.as_str(), "Home" | "End" | "Up" | "Down" | "Left" | "Right" | "Insert")) {
        return None;
    }
    parse_chord(&chord).ok().map(|c| (c.display(), times))
}

/// "tab twice", "the down arrow key 5 times": without the count, and the count.
fn how_often(t: &str) -> Option<(&str, u32)> {
    if let Some(r) = t.strip_suffix(" twice") {
        return Some((r, 2));
    }
    if let Some(r) = t.strip_suffix(" once") {
        return Some((r, 1));
    }
    let Some(r) = t.strip_suffix(" times") else { return Some((t, 1)) };
    let (r, n) = r.rsplit_once(' ')?;
    let n = digit(n).map(u32::from).or_else(|| n.parse().ok()).or(match n {
        "ten" => Some(10),
        _ => None,
    })?;
    (1..=MOST_TIMES).contains(&n).then_some((r, n))
}

fn digit(w: &str) -> Option<u8> {
    ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"].iter().position(|x| *x == w).and_then(|n| u8::try_from(n).ok())
}

fn modifier(w: &str) -> Option<&'static str> {
    Some(match w {
        // people who come from a Mac say "command" for what is Ctrl here
        "control" | "ctrl" | "command" | "cmd" => "Ctrl",
        "alt" | "option" => "Alt",
        "shift" => "Shift",
        "windows" | "window" | "win" => "Win",
        _ => return None,
    })
}

/// "control shift p", "ctrl+s", "page down", "f five" as a chord `parse_chord` reads.
fn chord(t: &str) -> Option<String> {
    // "ctrl+s", "ctrl-shift-p"; a lone "+" or "-" is a key
    let spaced: String = t.split(' ').map(|w| if w.len() > 1 { w.replace(['+', '-'], " ") } else { w.to_string() }).collect::<Vec<_>>().join(" ");
    let mut words: Vec<&str> = spaced.split_whitespace().collect();
    let mut mods: Vec<&str> = Vec::new();
    while let Some(first) = words.first().copied() {
        // "the left control key", "control and s", "control plus s"
        let sided = matches!(first, "left" | "right") && words.get(1).is_some_and(|w| modifier(w).is_some());
        let joins = !mods.is_empty() && words.len() > 1 && matches!(first, "plus" | "and" | "+" | "key");
        if sided || joins {
            words.remove(0);
            continue;
        }
        let Some(m) = modifier(first) else { break };
        if mods.contains(&m) {
            return None;
        }
        mods.push(m);
        words.remove(0);
    }
    let key: String = match words.as_slice() {
        // the Windows key alone opens the start menu, and so does this
        [] if mods == ["Win"] => return Some("Ctrl+Esc".into()),
        [] => return None,
        ["enter" | "return"] => "Enter".into(),
        ["escape" | "esc"] => "Esc".into(),
        ["tab"] => "Tab".into(),
        ["space" | "spacebar"] | ["space", "bar"] => "Space".into(),
        ["backspace"] | ["back", "space"] => "Backspace".into(),
        ["delete" | "del"] => "Delete".into(),
        ["insert"] => "Insert".into(),
        ["home"] => "Home".into(),
        ["end"] => "End".into(),
        ["page", "up"] | ["pageup"] => "PageUp".into(),
        ["page", "down"] | ["pagedown"] => "PageDown".into(),
        ["print", "screen"] | ["printscreen"] => "PrintScreen".into(),
        [way @ ("up" | "down" | "left" | "right")] | [way @ ("up" | "down" | "left" | "right"), "arrow"] | ["arrow", way @ ("up" | "down" | "left" | "right")] => {
            let mut c = way.chars();
            c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str())?
        }
        ["f" | "function", n] => function(n)?,
        [f] if f.len() > 1 && f.starts_with('f') && f[1..].bytes().all(|b| b.is_ascii_digit()) => function(&f[1..])?,
        ["zed" | "zee"] => "Z".into(),
        ["plus" | "+"] => "Plus".into(),
        ["minus" | "dash" | "-"] => "Minus".into(),
        ["comma"] => ",".into(),
        ["period" | "dot"] => ".".into(),
        ["slash"] => "/".into(),
        [c] if c.len() == 1 && c.bytes().all(|b| b.is_ascii_alphanumeric()) => c.to_ascii_uppercase(),
        [n] => digit(n)?.to_string(),
        _ => return None,
    };
    mods.push(&key);
    Some(mods.join("+"))
}

fn function(n: &str) -> Option<String> {
    let n = digit(n).map(u32::from).or_else(|| n.parse().ok()).or(match n {
        "ten" => Some(10),
        "eleven" => Some(11),
        "twelve" => Some(12),
        _ => None,
    })?;
    (1..=12).contains(&n).then(|| format!("F{n}"))
}

/// What has the keyboard.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Focus {
    /// A box one can write in.
    pub text: bool,
    /// The name of the button or link Enter or Space would press.
    pub button: Option<String>,
}

/// What has the keyboard, for a key said by name. Unknown counts as neither a text nor a button.
pub(crate) fn focus() -> Focus {
    #[cfg(target_os = "windows")]
    if let Some(e) = crate::desktop_native::ui_automation().ok().and_then(|a| a.get_focused_element().ok()) {
        use uiautomation::types::ControlType;
        let kind = e.get_control_type().ok();
        let pressed = matches!(kind, Some(ControlType::Button | ControlType::SplitButton | ControlType::Hyperlink | ControlType::MenuItem | ControlType::ListItem));
        return Focus {
            text: crate::text_target::focused_text().is_some(),
            button: pressed.then(|| e.get_name().ok()).flatten().filter(|n| !n.trim().is_empty()),
        };
    }
    Focus::default()
}

/// Which element has the keyboard.
pub(crate) fn focused_id() -> Option<Vec<i32>> {
    #[cfg(target_os = "windows")]
    return crate::desktop_native::ui_automation().ok()?.get_focused_element().ok()?.get_runtime_id().ok();
    #[cfg(not(target_os = "windows"))]
    None
}

/// Write into the field that has the keyboard. `Ok(true)` when the field shows it afterwards.
pub(crate) fn write_here(text: &str) -> Result<bool, ()> {
    #[cfg(target_os = "windows")]
    return crate::desktop_native::insert_text_checked(text, || crate::live::commands::keyboard::type_text(text)).map_err(|_| ());
    #[cfg(not(target_os = "windows"))]
    {
        let _ = text;
        Err(())
    }
}

const ENTER: u16 = 0x0D;
const SPACE: u16 = 0x20;
const DELETE: u16 = 0x2E;

/// Does this key change nothing by itself? It may go to any window, also a terminal. Everything else counts as editing.
pub(crate) fn only_moves(c: &Chord) -> bool {
    let win_or_alt = c.mods.iter().any(|m| matches!(m, Modifier::Win | Modifier::Alt));
    // Esc, Tab, Page up/down, End, Home, arrows, F1 to F12
    let quiet = matches!(c.vk, 0x1B | 0x09 | 0x21..=0x28 | 0x70..=0x7B);
    quiet || win_or_alt && c.vk != ENTER
}

/// Does Enter send something to people in this window?
fn sends_here(exe: &str, title: &str) -> bool {
    let (exe, title) = (exe.to_lowercase(), title.to_lowercase());
    crate::typing::sends_with_ctrl_enter(&title, &exe)
        || ["whatsapp", "telegram", "slack", "discord", "teams", "ms-teams", "signal", "messenger", "skype", "zoom", "thunderbird", "hxoutlook", "olk"].iter().any(|a| exe.starts_with(a))
        || ["whatsapp", "telegram", "slack", "discord", "microsoft teams", "messenger", "instagram", "google chat"].iter().any(|a| title.contains(a))
}

/// Why this key is not pressed here, as the line to say; nothing when it may be.
pub(crate) fn refusal(c: &Chord, exe: &str, title: &str, focus: &Focus) -> Option<String> {
    let has = |m: Modifier| c.mods.contains(&m);
    if has(Modifier::Win) && c.vk == u16::from(b'L') {
        return Some("Say lock the laptop for that, sir.".into());
    }
    if exe.eq_ignore_ascii_case("explorer.exe") && !focus.text && c.vk == u16::from(b'D') && c.mods == [Modifier::Ctrl] {
        return Some("That would delete files here, sir. Say delete and the name of the file.".into());
    }
    if c.vk == DELETE && !focus.text && !has(Modifier::Ctrl) {
        return Some("The cursor isn't in a text, sir, so Delete could remove more than a letter. I pressed nothing.".into());
    }
    let outlook_send = has(Modifier::Alt) && c.vk == u16::from(b'S');
    if (c.vk == ENTER && !has(Modifier::Shift) || outlook_send) && sends_here(exe, title) {
        return Some("That sends the message here, sir. If I typed it, say send it. I pressed nothing.".into());
    }
    if matches!(c.vk, ENTER | SPACE) {
        if let Some(name) = focus.button.as_deref().filter(|n| crate::needs_yes::costs(n).is_some() || crate::ghost_center::is_risky_target(n)) {
            return Some(format!("That would press {name}, sir, so I leave it to you."));
        }
    }
    None
}

/// "Type my name is Ravi then press enter": the words, and the key behind them.
pub(crate) fn text_then_key(text: &str) -> (String, Option<&'static str>) {
    static TAIL: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| {
        regex::Regex::new(r"(?i)^(.*?\S)[\s,.;]+(?:and then|then|and)\s+(?:press|hit|tap)\s+(?:the\s+)?(enter|return|tab)(?:\s+key)?[\s.!]*$").expect("then key")
    });
    let Some(c) = TAIL.captures(text) else { return (text.to_string(), None) };
    let words = c[1].trim().trim_end_matches([',', ';']).trim_end();
    if words.is_empty() {
        return (text.to_string(), None);
    }
    (words.to_string(), Some(if c[2].eq_ignore_ascii_case("tab") { "Tab" } else { "Enter" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_read_however_it_is_said() {
        for (said, chord, times) in [
            ("Press control s", "Ctrl+S", 1),
            ("press ctrl+s", "Ctrl+S", 1),
            ("press control and s", "Ctrl+S", 1),
            ("press control plus s please", "Ctrl+S", 1),
            ("press control plus", "Ctrl+Plus", 1),
            ("press ctrl-shift-t", "Ctrl+Shift+T", 1),
            ("Press Command Shift P", "Ctrl+Shift+P", 1),
            ("press alt tab", "Alt+Tab", 1),
            ("Press the left arrow key.", "Left", 1),
            ("press arrow down five times", "Down", 5),
            ("press the tab key twice", "Tab", 2),
            ("hit escape", "Esc", 1),
            ("hit the enter key", "Enter", 1),
            ("press space bar", "Space", 1),
            ("press f five", "F5", 1),
            ("press f12", "F12", 1),
            ("press function 2", "F2", 1),
            ("press page down", "PageDown", 1),
            ("press the windows key", "Ctrl+Esc", 1),
            ("press windows d", "Win+D", 1),
            ("press the y key", "Y", 1),
            ("press control zed", "Ctrl+Z", 1),
            ("press the left control key and c", "Ctrl+C", 1),
            ("start a new line", "Shift+Enter", 1),
        ] {
            assert_eq!(parse(said), Some((chord.to_string(), times)), "{said}");
        }
    }

    #[test]
    fn a_button_a_name_and_talk_are_no_key() {
        for said in [
            "press the blue button", "press save", "press play", "press y", "hit home", "hit the lights", "hit the road", "tap up", "press the enter button", "press reporters were waiting outside",
            "press control", "press the shift", "press control control c", "press the tab key ninety times", "push up", "the end key is broken", "press enter to continue", "press",
        ] {
            assert_eq!(parse(said), None, "{said}");
        }
    }

    fn refused(chord: &str, exe: &str, title: &str, focus: &Focus) -> bool {
        refusal(&parse_chord(chord).unwrap(), exe, title, focus).is_some()
    }

    #[test]
    fn a_key_that_sends_deletes_pays_or_locks_is_not_pressed() {
        let box_ = Focus { text: true, button: None };
        let on = |name: &str| Focus { text: false, button: Some(name.into()) };
        assert!(refused("Enter", "whatsapp.root.exe", "WhatsApp", &box_));
        assert!(refused("Enter", "chrome.exe", "(2) WhatsApp - Google Chrome", &box_));
        assert!(refused("Ctrl+Enter", "chrome.exe", "Inbox - Gmail - Google Chrome", &box_));
        assert!(refused("Alt+S", "outlook.exe", "Untitled - Message", &box_));
        assert!(refused("Enter", "chrome.exe", "Checkout", &on("Pay now")));
        assert!(refused("Space", "chrome.exe", "Drafts", &on("Delete")));
        assert!(refused("Delete", "explorer.exe", "Downloads", &Focus::default()));
        assert!(refused("Shift+Delete", "explorer.exe", "Downloads", &Focus::default()));
        assert!(refused("Ctrl+D", "explorer.exe", "Downloads", &Focus::default()));
        assert!(refused("Win+L", "notepad.exe", "", &box_));

        assert!(!refused("Enter", "notepad.exe", "Untitled - Notepad", &box_));
        assert!(!refused("Enter", "chrome.exe", "Google", &box_));
        assert!(!refused("Enter", "chrome.exe", "Settings", &on("Next")));
        assert!(!refused("Shift+Enter", "slack.exe", "Slack", &box_), "a new line");
        assert!(!refused("Delete", "explorer.exe", "Downloads", &box_), "a file name being changed");
        assert!(!refused("Ctrl+S", "winword.exe", "Letter", &box_));
    }

    #[test]
    fn keys_that_only_move_may_go_to_a_terminal() {
        for (chord, moves) in [("Esc", true), ("Tab", true), ("Left", true), ("F5", true), ("Alt+Tab", true), ("Win+D", true), ("Enter", false), ("Alt+Enter", false), ("Backspace", false), ("Ctrl+C", false), ("Space", false)] {
            assert_eq!(only_moves(&parse_chord(chord).unwrap()), moves, "{chord}");
        }
    }

    #[test]
    fn a_key_behind_the_words_is_not_typed() {
        for (said, words, key) in [
            ("my name is Ravi then press enter", "my name is Ravi", Some("Enter")),
            ("Hello there, and then hit the enter key.", "Hello there", Some("Enter")),
            ("Ravi and press tab", "Ravi", Some("Tab")),
            ("press enter", "press enter", None),
            ("tell them to press enter twice", "tell them to press enter twice", None),
            ("then we press on", "then we press on", None),
            ("wait and see", "wait and see", None),
        ] {
            assert_eq!(text_then_key(said), (words.to_string(), key), "{said}");
        }
    }
}
