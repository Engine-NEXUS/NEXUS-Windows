//! Which steps wait for the owner's yes, decided from what this computer can see and never from the model's words.
//!
//! The rule and its shape are from Opensky (`app/controls/guard.js` `needsReview`: "A model cannot grant itself
//! permission with a confirmed flag or a reply. Unknown targets get the same review as explicitly sensitive ones" and
//! `safeKey`; `app/controls/question.js`: the question is made of the action, the control's own name, the window and
//! the exact text, hidden characters made visible, never the model's account of its plan). MIT, see
//! THIRD_PARTY_NOTICES.md. Modified by NEXUS: a plain named button does not ask, only a risky or unknown one.

use super::{Act, Control, Role, View};

/// What a risky step does. `Unknown` is a button whose name says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    Send,
    Delete,
    Pay,
    Merge,
    PowerOff,
    Other,
    Unknown,
}

/// Words that decide the kind, checked in this order. Everything `ghost_center::is_risky_target` knows and this list
/// does not is `Other`.
const KINDS: &[(Risk, &[&str])] = &[
    (Risk::Merge, &["merge", "squash", "rebase", "fast forward", "zusammenführen", "fusionner", "fusionar", "合并"]),
    (
        Risk::PowerOff,
        &[
            "shut down", "shutdown", "power off", "turn off computer", "restart", "reboot", "hibernate", "sign out",
            "log out", "log off", "sign off", "power down", "switch off pc", "turn off pc", "end session", "logout", "herunterfahren", "ausschalten", "neu starten", "éteindre", "redémarrer",
            "apagar equipo", "reiniciar", "выключить", "перезагрузить", "关机", "重启", "シャットダウン", "再起動", "종료",
        ],
    ),
    (
        Risk::Pay,
        &["pay", "buy", "purchase", "checkout", "check out", "place order", "place your order", "order now", "buy now", "complete order", "confirm order", "complete purchase", "confirm purchase", "place bid", "top up", "add funds", "withdraw", "confirm booking", "book and",
          "transfer", "donate", "subscribe", "upgrade", "renew", "bezahlen", "kaufen", "payer", "pagar", "comprar", "оплатить", "支付"],
    ),
    (
        Risk::Delete,
        &["delete", "remove", "erase", "discard", "empty", "overwrite", "replace", "format disk", "format drive", "wipe", "uninstall",
          "don't save", "dont save", "move to trash", "move to bin", "move to the bin", "move to recycle bin", "purge", "shred", "destroy", "throw away", "unlink", "get rid of", "send to trash", "send to bin", "send to recycle bin", "put in the bin", "put in trash", "trash it", "trash this", "trash file", "trash item", "nuke", "deactivate account", "close account", "cancel subscription", "close without saving", "revert", "reset", "clear", "löschen", "supprimer",
          "eliminar", "borrar", "удалить", "删除", "削除", "삭제"],
    ),
    (
        Risk::Send,
        &["send", "submit", "post", "publish", "reply all", "tweet", "share", "invite", "send now", "resend", "dispatch", "transmit", "broadcast", "go live", "request to join", "hand in", "turn in", "send off", "fire off", "ship it", "register", "sign up", "signup", "enroll", "rsvp", "senden",
          "envoyer", "enviar", "отправить", "发送", "送信", "보내기"],
    ),
    (Risk::Other, &["deploy", "publish release", "force push", "close pull request", "close issue", "call", "book now", "accept all", "run", "execute"]),
];

/// Words that are a deed only when they are the whole name of a button. "Address book" and the folder "Bin" are none.
const ALONE: &[(Risk, &[&str])] = &[
    (Risk::Merge, &["land", "integrate"]),
    (Risk::PowerOff, &["sleep", "power", "lock", "shut", "switch off"]),
    (Risk::Pay, &["order", "book", "reserve", "rent", "bid", "sell", "trade", "tip", "invest", "deposit"]),
    (Risk::Delete, &["trash", "bin", "bin it", "drop", "scrap", "void", "forget", "undo all", "recycle", "dump", "toss", "expunge"]),
    (Risk::Send, &["comment", "deliver", "release", "announce", "notify", "join", "apply now", "forward", "reply", "vote", "sign", "ship"]),
    (Risk::Other, &["approve", "authorize", "authorise", "grant", "allow", "install", "disconnect", "unsubscribe", "leave", "block", "report"]),
];

