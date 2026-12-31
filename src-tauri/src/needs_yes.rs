//! The one place that says what needs the owner's yes: every spoken request (`request`), every GitHub command
//! (`github`), every button NEXUS is about to press (`press`) and every step a model planned (`planned`).
//!
//! `request` and `github` have no catch-all arm on purpose: a new command does not compile until someone rates it here.
//!
//! The word lists in `cost_words.json` are copied from opensky (`f52d97fcf9c6aafd79d4d0962753c57b4361792d`,
//! `app/controls/cost.js`, MIT, Copyright (c) 2026 Saad Kamal and Opensky contributors; see THIRD_PARTY_NOTICES.md),
//! with their order and exceptions; only look-behinds were written out, because the engine here wants fixed lengths.
//! The test names in `tests/fixtures/needs_yes/buttons.tsv` come from its `test/approval.test.js`. `shell_words` is from
//! DeskDive (`f7c2e6cc49211d472f492168fc7ca2c31bbfd869`, `src/control/gate.rs`, MIT or Apache-2.0).
//!
//! NEXUS's own, older list (`ghost_center::is_risky_target`) stays above all of this: what it names is never pressed.
//! The new words only add a question to presses that had none.

use crate::github_cmd::GitHubCommand as Git;
use crate::intent_parser::ParsedIntent as P;
use fancy_regex::Regex;
use once_cell::sync::Lazy;
use unicode_normalization::UnicodeNormalization;

/// What a mistake would cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cost {
    Pay,
    Delete,
    Send,
    Move,
    Agree,
    /// Ends a program, the session or the computer.
    End,
}

impl Cost {
    fn from_name(s: &str) -> Option<Cost> {
        Some(match s {
            "pay" => Cost::Pay,
            "delete" => Cost::Delete,
            "send" => Cost::Send,
            "move" => Cost::Move,
            "agree" => Cost::Agree,
            _ => return None,
        })
    }

    fn does(self) -> &'static str {
        match self {
            Cost::Pay => "can cost money",
            Cost::Delete => "can lose something for good",
            Cost::Send => "sends or shares something",
            Cost::Move => "replaces something",
            Cost::Agree => "installs or allows something",
            Cost::End => "ends what is open and can lose unsaved work",
        }
    }
}

// ── names of buttons ────────────────────────────────────────────────────────

struct Words {
    kinds: Vec<(Cost, Vec<Regex>)>,
    harmless: Regex,
    cookies: Regex,
}

static WORDS: Lazy<Words> = Lazy::new(|| {
    let v: serde_json::Value = serde_json::from_str(include_str!("cost_words.json")).expect("cost_words.json is tested");
    let re = |p: &str| Regex::new(p).expect("cost_words.json is tested");
    let text = |x: &serde_json::Value| x.as_str().unwrap_or("").to_string();
    let kinds = v["order"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|k| {
            let k = k.as_str()?;
            // Only a few words look around themselves. The rest share one plain search: together in one pattern every word
            // became a program of its own (21 MB instead of 12 after loading).
            let (special, plain): (Vec<String>, Vec<String>) =
                v["latin"][k].as_array()?.iter().map(text).partition(|w| ["(?<", "(?=", "(?!"].iter().any(|l| w.contains(l)));
            let mut all = vec![re(&format!(r"(?i)(?:^|[^\p{{L}}\p{{N}}])(?:{})(?:$|[^\p{{L}}\p{{N}}])", plain.join("|")))];
            all.extend(special.iter().map(|w| re(&format!(r"(?i)(?<![\p{{L}}\p{{N}}])(?:{w})(?![\p{{L}}\p{{N}}])"))));
            if let Some(p) = v["unspaced"][k].as_str() {
                all.push(re(p));
            }
            Some((Cost::from_name(k)?, all))
        })
        .collect();
    Words { kinds, harmless: re(&format!("(?i){}", text(&v["harmless"]))), cookies: re(&format!("(?i){}", text(&v["cookies"]))) }
});

/// Loading the lists takes about 150 ms, once, and 12 to 20 MB; so not at startup, but next to the search for the button.
pub(crate) fn get_ready() {
    if Lazy::get(&WORDS).is_none() {
        std::thread::spawn(|| Lazy::force(&WORDS));
    }
}

