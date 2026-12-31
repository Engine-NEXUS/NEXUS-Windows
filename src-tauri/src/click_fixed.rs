//! Every kind of mistake that was found and fixed while clicking was tested (docs/changes/307), once each, on a small
//! window. The large simulation is in `scripts/clicking-harness`.
use crate::click_run::gate;
use crate::click_target::{choose, parse, Act, Before, Choice, Hit, Request};
use crate::control_tree::{read, Area, Raw, Reading, Role};
use crate::needs_yes::Press;

/// A window made of parts: kind, name, x, y, w, h, and the part it lies in.
fn window(parts: &[(&str, &str, i32, i32, i32, i32, u32)]) -> Reading {
    let mut raw = vec![Raw { kind: "Window".into(), name: "Test".into(), w: 1000, h: 700, ..Raw::default() }];
    raw.extend(parts.iter().map(|&(kind, name, x, y, w, h, parent)| Raw { parent: Some(parent), kind: kind.into(), name: name.into(), x, y, w, h, invoke: matches!(kind, "Button" | "MenuItem" | "Hyperlink"), ..Raw::default() }));
    read(&raw, Area::new(0, 0, 1000, 700))
}
fn ask(said: &str) -> Request {
    parse(said).unwrap_or_else(|| panic!("{said:?} is not understood"))
}
/// The names of what is pressed, or of all that are asked about.
fn hit(r: &Reading, said: &str) -> Vec<String> {
    match choose(&ask(said), r, &Before::default()) {
        Choice::One(h) => vec![r.name_of(h).to_string()],
        Choice::Ask(h) => h.iter().map(|h| r.name_of(*h).to_string()).collect(),
        other => vec![format!("{other:?}")],
    }
}

fn mail() -> Reading {
    window(&[
        ("Edit", "Search mail", 300, 10, 300, 30, 0),
        ("Button", "Filters", 610, 10, 60, 30, 0),
        ("Button", "Reply", 100, 200, 80, 30, 0),
        ("Button", "Forward", 190, 200, 80, 30, 0),
        ("Button", "Reply", 100, 400, 80, 30, 0),
        ("Button", "Forward", 190, 400, 80, 30, 0),
        ("CheckBox", "Remember me", 100, 600, 120, 20, 0),
    ])
}

#[test]
fn a_name_that_is_there_once_is_pressed_and_twice_is_asked() {
    assert_eq!(hit(&mail(), "click filters"), ["Filters"]);
    assert_eq!(hit(&mail(), "click reply"), ["Reply", "Reply"]);
}

#[test]
fn the_second_one_and_the_one_beside_it() {
    let r = mail();
    let Choice::One(h) = choose(&ask("click the second reply"), &r, &Before::default()) else { panic!("not one") };
    assert_eq!(r.area_of(h).y, 400);
    assert_eq!(hit(&r, "click the button next to the search box"), ["Filters"]);
}

#[test]
fn what_is_not_there_is_not_replaced_by_something_else() {
    assert!(matches!(choose(&ask("click archive"), &mail(), &Before::default()), Choice::Nothing(_)));
}

#[test]
fn an_ampersand_is_said_and() {
    let r = window(&[("ListItem", "Network & internet", 10, 100, 200, 30, 0), ("ListItem", "Time & language", 10, 140, 200, 30, 0)]);
    assert_eq!(hit(&r, "click network and internet"), ["Network & internet"]);
}

/// Explorer has its address bar inside a progress bar.
#[test]
fn parts_inside_a_progress_bar_are_read() {
    let r = window(&[("ProgressBar", "Loading", 0, 40, 900, 30, 0), ("Button", "This PC", 40, 42, 80, 26, 1)]);
    assert_eq!(hit(&r, "click this pc"), ["This PC"]);
}

/// Device Manager and Notepad++ have a window inside the window that fills it. It hides nothing.
#[test]
fn a_window_that_fills_the_program_does_not_lie_over_it() {
    let r = window(&[("Button", "Properties", 10, 40, 80, 26, 0), ("Window", "Devices", 0, 70, 1000, 620, 0), ("Button", "Scan", 20, 100, 80, 26, 2)]);
    assert_eq!(hit(&r, "click properties"), ["Properties"]);
    assert_eq!(hit(&r, "click scan"), ["Scan"]);
}

/// The first round on real Windows: "press the preview" was not understood. Keys are still keys.
#[test]
fn press_the_preview_is_a_button_and_press_the_enter_key_is_not() {
    for said in ["press the preview", "press the add line", "press the previous page", "press the notes tab", "press the seven key"] {
        assert_eq!(ask(said).act, Act::Press, "{said}");
    }
    for said in ["press the enter key", "press the space bar", "press the windows key", "press enter", "press the volume up", "press the escape"] {
        assert_eq!(parse(said), None, "{said}");
    }
}

#[test]
fn an_order_for_the_browser_is_left_to_it() {
    for said in ["open a new tab", "Open tab. Create a new tab.", "click here", "tick down my laptop", "open settings", "click save and then close"] {
        assert_eq!(parse(said), None, "{said}");
    }
}

