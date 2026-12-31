//! Requests that need no name: volume, brightness, windows, music buttons, the modes, timers, the alarm, the mail digest,
//! today's plan, the weather. People put the same few words in any order ("volume little up", "put the volume high",
//! "sound is too low, raise it"), so here the order does not count, but EVERY word does: one word that is not on the
//! lists of its subject ("the volume of traffic is high", "i paused the music yesterday") and nothing happens. Pure.

use super::shape;
use super::when;

/// Words that change nothing about any of these requests.
const SMALL: &[&str] = &[
    "the", "my", "this", "that", "a", "an", "of", "on", "to", "for", "at", "it", "is", "be", "should", "must", "need", "needs", "has", "have", "want", "would",
    "like", "i", "you", "we", "me", "us", "get", "give", "do", "make", "put", "set", "keep", "take", "turn", "bring", "let", "go", "some", "any", "please", "just", "now",
    "only", "itself", "so", "and", "then", "can", "could", "karo", "kar", "kardo", "karna", "kijiye", "mujhe", "ko", "ka", "ki", "ke", "zara", "sir", "right", "again",
];
/// A sentence that begins with one of these asks something.
const ASKS: &[&str] = &["is", "are", "was", "were", "did", "does", "has", "had", "what", "why", "how", "when", "where", "who", "which", "whose"];

struct Words<'a> {
    w: Vec<&'a str>,
}

impl Words<'_> {
    fn has(&self, list: &[&str]) -> bool {
        self.w.iter().any(|w| list.contains(w))
    }
    /// Is every word on one of the lists?
    fn only(&self, lists: &[&[&str]]) -> bool {
        self.w.iter().all(|w| SMALL.contains(w) || lists.iter().any(|l| l.contains(w)))
    }
    fn together(&self, pair: &[&str]) -> bool {
        self.w.windows(pair.len()).any(|x| x == pair)
    }
    fn asks(&self) -> bool {
        self.w.first().is_some_and(|w| ASKS.contains(w))
    }
    /// "i am at full volume" is about the speaker; "i want", "i cannot hear" ask for something.
    fn about_me(&self) -> bool {
        self.has(&["i", "we"]) && !self.has(&["want", "need", "cannot", "like", "let", "can", "could"])
    }
}

/// "should be muted", "i want it paused": the verb in it. In "i paused the music" it stays, and matches nothing.
fn verbs_only(t: &str) -> Vec<&str> {
    let w: Vec<&str> = t.split(' ').collect();
    let asked = w.iter().any(|x| matches!(*x, "want" | "need" | "needs" | "should" | "must" | "be" | "get" | "would"));
    w.into_iter().map(|x| if asked { shape::from_done(x).filter(|_| x != "open").unwrap_or(x) } else { x }).collect()
}

/// The sentence a grammar knows, or nothing. `t` is bare and lower case.
pub(super) fn known(t: &str) -> Option<String> {
    if t.split(' ').count() > 16 {
        return None;
    }
    let mut s = Words { w: verbs_only(t) };
    // "monday's schedule", "the week's meetings"
    for w in &mut s.w {
        if let Some(day) = w.strip_suffix("'s").filter(|d| DAYS.contains(d) || matches!(*d, "week" | "day")) {
            *w = day;
        }
    }
    level(&s, true)
        .or_else(|| level(&s, false))
        .or_else(|| window(&s))
        .or_else(|| music(&s))
        .or_else(|| modes(&s))
        .or_else(|| clocks(&s))
        .or_else(|| screen(&s))
        .or_else(|| mail(&s))
        .or_else(|| plans(&s))
        .or_else(|| whatsapp(&s))
        .or_else(|| undo(&s))
}

// ── volume and brightness ──

const SOUND: &[&str] = &["volume", "sound", "audio", "awaaz", "awaz", "loudness", "volumes"];
const LIGHT: &[&str] = &["brightness", "backlight"];
const SCREEN: &[&str] = &["screen", "display", "monitor"];
const MACHINE: &[&str] = &["laptop", "computer", "system", "pc", "device", "speaker", "speakers", "machine"];
const UP: &[&str] = &["increase", "raise", "boost", "pump", "bump", "crank", "whack", "jack", "step", "amplify", "enhance", "badhao", "badha", "louder", "brighter", "brighten", "lighten", "strengthen", "ramp", "push"];
const DOWN: &[&str] = &["decrease", "reduce", "lower", "soften", "quieten", "quieter", "softer", "drop", "dial", "cut", "slow", "dim", "dimmer", "darken", "darker", "lessen", "tone", "knock"];
const HIGH: &[&str] = &["high", "higher", "more", "loud", "bright", "zyada", "jyada", "big", "much"];
const LOW: &[&str] = &["low", "less", "soft", "quiet", "dark", "kam", "dull", "faint", "small"];
const LITTLE: &[&str] = &["little", "bit", "slightly", "lot", "somewhat", "thoda", "touch", "notch", "tad", "too", "very", "enough", "not", "properly", "percent", "level", "by", "in"];
const PAIN: &[&str] = &["cannot", "hear", "see", "anything", "clearly", "coming", "hurting", "paining", "ears", "eyes"];
const ALL: &[&str] = &["full", "max", "maximum", "highest", "fully", "half", "maxed", "out"];

fn level(s: &Words, sound: bool) -> Option<String> {
    let (noun, says_it): (&[&str], &[&str]) = if sound { (SOUND, &["louder", "quieter", "softer", "loud"]) } else { (LIGHT, &["brighter", "brighten", "dim", "dimmer", "darken", "darker", "bright", "dark", "lighten"]) };
    let other = if sound { LIGHT } else { SOUND };
    let lights: &[&str] = &["light", "lights"];
    let named = s.has(noun) || s.has(says_it) || !sound && s.has(SCREEN) && s.has(lights);
    if sound && s.has(&["mute", "unmute", "silent", "silence"]) || sound && s.has(SOUND) {
        if let Some(m) = mute(s) {
            return Some(m);
        }
    }
    if !named || s.has(other) || s.asks() || s.about_me() || sound && s.has(SCREEN) && !s.has(SOUND) {
        return None;
    }
    // the number, and the words around it
    let mut number: Option<(u32, bool)> = None;
    let mut words: Vec<&str> = Vec::with_capacity(s.w.len());
    let mut i = 0;
    while i < s.w.len() {
        match when::number(&s.w[i..]).filter(|(n, _)| *n <= 100) {
            Some((n, used)) => {
                let by = i > 0 && s.w[i - 1] == "by";
                let to = i > 0 && matches!(s.w[i - 1], "to" | "at");
                let more = matches!(s.w[i + used..].iter().find(|w| **w != "percent"), Some(&("more" | "less" | "up" | "down" | "higher" | "lower")));
                if number.replace((n, (by || more) && !to)).is_some() {
                    return None;
                }
                i += used;
            }
            None => {
                words.push(s.w[i]);
                i += 1;
            }
        }
    }
    let r = Words { w: words };
    let hurts: &[&str] = if sound { &["ears"] } else { &["eyes"] };
    let screen: &[&[&str]] = if sound { &[SOUND, MACHINE] } else { &[LIGHT, SCREEN, lights, MACHINE] };
    let fine = r.w.iter().all(|w| {
        SMALL.contains(w) || [UP, DOWN, HIGH, LOW, LITTLE, PAIN, ALL].iter().any(|l| l.contains(w)) || screen.iter().any(|l| l.contains(w)) || matches!(*w, "up" | "down" | "adjust" | "change" | "fix")
    });
    if !fine || r.has(&["ears", "eyes"]) && !r.has(hurts) {
        return None;
    }
    let name = if sound { "volume" } else { "brightness" };
    let (up, down) = (r.has(&["up"]), r.has(&["down"]));
    let (raise, lower) = (r.has(UP), r.has(DOWN));
    let (high, low) = (r.has(HIGH), r.has(LOW));
    // "too low", "very less", "not enough" complain: the opposite is wanted
    let complains = r.has(&["too", "very", "hurting", "paining", "cannot", "enough", "not"]) || r.together(&["so", "low"]) || r.together(&["so", "loud"]);
    // "less bright", "not so loud", "do not keep it loud" want less of it; "less dim" more
    let loud: &[&str] = if sound { &["loud", "louder", "high", "noisy"] } else { &["bright", "brighter", "high"] };
    let dim: &[&str] = if sound { &["quiet", "soft", "low", "faint"] } else { &["dim", "dark", "dull", "low", "faint"] };
    let less = |of: &[&str]| r.w.windows(2).any(|p| matches!(p[0], "less" | "so" | "that" | "much" | "not") && of.contains(&p[1])) && (r.has(&["less", "not"]) || !r.has(&["not"]) && r.together(&["so", p_first(of, &r)]));
    let how = if up == down && less(loud) && !r.has(&["cannot", "enough"]) {
        false
    } else if up == down && less(dim) && r.has(&["less", "not", "so"]) {
        true
    } else if up == down && r.has(&["too", "very", "bit", "little"]) && r.has(dim) && !raise && !r.has(&["keep", "make", "put", "set", "turn", "bring", "want"]) && r.has(&["is", "too", "very"]) {
        true
    } else if up != down {
        up
    } else if raise != lower {
        raise
    } else if raise || lower {
        return None;
    } else if r.has(&["cannot"]) {
        true
    } else if r.has(&["not", "enough"]) && (high || r.has(&["enough"])) && !low {
        true
    } else if high != low && !(high && r.w == ["much"]) {
        if complains { low } else { high }
    } else {
        if let Some((n, false)) = number {
            return Some(format!("set the {name} to {n}"));
        }
        return match () {
            () if r.has(&["half"]) => Some(format!("set the {name} to 50")),
            () if r.has(ALL) => Some(format!("set the {name} to 100")),
            () => None,
        };
    };
    match number {
        Some((n, true)) => Some(format!("{} the {name} by {n}", if how { "increase" } else { "decrease" })),
        // "turn it down to 20"
        Some((n, false)) => Some(format!("set the {name} to {n}")),
        None if r.has(ALL) && how => Some(format!("set the {name} to 100")),
        None if r.has(&["half"]) => Some(format!("set the {name} to 50")),
        None => Some(format!("{} the {name}", if how { "increase" } else { "decrease" })),
    }
}