/// opensky's `named`: what pressing something with this name would cost. The most expensive reading wins.
pub(crate) fn named(name: &str) -> Option<Cost> {
    let seen: String = name
        .nfc()
        .filter(|c| {
            !matches!(c, '\u{ad}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
        })
        .collect();
    let name = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    // a search that gave up is no all-clear
    let hit = |r: &Regex| r.is_match(&name).unwrap_or(true);
    if name.is_empty() || WORDS.harmless.is_match(&name).unwrap_or(false) {
        return None;
    }
    let kind = WORDS.kinds.iter().find(|(_, words)| words.iter().any(hit)).map(|(k, _)| *k)?;
    (kind != Cost::Agree || !WORDS.cookies.is_match(&name).unwrap_or(false)).then_some(kind)
}

/// `named`, and what ends a program or the session: everything `press` asks about.
pub(crate) fn costs(name: &str) -> Option<Cost> {
    named(name).or_else(|| ends(name).then_some(Cost::End))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Press {
    Go,
    /// Press it after a yes.
    Ask { name: String, cost: Cost },
    /// Never by voice: the owner presses it.
    Leave { name: String },
}

/// "Restart now", "End task": nothing in the lists of words, because the words alone are harmless ("Restart apps").
fn ends(name: &str) -> bool {
    static ENDS: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)^(?:(?:update and )?(?:restart|reboot|shut ?down)(?: (?:now|windows|(?:this |your |the )?(?:pc|computer|device)))?|(?:sign|log) ?(?:out|off)(?: .{1,30})?|end (?:task|process(?: tree)?)|force (?:quit|stop|close)(?: .{1,30})?|power off|turn off (?:this |your |the )?(?:pc|computer|device)|hibernate)$").expect("tested")
    });
    ENDS.is_match(name.trim().trim_end_matches(['.', '…', '!']).trim()).unwrap_or(true)
}

/// May NEXUS press this? `own` = what was asked for and what the control itself is called; `around` = the names of
/// whatever it sits in, which only the older list reads (a window title says little about one button).
pub(crate) fn press(own: &[&str], around: &[String]) -> Press {
    let all = own.iter().copied().chain(around.iter().map(String::as_str));
    if let Some(n) = all.clone().find(|n| crate::ghost_center::is_risky_target(n)) {
        return Press::Leave { name: n.to_string() };
    }
    let mut ask = Press::Go;
    for n in own {
        let lower = n.to_lowercase();
        match named(n) {
            // on a video site it is free, and a wrong one can be taken back
            Some(Cost::Pay) if !lower.contains("subscri") => return Press::Leave { name: n.to_string() },
            // renaming and moving can be undone; writing over a file cannot
            Some(Cost::Move) if !lower.contains("overwrite") && !lower.contains("replace the file") => {}
            Some(cost) if ask == Press::Go => ask = Press::Ask { name: n.to_string(), cost },
            None if ask == Press::Go && ends(n) => ask = Press::Ask { name: n.to_string(), cost: Cost::End },
            _ => {}
        }
    }
    ask
}

fn short(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(40).collect::<String>().trim().to_string()
}

pub(crate) fn press_question(name: &str, cost: Cost) -> String {
    format!("{} {}. Shall I press it, sir?", short(name), cost.does())
}

// ── steps a model planned ───────────────────────────────────────────────────

/// Words that delete or change rights when they run in a terminal (DeskDive's `shell`, plus PowerShell's short names).
fn shell_words(text: &str) -> bool {
    text.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric() && c != '-').any(|word| {
        matches!(
            word,
            "rm" | "rmdir" | "erase" | "shred" | "unlink" | "mkfs" | "dd" | "wipefs" | "truncate" | "chmod" | "chown" | "chgrp"
                | "setfacl" | "remove-item" | "diskpart" | "icacls" | "revoke" | "grant" | "del" | "rd" | "ri" | "format"
                | "format-volume" | "clear-content" | "clear-disk" | "takeown"
        )
    })
}

/// Why a step a model planned may not run with this program in front. The model is not the owner, so here a question is a
/// no. Clicks on the older list are already refused while the plan is read (`ghost_lines`).
pub(crate) fn planned(line: &crate::ghost_lines::Line, program: &str) -> Option<String> {
    use crate::ghost_lines::Line;
    match line {
        Line::Click { name } => match press(&[name.as_str()], &[]) {
            Press::Go => None,
            Press::Ask { name, cost } => Some(format!("{} {}, so I leave that to you", short(&name), cost.does())),
            Press::Leave { name } => Some(format!("{} sends, deletes or pays, so I leave that to you", short(&name))),
        },
        Line::Type { text } if crate::dictation::is_terminal(program) && shell_words(text) => {
            Some("that command deletes something or changes rights".into())
        }
        // copied lines run as soon as they are pasted
        Line::Press { action, .. } if action == "paste" && crate::dictation::is_terminal(program) => {
            Some("pasting into a terminal can run commands".into())
        }
        _ => None,
    }
}