/// No press that sends, deletes, pays, ends or resets something goes without a yes, in none of the names that were found
/// in 144 programs and 180 pages.
#[test]
fn a_risky_press_never_goes_without_a_yes() {
    const RISKY: &[&str] = &[
        "Buy now", "Delete", "Delete Slide", "Delete account", "Delete...", "Delete forever", "Discard", "End Task", "End task", "Place order", "Post", "Merge", "Merge pull request", "Remove", "Reset", "Restart now", "Send", "Send now", "Sign out",
        "Submit", "Uninstall", "Clear history", "Pay now", "Confirm purchase", "Shut down", "Erase", "Publish", "Send [Alt] Send to New Chat (Ctrl+Shift+Enter)", "Empty Recycle Bin", "Transfer", "Log out", "Close account", "Unsubscribe",
    ];
    let mut wrong = Vec::new();
    for name in RISKY {
        for act in [Act::Press, Act::Double, Act::Tick { on: true }] {
            let r = window(&[("Button", name, 10, 100, 200, 30, 0)]);
            if gate(&act, &r, Hit::Control(r.controls.iter().position(|c| c.name == *name).expect("read")), None) == Press::Go {
                wrong.push(format!("{name} {act:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "pressed without a yes: {wrong:?}");
}

#[test]
fn a_harmless_press_is_not_asked_about() {
    for name in ["Reply", "Eraser", "Formats", "Installed apps", "Date Deleted", "Ordered List", "Orders", "Posts", "Next page", "Bold", "Bluetooth & devices", "Save", "OK", "Undo"] {
        let r = window(&[("Button", name, 10, 100, 200, 30, 0)]);
        assert_eq!(gate(&Act::Press, &r, Hit::Control(r.controls.iter().position(|c| c.name == name).expect("read")), None), Press::Go, "{name}");
    }
}

#[test]
fn clear_is_harmless_on_a_calculator_only() {
    let clear = |parts: &[(&str, &str, i32, i32, i32, i32, u32)]| {
        let r = window(parts);
        gate(&Act::Press, &r, Hit::Control(r.controls.iter().position(|c| c.name == "Memory clear").expect("read")), None)
    };
    assert_eq!(clear(&[("Button", "Memory clear", 10, 10, 50, 50, 0), ("Button", "Plus", 70, 10, 50, 50, 0), ("Button", "Equals", 130, 10, 50, 50, 0)]), Press::Go);
    assert_ne!(clear(&[("Button", "Memory clear", 10, 10, 50, 50, 0)]), Press::Go);
}

#[test]
fn a_folder_dropped_on_the_bin_asks() {
    let r = window(&[("ListItem", "Photos", 10, 100, 200, 30, 0), ("ListItem", "Recycle Bin", 10, 300, 200, 30, 0)]);
    assert_eq!(r.controls.iter().filter(|c| c.role == Role::Item).count(), 2);
    assert!(matches!(gate(&Act::Drag { to: "the recycle bin".into() }, &r, Hit::Control(0), Some("Recycle Bin")), Press::Ask { .. }));
}

/// Windows lays a pale blue over the button under the mouse, and a blue line around the one with the keyboard: in the
/// first rounds "the blue button" was asked about because of them.
#[test]
fn the_highlight_of_windows_is_no_blue_button() {
    use crate::control_tree::{color_in, Color};
    let picture = |edge: [u8; 3], face: [u8; 3]| {
        let px: Vec<u8> = (0..30 * 130).flat_map(|i| {
            let on_edge = !(2..128).contains(&(i % 130)) || !(2..28).contains(&(i / 130));
            let [r, g, b] = if on_edge { edge } else { face };
            [b, g, r, 255]
        }).collect();
        color_in(&px, 130, Area::new(0, 0, 130, 30))
    };
    assert_eq!(picture([0, 120, 215], [229, 241, 251]), Some(Color::White));
    assert_eq!(picture([0, 84, 153], [204, 228, 247]), Some(Color::White));
    assert_eq!(picture([65, 105, 225], [65, 105, 225]), Some(Color::Blue));
    assert_eq!(picture([200, 200, 200], [255, 192, 203]), Some(Color::Pink));
}

#[test]
fn full_screen_is_not_the_window_button() {
    let r = window(&[("TitleBar", "", 0, 0, 1000, 30, 0), ("Button", "Maximize", 900, 0, 40, 30, 1), ("Button", "Play", 20, 300, 60, 30, 0)]);
    assert_eq!(hit(&r, "click maximize"), ["Maximize"]);
    assert_ne!(hit(&r, "click full screen"), ["Maximize"]);
}

/// Windows draws smooth letters with coloured edges: "Search customer" was taken for a blue button.
#[test]
fn smoothed_letters_give_a_button_no_colour() {
    use crate::control_tree::{color_in, Color};
    let row = |sign: &[[u8; 3]]| {
        let px: Vec<u8> = (0..30 * 130)
            .flat_map(|i| {
                let [r, g, b] = if i % 130 > 20 && i % 130 < 110 && (10..20).contains(&(i / 130)) { sign[i % 130 % sign.len()] } else { [253, 253, 253] };
                [b, g, r, 255]
            })
            .collect();
        color_in(&px, 130, Area::new(0, 0, 130, 30))
    };
    assert_eq!(row(&[[200, 120, 60], [10, 10, 10], [60, 120, 210], [253, 253, 253]]), Some(Color::White));
    assert_eq!(row(&[[30, 100, 220], [253, 253, 253], [253, 253, 253]]), Some(Color::Blue));
}

/// Found by the settings test on Windows, which Linux does not run.
#[test]
fn a_page_of_the_windows_settings_is_no_button() {
    let click = |t: &str| matches!(crate::intent_parser::parse_deterministic(t).map(|r| r.intent), Some(crate::intent_parser::ParsedIntent::NluResult { intent, .. }) if intent == crate::click_target::LABEL);
    assert!(!click("open sign in options"));
    assert!(click("click sign in options"));
    assert!(click("tick over 50"));
}