/// The same deeds as a window tells about them: "Old backups can be deleted to free 3 GB."
const TOLD: &[(Risk, &[&str])] = &[
    (Risk::Merge, &["merged", "merging"]),
    (Risk::PowerOff, &["restarted", "restarting", "rebooted", "shutting down", "signed out", "logged out"]),
    (Risk::Pay, &["paid", "paying", "bought", "buying", "purchased", "purchasing", "charged", "billed", "transferred", "premium", "a month", "per month", "per year", "free trial"]),
    (Risk::Delete, &["deleted", "deleting", "removed", "removing", "erased", "erasing", "discarded", "replaced", "overwritten", "uninstalled", "wiped", "cleared", "lost"]),
    (Risk::Send, &["sent", "sending", "submitted", "submitting", "posted", "published", "shared", "sharing", "invited"]),
];

/// What a text in a window says that will happen.
fn told(text: &str) -> Option<Risk> {
    let t = plain(text);
    named(text).or_else(|| TOLD.iter().find(|(_, words)| words.iter().any(|w| has_words(&t, w))).map(|(risk, _)| *risk))
}

/// Buttons that mean whatever the window says they mean.
const GENERIC: &[&str] = &[
    "ok", "okay", "yes", "continue", "next", "proceed", "accept", "agree", "i agree", "go", "do it", "done", "finish",
    "apply", "start", "yes to all", "ja", "oui", "sí", "si", "да", "确定", "はい", "예",
];

/// Programs where typed text is a command.
const COMMAND_APPS: &[&str] = &[
    "cmd", "command prompt", "powershell", "pwsh", "windows powershell", "terminal", "windows terminal", "wt", "bash",
    "wsl", "ubuntu", "conhost", "git bash", "registry editor", "regedit", "run",
];

fn plain(name: &str) -> String {
    let n = crate::risk_words::normalize(name).replace(['_', '-'], " ").replace('’', "'");
    n.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has_words(text: &str, words: &str) -> bool {
    if !words.is_ascii() {
        return text.contains(words); // languages that do not put spaces between words
    }
    let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric());
    text.match_indices(words)
        .any(|(i, w)| edge(text[..i].chars().next_back()) && edge(text[i + w.len()..].chars().next()))
}

/// Does this text name a risky action, and which one?
pub(crate) fn named(text: &str) -> Option<Risk> {
    let t = plain(text);
    KINDS
        .iter()
        .find(|(_, words)| words.iter().any(|w| has_words(&t, w)))
        .map(|(risk, _)| *risk)
        .or_else(|| crate::ghost_center::is_risky_target(text).then_some(Risk::Other))
}

fn generic(name: &str) -> bool {
    GENERIC.contains(&plain(name).as_str())
}

/// Boxes that only look something up or name a file. Text in them is not content.
pub(crate) fn lookup(control: &Control) -> bool {
    let name = plain(&control.name);
    ["search", "find", "filter", "url", "go to", "file name", "filename"].iter().any(|w| has_words(&name, w))
}

/// Is typed text a command in this program?
pub(crate) fn command_app(app: &str) -> bool {
    let a = plain(app);
    let a = a.strip_suffix(".exe").unwrap_or(&a);
    COMMAND_APPS.contains(&a)
}

/// The risk a button carries in this window.
fn button(control: &Control, view: &View) -> Option<Risk> {
    if let Some(risk) = named(&control.name) {
        return Some(risk);
    }
    if control.role == Role::Button {
        let name = plain(&control.name);
        if let Some((risk, _)) = ALONE.iter().find(|(_, words)| words.contains(&name.as_str())) {
            return Some(*risk);
        }
    }
    if !control.name.chars().any(char::is_alphanumeric) {
        return Some(Risk::Unknown); // a picture of a paper plane has no name to judge
    }
    // A tick box called "Done" is not a button called "Done": it can be ticked back.
    if generic(&control.name) && control.role != Role::Check {
        // "Yes" means what the question above it says. A question that could not be read is not a harmless one.
        let mut words = std::iter::once(&view.window.title).chain(&view.texts);
        return match words.find_map(|t| told(t)) {
            Some(risk) => Some(risk),
            // "Are you sure?" does not say of what.
            None if view.texts.is_empty() || view.texts.iter().any(|t| t.contains('?')) => Some(Risk::Unknown),
            None => None,
        };
    }
    None
}