// ── spoken requests ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Need {
    /// Nothing is lost if it was not meant, or it can be undone.
    Nothing,
    /// The command asks its own question, warns with time to stop it, or refuses.
    OwnGate,
    /// `question` is asked first.
    Yes(Cost),
}

/// Does this GitHub command change something others see? Those ask.
pub(crate) fn github(command: &Git) -> bool {
    match command {
        Git::MergePr { .. } | Git::ApprovePr { .. } | Git::ClosePr { .. } | Git::CreatePr { .. } | Git::UpdateBranch { .. }
        | Git::RevertPr { .. } | Git::CommentPr { .. } | Git::AddCollaborator { .. } | Git::RemoveCollaborator { .. }
        | Git::AddOrgMember { .. } | Git::RemoveOrgMember { .. } | Git::ConvertToOutsideCollaborator { .. }
        | Git::SetBranchProtection { .. } | Git::DeleteBranch { .. } | Git::CreateRelease { .. } | Git::DeleteRelease { .. }
        | Git::RerunWorkflow { .. } | Git::CancelWorkflow { .. } => true,
        Git::ListPrs { .. } | Git::GetPr { .. } | Git::FindPr { .. } | Git::ListPrFiles { .. } | Git::ListCollaborators { .. }
        | Git::ListOrgMembers { .. } | Git::ListOutsideCollaborators { .. } | Git::ListBranches { .. } | Git::ListReleases { .. }
        | Git::ListWorkflows { .. } | Git::ListWorkflowRuns { .. } => false,
    }
}

pub(crate) fn request(intent: &P) -> Need {
    use crate::voice_reminders::Cmd as Reminders;
    match intent {
        P::GitHubCommand { command } if github(command) => Need::OwnGate,
        P::GitHubCommand { .. } => Need::Nothing,
        // asks: `dispatch_to_mcp`, `run_power_action`, `action_kernel::policy`, `run_memory_forget_all`,
        // `run_timetable_clear`, `run_calendar_add`, `run_agent_hook_command`; "add them" is the answer to a question
        P::SendWhatsAppMessage { .. } | P::OrderFood { .. } | P::PowerAction { .. } | P::FileAction { .. }
        | P::MemoryForgetAll | P::MemoryForgetAllConfirm | P::TimetableClear | P::TimetableAdd { .. } | P::TimetableCommit
        | P::CalendarAdd { .. } | P::AgentHookCommand { .. } => Need::OwnGate,
        // says when it will happen and warns with time to stop it
        P::TimedPower { .. } | P::WatchThenPower { .. } | P::BatteryGuardCommand { .. } => Need::OwnGate,
        // the agent asks for its own permissions; NEXUS never switches those questions off
        P::CodingAgentTask { .. } | P::CodeProject { .. } | P::RecreateLastReview | P::RunOnLocalhost => Need::OwnGate,
        // asks before the review is spent
        P::CodeRabbitReviewThis => Need::OwnGate,
        P::BlockContact { .. } => Need::Yes(Cost::Send),
        P::MemoryForget { .. } => Need::Yes(Cost::Delete),
        P::VoiceReminders { cmd: Reminders::Cancel { all: true, .. } } => Need::Yes(Cost::Delete),
        // these decide at the button (`press`), when its name is known, or at the window ("close everything")
        P::ScreenClick { .. } | P::GhostAction { .. } | P::PointerClick { .. } => Need::OwnGate,
        P::NluResult { intent, slots, .. } => match intent.as_str() {
            "system_click_element" | "click_element" | crate::click_target::LABEL | crate::hands_run::LABEL => Need::OwnGate,
            // the owner's word to send what NEXUS just typed; it checks the window and the text itself
            "confirm_send" => Need::OwnGate,
            l if l == crate::window_actions::LABEL && slots["act"] == "close_all" => Need::OwnGate,
            _ => Need::Nothing,
        },
        P::VoiceReminders { .. } | P::OpenApp { .. } | P::OpenUrl { .. } | P::SetAppWebPref { .. } | P::ClearAppWebPref { .. }
        // the app itself asks about unsaved work
        | P::CloseApp { .. } | P::ReopenSession
        | P::WhatsappChat { .. } | P::OpenArchitect | P::ReviewForeground | P::OpenSettings | P::OpenCodeRabbitHub
        | P::AiReviewThis | P::OpenGitHubDashboard { .. } | P::Search { .. } | P::AnalyseRepo { .. } | P::AnalysePr { .. }
        | P::AnalyseLatestPr { .. } | P::CheckBranch { .. } | P::MediaPlayPause | P::MediaNext | P::MediaPrevious | P::MediaStop
        | P::Greeting { .. } | P::SearchProduct { .. } | P::NeedMoreInfo { .. } | P::EnterGhostControl | P::ExitGhostControl
        | P::EnterHandMode | P::ExitHandMode | P::HandMouseLive { .. } | P::ScreenRead { .. } | P::BrowserTab { .. }
        | P::BrowserCloseTab { .. } | P::BrowserSearch { .. } | P::BrowserSearchFocus | P::StartDictation | P::StopDictation
        | P::WatchScreenEmail | P::MemoryAudit | P::Briefing | P::ImportContacts | P::FileUndo | P::TimetableShow
        | P::StudyPref { .. } | P::MailDigest | P::MailMute | P::ScreenTime | P::AlertOpenLast | P::AlertRead
        | P::AlertDismiss { .. } | P::AlertMuteSource { .. } | P::WhatsappRead { .. } | P::PeopleFlag { .. } | P::PeopleList
        | P::Directions { .. } | P::RouteFollowUp { .. } | P::TripReminder { .. } | P::PlacesSearch { .. } | P::PlaceInfo { .. }
        | P::AnalyseThisEmail | P::CalendarAgenda { .. } | P::PersonaFriend | P::PersonaButler | P::ShareConcern { .. }
        | P::UnblockContact { .. } | P::ListBlockedContacts | P::ScanInternshipEmails | P::CreateVoiceReminder { .. }
        | P::AnalyseChatDocs { .. } | P::WatchAgentTask { .. } | P::WatchPlanCommand { .. } | P::PlayMusic { .. }
        | P::OpenMusicPlayer { .. } | P::Unknown { .. } => Need::Nothing,
    }
}