/// The first word of `of` that is said, or "".
fn p_first<'a>(of: &[&'a str], s: &Words) -> &'a str {
    of.iter().copied().find(|x| s.has(&[x])).unwrap_or("")
}

fn mute(s: &Words) -> Option<String> {
    if s.asks() || s.about_me() || !s.only(&[SOUND, MACHINE, &["mute", "unmute", "silent", "silence", "off", "remove", "cancel", "no", "band", "cut", "back", "switch", "kill", "everything", "return", "chalu", "restore", "from", "mode", "shut"]]) {
        return None;
    }
    let quiet = s.has(&["mute", "silent", "silence"]);
    let undo = s.has(&["unmute", "remove", "cancel"]) || quiet && s.has(&["off", "from", "no"]);
    if quiet || s.has(&["unmute"]) {
        return Some(if undo { "unmute the laptop" } else { "mute the laptop" }.into());
    }
    // "no sound", "sound off", "cut the sound" ... and "sound back on"
    if s.has(&["off", "no", "band", "cut", "kill", "shut"]) {
        return Some("mute the laptop".into());
    }
    let on = s.has(&["back", "chalu", "return", "restore"]) || s.w.first() == Some(&"on") || s.w.last() == Some(&"on") || s.together(&["turn", "on"]) || s.together(&["switch", "on"]);
    on.then(|| "unmute the laptop".into())
}

// ── windows ──

const WINDOW: &[&str] = &["window", "windows", "it", "app", "application", "program", "tab", "screen"];
/// "The window I am in", "whatever is open", "the app in front".
const HERE: &[&str] = &["current", "active", "open", "opened", "one", "front", "in", "whatever", "what", "am", "looking", "here", "isko", "ise", "ye", "yeh", "is", "wala", "wali", "focused", "working", "from", "with", "thing"];

/// "Out of the way", "away", "to the taskbar".
fn out_of_sight(s: &Words) -> bool {
    s.has(&["away", "taskbar"]) || s.has(&["out", "aside"]) && s.has(&["way"])
}

fn window(s: &Words) -> Option<String> {
    let full = s.together(&["full", "screen"]) || s.has(&["fullscreen"]);
    let named = s.has(&["window", "windows"]);
    // "whatever is open", "the app in front", "the program i am in": the window of now
    let front = named || s.has(&["app", "application", "program", "whatever"]) && (s.has(&["this", "current", "front", "active", "open", "whatever"]) || s.together(&["i", "am"])) || s.has(&["isko", "ise", "ye", "yeh"]) || s.together(&["what", "is", "open"]);
    let it = s.has(&["this", "it", "that"]);
    let mine = s.together(&["i", "am"]) || s.together(&["i", "was"]) || s.together(&["i", "had"]);
    if s.asks() && !s.has(&["what", "whatever"]) || s.about_me() && !s.has(&["back"]) && !mine {
        return None;
    }
    let small_window = s.together(&["window", "is"]) || s.together(&["it", "is"]);
    let screen: &[&str] = &["full", "screen", "fullscreen"];
    // the desktop
    let down: &[&str] = &["minimize", "hide", "down", "drop", "shrink", "away", "aside", "way", "clear", "out", "niche", "close", "collapse", "push", "small", "smaller", "taskbar", "rid"];
    let everything = s.has(&["everything", "sab", "sabhi", "sare", "saare", "saari", "sari"]) || s.has(&["windows", "window", "apps"]) && s.has(&["all", "every", "each"]) || s.w == ["minimize", "all"] || s.has(&["minimize"]) && (s.together(&["all", "of", "them"]) || s.together(&["whole", "lot"])) || s.has(&["windows"]) && out_of_sight(s) && !s.has(&["this"]);
    if everything && !s.has(&["close"]) && s.has(down) && s.only(&[WINDOW, down, &["everything", "sab", "sabhi", "sare", "saare", "saari", "sari", "kuch", "apps", "taskbar", "move", "all", "every", "open", "opened", "from", "in", "front", "send", "off", "else", "each", "of", "them", "whole", "lot", "these", "get", "take", "for", "now"]]) {
        return Some("show desktop".into());
    }
    let to_desktop: &[&str] = &["show", "go", "take", "see", "bring", "clear", "back", "want", "switch", "get", "jump", "straight", "open", "reveal", "uncover", "head", "return", "move", "dikhao", "jao", "chalo", "need", "let", "display", "view", "come", "up"];
    if s.has(&["desktop"]) && (s.has(to_desktop) || s.w.len() <= 2) && s.only(&[to_desktop, &["desktop", "home", "screen", "main", "pe", "par", "directly", "over", "view"]]) && !(s.has(&["put"])) || s.together(&["home", "screen"]) && s.only(&[to_desktop, &["home", "screen"]]) {
        return Some("show desktop".into());
    }
    // out of full screen
    let undone: &[&str] = &["out", "exit", "leave", "stop", "quit", "off", "remove", "no", "not", "cancel", "come", "undo", "end", "close", "band", "disable"];
    if (full || s.has(&["maximize"]) && s.has(&["undo", "cancel"])) && s.has(undone) && s.only(&[WINDOW, screen, undone, &["from", "mode", "more", "maximize", "anymore", "hatao"]]) {
        return Some("restore this window".into());
    }
    // to one side
    let place: &[&str] = &["side", "half", "hand", "corner", "edge", "screen", "in", "onto", "into", "mein", "me", "par", "pe", "with", "portion", "part", "area", "over"];
    let side = match (s.has(&["left"]), s.w.contains(&"right")) {
        (true, false) => Some("left"),
        (false, true) => Some("right"),
        _ => None,
    };
    let moves: &[&str] = &["snap", "stick", "shift", "tile", "send", "move", "dock", "place", "chuck", "throw", "push", "pin", "align", "slide", "drag", "bung", "pop", "fix", "attach", "arrange", "park", "shove", "fit", "position", "resize", "use", "lagao", "rakho"];
    if let Some(side) = side.filter(|_| s.only(&[WINDOW, HERE, &["left", "right"], place, moves])) {
        // "window left", "half screen left", "move it to the left side", "this on the left please"
        let split = s.has(&["half"]) && s.has(&["screen", "window"]);
        let ordered = s.has(moves) || s.has(&["put", "should", "take", "keep", "set", "want", "make", "bring", "needs", "need", "let", "get", "be"]);
        if named && (ordered || s.w.len() <= 5) && !(s.has(&["is"]) && !ordered) || split || ordered && s.has(&["this", "it"]) && (s.has(&["side", "half", "snap", "dock", "tile"]) || s.has(&["on", "to", "it"])) && (s.has(moves) || s.has(&["put", "keep"])) || s.w.len() == 2 && s.has(&["snap", "tile", "dock"]) {
            return Some(format!("snap this window to the {side}"));
        }
    }
    // the one before
    let turn: &[&str] = &[
        "change", "switch", "previous", "last", "other", "another", "flip", "back", "between", "toggle", "jump", "cycle", "next", "hop", "alternate", "earlier", "was", "from", "one", "swap", "show", "see", "move", "return", "before", "had", "badlo", "over", "up", "second", "shift", "different",
        "in", "through", "using", "open", "dusra", "dusri", "pichla", "rotate", "my", "pichli", "doosra", "doosri", "pe", "par", "jao", "dikhao", "kholo", "go", "app", "apps", "press",
    ];
    let which = s.has(&["previous", "last", "other", "another", "next", "before", "second", "different", "earlier", "dusra", "dusri", "pichla", "pichli", "doosra", "doosri"]);
    let changes = s.has(&["change", "switch", "flip", "toggle", "cycle", "between", "swap", "badlo", "rotate", "alternate"]);
    let apps = !named && (s.has(&["app"]) && which && (changes || s.has(&["back", "go"])) || s.w == ["switch", "app"] || s.w == ["switch", "apps"] || s.w == ["change", "app"]);
    if (named || apps) && (which || changes) && !s.has(&["restore", "reopen"]) && !(s.has(&["yesterday"])) && !(s.has(&["windows"]) && s.has(&["last", "previous"]) && s.has(&["open"])) && s.only(&[&["window", "windows"], turn]) {
        return Some("switch to the previous window".into());
    }
    if s.together(&["alt", "tab"]) && s.only(&[&["alt", "tab", "press", "hit", "do"]]) {
        return Some("switch to the previous window".into());
    }
    // bigger
    let grow: &[&str] = &["maximize", "expand", "enlarge", "bigger", "larger", "big", "large", "stretch", "fill", "cover", "bada", "badi", "blow", "whole", "entire", "full", "widen"];
    let grown = s.has(&["maximize", "expand", "enlarge", "stretch", "fill", "cover", "blow", "bada", "badi", "full"]) || full || s.has(&["big", "bigger", "larger", "large", "whole", "entire"]) && (s.has(&["make", "want", "put", "should", "needs", "need", "use", "get"]));
    let says_so = s.has(&["maximize"]) || full || named || s.has(&["fill", "cover", "whole", "full"]) && s.has(&["screen", "size"]) || it && s.has(&["expand", "enlarge", "bigger", "larger", "big", "stretch"]);
    if grown && says_so && !(s.has(&["volume", "sound", "text", "font"])) && s.only(&[WINDOW, HERE, screen, grow, &["size", "into", "mode", "see", "show", "view", "fully", "completely", "too", "small", "up", "switch", "display", "across", "over", "use", "out", "play", "watch", "very", "using"]]) && !(s.has(&["is"]) && !small_window && !s.has(&["whatever", "what"])) && !(s.has(&["is"]) && !s.has(&["make", "too", "small", "maximize", "expand"])) {
        let alone = s.w.iter().all(|w| matches!(*w, "full" | "the" | "a"));
        return (!alone && !(s.w.len() == 2 && s.has(&["full"]) && s.has(&["it"]))).then(|| "maximize this window".into());
    }
    if !(front || it || s.has(&["minimize", "restore", "unmaximize", "size"])) {
        return None;
    }
    // back to how it was
    let normal: &[&str] = &["restore", "unminimize", "back", "normal", "size", "original", "previous", "come", "earlier", "return", "unmaximize", "undo", "reset", "wapas", "lao", "show", "again", "actual", "usual", "its", "regular", "default", "was", "how", "way", "before", "down"];
    if s.has(&["windows"]) && !s.has(&["this", "switch"]) && s.has(&["restore", "back", "reopen"]) && s.only(&[&["windows", "all", "restore", "back", "reopen", "open", "everything", "were", "was"]]) {
        return Some("reopen my session".into());
    }
    let restores = s.has(&["restore", "unminimize", "unmaximize"]) || s.has(&["normal", "original", "actual", "usual", "regular", "default"]) && (named || s.has(&["size"])) || named && (s.has(&["wapas", "return", "reset"]) || s.has(&["back"]) && !s.has(&["go"]) || s.has(&["show"]) && s.has(&["again"]));
    if restores && s.only(&[WINDOW, HERE, normal, &["all"]]) && !(s.w == ["restore"]) && !(s.has(&["size"]) && s.w.len() <= 2) {
        return Some("restore this window".into());
    }
    if s.has(&["smaller", "small", "chota", "choti"]) && named && s.has(&["make", "want", "should", "put", "chota", "choti", "karo"]) && s.only(&[WINDOW, HERE, &["smaller", "small", "size", "chota", "choti", "too", "big"]]) {
        return Some("make the window smaller".into());
    }
    let shrink: &[&str] = &["minimize", "hide", "down", "taskbar", "shrink", "away", "lower", "collapse", "tuck", "push", "send", "drop", "move", "way", "out", "aside", "niche", "neeche", "into", "while", "sight", "now"];
    let shrinks = s.has(&["minimize"]) || (named || it && s.has(&["hide"])) && (s.has(&["hide", "shrink", "lower", "collapse", "tuck", "niche", "neeche"]) || out_of_sight(s) || s.has(&["down"]) && !s.has(&["close", "shut"]));
    if shrinks && !s.has(&["rid"]) && s.only(&[WINDOW, HERE, shrink]) {
        return Some("minimize this window".into());
    }
    let shut: &[&str] = &["close", "shut", "exit", "quit", "band", "rid", "kill", "end", "gone", "remove", "done", "finish", "finished", "hatao", "dismiss", "leave"];
    // "i want this windows closed" is one window misheard
    let one = s.has(&["window"]) || s.has(&["windows"]) && s.has(&["this"]) || front && !named || s.has(&["screen"]) && s.has(&["this"]) || s.has(&["app", "program"]) && s.w.len() <= 3 || s.together(&["this", "one"]) || it && s.has(&["close"]) && s.has(&["down"]);
    let closes = s.has(shut) || s.has(&["not"]) && s.has(&["need", "want"]) && s.has(&["this"]);
    if one && closes && !everything && !(s.has(&["is"]) && !s.has(&["whatever", "what"])) && s.only(&[WINDOW, HERE, shut, &["down", "off", "from", "out", "not", "anymore", "longer", "no", "more"]]) {
        return Some("close this window".into());
    }
    None
}

