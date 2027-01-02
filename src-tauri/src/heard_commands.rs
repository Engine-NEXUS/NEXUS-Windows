//! Commands as speech-to-text writes them (docs/changes/306): does the misheard sentence still do what was said?
//!
//! `measure` (ignored) reads lines `id<TAB>said<TAB>heard` and writes one letter for each; `every_heard_command_still_works`
//! holds the cases that went wrong once and were put right, `ordinary_sentences_stay_ordinary` the ones that must do nothing.

use crate::app_registry::{AppEntry, LaunchMethod};

/// What an ordinary computer has. Sentences are read against these names, as on a real one.
const APPS: &[&str] = &[
    "Notepad", "Calculator", "Paint", "Brave", "Google Chrome", "Microsoft Edge", "Firefox", "Spotify", "WhatsApp", "Discord", "Slack", "Microsoft Teams", "Zoom",
    "Visual Studio Code", "Word", "Excel", "PowerPoint", "Outlook", "OneNote", "Photos", "Camera", "Settings", "Terminal", "File Explorer", "Task Manager",
    "Snipping Tool", "Clock", "Calendar", "Microsoft Store", "Steam", "GitHub Desktop", "Cursor", "Postman", "Figma", "VLC", "Notion", "Telegram", "OBS Studio", "Audacity",
    "Control Panel", "Command Prompt", "Docker Desktop", "Android Studio", "PyCharm", "Netflix", "Canva", "Claude", "Antigravity", "Sticky Notes", "Voice Recorder",
];

fn apps() -> crate::app_registry::test_support::Installed {
    crate::app_registry::test_support::install(
        APPS.iter()
            .map(|name| {
                let full = name.to_lowercase();
                let mut names = vec![full.clone()];
                names.extend(["google ", "microsoft "].iter().filter_map(|v| full.strip_prefix(v)).map(str::to_string));
                if full == "visual studio code" {
                    names.push("vs code".into());
                }
                AppEntry { display_name: name.to_string(), search_names: names, launch: LaunchMethod::Exe { path: format!("{full}.exe") }, use_count: 0, last_used: 0 }
            })
            .collect(),
    )
}

/// The contacts of the computer that is measured: a file with one name in each line (`NEXUS_NAMES`), or nobody.
static NAMES: std::sync::LazyLock<Vec<String>> =
    std::sync::LazyLock::new(|| std::env::var("NEXUS_NAMES").ok().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default());

#[derive(Debug, Clone, PartialEq)]
struct Outcome {
    label: String,
    /// The app, song, name or number, without case and punctuation.
    detail: String,
    /// NEXUS would ask "did you mean ...?" first.
    asks: bool,
}

fn outcome(text: &str) -> Outcome {
    let (label, detail) = crate::wordings::result(text);
    let mut detail: String = detail.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let mut asks = false;
    if let Some(mut p) = crate::intent_parser::parse_deterministic(text) {
        if !NAMES.is_empty() {
            crate::vocabulary::with_saved_name(&mut p.intent, || NAMES.clone());
            detail = format!("{:?}", p.intent).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        }
        use crate::intent_parser::ParsedIntent::{CloseApp, OpenApp};
        if let OpenApp { target } | CloseApp { target } = &p.intent {
            let sure = crate::app_registry::lookup_strict(target);
            asks = sure.is_none();
            let app = sure.or_else(|| crate::app_registry::lookup(target)).or_else(|| crate::app_registry::lookup_phonetic(target).map(|(e, _)| e));
            detail = app.map_or(format!("?{target}"), |e| e.display_name);
        }
    }
    Outcome { label, detail, asks }
}

/// Nothing is carried out for these.
fn does_nothing(label: &str) -> bool {
    matches!(label, "talk" | "NOT UNDERSTOOD" | "greeting" | "continue" | "need_more_info" | "AskWhat" | "HowTo") || label.starts_with("ask ")
}

/// `=` the same is done · `?` NEXUS asks about the right thing · `~` the right feature with another name or number ·
/// `-` nothing is done · `!` something else is done.
fn judge(said: &Outcome, heard: &Outcome) -> char {
    if said.label == heard.label && (said.detail == heard.detail || alike(&said.detail, &heard.detail)) {
        return if heard.asks && !said.asks { '?' } else { '=' };
    }
    if said.label == heard.label {
        return if said.detail.starts_with('?') || !heard.detail.starts_with('?') { '~' } else { '-' };
    }
    // "sit down the laptop": NEXUS asks whether to shut down
    if heard.label.strip_prefix("ask ").is_some_and(|x| said.label.strip_prefix("power ") == Some(x)) {
        return '?';
    }
    if does_nothing(&heard.label) { '-' } else { '!' }
}