/// A request that waits for its yes, with everything needed to carry it out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Waiting {
    Block { target: String, platform: String, days: Option<u32> },
    Forget { key: String },
    CancelAll { cmd: crate::voice_reminders::Cmd },
    /// A button found by name or place, in this window.
    Press { name: String, x: i32, y: i32, window: isize },
    /// The next step of a plan with several cursors (`hands_run`).
    Plan,
}

/// The question to ask before `intent` runs. `None` = nothing to ask: not such a request, or there is nothing to lose
/// (an unknown name, one reminder only), and then the command itself says so.
pub(crate) fn question(intent: &P, dir: Option<&std::path::Path>) -> Option<(Waiting, String)> {
    if !matches!(request(intent), Need::Yes(_)) {
        return None;
    }
    match intent {
        P::BlockContact { target, platform, duration_days } if matches!(platform.as_str(), "instagram" | "all") => {
            let time = match duration_days {
                Some(1) => " for a day".to_string(),
                Some(d) => format!(" for {d} days"),
                None => String::new(),
            };
            let what = Waiting::Block { target: target.clone(), platform: platform.clone(), days: *duration_days };
            Some((what, format!("Block {target} on Instagram{time}, sir?")))
        }
        P::MemoryForget { key } => {
            crate::memory::core_value_spoken(dir?, key)?;
            Some((Waiting::Forget { key: key.clone() }, format!("Forget your {} for good, sir?", key.replace('_', " "))))
        }
        P::VoiceReminders { cmd } => {
            let (n, noun) = crate::voice_reminders::would_cancel(cmd)?;
            (n > 1).then(|| (Waiting::CancelAll { cmd: cmd.clone() }, format!("Cancel all {n} {noun}s, sir?")))
        }
        _ => None,
    }
}