// ── music ──

const MUSIC: &[&str] = &["music", "song", "songs", "track", "tune", "tunes", "gaana", "gana", "gaane", "playback", "playlist", "tracks"];

fn music(s: &Words) -> Option<String> {
    let named = s.has(MUSIC);
    let hits = s.has(&["hit", "press", "tap", "click"]) && !named;
    if s.asks() && !s.w.starts_with(&["how", "about"]) {
        return None;
    }
    let pause: &[&str] = &["pause", "hold", "roko", "roka", "halt", "freeze"];
    let player: &[&str] = &["spotify", "youtube", "video", "movie", "player", "podcast", "audio"];
    let brief: &[&str] = &["minute", "second", "moment", "while", "sometime", "button", "hit", "press", "tap", "click", "there", "bit", "one", "in"];
    if s.has(pause) && (named || hits || s.w.iter().all(|w| pause.contains(w) || SMALL.contains(w) || brief.contains(w))) && !s.about_me() && s.only(&[MUSIC, pause, brief, player]) || s.has(pause) && s.has(player) && !s.about_me() && s.only(&[MUSIC, pause, brief, player]) {
        return Some("pause".into());
    }
    if s.has(pause) && s.has(&["playing"]) && s.has(&["what", "whatever"]) && s.only(&[MUSIC, pause, &["what", "whatever", "playing"]]) || named && s.has(&["break", "pause"]) && s.has(&["give", "take"]) && s.only(&[MUSIC, &["break", "pause", "from"]]) {
        return Some("pause".into());
    }
    let from_there: &[&str] = &["from", "where", "stopped", "was", "left", "off", "there", "same", "place"];
    let goes_on: &[&str] = &["resume", "continue", "unpause", "carry", "going", "play", "start", "playing", "hit", "press", "tap", "click", "button", "with", "on"];
    // "put the music back on", "phir se music chalao", "play from where you left"
    let whole_music = s.has(&["music", "playback", "gaana", "gaane"]);
    let again: &[&str] = &["back", "wapas", "phir", "se", "restart", "again", "music", "playback", "gaana", "gaane", "play", "playing", "start", "chalao", "lagao", "bajao", "switch", "going"];
    if whole_music && s.has(&["back", "wapas", "phir", "restart"]) && !s.about_me() && !s.has(&["go"]) && s.only(&[again]) {
        return Some("resume".into());
    }
    if s.has(&["play", "start", "continue"]) && s.together(&["from", "where"]) && s.has(&["stopped", "left", "paused", "was"]) && s.only(&[MUSIC, goes_on, from_there, &["paused"]]) {
        return Some("resume".into());
    }
    if s.w == ["play", "again"] || s.w == ["start", "playing", "again"] || s.w == ["let", "it", "play"] || named && s.w.starts_with(&["go"]) && s.has(&["on", "ahead"]) && s.has(&["with"]) && s.only(&[MUSIC, &["with", "ahead"]]) {
        return Some("resume".into());
    }
    if s.has(&["resume", "continue", "unpause", "carry"]) && (named || s.has(player) || s.w.len() <= 2) && !s.about_me() && s.only(&[MUSIC, goes_on, from_there, player]) {
        return Some("resume".into());
    }
    if (s.has(&["play", "start"]) && (s.has(&["again", "back"]) && (named || s.together(&["play", "it", "again"])) && s.has(&["from", "stopped", "it", "going"]) || hits)) && s.only(&[MUSIC, goes_on, from_there]) {
        return Some("resume".into());
    }
    if s.has(&["keep"]) && s.has(&["playing", "going"]) && (named || s.w.len() == 2 && s.has(&["playing"])) && !s.about_me() && s.only(&[MUSIC, goes_on]) {
        return Some("resume".into());
    }
    if s.has(&["play", "start"]) && s.has(&["again"]) && s.has(&["music", "song", "track"]) && !s.has(&["that", "a", "some", "songs"]) && s.only(&[MUSIC, &["play", "start"]]) {
        return Some("resume".into());
    }
    if named && s.has(&["going"]) && s.has(&["again"]) && s.only(&[MUSIC, goes_on]) {
        return Some("resume".into());
    }
    if s.w == ["play", "next"] || s.w == ["next", "one"] {
        return Some("next song".into());
    }
    if s.w == ["previous", "one"] || s.w == ["play", "previous", "one"] || s.w == ["play", "the", "previous", "one"] || s.w == ["the", "previous", "one"] {
        return Some("previous song".into());
    }
    if matches!(s.w[..], ["hit" | "press" | "tap", "previous"] | ["skip", "backwards" | "backward"] | ["play", "the", "earlier", "one"]) {
        return Some("previous song".into());
    }
    if matches!(s.w[..], ["quit", "playing"] | ["stop", "playing", "this" | "it" | "that"] | ["make", "it", "stop", "playing"]) {
        return Some("stop the music".into());
    }
    if !named {
        // "skip back", "skip it"
        return (s.has(&["skip"]) && s.has(&["back"]) && s.only(&[&["skip", "back", "one"]])).then(|| "previous song".into());
    }
    // the one before, the one after
    let before: &[&str] = &["previous", "last", "back", "earlier", "before", "pichla", "pehle", "rewind"];
    let moves: &[&str] = &["play", "skip", "change", "switch", "jump", "one", "move", "put", "from", "was", "hear", "start", "return", "over", "replay", "ahead", "pass", "leave", "bajao", "lagao", "chalao", "wala", "backwards"];
    let dislikes = s.has(&["not"]) || s.has(&["hate", "boring", "bore"]);
    if s.has(before) && !s.about_me() && !dislikes && s.only(&[MUSIC, before, moves]) && !s.together(&["keep"]) {
        return Some("previous song".into());
    }
    let after: &[&str] = &["next", "another", "different", "other", "aage", "agla", "skip", "change", "else"];
    if (s.has(after) && !s.has(&["music"]) || s.has(&["change", "skip", "next", "agla"])) && s.only(&[MUSIC, after, moves, &["not", "hate", "boring", "ahead", "forward", "something", "bad", "badlo", "badal"]]) {
        return Some("next song".into());
    }
    if s.has(&["badlo", "badal"]) && s.only(&[MUSIC, &["badlo", "badal"]]) || s.has(&["pass", "leave", "ahead"]) && s.has(&["song", "track"]) && s.has(&["this", "one"]) && s.only(&[MUSIC, &["pass", "leave", "ahead", "one", "next", "play"]]) {
        return Some("next song".into());
    }
    if dislikes && s.has(&["song", "track"]) && s.has(&["this"]) && s.only(&[&["song", "track", "not", "hate", "boring", "play", "one"]]) {
        return Some("next song".into());
    }
    let ends: &[&str] = &["stop", "off", "band", "end", "finish", "cut", "kill", "shut", "no", "enough", "not", "switch", "playing", "play", "more", "close", "anymore", "quit", "hear", "listen", "down", "rok", "silence", "it", "playing"];
    if s.has(&["stop", "off", "band", "end", "finish", "cut", "kill", "shut", "no", "enough", "not", "close", "quit", "rok", "silence"]) && s.only(&[MUSIC, ends]) {
        return (!s.has(&["i"]) || s.has(&["not", "want", "need"])).then(|| "stop the music".into());
    }
    let begins: &[&str] = &["play", "start", "going", "good", "nice", "bajao", "lagao", "laga", "chalao", "chalu", "one", "bang", "blast", "crank", "hear", "listen", "how", "about", "time", "running", "something", "in", "background", "few", "sunao", "shuru", "bung", "switch", "bring"];
    if s.w == ["music", "on"] || s.w == ["some", "music"] || s.w == ["some", "songs"] {
        return Some("play some music".into());
    }
    if s.only(&[MUSIC, begins]) && (s.has(begins) || s.has(&["put", "turn", "want", "need", "give", "gimme"]) || s.has(&["have", "get"]) && s.has(&["some", "can", "could", "let"])) && !s.has(&["that", "do", "keep", "set", "make", "like"]) && !(s.has(&["this", "is"])) {
        return Some("play some music".into());
    }
    None
}

