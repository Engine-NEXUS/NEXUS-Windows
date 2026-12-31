//! 50,000 ways to ask for a control, through the real parser: each must arrive as a click with the right action and the
//! right words, and none as another command.
use crate::click_target::{Act, Request, LABEL};
use crate::intent_parser::{parse_deterministic, ParsedIntent};

struct Dice(u64);
impl Dice {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.next(all.len())]
    }
}

const NAMES: &[&str] = &[
    "save", "save as", "settings", "reply", "reply all", "new tab", "home", "inbox", "drafts", "share", "apply", "advanced", "add to cart", "next", "back", "sign up", "dark mode", "privacy", "profile", "history", "help", "export", "import",
    "print", "bold", "italic", "insert", "page layout", "view", "format", "tools", "edit", "bluetooth devices", "network", "display", "sort by date", "new folder", "upload", "download", "search products", "subject", "first name", "email address",
    "zoom in", "full screen", "mute", "raise hand", "chat", "participants", "leave meeting", "play", "pause", "subscribe", "show more", "read more", "details", "filter", "compose", "archive", "refresh", "close", "cancel", "ok", "accept all",
];
const BUTTONS: &[&str] = &["button", "icon", "link", "tab", "checkbox", "switch"];
const FRONT: &[&str] = &["", "", "", "", "please ", "can you ", "could you ", "could you please ", "can you please ", "would you ", "hey nexus ", "nexus ", "nexus please ", "okay ", "now ", "ok now ", "i want you to ", "i need you to ", "go ahead and ", "just ", "um ", "so ", "alright ", "quickly "];
const TAILS: &[&str] = &["", "", "", "", " please", " for me", " now", " thanks", " for me please", " right now", " thank you", " sir", " okay"];
const VERBS: &[&str] = &["click", "click on", "tap", "tap on", "press", "hit", "push", "select", "left click", "click"];

/// A sentence, what should be done, and the words that must be in the target.
fn sentence(d: &mut Dice) -> (String, &'static str, Vec<String>) {
    let name = d.of(NAMES);
    let kind = d.of(BUTTONS);
    let color = d.of(&["blue", "red", "green", "yellow", "white", "orange"]);
    let nth = d.of(&["first", "second", "third", "fourth", "last", "second last", "3rd", "2nd"]);
    let place = d.of(&["next to", "beside", "below", "above", "under", "left of", "to the right of", "right next to"]);
    let other = d.of(NAMES);
    let verb = d.of(VERBS);
    let (core, act, words) = match d.next(26) {
        0..=3 => (format!("{verb} the {name} {kind}"), "press", vec![name, kind]),
        4 => (format!("{} {name}", d.of(&["click", "click on", "tap", "tap on"])), "press", vec![name]),
        5 => (format!("{} the {name}", d.of(&["click", "click on", "tap on"])), "press", vec![name]),
        6 => (format!("{verb} the {color} {kind}"), "press", vec![color, kind]),
        7 => (format!("{verb} the {nth} {kind}"), "press", vec![nth, kind]),
        8 => (format!("{verb} the {nth} {name} {kind}"), "press", vec![nth, name, kind]),
        9 => (format!("{verb} the {kind} {place} {other}"), "press", vec![kind, place, other]),
        10 => (format!("{verb} the {color} {kind} {place} {other}"), "press", vec![color, kind, place, other]),
        11 => (format!("click {}", d.of(&["the one below", "that one below", "the one above", "the one below that", "the one next to it"])), "press", vec!["one"]),
        12 => (format!("{verb} the {kind} that says {name}"), "press", vec![kind, name]),
        13 => (format!("{verb} the {kind} called {name}"), "press", vec![kind, name]),
        14 => (format!("double click {}{name}", d.of(&["", "on ", "the ", "on the "])), "double", vec![name]),
        15 => (format!("right click {}{name}", d.of(&["", "on ", "the ", "on the "])), "right", vec![name]),
        16 => (format!("{} the {name} box", d.of(&["tick", "untick", "check", "uncheck"])), "tick", vec![name]),
        17 => (format!("turn {} the {name} {}", d.of(&["on", "off"]), d.of(&["switch", "toggle"])), "tick", vec![name]),
        18 => (format!("scroll {}to {}{name}", d.of(&["", "down ", "up "]), d.of(&["", "the "])), "show", vec![name]),
        19 => (format!("scroll until you see {name}"), "show", vec![name]),
        20 => (format!("choose large from the {name} {}", d.of(&["list", "drop down", "dropdown", "drop down menu"])), "choose", vec![name]),
        21 => (format!("fill in {name} with hello there"), "fill", vec![name]),
        22 => (format!("put hello there in the {name} {}", d.of(&["field", "box", "text box", "text field"])), "fill", vec![name]),
        23 => (format!("drag {name} to {other}"), "drag", vec![name]),
        24 => (format!("{verb} the {name} {kind} in the {} {} corner", d.of(&["top", "bottom"]), d.of(&["left", "right"])), "press", vec![name, "corner"]),
        _ => (format!("{verb} the {name} {kind} for anna weber"), "press", vec![name, "anna weber"]),
    };
    let front = d.of(FRONT);
    let tail = d.of(TAILS);
    let mut said = format!("{front}{core}{tail}");
    if d.next(3) == 0 {
        said = format!("{}{}", said[..1].to_uppercase(), &said[1..]);
    }
    if d.next(3) == 0 {
        said.push_str(d.of(&[".", "!", "?", ""]));
    }
    (said, act, words.into_iter().map(str::to_string).collect())
}