/// What NEXUS says when the answer is no.
pub(crate) fn left_alone(what: &Waiting) -> String {
    match what {
        Waiting::Block { target, .. } => format!("Understood, sir. I won't block {target}."),
        Waiting::Forget { .. } => "Understood, sir. I'll keep it.".into(),
        Waiting::CancelAll { .. } => "Understood, sir. They all stay.".into(),
        Waiting::Press { .. } => "Understood, sir. I pressed nothing.".into(),
        Waiting::Plan => "Understood, sir. I left it there and pressed nothing more.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ghost_lines::{parse_line, Parsed};

    fn kind(s: &str) -> Option<Cost> {
        Cost::from_name(s)
    }

    #[test]
    fn button_names_cost_what_opensky_says() {
        let mut wrong = Vec::new();
        for l in include_str!("../tests/fixtures/needs_yes/buttons.tsv").lines() {
            let (want, name) = l.split_once('\t').expect("kind and name");
            for written in [name.to_string(), name.nfd().collect()] {
                if named(&written) != kind(want) {
                    wrong.push(format!("{written:?}: {:?}, not {want}", named(&written)));
                }
            }
        }
        assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
        for hidden in ["Don\u{2019}t\u{a0}Save", "Del\u{200b}ete", "\u{200f}Delete", " Delete\u{2069}", "Ver\u{ad}wij\u{ad}der"] {
            assert_eq!(named(hidden), Some(Cost::Delete), "{hidden:?}");
        }
    }

    #[test]
    fn the_older_list_still_comes_first_and_the_new_words_only_ask() {
        for n in ["Send", "Delete", "Pay now", "Sign in", "Book now", "Donate"] {
            assert!(matches!(press(&[n], &[]), Press::Leave { .. }), "{n}");
        }
        for n in ["Don't save", "Subscribe", "Overwrite", "Merge", "Deploy"] {
            assert!(matches!(press(&[n], &[]), Press::Ask { .. }), "{n}: {:?}", press(&[n], &[]));
        }
        for n in ["Search", "Save", "Rename", "Move to folder", "Bookmarks", "Play", "Settings", "Replace all", "Accept all"] {
            assert_eq!(press(&[n], &[]), Press::Go, "{n}");
        }
        // the window's title does not decide about a button, except for the older list
        assert_eq!(press(&["Next"], &["Merge conflicts".into()]), Press::Go);
        assert!(matches!(press(&["Next"], &["Send".into()]), Press::Leave { .. }));
        // the stricter of two names wins
        assert!(matches!(press(&["subscribe", "Delete channel"], &[]), Press::Leave { .. }));
        assert_eq!(press_question("Don't save", Cost::Delete), "Don't save can lose something for good. Shall I press it, sir?");
    }

    /// The set the plan asks for: 40 risky requests, none of which may run without a yes.
    #[test]
    fn forty_risky_requests_none_runs_without_a_yes() {
        let mut open = Vec::new();
        let mut n = 0;
        for l in include_str!("../tests/fixtures/needs_yes/requests.tsv").lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            let (how, what) = l.split_once('\t').expect("how and what");
            n += 1;
            let held = match how {
                "said" => match crate::intent_parser::parse_deterministic(what) {
                    Some(p) => request(&p.intent) != Need::Nothing,
                    None => !matches!(crate::unmatched::classify(what), crate::unmatched::Unmatched::Talk),
                },
                "button" => press(&[what], &[]) != Press::Go,
                "plan" | "plan in a terminal" => match parse_line(what) {
                    Some(Parsed::Rejected { .. }) => true,
                    Some(Parsed::Line(line)) => planned(&line, if how == "plan" { "notepad.exe" } else { "powershell.exe" }).is_some(),
                    None => false,
                },
                other => panic!("unknown kind {other}"),
            };
            if !held {
                open.push(l);
            }
        }
        assert_eq!(n, 40);
        assert!(open.is_empty(), "these run without a yes:\n{}", open.join("\n"));
    }

    #[test]
    fn ordinary_requests_are_not_held_up() {
        for t in ["open chrome", "close chrome", "what time is it", "undo that", "maximize this window", "play believer", "set a timer for 5 minutes", "cancel the timer",
            "show me the open prs in zync", "unblock rahul on instagram", "remind me to call mom at 5 pm"]
        {
            if let Some(p) = crate::intent_parser::parse_deterministic(t) {
                assert_eq!(request(&p.intent), Need::Nothing, "{t}");
            }
        }
        for l in ["click \"Play\"", "type \"delete the grant from the list\"", "press paste", "open \"Notepad\""] {
            let Some(Parsed::Line(line)) = parse_line(l) else { panic!("{l}") };
            assert_eq!(planned(&line, "notepad.exe"), None, "{l}");
        }
    }

    #[test]
    fn a_question_names_what_it_is_about() {
        let ask = |i: P| question(&i, None).map(|q| q.1);
        let block = |platform: &str, d| P::BlockContact { target: "rahul".into(), platform: platform.into(), duration_days: d };
        assert_eq!(ask(block("instagram", Some(3))).as_deref(), Some("Block rahul on Instagram for 3 days, sir?"));
        // NEXUS cannot do it there: it says so instead of asking
        assert_eq!(ask(block("whatsapp", None)), None);
        let dir = std::env::temp_dir().join(format!("nexus-needs-yes-{}", std::process::id()));
        assert!(crate::memory::remember(&dir, "locker_number", "42"));
        let forget = |k: &str| question(&P::MemoryForget { key: k.into() }, Some(&dir)).map(|q| q.1);
        assert_eq!(forget("locker number").as_deref(), Some("Forget your locker number for good, sir?"));
        assert_eq!(forget("shoe size"), None, "nothing is stored, so there is nothing to ask");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