// ── ghost mode, typing ──

const OFF: &[&str] = &["off", "stop", "exit", "quit", "leave", "end", "close", "drop", "finish", "finished", "complete", "completed", "out", "kill", "disable", "deactivate", "cancel", "band", "enough", "over", "wrap", "wind", "shut", "no", "more", "not", "from", "come", "done", "switch", "am", "with", "anymore", "longer", "remove", "down", "halt", "up", "rid", "needed", "required", "terminate", "abort", "se", "bahar", "aao", "niklo", "nikal", "hatao", "return", "normal", "writing", "taking", "type", "write", "typing", "listening", "pause", "say", "what", "for", "do"];
const ON: &[&str] = &["on", "start", "enter", "activate", "enable", "open", "begin", "use", "switch", "into", "in", "launch", "kick", "off", "fire", "up", "run", "running", "resume", "shift", "change", "chalu", "shuru", "time", "back", "jump", "initiate", "engage", "trigger", "laptop", "computer", "yourself", "pc"];

/// Is the mode to end (`Some(false)`) or to begin (`Some(true)`)?
fn switched(s: &Words) -> Option<bool> {
    if s.asks() || s.about_me() && !s.has(&["not", "done", "finished", "no"]) {
        return None;
    }
    if s.together(&["kick", "off"]) {
        return Some(true);
    }
    let off = s.has(&["off", "stop", "exit", "quit", "leave", "end", "close", "drop", "finish", "out", "kill", "disable", "deactivate", "cancel", "band", "enough", "over", "wrap", "wind", "shut", "no", "not", "from", "done", "finished", "complete", "completed", "remove", "down", "halt", "rid", "terminate", "abort", "bahar", "hatao", "return", "pause"]) || s.has(&["normal"]) && s.has(&["back"]);
    let on = s.has(&["on", "start", "enter", "activate", "enable", "open", "begin", "use", "switch", "into", "in", "launch", "fire", "run", "running", "resume", "shift", "change", "chalu", "shuru", "time", "jump", "initiate", "engage", "trigger", "put", "bring", "go", "want", "need", "get", "give", "back"]);
    (off || on).then_some(!off)
}

fn modes(s: &Words) -> Option<String> {
    let ghost = s.has(&["ghost"]);
    // "flip on ghost mode", "proceed with ghost mode", "ghost mode chahiye": any word for having it, none for ending it
    let calls: &[&str] = &[
        "ghost", "mode", "control", "needed", "required", "chahiye", "laga", "lagao", "flip", "throw", "kickstart", "wake", "call", "ready", "proceed", "with", "work", "operate", "help", "going", "load", "power", "push", "slip", "dive", "apply", "allow", "execute", "invoke", "boot", "nexus", "become", "getting", "over", "full", "hop", "move", "enter", "commence", "summon",
        "pop", "stick", "chuck", "kindly", "pull", "transition", "return", "chalo", "chale", "jao", "mein",
    ];
    let ending = s.has(&["off", "stop", "exit", "quit", "leave", "end", "close", "not", "no", "out", "from", "bahar", "hatao", "band"]) && !s.together(&["kick", "off"]) || s.has(&["over"]) && !s.together(&["take", "over"]) || s.has(&["return"]) && !s.has(&["to"]);
    if s.together(&["ghost", "mode"]) && !ending && !s.asks() && !s.has(&["is", "was", "has", "of"]) && (!s.about_me()) && s.only(&[calls, ON]) && s.w.len() >= 3 || matches!(s.w[..], ["be" | "become", "a", "ghost"]) {
        return Some("ghost mode".into());
    }
    if ghost && s.only(&[&["ghost", "mode", "control"], ON, OFF]) && (s.has(&["mode", "control"]) || s.w.len() <= 3) {
        return switched(s).map(|on| if on { "ghost mode" } else { "exit ghost mode" }.into());
    }
    let typing: &[&str] = &["dictation", "dictating", "ghostwriter", "typing", "voice", "mode"];
    // "don't type anymore", "do not write now", "type karna band karo"
    if s.w.starts_with(&["do", "not"]) && s.has(&["type", "write", "typing"]) && s.has(&["anymore", "more", "now", "longer"]) && s.only(&[OFF]) || s.w.starts_with(&["type", "karna", "band"]) && s.w.len() <= 4 {
        return Some("stop typing".into());
    }
    // "stop writing what i say", "dictation khatam karo", "that is it for the dictation"
    let ends: &[&str] = &["khatam", "roko", "bandh", "cut", "conclude", "ends", "here", "all", "everything", "say", "saying", "what", "is", "that", "that's", "it", "for", "today", "now", "transcribing", "noting", "down", "stopping", "be", "dictate", "karna", "likhna", "i", "to", "want", "whatever", "speak"];
    let stops = s.has(&["khatam", "roko", "bandh", "band", "cut", "conclude", "ends", "stop", "stopping", "not"]) || s.together(&["is", "all", "for"]) || s.together(&["is", "it", "for"]) || s.together(&["enough"]);
    let written = s.has(&["dictation", "dictating", "typing", "writing", "transcribing", "noting", "dictate", "likhna"]);
    let refuses = !s.has(&["not"]) || s.has(&["anymore", "longer", "now"]);
    if stops && refuses && written && !s.asks() && (!s.about_me() || s.has(&["not", "say", "saying", "speak"])) && s.only(&[typing, OFF, ends]) {
        return Some("stop typing".into());
    }
    if s.w.starts_with(&["do", "not", "type"]) && (s.w.len() == 3 || s.w[3..] == ["now"]) || s.w.starts_with(&["do", "not", "take", "dictation"]) || s.w.starts_with(&["type", "karna", "bandh"]) {
        return Some("stop typing".into());
    }
    if s.has(&["dictation", "dictating", "ghostwriter", "typing", "writing"]) && s.only(&[typing, OFF]) && switched(s) == Some(false) {
        return Some("stop typing".into());
    }
    None
}