/// "Kesaria" and "Kesariya": spelled in another way, the same to the ear. Numbers are never alike.
fn alike(a: &str, b: &str) -> bool {
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    if digits(a) != digits(b) || a.is_empty() || b.is_empty() {
        return false;
    }
    let (x, y) = (crate::sound_match::phrase_phones(a), crate::sound_match::phrase_phones(b));
    crate::sound_match::phoneme_distance(&x, &y) < 1.0 && x.len().abs_diff(y.len()) < 2
}

/// `NEXUS_HEARD` (lines `id<TAB>said<TAB>heard`) to `NEXUS_HEARD_OUT` (`letter<TAB>id<TAB>what said does<TAB>what heard does`,
/// the last two only for a mistake). Four threads.
#[test]
#[ignore]
fn measure() {
    let _apps = apps();
    let text = std::fs::read_to_string(std::env::var("NEXUS_HEARD").expect("NEXUS_HEARD")).expect("read");
    let short = std::env::var_os("NEXUS_HEARD_SHORT").is_some();
    let lines: Vec<&str> = text.lines().collect();
    let started = std::time::Instant::now();
    let parts: Vec<String> = std::thread::scope(|s| {
        let work: Vec<_> = lines
            .chunks(lines.len().div_ceil(4).max(1))
            .map(|part| {
                s.spawn(move || {
                    let mut out = String::new();
                    let mut last: Option<(&str, Outcome)> = None;
                    for line in part {
                        let mut c = line.split('\t');
                        let (id, said, heard) = (c.next().unwrap_or(""), c.next().unwrap_or(""), c.next().unwrap_or(""));
                        if last.as_ref().is_none_or(|(t, _)| *t != said) {
                            last = Some((said, outcome(said)));
                        }
                        let want = &last.as_ref().expect("set").1;
                        let got = if said == heard { want.clone() } else { outcome(heard) };
                        let mark = judge(want, &got);
                        if mark == '=' && short {
                            out += "=\n";
                        } else {
                            out += &format!("{mark}\t{id}\t{}\t{}\t{}\t{}\n", want.label, want.detail, got.label, got.detail);
                        }
                    }
                    out
                })
            })
            .collect();
        work.into_iter().map(|w| w.join().expect("thread")).collect()
    });
    std::fs::write(std::env::var("NEXUS_HEARD_OUT").expect("NEXUS_HEARD_OUT"), parts.concat()).expect("write");
    println!("{} lines in {:.1} s", lines.len(), started.elapsed().as_secs_f32());
}

/// `said | heard`: each went wrong once on a real or a computer voice and was put right.
const HEARD: &str = include_str!("heard_commands/heard.txt");
/// Sentences that did something once and must do nothing.
const ORDINARY: &str = include_str!("heard_commands/ordinary.txt");

#[test]
fn every_heard_command_still_works() {
    let _apps = apps();
    let wrong: Vec<String> = HEARD
        .lines()
        .filter_map(|l| l.split_once(" | "))
        .filter_map(|(said, heard)| {
            let (want, got) = (outcome(said), outcome(heard));
            (does_nothing(&want.label) || !matches!(judge(&want, &got), '=' | '?')).then(|| format!("{said:?} heard as {heard:?}: {got:?}, wanted {want:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{} commands go wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// "mic settings" is no app, but Windows has the page: NEXUS's own settings must not open instead.
#[test]
fn a_windows_settings_page_is_not_a_misheard_command() {
    let _apps = apps();
    for (said, page) in [("open mic settings", "privacy-microphone"), ("open apps settings", "appsfeatures"), ("open power settings", "powersleep")] {
        let result = crate::intent_parser::parse_deterministic(said).expect(said);
        let crate::intent_parser::ParsedIntent::OpenApp { target } = &result.intent else { panic!("{said}: {:?}", result.intent) };
        assert_eq!(crate::windows_settings::page_for(target).map(|p| p.uri), Some(page), "{said}");
    }
}

#[test]
fn ordinary_sentences_stay_ordinary() {
    let _apps = apps();
    let wrong: Vec<String> = ORDINARY.lines().filter(|l| !l.is_empty()).map(|l| (l, outcome(l))).filter(|(_, o)| !does_nothing(&o.label)).map(|(l, o)| format!("{l:?}: {o:?}")).collect();
    assert!(wrong.is_empty(), "{} sentences do something:\n{}", wrong.len(), wrong.join("\n"));
}
