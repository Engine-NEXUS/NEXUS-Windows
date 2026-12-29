//! Commands by how they SOUND, for a sentence nothing understood: "dim the skin", "handmade", "start a time for ten
//! minutes". Speech-to-text writes down words it knows, so the letters can be far away while the sounds are close.
//!
//! Three things are tried: a whole command that needs no name, an opening whose rest is kept as it was heard, and "open"
//! or "close" with an app that is installed. Each has to be close, and clearly closer than any OTHER command; what is
//! found is a sentence the grammars know, so every confirmation they ask for stays. `ordinary_sentences_stay_ordinary`
//! (`heard_commands.rs`) and the counts in docs/changes/306 say how close is close enough. Pure but for the list of apps.

use std::sync::OnceLock;

use crate::sound_match::{phoneme_distance, phrase_phones};

/// These are only there to win: what sounds like switching off is asked about (`howto`, `AskWhat`), never done.
const POWER: [&str; 4] = ["lock the laptop", "shut down the laptop", "restart the laptop", "put the laptop to sleep"];

/// A line: the sentence the grammars are given, then other ways to say the same.
const WHOLE: &str = "\
volume up: increase the volume, turn up the volume, raise the volume
volume down: decrease the volume, turn down the volume, lower the volume, reduce the volume
mute: mute the sound, mute the volume
unmute: unmute the sound
brightness up: increase the brightness, turn up the brightness
brightness down: decrease the brightness, reduce the brightness, lower the brightness, dim the screen
pause: pause the music, pause the song
stop the music: stop the song
resume the music: continue the music
next song: play the next song, skip this song
previous song: play the previous song, go back one song
minimize this window: minimize the window
maximize this window: maximize the window
close this window: close the window
switch window: switch the window
show the desktop: go to the desktop, minimize everything, minimize all windows
snap this window to the left:
snap this window to the right:
lock the laptop: lock the screen, lock the computer
shut down the laptop: turn off the laptop, shut down the computer
restart the laptop: restart the computer
put the laptop to sleep:
cancel the shutdown:
take a screenshot:
what time is it: what is the time
what is the date today: what is the date
how much battery is left: battery percentage
is the wifi connected:
start dictation: type for me
stop dictation: stop typing
ghost mode: start ghost mode
exit ghost mode: stop ghost mode
hand mode: start hand mode
exit hand mode: stop hand mode
show my reminders: what are my reminders
what is on my calendar today: show my calendar
read my emails: check my email, any new mails
read my notifications: show my notifications
read my whatsapp messages:
show my pull requests: show me the pull requests
open github dashboard:
analyse my screen:
what is on my screen:
show numbers: show the numbers
hide the numbers: hide numbers
open settings: open the settings
open the downloads folder: open downloads
open the documents folder: open documents
how is the weather: what is the weather
is it going to rain today:
screen time: what is my screen time today
undo that:
clear the notifications: clear all notifications
give me my briefing:
what did i miss:
copy: copy that
paste: paste that
redo:
select all:
new tab: open a new tab
close tab: close the tab, close this tab
reopen the last tab:
refresh the page:
scroll down:
scroll up:
zoom in:
zoom out:
go back:
go forward:
press enter:
press escape:
cancel the timer: stop the timer
cancel the alarm: turn off the alarm
where was i:
";

/// What stands in front of a name, a number or a text of the speaker's own.
const OPENINGS: &str = "\
set the volume to|make the volume|increase the volume to|reduce the volume to|set the brightness to|make the brightness|increase the brightness to|reduce the brightness to|\
set a timer for|start a timer for|set an alarm for|wake me up at|remind me to|remind me in|\
send a message to|open my chat with|read my messages from|take me to|directions to|how do i get to|\
what is the weather in|how is the weather in|weather in|search for|search the web for|play songs by|play some|\
merge pull request|review pull request|show pull request|click on";

/// The most a match may cost, as a part of its length, and how much clearer it must be than any other command.
const CLOSE: f32 = 0.2;
const CLEARER: f32 = 0.06;
/// A short command ("pause", "go back") has few sounds: one that is swapped for a similar one, not more.
const SHORT: usize = 7;
const SHORT_COST: f32 = 0.45;

struct Saying {
    phones: Vec<u8>,
    words: usize,
    order: &'static str,
}

fn read(said: &'static str, order: &'static str) -> Saying {
    Saying { phones: phrase_phones(said), words: said.split(' ').count(), order }
}