// ── timers, the alarm, the list of reminders ──

fn clocks(s: &Words) -> Option<String> {
    let said = s.w.join(" ");
    let timer = s.has(&["timer", "countdown", "timers"]);
    let alarm = s.has(&["alarm", "alarms"]);
    let reminder = s.has(&["reminder", "reminders"]);
    let mut i = 0;
    let mut length = None;
    let mut others: Vec<&str> = Vec::with_capacity(s.w.len());
    while i < s.w.len() {
        // "the timer at", "two timers" hold no length
        if let Some((secs, k)) = when::length(&s.w[i..]) {
            if length.replace(secs).is_some() {
                return None;
            }
            i += k;
        } else {
            others.push(s.w[i]);
            i += 1;
        }
    }
    // "a rice timer for ten minutes": what it is for
    if let Some(at) = others.iter().position(|w| *w == "timer").and_then(|i| i.checked_sub(1)).filter(|i| length.is_some() && *i > 0 && !SMALL.contains(&others[*i]) && !matches!(others[*i], "off" | "cancel" | "stop" | "old")) {
        others.remove(at);
    }
    // "a timer for the eggs, 5 minutes"
    let mut rest = Words { w: others };
    if timer && length.is_some() && !rest.has(&["cancel", "stop", "off", "remove", "delete"]) {
        if let Some(i) = rest.w.iter().position(|w| *w == "for") {
            let from = i + 1 + usize::from(matches!(rest.w.get(i + 1), Some(&("the" | "my"))));
            let n = rest.w[from.min(rest.w.len())..].iter().take_while(|w| !SMALL.contains(w) && w.len() > 2).count();
            if (1..=2).contains(&n) && i > 0 && rest.w[..i].contains(&"timer") {
                rest.w.drain(i..from + n);
            }
        }
    }
    let filler: &[&str] = &["one", "in", "after", "from", "start", "begin", "add", "create", "lagao", "laga", "karo", "tea", "egg", "quick", "pop", "run", "launch", "going", "about", "around", "every", "new", "chalu", "shuru", "count", "down", "clock", "schedule", "fire", "up", "by", "until", "off", "kick", "fix", "another", "more", "counting", "stopwatch", "keep", "ring", "chuck", "stick"];
    if let Some(secs) = length {
        if s.asks() && !timer {
            return None;
        }
        let set = format!("set a timer for {}", when::spoken_length(secs));
        if timer && !alarm && !s.about_me() && rest.only(&[&["timer", "countdown"], filler]) && !rest.has(&["off", "every"]) {
            return Some(set);
        }
        if alarm && !s.about_me() && rest.only(&[&["alarm"], filler]) && rest.has(&["in", "after"]) {
            return Some(format!("set an alarm in {}", when::spoken_length(secs)));
        }
        if (rest.has(&["clock"]) && (rest.has(&["put", "set", "give"]) || rest.w.starts_with(&["on"])) || rest.together(&["count", "down"])) && rest.only(&[&["clock", "count", "down", "from"]]) {
            return Some(set);
        }
        // "time me for 5 minutes", "count five minutes", "set 5 minutes"
        let counts = matches!(rest.w[..], ["time"] | ["time", "me"] | ["time", "me", "for"] | ["time", "for", "me"] | ["count"] | ["count", "for", "me"] | ["set"] | ["start", "counting"] | ["start", "counting", "down"] | ["start", "counting", "down", "from"] | ["keep", "track", "of"]);
        // "mujhe 5 minute baad batana"
        let baad = rest.has(&["baad"]) && rest.has(&["batana", "bata", "batao", "bolna", "yaad", "bulana"]) && rest.only(&[&["baad", "batana", "bata", "batao", "bolna", "yaad", "dilana", "dila", "dena", "bulana", "mein"]]) || rest.together(&["mein", "batana"]) && rest.w.len() <= 3;
        let later = rest.together(&["from", "now"]) && rest.has(&["alert", "tell", "ring", "remind", "ping", "notify", "beep", "buzz"]) && rest.only(&[&["from", "now", "alert", "tell", "ring", "remind", "ping", "notify", "beep", "buzz", "timer", "bell", "know"]]);
        let bell = rest.has(&["ring", "sound"]) && rest.has(&["bell", "buzzer"]) && rest.has(&["in", "after"]) && rest.only(&[&["ring", "sound", "bell", "buzzer", "in", "after"]]);
        if counts || baad || later || bell {
            return Some(set);
        }
        // "tell me after 45 minutes", "beep in two minutes", "let me know when one minute is up"
        let calls: &[&str] = &["tell", "ping", "alert", "remind", "notify", "beep", "buzz", "ring", "inform", "shout", "know", "nudge", "call", "poke", "yaad", "dilana", "dilao", "warn"];
        let after = rest.has(&["in", "after"]) || rest.has(&["when", "once"]) && rest.has(&["up", "over", "done", "passed", "are", "gone"]);
        if rest.has(calls) && after && rest.only(&[calls, &["in", "after", "when", "once", "up", "over", "done", "passed", "are", "back", "later", "gone", "is"]]) && !rest.has(&["i", "it"]) {
            return Some(set);
        }
        return None;
    }
    let ends: &[&str] = &["cancel", "delete", "remove", "stop", "kill", "end", "drop", "scrap", "off", "band", "clear", "call", "no", "not", "finish", "switch", "ditch", "bin", "forget", "abort", "from", "close", "shut", "dismiss", "rid", "wipe", "hatao", "hata", "undo", "never", "mind", "away", "needed", "about", "quit", "halt", "quiet", "silence", "mute", "up", "enough", "ok", "awake", "am", "out"];
    // the noise itself: "stop ringing", "stop the beeping"
    if s.has(&["ringing", "beeping", "buzzing"]) && s.has(&["stop"]) && s.only(&[&["ringing", "beeping", "buzzing", "stop", "alarm", "timer"]]) && !s.has(&["i"]) {
        return Some("stop the alarm".into());
    }
    if s.w.starts_with(&["do", "not", "wake"]) && s.only(&[&["do", "not", "wake", "up", "tomorrow", "today", "anymore", "morning", "in"]]) {
        return Some("cancel the alarm".into());
    }
    let timer = timer || alarm_free(s) && s.has(&["countdown"]);
    let ending = s.has(&["cancel", "delete", "remove", "stop", "kill", "end", "drop", "scrap", "off", "band", "clear", "no", "not", "finish", "ditch", "bin", "forget", "abort", "close", "shut", "dismiss", "rid", "wipe", "hatao", "hata", "undo", "away", "quit", "halt", "quiet", "silence", "mute"]) || s.together(&["never", "mind"]);
    let ones: &[&str] = &["countdown", "timer", "timers", "alarm", "alarms", "reminder", "reminders", "all", "today", "tomorrow", "longer", "more", "anymore", "one", "last"];
    if ending && [timer, alarm, reminder].iter().filter(|x| **x).count() == 1 && !s.asks() && s.only(&[ends, ones, &["ringing"]]) && (!s.about_me() || s.has(&["not", "awake"]) || s.together(&["i", "am", "up"])) && !(s.has(&["up"]) && s.has(&["set", "put"])) {
        if s.has(&["i"]) && !s.has(&["awake"]) && !s.together(&["i", "am", "up"]) && !(s.has(&["not", "no"]) || s.has(&["want", "need"])) {
            return None;
        }
        let all = if s.has(&["all", "timers", "alarms", "reminders"]) { "all " } else { "the " };
        if alarm {
            let ringing = !s.has(&["tomorrow", "all", "alarms"]) && (s.has(&["stop", "off", "band", "shut", "kill", "end", "dismiss", "quiet", "silence", "mute", "halt"]) && !s.together(&["call", "off"]));
            return Some(if ringing { "stop the alarm".into() } else { format!("cancel {all}{}", if all == "all " { "alarms" } else { "alarm" }) });
        }
        let what = if timer { "timer" } else { "reminder" };
        return Some(format!("cancel {all}{what}{}", if all == "all " { "s" } else { "" }));
    }
    if s.has(&["snooze"]) && s.only(&[&["snooze", "alarm"]]) {
        return Some("snooze".into());
    }
    let looks: &[&str] = &[
        "how", "much", "many", "time", "minutes", "minute", "seconds", "left", "remaining", "remains", "in", "is", "are", "what", "where", "show", "check", "tell", "status", "running", "still", "long", "more", "know",
        "timer", "countdown", "see", "on", "going", "progress", "there", "was", "does",
        "until", "till", "ends", "end", "ending", "goes", "off", "will", "when", "ring", "rings", "which", "timers", "doing", "any", "kitna", "baki", "bacha", "hai", "mein", "over", "done", "finish", "finishes", "up", "far", "list", "run", "out",
    ];
    // "timer kitna baki hai", "kitna time bacha hai", "when will the timer go off"
    if s.has(&["kitna"]) && s.has(&["time", "timer"]) && s.has(&["baki", "bacha"]) && s.only(&[looks]) || timer && s.only(&[looks]) && s.w[0] == "when" && s.has(&["ends", "end", "off", "ring", "rings", "over", "done", "finish", "finishes", "up", "run"]) {
        return Some("how much time is left on the timer".into());
    }
    let runs_out = said.starts_with("how much time") || said.starts_with("how many minutes") || said.starts_with("how long") || said.contains("time left") || said.contains("time remaining") || said.contains("time is remaining") || said.contains("time is left") || said == "how much more time";
    if (timer || runs_out && s.has(&["left", "remaining", "remains", "more"])) && s.only(&[looks]) && !s.has(&["was"]) {
        let asked = s.asks() || s.has(&["show", "check", "tell", "status", "see", "know"]) || s.w.starts_with(&["do", "i", "have"]) && s.has(&["running", "on", "going"]) || s.w.len() <= 6 && !s.has(&["is"]) && s.has(&["left", "remaining", "progress"]);
        return (asked && !s.has(&["put", "set", "make", "give"])).then(|| "how much time is left on the timer".into());
    }
    let lists: &[&str] = &["read", "out", "show", "all", "are", "there", "what", "is", "list", "how", "many", "tell", "check", "see", "which", "left", "pending", "upcoming", "today", "tomorrow", "reminder", "reminders", "about", "today's", "active", "hear", "view", "remind", "open", "saved", "got", "display", "know", "go", "through", "if", "pull", "up", "bring", "dikhao", "batao", "mere", "mera", "meri", "koi", "hai", "hain", "kya", "in", "asked", "did", "ask", "on", "every", "listen", "mine"];
    if reminder && s.has(&["read", "show", "are", "what", "list", "many", "tell", "check", "see", "which", "left", "pending", "any", "hear", "view", "display", "have", "upcoming", "know", "open", "through", "pull", "bring", "dikhao", "batao", "kya", "give"]) && s.only(&[lists]) && !(s.has(&["put", "set", "make", "keep", "a", "an"]) && !s.asks() && !s.w.starts_with(&["have", "i"])) && !(s.w.first() == Some(&"i") && !s.has(&["want", "need", "like"])) {
        let asked = s.asks() || s.has(&["reminders", "list", "show", "read", "check", "any", "koi"]);
        return asked.then(|| "what reminders do i have".into());
    }
    if s.together(&["remind", "me"]) && s.has(&["what"]) && s.has(&["have", "going", "supposed", "ask", "asked", "did"]) && s.only(&[&["what", "are", "going", "supposed", "remind", "about", "today", "tomorrow", "all", "did", "ask", "asked", "tell", "told"]]) {
        return Some("what reminders do i have".into());
    }
    None
}