/// No cursor to be seen: it may be in any box, so the one that has something to lose counts.
fn filled(view: &View) -> Option<&Control> {
    view.controls.iter().find(|c| c.role == Role::Edit && !lookup(c) && c.value.as_deref().is_some_and(|v| !v.trim().is_empty()))
}

/// Whether this step needs a yes, and for what. `None`: it can be done without asking.
pub(crate) fn of(act: &Act, view: &View) -> Option<Risk> {
    let commands = command_app(&view.window.app);
    match act {
        Act::Click { control } => {
            let c = view.control(*control)?;
            match c.role {
                // Putting the cursor in a box or picking a list row changes nothing by itself.
                Role::Edit | Role::Document | Role::Cell => None,
                // A row is only a choice, and a mail about a payment is not a payment. A row that is called just
                // "Shut down" is a command drawn as a list.
                Role::Item if plain(&c.name).split(' ').count() > 2 || !c.name.chars().any(char::is_alphanumeric) => None,
                Role::Item => named(&c.name),
                _ => button(c, view),
            }
        }
        Act::Type { .. } if commands => Some(Risk::Other),
        // A new line in the text is the Enter key, and that sends in a chat box. In a document it is only a line.
        Act::Type { control, text } if text.contains(['\n', '\r']) => view.control(*control).filter(|c| c.role == Role::Edit && !lookup(c)).map(|_| Risk::Send),
        Act::Type { .. } => None,
        Act::Key { key } => match key.as_str() {
            _ if commands && !matches!(key.as_str(), "escape" | "up" | "down" | "left" | "right" | "ctrl+c") => {
                Some(Risk::Other)
            }
            // Enter in a chat box sends; in a dialog it presses the default button.
            "enter" => match view.controls.iter().find(|c| c.focused).or_else(|| filled(view)) {
                Some(c) if !c.role.takes_text() => button(c, view),
                Some(c) if lookup(c) => None,
                // In a box it sends in every chat and submits in most forms, whether or not a button says so.
                Some(c) if c.role == Role::Edit => {
                    let known = view.controls.iter().filter(|c| c.enabled && !c.role.takes_text()).filter_map(|c| button(c, view)).min();
                    // A "Call" button beside a chat box does not make it a call.
                    Some(known.filter(|r| !matches!(r, Risk::Unknown | Risk::Other)).unwrap_or(Risk::Send))
                }
                // The cursor may be in a form that is scrolled out of sight.
                None if view.cut => Some(Risk::Unknown),
                _ => view
                    .controls
                    .iter()
                    .filter(|c| c.enabled && !c.role.takes_text())
                    .filter_map(|c| button(c, view))
                    .min(),
            },
            "ctrl+enter" => Some(Risk::Send),
            // Delete takes away a letter in a one-line box, everything that is selected in a document, and a file
            // anywhere else.
            "delete" | "backspace" => {
                let one_line = view.controls.iter().any(|c| c.focused && matches!(c.role, Role::Edit | Role::Cell));
                (!one_line).then_some(Risk::Delete)
            }
            _ => None,
        },
        Act::Open { app } => {
            let app = super::files::last(app);
            if command_app(app) {
                Some(Risk::Other)
            } else {
                // Only a deed of its own ("Shut down"). A program may be called Total Commander or Send Anywhere.
                let a = plain(app);
                KINDS.iter().find(|(_, words)| words.contains(&a.as_str())).map(|(risk, _)| *risk)
            }
        }
        Act::Scroll { .. } | Act::Wait { .. } => None,
    }
}

/// The names of what this step may press. A box, a list row, a tab or a tick box is not pressed like a button.
pub(crate) fn presses<'a>(act: &Act, view: &'a View) -> Vec<&'a str> {
    let pressed = |c: &&Control| matches!(c.role, Role::Button | Role::Link | Role::Menu);
    match act {
        Act::Click { control } => view.control(*control).filter(pressed).map(|c| c.name.as_str()).into_iter().collect(),
        Act::Key { key } if key == "enter" => match view.controls.iter().find(|c| c.focused) {
            Some(c) => Some(c).filter(pressed).map(|c| c.name.as_str()).into_iter().collect(),
            // The default button of a dialog.
            None if view.dialog => view.controls.iter().filter(|c| c.enabled).filter(pressed).map(|c| c.name.as_str()).collect(),
            None => vec![],
        },
        _ => vec![],
    }
}