fn whole_sayings() -> &'static Vec<Saying> {
    static LIST: OnceLock<Vec<Saying>> = OnceLock::new();
    LIST.get_or_init(|| {
        WHOLE
            .lines()
            .filter_map(|l| l.split_once(':'))
            .flat_map(|(order, more)| std::iter::once(order).chain(more.split(',').map(str::trim).filter(|m| !m.is_empty())).map(move |said| read(said, order)))
            .collect()
    })
}

fn openings() -> &'static Vec<Saying> {
    static LIST: OnceLock<Vec<Saying>> = OnceLock::new();
    LIST.get_or_init(|| OPENINGS.split('|').map(|o| read(o, o)).collect())
}

/// How far apart two sounds are, as a part of the longer one; None when it is too far for this length.
fn cost(heard: &[u8], saying: &[u8]) -> Option<f32> {
    let longer = heard.len().max(saying.len());
    if longer == 0 || heard.len().abs_diff(saying.len()) * 4 > longer {
        return None;
    }
    let far = phoneme_distance(heard, saying);
    let near = if saying.len() < SHORT { far <= SHORT_COST } else { far <= CLOSE * longer as f32 };
    near.then(|| far / longer as f32)
}

/// The command without a name that this sentence sounds like.
pub(super) fn whole(t: &str) -> Option<String> {
    if t.split(' ').count() > 9 {
        return None;
    }
    // things of the house that sound like a command word and are none
    if t.split(' ').any(|w| matches!(w, "vacuum" | "windows" | "curtains")) {
        return None;
    }
    let heard = phrase_phones(t);
    let mut best: Option<(f32, &Saying)> = None;
    let mut other = f32::INFINITY;
    for s in whole_sayings() {
        let Some(c) = cost(&heard, &s.phones) else { continue };
        match best {
            Some((b, was)) if c >= b => {
                if was.order != s.order {
                    other = other.min(c);
                }
            }
            _ => {
                if let Some((b, _)) = best.filter(|(_, was)| was.order != s.order) {
                    other = other.min(b);
                }
                best = Some((c, s));
            }
        }
    }
    best.filter(|(c, s)| other - c >= CLEARER && !POWER.contains(&s.order)).map(|(_, s)| s.order.to_string())
}

/// The sentence with its first words put right, when they sound like the opening of a command: "start a time for ten
/// minutes" is "start a timer for ten minutes". The rest stays as it was heard.
pub(super) fn opening(t: &str) -> Option<String> {
    let w: Vec<&str> = t.split(' ').collect();
    let phones: Vec<Vec<u8>> = w.iter().take(8).map(|x| phrase_phones(x)).collect();
    let mut best: Option<(f32, usize, &Saying)> = None;
    // spoken like an opening and written as one word less, it is another sentence: "remind me two days before"
    let begins = |o: &str| o.split(' ').zip(&w).take_while(|(a, b)| a == *b).count() >= 2 && o.split(' ').count() <= 3;
    for s in openings().iter().filter(|s| !begins(s.order)) {
        for n in s.words.saturating_sub(1).max(1)..=(s.words + 1).min(phones.len()).min(w.len() - 1) {
            let heard = phones[..n].concat();
            // "plate some taylor swift"; "played some" tells about the past
            let short = s.phones.len() < SHORT && s.words > 1 && w[n - 1] == s.order.rsplit(' ').next().unwrap_or("") && !w[0].ends_with("ed") && phoneme_distance(&heard, &s.phones) <= 0.8;
            let Some(c) = cost(&heard, &s.phones).or(short.then_some(CLOSE)) else { continue };
            // of two that are alike the longer one: "set the volume to", not "set the volume"
            if best.as_ref().is_none_or(|(b, _, was)| c < *b || c == *b && s.words > was.words) {
                best = Some((c, n, s));
            }
        }
    }
    let (_, n, s) = best?;
    let put = format!("{} {}", s.order, w[n..].join(" "));
    (put != t).then_some(put)
}