fn alarm_free(s: &Words) -> bool {
    !s.has(&["alarm", "alarms", "reminder", "reminders"])
}

// ── the screen ──

fn screen(s: &Words) -> Option<String> {
    let look: &[&str] = &["look", "looking", "seeing", "see", "analyse", "explain", "read", "check", "describe", "summarize", "examine", "inspect", "observe", "scan", "analysis", "summary", "description", "padho", "dekho", "review", "understand", "walk", "talk", "through", "help", "study", "view", "interpret", "gist", "overview", "peek", "glance", "evaluate", "assess", "process", "narrate", "speak", "report", "detail", "rundown", "figure", "sense", "guide", "explanation", "breakdown", "analysing", "describing", "reading"];
    let around: &[&str] = &["what", "there", "written", "in", "with", "tell", "here", "once", "not", "kya", "hai", "pe", "par", "mera", "meri", "know", "about", "am", "are", "says", "say", "shown", "showing", "currently", "page", "website", "article", "whatever", "open", "everything", "happening", "going", "out", "from", "mean", "means", "right", "front", "content", "contents", "aloud", "over", "quick", "error", "problem", "popup", "does", "do", "did", "text", "site", "message", "window", "dikh", "raha", "batao", "visible", "displayed", "find", "likha", "ke", "aur", "sunao", "dekh", "padh", "use", "using", "ye", "yeh", "eyes", "one", "one's", "details", "break", "down", "perform", "run", "start", "begin", "capture", "something", "into", "possible", "anything", "wrong", "am", "currently", "able", "website"];
    // "take a screenshot and explain it": the screenshot alone stays a screenshot
    if s.has(&["screenshot"]) && s.has(&["explain", "describe", "analyse", "tell"]) && s.only(&[look, around, &["screenshot"]]) && !s.asks() {
        return Some("analyse my screen".into());
    }
    if s.has(&["look"]) && s.together(&["what", "i", "have", "open"]) && s.only(&[look, around]) {
        return Some("analyse my screen".into());
    }
    if !s.only(&[look, around, &["screen"]]) || s.has(&["was"]) {
        return None;
    }
    if s.has(&["screen"]) {
        let asks = s.has(look) || s.has(&["what", "kya", "tell", "dekh", "padh"]) || s.has(&["break"]) && s.has(&["down"]) || s.has(&["error", "problem"]) && s.has(&["any", "there"]);
        // "i see the screen", "the screen is open" tell something
        let states = s.w.first() == Some(&"i") && !s.has(&["not", "want", "need", "cannot"]) || s.w.starts_with(&["we"]);
        let sets = s.has(&["open", "turn", "put", "set", "make", "keep"]) && !s.has(look);
        return (asks && !states && !sets).then(|| "analyse my screen".into());
    }
    if s.w == ["what", "error", "is", "this"] || s.together(&["can", "not", "understand", "this"]) && s.has(&["page", "website"]) || s.together(&["cannot", "understand", "this"]) && s.has(&["page", "website"]) || s.together(&["what", "does", "this", "website", "say"]) || s.together(&["break", "down", "this", "page"]) || s.w.starts_with(&["look", "at", "this", "and"]) && s.has(&["tell", "explain"]) {
        return Some("analyse my screen".into());
    }
    if s.together(&["what", "you", "see"]) && s.has(&["tell", "describe", "explain"]) && s.w.len() <= 7 || s.together(&["what", "does", "this"]) && s.has(&["error", "popup"]) && s.has(&["mean", "say"]) {
        return Some("analyse my screen".into());
    }
    // "read this page to me", "explain this error"
    if s.has(&["this"]) && s.has(&["page", "website", "article", "error", "site", "popup"]) && s.has(look) && !s.has(&["open", "check", "review"]) && s.w.first() != Some(&"i") {
        return Some("analyse my screen".into());
    }
    let mine = s.together(&["i", "am", "looking", "at"]) || s.together(&["i", "am", "seeing"]) || s.together(&["page", "i", "am", "on"]) || s.together(&["am", "i", "looking", "at"]);
    (mine && s.has(&["analyse", "explain", "read", "check", "describe", "summarize", "look", "tell", "see", "review", "what", "understand", "help"]) && s.w.first() != Some(&"i")).then(|| "analyse my screen".into())
}

// ── mail ──

const MAIL: &[&str] = &["mail", "mails", "email", "emails", "inbox", "gmail", "mailbox"];