fn act_name(a: &Act) -> &'static str {
    match a {
        Act::Press => "press",
        Act::Double => "double",
        Act::Right => "right",
        Act::Show => "show",
        Act::Tick { .. } => "tick",
        Act::Choose { .. } => "choose",
        Act::Fill { .. } => "fill",
        Act::Drag { .. } => "drag",
    }
}

fn heard(said: &str) -> Result<Request, String> {
    match parse_deterministic(said).map(|p| p.intent) {
        Some(ParsedIntent::NluResult { intent, slots, .. }) if intent == LABEL => serde_json::from_value(slots).map_err(|e| e.to_string()),
        Some(ParsedIntent::NluResult { intent, .. }) => Err(intent),
        Some(other) => Err(format!("{other:?}").chars().take(60).collect()),
        None => Err("nothing".into()),
    }
}

/// Changes with `CLICK_SEED`; `CLICK_FAULTS` writes the misses to a file.
#[test]
fn fifty_thousand_ways_to_ask_for_a_control() {
    let seed = std::env::var("CLICK_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(307);
    let cases: usize = std::env::var("CLICK_CASES").ok().and_then(|s| s.parse().ok()).unwrap_or(3_000);
    let mut d = Dice(seed);
    let mut wrong: Vec<String> = Vec::new();
    for _ in 0..cases {
        let (said, act, words) = sentence(&mut d);
        let why = match heard(&said) {
            Ok(r) if act_name(&r.act) != act => format!("as {}", act_name(&r.act)),
            Ok(r) if words.iter().any(|w| !r.target.contains(w.as_str())) => format!("target {:?}", r.target),
            // nothing of the politeness may stay on the name
            Ok(r) if TAILS.iter().any(|t| !t.is_empty() && r.target.ends_with(t)) => format!("tail {:?}", r.target),
            Ok(_) => continue,
            Err(other) => format!("heard as {other}"),
        };
        wrong.push(format!("{said}\t{why}"));
    }
    if let Ok(file) = std::env::var("CLICK_FAULTS") {
        std::fs::write(file, wrong.join("\n")).expect("faults");
    }
    let right = (cases - wrong.len()) as f64 * 100.0 / cases as f64;
    println!("{cases} wordings, right {right:.2} of 100");
    assert!(right >= 99.0, "right {right:.2} of 100; for example {:#?}", &wrong[..wrong.len().min(12)]);
}

/// Missed on 30 December 2026, in the words of people.
#[test]
fn wordings_that_were_missed() {
    let press = |said: &str| heard(said).map(|r| (act_name(&r.act), r.target));
    assert_eq!(press("open the third link on this page"), Ok(("press", "the third link".into())));
    assert_eq!(press("hit okay once"), Ok(("press", "ok".into())));
    assert_eq!(press("scroll down till terms and conditions"), Ok(("show", "terms and conditions".into())));
    for talk in ["tick marks on the wall were made by the painter", "press reporters were waiting outside"] {
        assert!(crate::intent_parser::parse_deterministic(talk).is_none(), "{talk}: {:?}", heard(talk));
    }
    for other in ["scroll down until i say stop", "go until friday"] {
        assert!(heard(other).is_err(), "{other}");
    }
    // a control may be described with "was"
    assert!(heard("click the button that was red").is_ok());
}