/// "Redness eighty percent", "cedar volume to thirty five percent": with a number of percent behind it, a sentence without
/// anything else is about the brightness or the volume, whichever it sounds more like.
pub(super) fn percent(t: &str) -> Option<String> {
    const AROUND: &[&str] = &["set", "the", "to", "make", "reduce", "increase", "decrease", "lower", "raise", "turn", "up", "down", "can", "you", "please", "could", "hey", "of", "a", "my", "at", "put"];
    let w: Vec<&str> = t.trim_end_matches(" please").split(' ').collect();
    if w.last() != Some(&"percent") || w.len() < 3 {
        return None;
    }
    let from = (0..w.len() - 1).find(|i| super::super::when::number(&w[*i..w.len() - 1]).is_some_and(|(n, used)| n <= 100 && i + used == w.len() - 1))?;
    let before = &w[..from];
    let strange: Vec<&str> = before.iter().copied().filter(|x| !AROUND.contains(x)).collect();
    if strange.is_empty() || strange.len() > 2 || before.len() > 7 || matches!(strange[0], "battery" | "is" | "was" | "about" | "nearly" | "only" | "almost" | "over" | "under" | "i" | "we" | "what" | "why") {
        return None;
    }
    let far = |want: &str| {
        let want = phrase_phones(want);
        let one = strange.iter().map(|x| phoneme_distance(&phrase_phones(x), &want));
        one.chain([phoneme_distance(&phrase_phones(&strange.join(" ")), &want)]).fold(f32::INFINITY, f32::min) / want.len() as f32
    };
    let (bright, loud) = (far("brightness"), far("volume"));
    if bright.min(loud) > 0.36 || (bright - loud).abs() < 0.12 {
        return None;
    }
    let what = if bright < loud { "brightness" } else { "volume" };
    let verb = if before.iter().any(|x| matches!(*x, "reduce" | "decrease" | "lower" | "down")) {
        "reduce"
    } else if before.iter().any(|x| matches!(*x, "increase" | "raise" | "up")) {
        "increase"
    } else {
        "set"
    };
    Some(format!("{verb} the {what} to {}", w[from..].join(" ")))
}

/// "Prees launch paint", "send a message to mira saint i reached home": a word that has its place in an order and was
/// written as another one.
pub(super) fn small_words(t: &str) -> Option<String> {
    let mut w: Vec<&str> = t.split(' ').collect();
    let like = |x: &str, want: &str, far: f32| x != want && phoneme_distance(&phrase_phones(x), &phrase_phones(want)) <= far;
    let mut changed = false;
    if w.len() > 2 && !matches!(w[0], "play" | "close" | "place") && like(w[0], "please", 0.85) {
        w.remove(0);
        changed = true;
    }
    // "place check the weather", "call you please play believer"
    if w.len() > 2 && w[0] == "place" && matches!(w[1], "check" | "open" | "play" | "turn" | "show" | "close" | "search" | "start" | "stop" | "remind" | "tell") {
        w.remove(0);
        changed = true;
    }
    if w.len() > 3 && w[..3] == ["call", "you", "please"] {
        w.drain(..3);
        changed = true;
    }
    // the first word of an order, with the word behind it: "at meeting to my calendar", "said an alarm for two"
    const FIRST: &[(&str, &str, &str)] = &[
        ("at", "add", "meeting|a|an|event|appointment|dentist|reminder|lunch|dinner"), ("said", "set", "a|an|the|volume|brightness|alarm|timer|up"), ("sat", "set", "a|an|the|volume|brightness|alarm|timer"),
        ("sit", "set", "a|an|the|volume|brightness|alarm|timer"), ("sad", "set", "a|an|the|volume|brightness|alarm|timer"), ("such", "set", "a|an|the|alarm|timer"), ("sand", "send", "a|an|me|him|her"),
        ("send", "set", "alarm|timer|brightness|volume"), ("plate", "play", "some|songs|the|music"), ("pray", "play", "some|songs|the|music"), ("upon", "open", "the|my|a"), ("ton", "turn", "up|down|off|on|the"),
        ("tone", "turn", "up|down|off|on"), ("town", "turn", "up|down|off|on"), ("done", "turn", "up|down|off|on"), ("tick", "take", "a|me"), ("red", "read", "my|the|out"), ("sure", "show", "me|my"), ("shoe", "show", "me|my"),
        ("go", "show", "me"), ("dell", "tell", "me|my"), ("till", "tell", "me"), ("you", "remind", "mind me"), ("remained", "remind", "me"), ("track", "take", "a|me"), ("crack", "track", "claude|cloud|codex|gemini|cursor"),
    ];
    if w.len() > 1 {
        if let Some((_, right, _)) = FIRST.iter().find(|(x, _, next)| *x == w[0] && next.split('|').any(|n| n == w[1] || w[1..].join(" ").starts_with(&format!("{n} ")) && n.contains(' '))) {
            if w[0] == "you" {
                w.remove(0);
            }
            w[0] = right;
            changed = true;
        }
    }
    // "set an alarm for six arm"
    if matches!(w[0], "set" | "wake" | "remind") {
        for i in 1..w.len() {
            let half = match w[i] {
                "arm" | "m" | "em" | "ham" | "aim" | "hem" | "um" | "yam" => "am",
                "bm" | "pim" | "beam" | "pn" | "p.m" => "pm",
                _ => continue,
            };
            if super::super::when::number(&[w[i - 1], ""]).is_some_and(|(n, _)| (1..=12).contains(&n)) {
                w[i] = half;
                changed = true;
            }
        }
    }
    // "messaged teja saying ...", "sent harpreet a whatsapp message saying ...": nobody is named who did it
    if w.len() > 4 && w[2..].contains(&"saying") && matches!(w[0], "messaged" | "texted" | "sent") {
        w[0] = match w[0] {
            "messaged" => "message",
            "texted" => "text",
            _ => "send",
        };
        changed = true;
    }
    if w.len() > 5 && matches!(w[0], "send" | "message" | "text" | "tell") && !w.iter().any(|x| matches!(*x, "saying" | "that")) {
        let from = if w[0] == "send" { 4 } else { 2 };
        if let Some(i) = (from..w.len().min(from + 3)).find(|i| w.len() > i + 1 && matches!(w[*i], "saint" | "seeing" | "sing" | "sane" | "sayin" | "staying" | "singh" | "sign" | "sain" | "scene")) {
            w[i] = "saying";
            changed = true;
        }
    }
    changed.then(|| w.join(" "))
}