fn mail(s: &Words) -> Option<String> {
    let came: &[&str] = &["any", "come", "came", "received", "receive", "got", "arrived", "arrive", "aaya", "aayi", "aaye", "sent", "mailed", "emailed", "who", "all", "anyone", "anybody", "today", "new", "unread", "latest", "recent", "important", "urgent", "there", "are", "in", "today's", "how", "many", "anything", "something", "am", "did", "since", "morning", "yet", "landed", "interesting", "waiting"];
    let look: &[&str] = &["check", "read", "show", "what", "tell", "summary", "summarize", "go", "through", "run", "look", "scan", "see", "hear", "know", "about", "kya", "say", "says", "if", "mera", "mere", "meri", "out", "list", "review", "gist", "overview", "quick", "which", "dekho", "padho", "over", "find", "analyse", "display", "update", "recap", "catch", "up", "aloud", "from", "walk", "take", "brief", "rundown", "into", "summarising", "summarizing", "something", "on", "whether", "padh", "checking", "reading", "going"];
    let one: &[&str] = &["they", "want", "wants", "he", "she", "about", "explain", "mean", "means", "sender", "with", "help", "understand", "not", "asking", "here", "open"];
    if s.w.starts_with(&["i"]) && !s.has(&["want", "need", "like", "get", "not"]) {
        return None;
    }
    let sent_me = s.has(&["mailed", "emailed", "mail", "email", "mails", "emails"]) && (s.has(&["me"]) || s.w.len() <= 3) && s.has(&["who", "anyone", "anybody", "someone"]);
    if sent_me && s.only(&[MAIL, came, &["tell", "know", "want", "let", "wrote", "on", "see", "check", "if", "has", "someone", "sent", "an", "a", "whether", "to"]]) && !s.w.starts_with(&["i", "know"]) {
        return Some("any important emails".into());
    }
    if matches!(s.w[..], ["inbox"] | ["emails"] | ["mails"]) || s.w[0] == "kiska" || s.w[0] == "kisne" || s.w[0] == "kitne" {
        let named = s.has(MAIL);
        return (named && s.w.len() <= 5).then(|| "any important emails".into());
    }
    if s.w[0] == "what" && s.has(&["inbox"]) && s.only(&[MAIL, &["what", "does", "look", "like", "say", "happening", "is", "in", "looks"]]) {
        return Some("any important emails".into());
    }
    if !s.has(MAIL) || s.has(&["put", "set", "make", "send"]) {
        return None;
    }
    let single = s.has(&["this", "that", "ye", "yeh"]) && s.has(&["mail", "email"]) || s.w[0] == "is" && s.has(&["mein", "ka"]) && s.has(&["mail", "email"]);
    let worth: &[&str] = &["important", "urgent", "scam", "genuine", "real", "spam", "fake", "safe", "legit", "phishing", "true", "reply", "respond", "answer", "matlab", "likha", "bol", "raha", "ye", "yeh", "hai", "mein", "in", "are", "do", "they", "us", "batao", "samjhao", "help"];
    if single && s.has(worth) && s.only(&[MAIL, look, one, worth]) && !s.w.starts_with(&["i"]) && !s.has(&["reply", "respond", "answer"]) || single && s.w.starts_with(&["do", "i", "need", "to"]) && s.only(&[MAIL, worth]) {
        return Some("analyse this email".into());
    }
    if single {
        let ask = s.has(look) || s.has(&["want", "wants", "explain", "important", "mean", "means", "understand"]);
        return (ask && s.only(&[MAIL, look, one, &["important", "urgent"]])).then(|| "analyse this email".into());
    }
    let shown: &[&str] = &["give", "get", "fetch", "pull", "bring", "up", "open", "read", "them"];
    let gets = s.has(&["my", "me"]) && s.has(&["emails", "mails", "inbox"]) && s.only(&[MAIL, shown]) && (!s.has(&["open"]) || s.has(&["read"])) && (s.has(&["get", "give", "fetch", "pull", "bring", "read"]));
    let hindi: &[&str] = &["koi", "naya", "naye", "nayi", "hai", "hain", "dikhao", "batao", "mere", "mera", "meri", "kya", "sunao"];
    if gets || s.has(&["batao", "dikhao", "sunao", "koi"]) && s.only(&[MAIL, came, hindi]) {
        return Some("any important emails".into());
    }
    if s.has(&["open"]) || !s.only(&[MAIL, came, look]) || s.has(&["up"]) && !s.has(&["catch"]) {
        return None;
    }
    let asks = s.has(&["any", "check", "read", "show", "what", "tell", "summary", "summarize", "through", "look", "scan", "see", "hear", "know", "kya", "new", "unread", "latest", "come", "came", "who", "how", "got", "received", "receive", "anything", "important", "urgent", "review", "gist", "overview", "which", "dekho", "padho", "over", "display", "list", "recap", "catch", "aaya", "walk", "brief", "rundown", "into", "summarising", "summarizing", "update", "padh", "checking", "reading", "today's"]);
    // "my mails please" asks for them, "i got mail" tells
    ((asks || s.w.len() <= 2 && s.w[0] == "my") && !(s.w.len() == 1)).then(|| "any important emails".into())
}

// ── the day ──