/// "12:41" or "0:42 / 3:10". It goes on while the owner thinks and is no reason to ask again. An amount is not a clock.
pub(crate) fn clock(text: &str) -> bool {
    text.contains(':') && text.chars().all(|c| c.is_ascii_digit() || ":/ ".contains(c))
}

/// A question to the owner. Every word comes from the screen or from the step itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub risk: Risk,
    /// The step, as it will run: `press "Send"`.
    pub step: String,
    pub window: String,
    pub app: String,
    /// The selected rows and the filled-in boxes of that window: which file, who it goes to, the subject.
    pub details: Vec<(String, String)>,
    /// What the window itself says, so "Yes" is not asked about without its question.
    pub says: Vec<String>,
}

impl Question {
    /// `unseen`: what NEXUS typed there and what cannot be seen right now.
    pub(crate) fn about(risk: Risk, step: String, view: &View, unseen: &[(String, String)]) -> Self {
        Self {
            risk,
            step: visible(&step),
            window: visible(&view.window.title),
            app: visible(&view.window.app),
            details: {
                let chosen = view.controls.iter().filter(|c| c.role == Role::Item && c.on == Some(true));
                let filled = view.controls.iter().filter(|c| c.role.takes_text() && !c.secure).filter_map(|c| {
                    let v = c.value.as_deref().unwrap_or("").trim();
                    (!v.is_empty()).then(|| (visible(&c.label()), visible(v)))
                });
                let unseen = unseen.iter().map(|(l, v)| (visible(l), visible(v.trim())));
                chosen.map(|c| ("selected".to_string(), visible(&c.name))).take(8).chain(unseen).chain(filled.take(40)).collect()
            },
            says: view.texts.iter().filter(|t| !clock(t)).take(4).map(|t| visible(t)).collect(),
        }
    }

    pub fn spoken(&self) -> String {
        let mut s = format!("Shall I {} in {}?", self.step, self.window);
        // Where a page lies is on the screen; read aloud it is only noise.
        let address = |label: &str| ["address and search bar", "address bar", "search or enter address"].contains(&label.to_lowercase().as_str());
        for (label, value) in self.details.iter().filter(|(l, _)| !address(l)).take(3) {
            let short: String = value.chars().take(60).collect();
            s.push_str(&format!(" {label}: {short}."));
        }
        s
    }
}

/// Hidden characters written out, so nothing in the text is invisible (Opensky's `visible`).
pub(crate) fn visible(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\n' | '\r' => out.push('↵'),
            '\t' => out.push(' '),
            c if c.is_control()
                || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}') =>
            {
                out.push_str(&format!("[U+{:04X}]", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(all(test, windows))]
mod as_a_click {
    /// What a normal click asks about, a larger task has to ask about too.
    #[test]
    fn a_larger_task_asks_wherever_a_click_asks() {
        let names = [
            "End task", "End process", "End process tree", "Force quit", "Force stop", "Force close Chrome", "Restart now", "Update and restart", "Shut down",
            "Sign out", "Log out", "Reboot", "Power off", "Delete", "Send", "Pay now", "Uninstall", "Empty Recycle Bin", "Allow", "Install",
        ];
        let missed: Vec<&str> = names
            .into_iter()
            .filter(|n| crate::needs_yes::press(&[n], &[]) != crate::needs_yes::Press::Go)
            .filter(|n| super::named(n).is_none() && !super::ALONE.iter().any(|(_, w)| w.contains(&super::plain(n).as_str())) && crate::task_run::costs(n).is_none())
            .collect();
        assert!(missed.is_empty(), "a larger task presses these without asking: {missed:?}");
        for harmless in ["Next", "Bold", "New folder", "Restart apps"] {
            assert_eq!(crate::task_run::costs(harmless), None, "{harmless}");
        }
    }
}