/// One word is wrong and the words around it leave only one meaning: "set an theme for eight am", "tubel me when claude is
/// done", "how is codex dang". A merge is still asked about, and nothing here switches the laptop off.
pub(super) fn frame(t: &str) -> Option<String> {
    const AGENTS: &[&str] = &["claude", "cloud", "codex", "gemini", "cursor", "antigravity", "copilot"];
    const OTHER: &[&str] = &["cancel", "stop", "delete", "remove", "clear", "need", "want", "had", "has", "have", "is", "was", "got", "bought", "forgot", "not", "about", "without", "and", "but", "with", "there's", "it's", "hear", "heard",
        "there", "any", "this", "that", "what", "which", "when", "why", "how", "my", "the", "your", "her", "his", "our", "for", "to", "of", "in", "on", "at", "i", "we", "he", "she", "they", "you", "it", "put", "see", "show", "check", "tell", "ask", "like", "use", "missed", "slept"];
    let w: Vec<&str> = t.split(' ').collect();
    let n = w.len();
    let number = |from: usize| super::super::when::number(w.get(from..)?).map(|(_, used)| from + used);
    // "... for ten minutes", "... for half past seven", "... for eight am": where it ends
    let long = |from: usize| number(from).is_some_and(|i| i + 1 == n && matches!(w[i], "minutes" | "minute" | "seconds" | "hours" | "hour"));
    let clock = |from: usize| number(from).is_some_and(|i| matches!(w.get(i..), Some(["am" | "pm"] | ["am" | "pm", "tomorrow"])));
    if n >= 5 && matches!(w[1], "a" | "an" | "the") && w[3] == "for" && !OTHER.contains(&w[0]) {
        let known = matches!(w[0], "set" | "start") || matches!(w[2], "timer" | "alarm");
        if known && long(4) && matches!(w[2], "timer" | "time" | "tamer" | "tyre" | "tire" | "team" | "tema" | "tiger" | "dimer" | "diamond" | "theme" | "demo") {
            return Some(format!("set a timer for {}", w[4..].join(" ")));
        }
        if known && clock(4) {
            return Some(format!("set an alarm for {}", w[4..].join(" ")));
        }
    }
    let agent = |x: &str| -> Option<&'static str> {
        let (heard, sayable) = (phrase_phones(x), x.len() > 3 && !matches!(x, "class" | "course" | "close" | "closed" | "clouds" | "clothes" | "cause"));
        AGENTS.iter().copied().find(|a| *a == x).or_else(|| {
            AGENTS.iter().filter(|_| sayable).map(|a| (phrase_phones(a), *a)).map(|(p, a)| (phoneme_distance(&heard, &p) / p.len() as f32, a)).filter(|(c, _)| *c <= 0.2).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, a)| a)
        })
    };
    match w[..] {
        ["show" | "open" | "review" | "explain", x, "request", ..] if x != "pull" && number(3).is_some() => return Some(format!("{} pull request {}", w[0], w[3..].join(" "))),
        [_, "me", "when" | "from" | "one" | "then" | "went" | "wen", x, "is", "done" | "finished"] => {
            if let Some(a) = agent(x) {
                return Some(format!("tell me when {a} is done"));
            }
        }
        ["how", "is", x] | ["how", "is", x, _] => {
            if let Some(a) = agent(x) {
                return Some(format!("how is {a} doing"));
            }
        }
        ["is", x, "done"] | ["is", x, "finished"] => {
            if let Some(a) = agent(x) {
                return Some(format!("is {a} done"));
            }
        }
        // only looked at, never merged: "shople request twelve"
        [x, "request", ..] if number(2).is_some() && !x.starts_with('m') && !matches!(x, "close" | "approve" | "a" | "the" | "my") => return Some(format!("show pull request {}", w[2..].join(" "))),
        ["reduce" | "revue" | "renew" | "reveal" | "with" | "view", "pull", "request", ..] => return Some(format!("review {}", w[1..].join(" "))),
        ["merge", "request", ..] if number(2).is_some() => return Some(format!("merge pull request {}", w[2..].join(" "))),
        ["merge", "pull", _, ..] | ["merge", _, "request", ..] if number(3).is_some() => return Some(format!("merge pull request {}", w[3..].join(" "))),
        [x, "to", ..] if n <= 5 && !matches!(x, "talk" | "listen" | "speak" | "say" | "reply" | "welcome" | "thanks" | "due" | "want" | "used" | "compared" | "next" | "add" | "send" | "according" | "similar" | "need" | "have" | "like") => {
            let name = w[2..].join(" ");
            if crate::app_registry::lookup_strict(&name).is_some() {
                return Some(format!("switch to {name}"));
            }
        }
        _ => {}
    }
    // "puts on some music", "changes the name of ...": nobody is named, so it is an order
    let power = w.iter().any(|x| matches!(*x, "laptop" | "computer" | "pc" | "system"));
    let base = match w[0] {
        "changes" => "change",
        x => x.strip_suffix('s').unwrap_or(""),
    };
    if n >= 3 && !power && matches!(base, "put" | "change" | "open" | "play" | "show" | "set" | "turn" | "close" | "send" | "take" | "increase" | "decrease" | "reduce" | "remind" | "tell") {
        return Some(format!("{base} {}", w[1..].join(" ")));
    }
    None
}