const DAYS: &[&str] = &["today", "tomorrow", "tonight", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const PARTS: &[&str] = &["morning", "afternoon", "evening", "night", "week", "weekend", "day", "next", "coming", "today's", "tomorrow's", "week's", "tonight's"];

fn plans(s: &Words) -> Option<String> {
    let things: &[&str] = &["calendar", "schedule", "agenda", "meeting", "meetings", "appointment", "appointments", "event", "events", "plans", "calls", "engagements"];
    let lessons: &[&str] = &["class", "classes", "lecture", "lectures", "timetable"];
    let ask: &[&str] = &["what", "how", "many", "show", "read", "tell", "check", "see", "are", "there", "in", "all", "anything", "free", "busy", "got", "look", "looks", "looking", "if", "am", "which", "out", "do", "lined", "up", "planned", "scheduled", "about", "does", "know", "when", "time", "list", "view", "with", "happening", "going", "today's", "available", "kya", "hai", "aaj", "kal", "open", "display", "over", "through", "by", "one", "first", "run",
        "batao", "dikhao", "meri", "mera", "mere", "koi", "mein", "who", "list", "rundown", "walk", "whether", "today", "tomorrow", "where", "summary", "for", "hain", "overview", "recap", "summarize", "cards", "anywhere", "coming", "something", "plan", "brief", "other", "packed", "full", "clear", "start", "starts", "whom", "meet", "next", "booked", "attend", "empty", "until", "till", "long", "much", "hear", "me", "list", "call", "soon", "or", "else", "after", "occupied", "any", "at"];
    let after_tomorrow = s.together(&["day", "after", "tomorrow"]).then_some("day after tomorrow");
    let day = after_tomorrow.or_else(|| s.has(&["weekend"]).then_some("weekend")).or_else(|| s.w.iter().find(|w| DAYS.contains(w)).copied()).or_else(|| s.has(&["today's", "aaj"]).then_some("today")).or_else(|| s.has(&["tomorrow's", "kal"]).then_some("tomorrow")).or_else(|| s.has(&["week", "week's"]).then_some("week")).or_else(|| s.has(&["morning", "afternoon", "evening", "night"]).then_some("today"));
    if s.has(lessons) && s.only(&[lessons, ask, DAYS, PARTS]) && (s.asks() || s.has(&["show", "tell", "check", "read", "any", "see"])) && !s.has(&["put", "set", "make"]) {
        return Some("show my timetable".into());
    }
    if !s.only(&[things, ask, DAYS, PARTS]) || s.has(&["put", "set", "keep", "make", "a", "bring", "turn"]) && !s.w.starts_with(&["do", "i", "have"]) && !s.w.starts_with(&["have", "i"]) && !s.has(&["is"]) {
        return None;
    }
    if s.w.first() == Some(&"i") && !s.has(&["want", "need", "like"]) || s.w.starts_with(&["we"]) {
        return None;
    }
    if s.w[0] == "plan" {
        return None;
    }
    let mine = s.has(&["i", "my", "me", "we"]) || s.has(&["are", "any", "is"]);
    let named = s.has(things);
    let free = s.has(&["free", "busy", "available"]) && s.has(&["i", "we"]) && (s.has(&["am", "are"]));
    let on = day.is_some() && (s.has(&["what", "anything", "plans"])) && (s.has(&["have", "there", "planned", "scheduled", "happening", "lined"]));
    let bare = s.w.len() <= 5 && named && (day.is_some() || s.has(&["calendar", "schedule", "agenda"])) && s.w[0] == "my";
    if s.has(&["open"]) && !s.has(&["for"]) {
        return None;
    }
    let asked = s.asks() || s.has(&["show", "read", "tell", "check", "see", "any", "anything", "what", "how", "view", "list", "display", "give", "know", "do", "have"]);
    // "how is my afternoon", "what is my day like"
    let mine_day = s.has(&["my"]) && s.has(&["how", "what"]) && (s.has(DAYS) || s.has(&["day", "afternoon", "morning", "evening", "week"])) && !named && !s.has(&["time", "one"]);
    // "today's schedule", "meetings on friday", "aaj ka schedule batao"
    let said_short = named && day.is_some() && s.w.len() <= 7 && !s.has(&["i", "we", "you"]) && !s.has(&["is"]) && (asked || s.w.len() <= 4 || s.has(&["batao", "dikhao", "kya", "koi"]));
    let hindi = named && s.has(&["batao", "dikhao", "kya", "koi"]) && s.has(&["mera", "meri", "mere", "aaj", "kal", "kya"]);
    let looked = day.is_some() && !named && s.w.len() <= 7 && (s.has(&["how", "what"]) && s.has(&["look", "looks", "looking"]) || s.w.starts_with(&["is"]) && s.has(&["free", "busy"]) || s.w.starts_with(&["what", "is", "on"]) || matches!(s.w[0], "anything" | "any") && s.has(&["anything"]));
    let my_day = s.has(&["my"]) && s.has(&["day", "schedule", "calendar", "agenda"]) && s.has(&["through", "over", "rundown", "about", "overview", "recap", "summary", "summarize"]) && !s.has(&["i"]);
    let next = (s.w.len() <= 3 && s.together(&["next", "meeting"]) || s.together(&["next", "appointment"]) && s.w.len() <= 3) || s.w.starts_with(&["what", "do", "i", "have"]) && s.has(&["next", "coming", "attend"]) || s.together(&["first", "meeting"]) && s.has(&["when"]);
    let due = s.together(&["next", "meeting"]) && s.w.starts_with(&["how"]) || matches!(s.w[..], ["what", "is", "next"] | ["what", "is", "next", "today"] | ["what", "is", "coming", "up", "next"] | ["calendar"] | ["show" | "open", "my", "schedule"] | ["show", "the", "calendar"] | ["show", "calendar"]);
    let singles = s.has(&["call", "meeting", "appointment", "something", "event"]) && (s.w.starts_with(&["do", "i", "have"]) || s.w.starts_with(&["do", "we", "have"]) || s.w.starts_with(&["have", "i"]) || s.w.starts_with(&["is", "there"])) && day.is_some();
    let taken = s.w.starts_with(&["am", "i"]) && s.has(&["occupied", "busy", "free", "booked"]);
    let packed = due || singles || taken || s.w.starts_with(&["how"]) && s.has(&["packed", "full", "busy"]) && s.together(&["my", "day"]) || s.w[0] == "is" && day.is_some() && s.has(&["packed", "busy", "clear", "full"]);
    let plan = day.is_some() && s.has(&["plan", "plans", "cards", "coming", "booked"]) && (s.w[0] == "what" || s.w.len() <= 3 && s.w[0] != "plan");
    let mine_whom = s.has(&["who", "whom"]) && s.has(&["meet", "meeting"]) && s.has(&["i"]) && day.is_some() || s.w.starts_with(&["do", "i", "have", "to", "be", "anywhere"]) || s.w.starts_with(&["do", "i", "need", "to", "be", "anywhere"]);
    let whom = next || packed || plan || mine_whom || s.w.starts_with(&["who", "am", "i", "meeting"]) || s.together(&["do", "i", "have", "to", "be"]) && s.has(&["where"]) && day.is_some() || s.w.starts_with(&["is", "my"]) && s.has(&["free", "busy"]);
    if !(named && mine && asked || free || on || bare || mine_day || said_short || hindi || looked || my_day || whom) {
        return None;
    }
    let day = match day {
        Some("tonight") | None => "today",
        Some(d) => d,
    };
    let next = if s.together(&["next", day]) || s.together(&["next", "week"]) { "next " } else { "" };
    Some(format!("what's on my calendar {next}{day}"))
}

// ── WhatsApp ──

fn whatsapp(s: &Words) -> Option<String> {
    let chat: &[&str] = &["message", "messages", "text", "texts", "whatsapp", "whatsapps", "chats", "msgs", "msg"];
    let ask: &[&str] = &["check", "read", "show", "what", "who", "all", "new", "unread", "anything", "anybody", "anyone", "did", "tell", "in", "from", "recent", "latest", "see", "out", "are", "there", "messaged", "texted", "pinged", "whatsapped", "padho", "dekho", "aaya", "kya", "how", "many", "got", "come", "came", "happening", "go", "through", "summarize", "catch", "up", "if", "last", "today", "hear", "aloud", "nobody", "somebody", "someone", "sent", "received", "miss", "missed", "over", "mere", "mera", "naye", "naya", "batao", "sunao", "dikhao", "koi", "hai", "hain", "kisne", "kiska", "kiya", "liye", "bheja", "pull", "bring", "view", "summary", "unread", "is", "pe", "par", "messaging", "texting", "receive", "look", "at", "run", "kis", "ne", "know", "about"];
    let named = s.has(chat) || s.has(&["messaged", "texted", "pinged", "whatsapped"]);
    let named = named || s.has(&["messaging", "texting"]);
    if !named || !s.only(&[chat, ask]) || s.w.starts_with(&["i"]) && !s.has(&["want", "need", "like"]) {
        return None;
    }
    if s.has(&["put", "set", "make", "send", "turn", "keep", "take"]) || s.has(&["someone", "somebody", "sent"]) && !s.asks() && !s.has(&["tell", "see", "check"]) {
        return None;
    }
    // "show whatsapp" and "run whatsapp" open it
    if s.w[0] == "run" && !s.has(&["through"]) {
        return None;
    }
    if s.w.len() <= 3 && s.has(&["show", "see", "pull", "bring", "view", "get", "give"]) && !s.has(&["messages", "texts", "msgs", "chats", "new"]) {
        return None;
    }
    let asks = s.has(&["check", "read", "show", "what", "who", "new", "unread", "anything", "anybody", "anyone", "any", "tell", "see", "padho", "dekho", "kya", "hear", "summarize", "many", "latest", "miss", "missed", "batao", "sunao", "dikhao", "koi", "kisne", "kiska", "through", "catch", "pull", "bring", "summary", "give", "view", "get", "look", "run", "receive", "kis", "know"]) || matches!(s.w[..], ["my", "messages"] | ["whatsapp", "messages"] | ["my", "whatsapp", "messages"]);
    // "who sent me a message", "have i got a message"
    let one = s.asks() && s.has(&["a"]) && s.has(&["me"]) && s.has(&["sent"]) || s.w.starts_with(&["have", "i"]);
    // "this message", "that text": one that is shown somewhere
    (asks && (one || !s.has(&["this", "that", "a", "an", "it"])) && (s.has(&["whatsapp", "whatsapps", "messages", "texts", "msgs", "chats", "messaged", "texted", "pinged"]) || s.has(&["who"]) && s.has(&["messaging", "texting"]) || s.has(&["any", "new", "kis", "koi", "kisne", "kiska", "sent"]))).then(|| "read my whatsapp messages".into())
}

// ── the last file action ──

fn undo(s: &Words) -> Option<String> {
    let back = s.has(&["file", "files", "folder"]) && s.has(&["back", "undo", "restore", "undelete"]) && s.only(&[&["file", "files", "folder", "back", "undo", "move", "restore", "where", "was", "were", "it", "original", "place", "last", "undelete", "same", "previous", "in"]]);
    // "that was wrong, undo it", "revert the last move", "file wapas lao", "put it back where it was"
    let reverts = s.has(&["undo", "revert", "reverse"]) && !s.has(&["i", "not"]) && s.w.len() >= 2 && s.only(&[&["undo", "revert", "reverse", "last", "action", "change", "changes", "move", "rename", "copy", "file", "folder", "what", "did", "oops", "no", "thing", "step", "that"]]) && (s.has(&["that", "it", "last", "action", "change", "changes", "move", "rename", "copy", "file", "folder", "did"]) || s.has(&["karo", "kar"]));
    let returns = s.has(&["put", "move", "bring", "keep", "take"]) && s.has(&["back"]) && s.has(&["it", "that"]) && s.together(&["where", "it", "was"]) && s.only(&[&["put", "move", "bring", "back", "where", "was", "it"]]);
    let wapas = s.has(&["file", "folder"]) && s.has(&["wapas"]) && s.only(&[&["file", "folder", "wapas", "lao", "rakho", "la", "do", "rakh", "woh", "wo", "vo"]]);
    (back || reverts || returns || wapas).then(|| "undo that".into())
}

#[cfg(test)]
mod tests {
    use super::known;

    #[test]
    fn small_words_in_any_order() {
        for (said, want) in [
            ("proceed with ghost mode", "ghost mode"),
            ("get out of ghost mode", "exit ghost mode"),
            ("dictation khatam karo", "stop typing"),
            ("minimize all of them", "show desktop"),
            ("skip backwards", "previous song"),
            ("take a screenshot and explain it", "analyse my screen"),
            ("who emailed me today", "any important emails"),
        ] {
            assert_eq!(known(said).as_deref(), Some(want), "{said}");
        }
    }

    #[test]
    fn one_word_that_does_not_belong_and_it_is_no_request() {
        for said in ["ghost mode of the car is famous", "what is ghost mode", "do not type my name", "the inbox was full", "minimize the risk", "take a screenshot"] {
            assert_eq!(known(said), None, "{said}");
        }
    }
}