/// "Open my covered with ayesha", "open gurpreet's cat": an app of that name is not here, a chat is meant.
pub(super) fn chat(t: &str) -> Option<String> {
    let w: Vec<&str> = t.split(' ').collect();
    match w[..] {
        ["open", "my", "with", _, ..] if w.len() <= 5 => Some(format!("open my chat with {}", w[3..].join(" "))),
        ["open", "my", _, "with", _, ..] if w.len() <= 6 && !matches!(w[2], "file" | "document" | "folder" | "project" | "notes") => Some(format!("open my chat with {}", w[4..].join(" "))),
        ["open", who, "cat" | "chats" | "chart" | "jat" | "chad" | "shot" | "chit" | "that" | "hat"] if who.ends_with("'s") => Some(format!("open {who} chat")),
        // "open simran shack", "open sized chit"
        ["open", who, "chad" | "ched" | "chit" | "jat" | "shack" | "shat"] if !matches!(who, "the" | "a" | "my" | "new" | "this" | "google" | "team" | "teams" | "group" | "live" | "snap") => Some(format!("open {who}'s chat")),
        _ => None,
    }
}

/// "Upon chrome", "clothes the notepad": the verb is misheard, the app is one that is here.
pub(super) fn app(t: &str) -> Option<String> {
    const VERBS: [(&str, &str); 7] = [("open", "open"), ("open the", "open"), ("launch", "open"), ("start", "open"), ("go to", "open"), ("switch to", "switch to"), ("close", "close")];
    let w: Vec<&str> = t.split(' ').collect();
    if w.len() < 2 || w.len() > 6 {
        return None;
    }
    (1..w.len().min(3)).find_map(|n| {
        let name = w[n..].join(" ");
        crate::app_registry::lookup_strict(&name)?;
        let heard = phrase_phones(&w[..n].join(" "));
        let (far, verb) = VERBS.iter().map(|(said, verb)| (phoneme_distance(&heard, &phrase_phones(said)), *verb)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        (far <= if n == 1 { 1.0 } else { 0.8 }).then(|| format!("{verb} {name}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_saying_is_a_command_the_grammars_know() {
        let mut wrong = Vec::new();
        for line in WHOLE.lines().filter_map(|l| l.split_once(':')) {
            let (label, _) = crate::wordings::result(line.0);
            assert!(!matches!(label.as_str(), "talk" | "NOT UNDERSTOOD" | "greeting" | "continue"), "{}: {label}", line.0);
            for other in line.1.split(',').map(str::trim).filter(|m| !m.is_empty()) {
                let got = crate::wordings::result(other).0;
                if got != label {
                    wrong.push(format!("{other} is {got}, {} is {label}", line.0));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn what_sounds_like_a_command_is_one() {
        for (heard, order) in [("dim the skin", "brightness down"), ("handmade", "hand mode"), ("go back on song", "previous song"), ("undo what", "undo that")] {
            assert_eq!(whole(heard).as_deref(), Some(order), "{heard}");
        }
        assert_eq!(opening("start a time for ten minutes").as_deref(), Some("start a timer for ten minutes"));
        for (heard, order) in [("said an alarm for two am", "set an alarm for two am"), ("plate some taylor swift", "play some taylor swift")] {
            assert_eq!(opening(heard).as_deref(), Some(order), "{heard}: {:?}", crate::rephrase::by_sound(heard, false));
        }
        for (heard, order) in [
            ("redness eighty percent", Some("set the brightness to eighty percent")), ("cedar volume to thirty five percent", Some("set the volume to thirty five percent")),
            ("reduce the business to forty percent", Some("reduce the brightness to forty percent")), ("battery eighty percent", None), ("prices went up by ten percent", None), ("the exam was only fifty percent", None),
        ] {
            assert_eq!(percent(heard).as_deref(), order, "{heard}");
        }
        for (heard, order) in [
            ("set an theme for eight am", Some("set an alarm for eight am")), ("said a timer for five minutes", Some("set a timer for five minutes")), ("start a team for ten minutes", Some("set a timer for ten minutes")),
            ("tubel me when claude is done", Some("tell me when claude is done")), ("how is codex dang", Some("how is codex doing")), ("merge poell request three in nexus", Some("merge pull request three in nexus")),
            ("puts on some music", Some("put on some music")), ("tell me from codex is done", Some("tell me when codex is done")), ("tell me from where he is", None),
            ("show poell request seven in nexus", Some("show pull request seven in nexus")), ("show my request to him", None), ("how is kursa doing", Some("how is cursor doing")), ("how is mom doing", None), ("is dinner done", None), ("shople request twelve nexus", Some("show pull request twelve nexus")), ("puts the laptop to sleep", None), ("set the table for ten people", None), ("cancel the alarm for eight am", None), ("there an alarm for ten am", None), ("i want a break for ten minutes", None),
        ] {
            assert_eq!(frame(heard).as_deref(), order, "{heard}");
        }
        assert_eq!(chat("open my covered with ayesha").as_deref(), Some("open my chat with ayesha"));
        assert_eq!(chat("open simran shack").as_deref(), Some("open simran's chat"));
        assert_eq!(chat("open gurpreet's cat").as_deref(), Some("open gurpreet's chat"));
        assert_eq!(small_words("prees launch paint").as_deref(), Some("launch paint"));
        assert_eq!(small_words("send a message to mira saint i reached home").as_deref(), Some("send a message to mira saying i reached home"));
        assert_eq!(small_words("you mind me to send the report at one pm").as_deref(), Some("remind me to send the report at one pm"));
        assert_eq!(small_words("said an alarm for two am").as_deref(), Some("set an alarm for two am"));
        assert_eq!(small_words("set an alarm for six arm").as_deref(), Some("set an alarm for six am"));
        assert_eq!(small_words("messaged teja saying i reached home").as_deref(), Some("message teja saying i reached home"));
        assert_eq!(small_words("play some music"), None);
        for no in ["the skin is dry", "we went back", "the winter was long", "thanks", "i love my window", "turn on the vacuum", "shock down my laptop", "sit down the laptop", "close the laptop"] {
            assert_eq!(whole(no), None, "{no}");
        }
    }
}
