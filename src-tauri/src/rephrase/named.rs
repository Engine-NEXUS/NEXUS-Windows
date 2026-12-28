//! Requests with a name in them: an app, a file, a repository, a place, a city, a song, a coding agent. The words around
//! the name are fixed, and the name has to look like one. Pure but for the list of installed apps.

use once_cell::sync::Lazy;
use regex::Regex;

use super::{is_app, shape, when, Only};

fn rx(p: &str) -> Regex {
    Regex::new(&format!("^(?:{p})$")).expect(p)
}

/// Words that are never (part of) the name of a file, a place, a repository or a person.
const NO_NAME: &[&str] = &[
    "i", "you", "he", "she", "it", "we", "they", "me", "him", "her", "us", "them", "my", "your", "his", "our", "their", "this", "that", "these", "those", "is", "are", "was", "were", "be", "been",
    "has", "have", "had", "do", "does", "did", "will", "would", "can", "could", "should", "and", "or", "but", "so", "if", "when", "while", "because", "what", "who", "how", "why", "where", "which",
    "not", "no", "yes", "any", "some", "every", "all", "about", "with", "for", "from", "to", "of", "in", "on", "at", "by", "a", "an", "the", "please", "there", "here", "then", "than", "as",
    "said", "says", "told", "went", "goes", "going", "got", "took", "made", "always", "never", "everyone", "everybody", "someone", "somebody", "anyone", "nobody", "people",
];

/// Is `name` a name of up to `most` words?
#[path = "repo.rs"]
mod repo;

/// A place with nothing but words about the way there around it: "from home show me the route to the airport", "hyderabad
/// to lulu mall route", "which bus goes to baga beach", "tell me how far indiranagar is".
fn way_words(t: &str) -> Option<String> {
    const AROUND: &[&str] = &[
        "tell", "me", "show", "find", "out", "check", "put", "let", "know", "i", "we", "want", "need", "would", "like", "can", "could", "you", "get", "give", "have", "has", "go", "going", "am", "are", "will", "be", "is", "it", "the", "a", "an", "to", "for", "of", "from", "here", "how", "far", "long", "much", "time", "many", "km", "kilometres",
        "kilometers", "minutes", "hours", "does", "do", "take", "takes", "reach", "reaching", "travel", "drive", "way", "route", "routes", "road", "bus", "train", "which", "what", "should", "best", "fastest", "shortest", "quickest", "path", "directions", "direction", "navigation", "navigate", "distance", "between", "traffic", "map", "maps", "google",
        "on", "in", "out", "lead", "guide", "bring", "head", "towards", "us", "now", "goes", "by", "car", "metro", "at", "somehow", "plan", "trip", "open", "away", "jana", "hai", "kitna", "kitni", "door", "dur", "kaise", "se", "tak", "ka", "ke", "ki", "rasta", "batao", "dikhao", "hours", "see", "there", "my", "way", "directions", "next", "trace", "draw",
    ];
    let w: Vec<&str> = t.split(' ').collect();
    let has = |l: &[&str]| w.iter().any(|x| l.contains(x));
    let pair = |a: &str, b: &[&str]| w.windows(2).any(|p| p[0] == a && b.contains(&p[1]));
    let front = w.iter().take_while(|x| AROUND.contains(x)).count();
    let back = w.iter().rev().take_while(|x| AROUND.contains(x)).count();
    if front + back >= w.len() {
        return None;
    }
    let asks = has(&["route", "routes", "directions", "direction", "navigation", "navigate", "rasta", "distance", "traffic"]) || has(&["door", "dur"]) && has(&["hai", "kitna", "kitni"])
        || pair("how", &["far"]) || pair("way", &["to", "for", "from"]) || pair("which", &["way", "route", "road", "bus", "train"]) && (back > 0 || has(&["to", "for", "is", "goes", "do", "should"])) || pair("how", &["to", "do", "i", "can", "should", "will"]) && has(&["reach", "go", "get", "travel"]) || pair("how", &["long", "much", "many"]) && (has(&["reach", "km", "kilometres", "kilometers", "drive"]) || has(&["from"]) && has(&["to"]) || has(&["time"]) && w[0] == "from")
        || pair("time", &["to"]) && has(&["reach", "travel"]) || has(&["map", "maps"]) && has(&["to"]) || w[0] == "take" && has(&["from"]) || pair("plan", &["a"]) && has(&["trip"]) || pair("travel", &["time"]) || pair("lead", &["the"]) || w.ends_with(&["way"]) && has(&["the"]);
    let tells = has(&["was", "were", "had", "lost", "took", "told", "said", "not"]) || w[0] == "i" && !has(&["want", "need", "would", "have", "am", "will", "can"]) || w[0] == "the" && has(&["is", "are"]) && !has(&["how", "which"]);
    // "the route of the nile", "his distance learning course", "how far have we come"
    let ties = has(&["to", "for", "from", "between", "towards", "se", "ka", "tak", "hai", "how", "which"]) || back > 0 && w.len() <= 6 && !matches!(w[0], "a" | "his" | "her" | "our" | "their" | "this" | "that" | "good");
    if !asks || tells || !ties || has(&["of"]) && !has(&["distance"]) || pair("far", &["have", "has", "will", "can", "do", "did"]) || w.last().is_some_and(|x| matches!(*x, "are" | "in" | "you" | "a") || *x == "is" && !has(&["how"])) {
        return None;
    }
    // the article belongs to the name: "the airport"
    let start = if front > 0 && w[front - 1] == "the" { front - 1 } else { front };
    let middle = &w[start..w.len() - back];
    let ok = |n: &[&str]| {
        let n = if n.first() == Some(&"the") { &n[1..] } else { n };
        (1..=4).contains(&n.len()) && !shape::is_verb(n[0]) && !n.iter().any(|x| x.len() > 5 && (x.ends_with("ing") || x.ends_with("ed")) || matches!(*x, "cook" | "bad" | "heavy" | "long" | "new" | "short" | "wrong" | "jam" | "police" | "light" | "signal" | "every" | "today" | "good" | "very" | "never" | "always")) && !n.iter().any(|x| NO_NAME.contains(x) || AROUND.contains(x) && !matches!(*x, "road" | "metro" | "bus" | "train" | "google"))
            && !matches!(n[0], "sleep" | "bed" | "success" | "top" | "goal" | "point" | "root" | "work" | "lunch" | "dinner" | "life" | "money" | "weight" | "better" | "page" | "end" | "level" | "heaven" | "moon" | "sun" | "mars" | "god" | "happiness" | "previous" | "last" | "first" | "file" | "folder" | "desktop" | "settings" | "inbox" | "chat" | "website") && Only::Place.holds(&n.join(" "))
    };
    // "the hotel to indiranagar", "whitefield se indiranagar", "between home and the office"
    let cut = middle.iter().position(|x| matches!(*x, "to" | "se" | "and"));
    let Some(at) = cut else {
        return ok(middle).then(|| format!("directions to {}", middle.join(" ")));
    };
    let mut b = &middle[at + 1..];
    // "from home show me the route to the office"
    let small = b.iter().take_while(|x| AROUND.contains(x) && **x != "the").count();
    b = &b[small..];
    if middle[at] == "and" && !has(&["between"]) {
        return None;
    }
    let a = &middle[..at];
    let a = &a[..a.len() - a.iter().rev().take_while(|x| AROUND.contains(x)).count()];
    (ok(a) && ok(b)).then(|| format!("directions from {} to {}", a.join(" "), b.join(" ")))
}

/// The same anywhere in the sentence.
fn rx_in(p: &str) -> Regex {
    Regex::new(p).expect("pattern")
}

fn is_name(name: &str, most: usize) -> bool {
    !name.is_empty() && name.split(' ').count() <= most && name.split(' ').all(|w| !NO_NAME.contains(&w))
}

pub(super) fn about_app(t: &str) -> Option<String> {
    app(t).filter(|k| k.split_once(' ').is_some_and(|(_, name)| is_app(name)))
}

pub(super) fn known(t: &str) -> Option<String> {
    github_home(t).or_else(|| app(t)).or_else(|| github(t)).or_else(|| agent(t)).or_else(|| super::files::known(t)).or_else(|| file(t)).or_else(|| song(t)).or_else(|| weather(t)).or_else(|| place(t)).or_else(|| way_words(t))
}

// ── apps ──

fn app(t: &str) -> Option<String> {
    const WHAT: &str = r"(?:app|application|program|software|windows?)";
    const WHERE: &str = r"(?: (?:on|in|from|to) (?:the |my |this )?(?:screen|laptop|computer|pc|desktop|start menu|system|taskbar|front|foreground))?";
    static OPEN: Lazy<Regex> = Lazy::new(|| {
        rx(&format!(
            r"(?:(?:firing|bringing|starting|pulling)(?: up)?|(?:whack|crack|pop|help me|help me to|we should|we need to|we have to|i have to|next|jaldi|ek baar|zara) open|(?:i|we) have to use|call up|double click(?: on)?|let me into|get me into|can we (?:have|get|use)|(?:pull|fire|boot|bring|start|load)|open(?: up)?|launch|start(?: up| working (?:with|on|in))?|turn on|switch on|put on|begin|opening|access|head to|i feel like (?:opening|using)|run|fire up|boot(?: up)?|pop open|pull up|bring up|bring(?: me)?(?: back)?|load(?: up)?|execute|activate|initiate|display|show(?: me)?|get(?: me)?(?: into)?|give me|use|switch(?: back)?(?: over)? to|(?:go|jump|move|shift|get|come|flip|hop)(?: me)?(?: back)?(?: over)? (?:to|into)|change to|take me(?: back)? to|chuck|pop|throw|let me (?:have|use)|let us have|have|may i have|can i (?:have|get|use)|i (?:want|need|am needing|would like)(?: to (?:use|have|go back to|go to|see))?|keep|put|focus(?: on)?|see|bring up|reopen|open me|run me|start me|put me (?:in|on)|get me on|hop on(?:to)?|i am opening|need|want|time for|make) (?:the |my |that |na |no |ya |an |a )*(?:{WHAT} )?(?:called |named )?(?:the )?(.+?)(?: {WHAT})?(?: (?:open|opened|on|up|ready|running|back|again|going|started|launched|visible|showing|to front|to the front))*{WHERE}(?: for me to see)?"
        ))
    });
    static CLOSE: Lazy<Regex> = Lazy::new(|| {
        rx(&format!(
            r"(?:close(?: down| up)?|shut(?: down| off)?|quit|exit|kill|end|terminate|stop|get out of|get rid of|make|turn off|switch off|i (?:do not|no longer) (?:need|want)|no need of|finish|force quit|come out of) (?:the |my |that |down |na |no )*(?:{WHAT} )?(?:called |named )?(?:the )?(.+?)(?: {WHAT})?(?: (?:down|off|close|closed|completely|fully|properly|totally|any ?more|now|running))*{WHERE}(?: (?:so )?(?:close|quit|exit|shut) it)?"
        ))
    });
    let named = |r: &Regex, said: &str| r.captures(said).map(|c| c[1].to_string()).filter(|n| is_app(n));
    let close_first = t.starts_with("make ").then(|| t.ends_with(" close") || t.ends_with(" closed"));
    if close_first != Some(false) {
        if let Some(n) = named(&CLOSE, t) {
            return Some(format!("close {n}"));
        }
    }
    // "teams" alone is the page of the GitHub teams to the grammar; people mean the app
    let open = |n: String| format!("open {}", if n == "teams" { "microsoft teams" } else { n.as_str() });
    if let Some(n) = named(&OPEN, t) {
        return Some(open(n));
    }
    // "zoom app", "paint now", "vlc is closed, open it"
    static ALONE: Lazy<Regex> = Lazy::new(|| rx(r"(?:jaldi |zara |ek baar )*(.+?)(?: wala)?(?: (?:app|application))?(?: (?:now|kholo|kholna|khol do|open|open karo|chalu karo))?|(?:if |my )?(.+?) (?:is|has) (?:not open|closed|not running|not opened|shut) (?:so )?(?:please )?(?:open it|start it|launch it|get it open)"));
    if let Some(n) = ALONE.captures(t).filter(|_| t.contains(' ')).and_then(|c| c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_string())).filter(|n| n != t && is_app(n)) {
        return Some(open(n));
    }
    // "open steam it is urgent"
    if let Some(short) = shape::without_reason(t) {
        for (r, verb) in [(&OPEN, "open"), (&CLOSE, "close")] {
            if short.starts_with(verb) {
                if let Some(n) = named(r, short) {
                    return Some(if verb == "open" { open(n) } else { format!("close {n}") });
                }
            }
        }
    }
    if let Some(known) = by_name(t) {
        return Some(known);
    }
    // an app this list does not know, but called one: "open the application called balsamiq", "close the balsamiq app"
    static CALLED: Lazy<Regex> = Lazy::new(|| {
        rx(r"(open|launch|start|run|close|quit)(?: up)? (?:the |my )?(?:(?:app|application|program|software)(?: called| named)? (.+)|(.+) (?:app|application|program|software))(?: (?:on|in|from) (?:the |my |this )?(?:screen|laptop|computer|pc|desktop|start menu))?")
    });
    let c = CALLED.captures(t)?;
    let name = c.get(2).or_else(|| c.get(3))?.as_str();
    // "the youtube desktop app": the grammar of the apps knows which part is the name
    (is_name(name, 3) && !name.split(' ').any(|w| matches!(w, "desktop" | "web") || super::SITES.contains(&w))).then(|| format!("{} {name}", if matches!(&c[1], "close" | "quit") { "close" } else { "open" }))
}

/// "I want github", "github dashboard dikhao", "what is going on on github": the page of GitHub itself.
fn github_home(t: &str) -> Option<String> {
    const PAGE: &[&str] = &["github", "dashboard", "panel", "page", "homepage", "home"];
    const REST: &[&str] = &[
        "open", "show", "launch", "start", "display", "view", "see", "check", "go", "to", "take", "bring", "pull", "up", "get", "give", "want", "need", "like", "would", "i", "me", "my", "the", "let", "us", "kholo", "khol", "do", "karo", "kar", "dikhao", "dikha", "please", "on", "in", "switch", "what", "is", "what's", "how", "going", "happening",
        "new", "doing", "please", "mera", "chalao", "chalu", "jump", "load",
    ];
    let w: Vec<&str> = t.split(' ').collect();
    let all = w.contains(&"github") && w.len() >= 2 && w.iter().all(|x| PAGE.contains(x) || REST.contains(x));
    let asks = w[0] == "what" || w[0] == "how";
    let sure = asks && (w.contains(&"going") || w.contains(&"happening") || w.contains(&"new") || w.contains(&"my")) || !asks && (w[0] != "i" || w.contains(&"want") || w.contains(&"need") || w.contains(&"like")) && w[0] != "github" || w[0] == "github" && !w.contains(&"is");
    (all && sure).then(|| "open the github dashboard".into())
}

/// Apps whose name is an everyday word: "give me a word", "take me to the edge", "i need a signal".
const EVERYDAY: &[&str] = &["word", "access", "publisher", "camera", "photos", "paint", "teams", "edge", "arc", "linear", "unity", "signal", "kite", "code", "cursor", "settings", "steam", "opera", "eclipse", "blender", "messenger", "clock", "calculator", "maps", "mail", "calendar", "weather", "store", "music", "phone", "brave"];

/// The name of an app, with nothing but words about opening or closing around it, in any order: "get chrome up and running",
/// "chrome is stuck, close it", "i'm going to need excel". One other word ("i used chrome yesterday") and nothing happens.
fn by_name(t: &str) -> Option<String> {
    const OPEN: &[&str] = &[
        "open", "launch", "start", "run", "load", "execute", "boot", "fire", "spin", "trigger", "wake", "show", "see", "bring", "pull", "pop", "get", "put", "need", "want", "use", "enter", "go", "take", "jump", "hop", "head", "move", "shift", "swap", "switch", "toggle", "change", "return", "back", "focus",
        "active", "activate", "kholo", "khol", "kholna", "chalao", "chalu", "shuru", "dikhao", "lagao", "chahiye", "prepare", "ready", "reopen", "on", "have", "make", "initiate", "display", "work", "restart", "begin", "running", "visible", "front", "look", "find", "give", "alt",
        "chala", "begin", "opening", "access",
    ];
    const CLOSE: &[&str] = &["close", "shut", "quit", "exit", "kill", "end", "terminate", "stop", "off", "band", "bandh", "hatao", "done", "finished", "finish", "remove", "rid", "leave", "away", "force", "wind", "gone", "out", "drop", "go"];
    const AROUND: &[&str] = &[
        "the", "my", "this", "that", "a", "an", "of", "on", "to", "for", "at", "it", "is", "be", "should", "must", "need", "needs", "needed", "has", "have", "want", "would", "like", "i", "you", "we", "me", "us", "let", "can", "could", "please", "just", "now", "only", "itself", "so", "and", "then", "karo", "kar", "do", "kardo",
        "karna", "dena", "ko", "mujhe", "zara", "sir", "up", "down", "in", "into", "inside", "from", "screen", "laptop", "computer", "window", "windows", "again", "once", "more", "fully", "completely", "directly", "simply", "straight", "properly", "am", "going", "will", "with", "using", "sure", "ensure", "process", "task",
        "not", "no", "longer", "anymore", "all", "every", "working", "app", "application", "program", "software", "over", "tab", "cannot", "where", "tell", "see", "first", "also", "too", "quickly", "goes", "taskbar", "work", "one", "browser", "time", "instead", "side", "somewhere", "here", "keep", "put", "take", "make", "get", "if", "possible", "try", "mere", "liye", "ke", "search", "hai", "na", "some", "new",
    ];
    /// Why it should be closed.
    const STUCK: &[&str] = &["hanging", "hung", "stuck", "frozen", "freezing", "slow", "responding", "crashing", "crashed", "lagging", "eating", "memory", "ram", "battery", "annoying", "useless", "extra", "unnecessary", "taking", "much", "space", "very", "not"];
    let w: Vec<&str> = t.split(' ').collect();
    if w.len() < 2 || w.len() > 14 || t.starts_with("is ") || t.starts_with("how ") || t.starts_with("why ") || t.starts_with("what ") || t.starts_with("when ") {
        return None;
    }
    let small = |x: &str| OPEN.contains(&x) || CLOSE.contains(&x) || AROUND.contains(&x) || STUCK.contains(&x) || shape::from_done(x).is_some_and(|v| OPEN.contains(&v) || CLOSE.contains(&v));
    // the words that are none of these are the name, with "google" and the like in front
    let first = w.iter().position(|x| !small(x))?;
    let last = w.iter().rposition(|x| !small(x))?;
    if last - first > 2 {
        return None;
    }
    let name = w[first..=last].join(" ");
    // "open windows settings", "taskbar settings kholo": the small word in front says whose settings
    if name == "settings" && first > 0 && w[first - 1] != "start" {
        let page = format!("{} settings", w[first - 1]);
        if crate::windows_settings::page_for(&page).is_some() {
            return Some(format!("open {page}"));
        }
    }
    if !is_app(&name) || first > 0 && matches!(w[first - 1], "a" | "an") {
        return None;
    }
    let rest: Vec<&str> = w[..first].iter().chain(&w[last + 1..]).copied().collect();
    let has = |l: &[&str]| rest.iter().any(|x| l.contains(x));
    let pair = |a: &str, b: &str| rest.windows(2).any(|p| p[0] == a && p[1] == b);
    let wished = has(&["want", "need", "needs", "should", "must", "be", "get", "make", "let", "would", "sure", "ensure", "keep"]);
    // "chrome is closed", "i opened chrome" tell something
    let done = |list: &[&str]| rest.iter().any(|x| *x != "open" && *x != "shut" && *x != "put" && shape::from_done(x).is_some_and(|v| list.contains(&v)));
    let done_close = done(&["close", "shut", "quit", "kill", "end", "terminate", "stop", "remove"]);
    let done_open = done(&["open", "launch", "start", "load", "activate", "focus"]);
    if (done_close || done_open) && (!wished || pair("i", "have")) {
        return None;
    }
    let i_am = rest.first() == Some(&"i") || rest.first() == Some(&"we");
    if i_am && !has(&["want", "need", "like", "cannot", "can", "done", "finished", "not", "no"]) && !(pair("have", "work") && has(&["open"])) {
        return None;
    }
    let every_day = EVERYDAY.contains(&name.as_str());
    let not_needed = has(&["not", "no"]) && has(&["need", "needed", "want", "longer"]) && !has(&["responding"]);
    let ends = has(&["close", "shut", "quit", "exit", "kill", "terminate", "band", "bandh", "hatao", "rid"]) || done_close;
    let ends_weakly = has(&["off", "end", "stop", "leave", "remove", "gone", "wind"]) || pair("get", "out") || pair("come", "out") || pair("drop", "out") || pair("go", "away") || pair("needs", "to") && rest.last() == Some(&"go") || has(&["done", "finished", "finish"]) && has(&["with", "using"]) || has(&["take", "put"]) && has(&["off", "away"]);
    let opens = has(&["open", "launch", "start", "load", "execute", "boot", "kholo", "khol", "kholna", "chalao", "chalu", "shuru", "dikhao", "reopen", "restart", "chala", "begin", "opening", "access", "launch", "run", "activate", "switch", "focus", "jump", "hop"]) || done_open;
    if has(STUCK) && !(ends || ends_weakly) {
        return None;
    }
    if ends || (ends_weakly || not_needed) && !every_day && !has(&["launch", "start", "kholo", "find"]) {
        // "chrome is open close it" closes; "open chrome and close it" is two orders
        let two = has(&["and"]) && opens && !has(&["finish", "done"]);
        return (!two && !(has(&["is"]) && !has(&["it", "not", "sure", "that"]) && rest.last() == Some(&"close"))).then(|| format!("close {name}"));
    }
    if ends_weakly || not_needed || every_day && !opens || pair("is", "open") || pair("is", "on") || pair("is", "running") || pair("is", "active") {
        return None;
    }
    let weakly = has(&["get", "put", "need", "want", "use", "enter", "go", "take", "head", "move", "shift", "swap", "toggle", "change", "return", "back", "bring", "pull", "pop", "fire", "spin", "wake", "trigger", "show", "see", "lagao", "chahiye", "prepare", "ready", "on", "active", "visible", "alt", "work", "look"]);
    (opens || weakly).then(|| format!("open {}", if name == "teams" { "microsoft teams" } else { &name }))
}

// ── files ──

fn folder(name: &str) -> Option<&'static str> {
    super::files::folder(name.trim_start_matches("the ").trim_start_matches("my ").trim_end_matches(" folder").trim_end_matches(" directory"))
}

fn file(t: &str) -> Option<String> {
    if !["file", "folder", "folders", "laptop", "computer", "document", "documents", "pdf", "desktop", "downloads", "pictures", "videos", "music", "bin", "trash", "photos"].iter().any(|w| super::has_word(t, w)) {
        return None;
    }
    static OPEN: Lazy<Regex> = Lazy::new(|| {
        rx(r"(?:open(?: up)?|show(?: me)?|see|let me see|take me(?: in)?to|take me to|go(?: in)?to|go to|get into|bring up|pull up|launch|i want(?: to (?:see|open|go to|check))?|check|browse|view|look in|jump to|switch to) (?:the |my )*(\w+) (?:folders?|directory)(?: (?:open|please))?")
    });
    if let Some(f) = OPEN.captures(t).and_then(|c| folder(c.get(1)?.as_str()).map(str::to_string)) {
        return Some(format!("open {f} folder"));
    }
    static CREATE: Lazy<Regex> = Lazy::new(|| {
        rx(r"(?:create|make|add|i need|i want|need|want|set up|put|open|start|give me|new) (?:me )?(?:a |an |one |the )?(?:new |fresh )?folders?(?: on (?:the|my) desktop)?(?: with the name(?: of)?| by the name(?: of)?| called| named| as| for| name)? (.+?)( (?:on|in|to) (?:the |my )?desktop)?")
    });
    static CREATE_FIRST: Lazy<Regex> = Lazy::new(|| rx(r"create (.+?)(?: naam ka| naam| name)?(?: ka)? folder"));
    if !t.starts_with("open ") || t.contains(" new folder") || t.contains("folder called") {
        if let Some(c) = CREATE.captures(t) {
            let name = c[1].trim_start_matches("called ").trim_start_matches("named ");
            if is_name(name, 4) && folder(name).is_none() {
                let on = if t.contains("desktop") { " on desktop" } else { "" };
                return Some(format!("create a folder called {name}{on}"));
            }
        }
    }
    if let Some(c) = CREATE_FIRST.captures(t).filter(|c| is_name(&c[1], 4) && folder(&c[1]).is_none() && !matches!(&c[1], "a" | "new" | "a new")) {
        return Some(format!("create a folder called {}", &c[1]));
    }
    // "the resume file", "my file called resume", "resume" (then the rest must say that a file is meant)
    const FILE: &str = r"(?:the |my |that |this |a )?(?:(?:file|document) (?:called |named )?(.+?)|(.+?)(?: (?:file|document|pdf))?)";
    static FIND: Lazy<Regex> = Lazy::new(|| {
        rx(&format!(r"(?:find(?: me)?|locate|look for|search(?: for)?|where is|where did i (?:keep|put|save|store)|track down|get me|find and open|open|open up|show(?: me)?|i (?:want|need) to find|i cannot find|hunt down|dig out|dig up|bring up|pull up|i am looking for|fetch) {FILE}( (?:on|in) (?:my |the |this )?(?:laptop|computer|pc|system))?(?: (?:search|look) for it| find it)?"))
    });
    if let Some(c) = FIND.captures(t) {
        let name = c.get(1).or_else(|| c.get(2)).map_or("", |m| m.as_str());
        let says_file = [" file", " document", " pdf"].iter().any(|f| t.contains(f)) || c.get(3).is_some() && !t.starts_with("open") && !t.starts_with("show");
        if says_file && is_name(name, 4) && !is_app(name) && !matches!(name, "explorer" | "manager" | "location") && folder(name).is_none() {
            return (name != "file").then(|| format!("find file {name}"));
        }
    }
    static BIN: Lazy<Regex> = Lazy::new(|| rx(&format!(r"(?:move|put|throw|send|drop|chuck|toss|shift) {FILE} (?:to|in|into|in to) (?:the |my )?(?:recycle bin|trash|bin|dustbin)")));
    static DELETE: Lazy<Regex> = Lazy::new(|| rx(r"(?:delete|remove|erase|trash|get rid of|i do not (?:need|want)|bin) (?:the |my |that )?(.+?) (?:file|document|pdf)(?: (?:from|in|on) (?:the |my )?(\w+)(?: folder)?)?(?: (?:any ?more|now))?(?: (?:so )?(?:delete|remove|erase) it)?"));
    if let Some(c) = BIN.captures(t) {
        let name = c.get(1).or_else(|| c.get(2)).map_or("", |m| m.as_str());
        return (t.contains(" file") || t.contains(" document") || t.contains(" pdf")).then_some(name).filter(|n| is_name(n, 4)).map(|n| format!("delete the {n} file"));
    }
    if let Some(c) = DELETE.captures(t) {
        // "i don't need the resume file" alone is no order to delete it
        let order = !t.starts_with("i do not") || t.ends_with(" it");
        let from = c.get(2).and_then(|m| folder(m.as_str())).map(|f| format!(" from {f}")).unwrap_or_default();
        return (order && is_name(&c[1], 4)).then(|| format!("delete the {} file{from}", &c[1]));
    }
    static RENAME: Lazy<Regex> = Lazy::new(|| {
        const TO: &str = r"(.+)";
        rx(&format!(
            r"rename (?:the |my |that )?(.+?) (?:file|document)(?: name)? (?:to|as) {TO}|change (?:the )?(?:file )?name of (?:the |my )?(.+?)(?: file| document)? to {TO}|change (?:the |my )?(.+?) file(?:'s)? name to {TO}|(?:give|call|name) (?:the |my )?(.+?) file (?:the name |a new name |as )?{TO}"
        ))
    });
    if let Some(c) = RENAME.captures(t) {
        let mut said = c.iter().skip(1).flatten().map(|m| m.as_str());
        let (old, new) = (said.next()?, said.next()?);
        return (is_name(old, 4) && is_name(new, 4) && (t.contains(" file") || t.contains(" document"))).then(|| format!("rename the {old} file to {new}"));
    }
    static MOVE: Lazy<Regex> = Lazy::new(|| {
        rx(&format!(
            r"(move|shift|put|drop|transfer|send|take|copy|make a copy of|i want|duplicate|save a copy of|save|keep|place) {FILE}(?: and (?:put|keep|save|drop) it)? (?:to|in|into|inside|over to|in to) (?:the |my )?(\w+)(?: folder| directory)?"
        ))
    });
    let c = MOVE.captures(t)?;
    let name = c.get(2).or_else(|| c.get(3)).map_or("", |m| m.as_str());
    let to = folder(c.get(4)?.as_str())?;
    // "put this window in the desktop", "send mom to music": only a file has "file" after it, unless it is moved or copied
    let said_file = t.contains(" file") || t.contains(" document") || t.contains(" pdf");
    if !is_name(name, 4) || !(said_file || t.contains("folder") || matches!(&c[1], "move" | "shift" | "transfer" | "copy" | "make a copy of")) || is_app(name) || super::has_word(name, "window") {
        return None;
    }
    let verb = if c[1].contains("copy") || &c[1] == "duplicate" { "copy" } else { "move" };
    Some(format!("{verb} the {name} file to {to}"))
}

// ── GitHub ──

/// "pull request number twelve" -> "pr 12", "repository" -> "repo".
fn short_git(t: &str) -> String {
    let t = t.replace("pull requests", "prs").replace("pull request", "pr").replace("p r ", "pr ").replace("pr's", "prs").replace("repository", "repo").replace("codebase", "repo").replace("repositories", "repos");
    let w: Vec<&str> = t.split(' ').collect();
    let mut out: Vec<String> = Vec::with_capacity(w.len());
    let mut i = 0;
    while i < w.len() {
        out.push(w[i].to_string());
        i += 1;
        if matches!(w[i - 1], "pr" | "prs") {
            let skip = usize::from(matches!(w.get(i), Some(&("number" | "no" | "#" | "num"))));
            if let Some((n, k)) = w.get(i + skip).map(|x| x.trim_start_matches('#')).and_then(|x| x.parse().ok().map(|n: u32| (n, 1))).or_else(|| when::number(&w[(i + skip).min(w.len())..])) {
                *out.last_mut().expect("pushed") = "pr".into();
                out.push(n.to_string());
                i += skip + k;
            }
        }
    }
    out.join(" ")
}

/// "Nexus ke open prs dikhao", "nexus build status": here "nexus" is no call for attention but the repository.
pub(super) fn nexus_repo(t: &str) -> Option<String> {
    t.starts_with("nexus ").then(|| repo::known(t)).flatten().filter(|k| k.ends_with(" in nexus"))
}

fn github(said: &str) -> Option<String> {
    if !["pr", "prs", "pull", "repo", "repository", "codebase", "github", "branches", "releases", "release", "ci", "build", "builds", "tests", "workflow", "workflows", "pipeline", "checks", "approval", "actions", "deployment", "branch"].iter().any(|w| super::has_word(said, w)) {
        return None;
    }
    if let Some(known) = repo::known(said) {
        return Some(known);
    }
    let t = &short_git(said);
    const IN: &str = r"(?: (?:in|of|on|for|from|into|at|inside) (?:the |my )?(.+?)(?: repo| project)?(?: on github)?)?";
    /// The name of a repository in one word, as GitHub writes it, or None if it cannot be one.
    fn repo(name: Option<regex::Match>) -> Option<String> {
        let n = name?.as_str();
        (is_name(n, 3) && !matches!(n, "github" | "me" | "today" | "review" | "open" | "current" | "active")).then(|| n.replace(' ', "-"))
    }
    let at = |c: &regex::Captures, i: usize| -> Option<String> {
        // a repository was named but does not look like one: leave the sentence alone
        match c.get(i) {
            None => Some(String::new()),
            m => repo(m).map(|r| format!(" in {r}")),
        }
    };
    static ACT: Lazy<Regex> = Lazy::new(|| {
        rx(&format!(
            r"(?:squash(?: and)? |go and )?(merge|approve|accept|close|give (?:my |an |the |your )?approval (?:to|for|on)|squash) (?:in )?(?:the )?pr (\d+){IN}|(?:get|have) (?:the )?pr (\d+) (merged|approved|closed){IN}"
        ))
    });
    static GOOD: Lazy<Regex> = Lazy::new(|| rx(&format!(r"(?:the )?pr (\d+){IN}(?: (?:is|looks))?(?: (?:good|fine|ok|okay|ready|great|approved|all|to me|now|done))+(?: so| you can)? (merge|approve|close) it")));
    static MERGE_LAST: Lazy<Regex> = Lazy::new(|| rx(&format!(r"(merge|approve|close) (.+?) pr (\d+)|(?:the )?pr (\d+){IN} (merge|approve|close)(?: it)?")));
    let act = |verb: &str, n: &str, at: String| {
        let verb = match verb {
            "merge" | "merged" | "squash" => "merge",
            "close" | "closed" => "close",
            _ => "approve",
        };
        format!("{verb} pr {n}{at}")
    };
    if let Some(c) = ACT.captures(t) {
        return match (c.get(1), c.get(4)) {
            (Some(v), _) => Some(act(v.as_str(), &c[2], at(&c, 3)?)),
            (_, Some(n)) => Some(act(&c[5], n.as_str(), at(&c, 6)?)),
            _ => None,
        };
    }
    if let Some(c) = GOOD.captures(t) {
        return Some(act(&c[3], &c[1], at(&c, 2)?));
    }
    if let Some(c) = MERGE_LAST.captures(t) {
        return match (c.get(1), c.get(4)) {
            (Some(v), _) => Some(act(v.as_str(), &c[3], at(&c, 2)?)),
            (_, Some(n)) => Some(act(&c[6], n.as_str(), at(&c, 5)?)),
            _ => None,
        };
    }
    const LOOK: &str = r"(?:open(?: up)?|show(?: me)?|get(?: me)?|see|view|check(?: out)?|review|analyse|explain|summarize|go through|go over|look (?:at|into|over)|(?:take|have) a (?:quick )?look (?:at|into)|(?:do |give |get |i want |i need )?(?:me )?(?:a |the |an )?(?:quick )?(?:code )?(?:review|summary|analysis|overview|breakdown|gist|details?) (?:of|on|for|about)|tell me(?: about| what is in)?|what is(?: there)?(?: in| new in)?|what does|what about|read|pull up|bring up|walk me through|run through|scan|is|describe|examine|inspect|study|how is|how does|status of|let me see|i want to (?:see|know about))";
    static ONE: Lazy<Regex> = Lazy::new(|| rx(&format!(r"{LOOK} (?:the )?pr (\d+)(?: (?:do|does|about|change|changes|ready|good|ok|okay|merged|look|looking|say|contain))*{IN}(?: (?:do|about|ready|good))?")));
    if let Some(c) = ONE.captures(t) {
        return Some(format!("analyse pr {}{}", &c[1], at(&c, 2)?));
    }
    static BEFORE: Lazy<Regex> = Lazy::new(|| rx(&format!(r"(?:{LOOK} )?(?:the )?(.+?) pr (\d+)(?: (?:review|analyse|check|show|open))?")));
    static NEWEST: Lazy<Regex> = Lazy::new(|| rx(&format!(r"{LOOK} (?:the )?(?:latest|last|newest|most recent|recent|new) prs?{IN}(?: about)?|(?:{LOOK} )?(?:the )?(.+?) (?:latest|last|newest) prs?(?: (?:review|analyse|check|show|open))?")));
    if let Some(c) = NEWEST.captures(t) {
        if let Some(r) = repo(c.get(1).or_else(|| c.get(2))) {
            return Some(format!("analyse the latest pr in {r}"));
        }
    }
    if let Some(r) = BEFORE.captures(t).and_then(|c| repo(c.get(1)).map(|r| format!("analyse pr {} in {r}", &c[2]))) {
        return Some(r);
    }
    const HAVE: &str = r"(?:(?:show|list|get|give|tell|check|see|view|open|display|fetch|pull up|bring up|find|read|look at|go through|what|which|how many|any|is|are|there|do|does|we|i|have|the|all|me|my|new|pending|active|latest|current|unmerged|recent|a|out|let|got|if|know|about|want to see|many|waiting|total|number of)\s)*";
    const STATE: &str = r"(?: (?:are|is|there|open|opened|pending|waiting|active|now|currently|we have|do we have|i have|have|has|raised|for me|to review|for my review|for review|do i have open|do i have|do we have|on me|left|assigned to me|status|right now))*";
    static LIST: Lazy<Regex> = Lazy::new(|| rx(&format!(r"{HAVE}prs?{STATE}{IN}{STATE}")));
    static LIST_AFTER: Lazy<Regex> = Lazy::new(|| rx(&format!(r"(?:show |open |list |check )?(?:me )?(?:the |all )?(.+?) (?:open |pending |active )?prs(?: (?:open|show|list|status))?")));
    static MINE: Lazy<Regex> = Lazy::new(|| {
        rx(&format!(r"{HAVE}(?:github (notifications?|issues?|alerts?)|(notifications?|issues?|alerts?)(?: (?:for me|assigned to me|are assigned to me|are there|do i have|i have|open|from|waiting))* (?:on|in|from) (?:my )?github)(?: (?:for me|are there|do i have|today|now))*"))
    });
    if let Some(c) = MINE.captures(t) {
        let what = c.get(1).or_else(|| c.get(2)).map_or("", |m| m.as_str());
        return Some(format!("open github {}", if what.starts_with("issue") { "issues" } else { "notifications" }));
    }
    if let Some(c) = LIST.captures(t).filter(|c| t.contains("prs") || c.get(1).is_some() || super::has_word(t, "any")) {
        match c.get(1).map(|m| m.as_str()) {
            None | Some("github" | "me") => return (t.split(' ').count() >= 2 && t != "the prs").then(|| "open github pull requests".into()),
            Some(_) => {
                if let Some(r) = repo(c.get(1)) {
                    return Some(format!("list open prs in {r}"));
                }
            }
        }
    }
    if let Some(r) = LIST_AFTER.captures(t).and_then(|c| repo(c.get(1))) {
        return Some(format!("list open prs in {r}"));
    }
    static REPO: Lazy<Regex> = Lazy::new(|| rx(&format!(r"{LOOK} (?:the |my |our )?(.+?) repo(?: (?:do|about|for|on github))*(?: for me)?")));
    if let Some(r) = REPO.captures(t).filter(|_| !t.starts_with("open")).and_then(|c| repo(c.get(1))) {
        return Some(format!("analyse {r} repo"));
    }
    static THINGS: Lazy<Regex> = Lazy::new(|| {
        rx(&format!(
            r"{HAVE}(?:git )?(branch(?:es)?|releases?|versions?)(?: (?:are|is|there|do we have|we have|exist|names?|list))* (?:in|of|on|for|from|at) (?:the )?(.+?)(?: repo| project)?(?: have| has)?|{HAVE}(branches|releases) (?:does|do) (?:the )?(.+?)(?: repo)? have"
        ))
    });
    if let Some(c) = THINGS.captures(t) {
        let (what, r) = c.get(1).map(|w| (w, c.get(2))).or_else(|| c.get(3).map(|w| (w, c.get(4))))?;
        return repo(r).map(|r| format!("list {} in {r}", if what.as_str().starts_with("branch") { "branches" } else { "releases" }));
    }
    static RUNS: Lazy<Regex> = Lazy::new(|| {
        const WHAT: &str = r"(?:the |my |our )?(?:latest |last |current |recent )?(?:github )?(?:build|builds|ci|tests?|checks?|pipeline|workflows?|actions?|deployment)";
        const HOW: &str = r"(?: (?:pass|passed|passing|green|failing|fail|failed|red|ok|okay|done|finished|running|run|successful|succeed|succeeded|status|state|runs?|results?|going|doing|looking|working|broken|fine|complete|completed|yet))*";
        rx(&format!(r"(?:is|are|did|has|have|was|were|what is|what are|show(?: me)?|check|tell me|how is|how are|see|list|get|any)(?: the status of| the state of| about)? {WHAT}{HOW}(?: (?:in|of|on|for|from|at) (?:the )?(.+?)(?: repo| project)?)"))
    });
    RUNS.captures(t).and_then(|c| repo(c.get(1))).map(|r| format!("list workflow runs in {r}"))
}

// ── coding agents ──

const AGENTS: &str = r"(claude|codex|cursor|copilot|gemini|kiro|antigravity|opencode|aider|devin|windsurf|kilo|trae)(?: code| cli| agent| ide)?";
/// What a coding agent is asked to do begins with one of these.
const WORK: &str = r"(?:fix|write|add|refactor|update|make|clean|review|find|build|upgrade|create|implement|run|test|optimi[sz]e|improve|debug|change|rename|convert|migrate|set up|deploy|generate|document|analyse|investigate|resolve|solve|rewrite|format|simplify|port|finish|complete|design|develop|prepare|replace|check|explain|remove|speed up|look into|look at|summarize|continue|draft|bump|connect|translate|work on|find out|compare|extract|style|polish|validate|install|configure|integrate|profile|audit|scan|tidy|sort out|redesign|restructure|extend|hook up|wire up|clean up|verify|patch|split|localise|localize)\b.*";

/// The agent, small words around it, and the work: "bring in gemini to clean up the build script", "fire up cursor and
/// clean up ...", "improve the error messages, give it to claude". Any other word, and it is no order for an agent.
fn work_for(t: &str) -> Option<String> {
    static NAME: Lazy<Regex> = Lazy::new(|| rx_in(&format!(r"\b{AGENTS}\b")));
    static STARTS: Lazy<Regex> = Lazy::new(|| rx(WORK));
    static LAST: Lazy<Regex> = Lazy::new(|| rx(r"(?:assign|delegate|give|hand|pass|leave|hand over)(?: the| this)?(?: task| job| work)?(?: of)? (\w+ing) (.+) to"));
    const BEFORE: &[&str] = &[
        "ask", "tell", "get", "have", "let", "make", "give", "assign", "use", "using", "with", "through", "via", "in", "on", "put", "set", "start", "run", "open", "launch", "go", "to", "call", "say", "message", "send", "pass", "forward", "hand", "over", "delegate", "instruct", "direct", "order", "command", "request",
        "prompt", "trigger", "kick", "off", "spin", "up", "fire", "bring", "hey", "i", "want", "need", "would", "like", "should", "that", "a", "the", "this", "task", "job", "new", "here", "is", "for", "can", "could", "we", "you", "mind", "having", "getting", "telling", "asking", "see", "if", "whether", "check", "it",
        "help", "of", "take", "work", "do", "one", "just", "please", "switch", "let's", "'s", "an", "agent", "my", "us", "some",
    ];
    const BETWEEN: &[&str] = &[
        "to", "it", "should", "must", "has", "needs", "that", "this", "task", "job", "on", "started", "handle", "take", "do", "doing", "working", "work", "with", "and", "ask", "tell", "him", "them", "her", "please", "you", "code", "could", "can", "ko", "kaam", "se", "he", "she", "a", "the", "at", "now", "go", "start",
        "'s", "help", "for", "have", "get", "make", "of", "these", "whether", "if", "one", "is", "will",
    ];
    const AFTER: &[&str] = &["to", "do", "it", "this", "for", "now", "please", "'s", "help", "on", "that", "handle", "take", "care", "of", "code", "me", "can", "the", "work", "job"];
    const HANDS: &[&str] = &["ask", "tell", "use", "using", "give", "let", "hand", "get", "have", "put", "by", "with", "pass", "assign", "to", "send", "leave", "it", "this", "through", "via", "help", "of", "the", "from", "and", "for", "that", "take", "call", "i", "want"];
    let m = NAME.captures(t)?;
    let name = m.get(1)?.as_str();
    let all = m.get(0)?;
    let front: Vec<&str> = t[..all.start()].split_whitespace().collect();
    let back: Vec<&str> = t[all.end()..].split_whitespace().collect();
    let is_work = |w: &[&str]| w.len() >= 2 && STARTS.is_match(&w.join(" ")) && NAME.find(&w.join(" ")).is_none();
    if front.iter().all(|x| BEFORE.contains(x)) {
        // "is claude writing ...", "can claude write": the second is said to it, the first asks about it
        let told = matches!(front.first(), None | Some(&("is" | "that" | "if" | "it")));
        let small = back.iter().take_while(|x| BETWEEN.contains(x)).count();
        // the work may itself begin with one of the small words: "make it faster"
        let at = (0..=small).find(|i| is_work(&back[*i..]))?;
        return (!told || back[..at].iter().any(|x| matches!(*x, "ko" | "se" | "you" | "should" | "must" | "please"))).then(|| format!("ask {name} to {}", back[at..].join(" ")));
    }
    if !back.iter().all(|x| AFTER.contains(x)) {
        return None;
    }
    if let Some(c) = LAST.captures(&front.join(" ")).filter(|_| back.is_empty()) {
        return Some(format!("ask {name} to {} {}", shape::from_ing(&c[1])?, &c[2]));
    }
    let hands = front.iter().rev().take_while(|x| HANDS.contains(x)).count();
    let work = &front[..front.len() - hands];
    // "write a letter to claude" is written by the owner
    let given = front[work.len()..].iter().any(|x| matches!(*x, "ask" | "tell" | "use" | "using" | "give" | "let" | "hand" | "get" | "have" | "by" | "with" | "pass" | "assign" | "through" | "via"));
    (hands > 0 && given && is_work(work)).then(|| format!("ask {name} to {}", work.join(" ")))
}

/// "Ask to my claude agent", "claude ko bolo ki", "start a new claude task to": the same with the agent as "ask claude to"
/// says it, and "fixing the bug" as "fix the bug" where it is the work.
fn agent_first(t: &str) -> String {
    static MY: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"\b(?:to |from )?(?:my |the |our )?(?:agent |coding agent )?{AGENTS}('s)?\b")).expect("my agent"));
    static KO: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"^{AGENTS} (?:ko|se) (?:bolo|bol do|kaho|keh do|task do|kaam do|karwao|karvao|batao)(?: ki| ke)?(?: to)? ")).expect("ko"));
    static TASK: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"^(?:(?:start|create|make|open|kick off|launch|begin|run) )?(?:a |an |one )?(?:new )?{AGENTS} (?:task|session|job|run)(?: to| for| that)? ")).expect("task"));
    static ING: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"\b(?:{AGENTS} (?:help )?|help |job |task |work )(on|for|of|to|by|with) (\w+ing) ")).expect("ing"));
    static ON: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"^(?:with|using|through|via|in|on|(?:i have )?(?:a |an |one |new |the |another )*(?:task|job|work) for) {AGENTS} (?:to )?")).expect("with"));
    let begins = ["ask", "tell", "say", "speak", "order", "request", "delegate", "give", "assign", "hand", "let"].iter().any(|v| t.split(' ').next() == Some(v));
    let mut s = if begins { MY.replace(t, "$1").into_owned() } else { t.to_string() };
    for (re, with) in [(&KO, "ask $1 to "), (&TASK, "ask $1 to "), (&ON, "ask $1 to ")] {
        if re.is_match(&s) && s.split(' ').count() > 4 {
            s = re.replace(&s, with).into_owned();
        }
    }
    let verb = |x: &str| shape::from_ing(x);
    if let Some((all, by, v)) = ING.captures(&s).and_then(|c| Some((c[0].to_string(), c[2].to_string(), verb(&c[3])?))) {
        let front = all.split(&format!("{by} ")).next().unwrap_or("").to_string();
        s = s.replacen(&all, &format!("{front}to {v} "), 1);
    }
    for (from, to) in [(" to to ", " to "), (" and ask it to ", " to "), ("say to ", "ask "), ("say ", "ask "), ("delegate to ", "ask ")] {
        s = if from.starts_with(' ') { s.replace(from, to) } else { s.strip_prefix(from).map_or(s.clone(), |r| format!("{to}{r}")) };
    }
    s
}

fn agent(said: &str) -> Option<String> {
    let t = &agent_first(&crate::spoken_names::join_names(said).replace("'s ", " 's "));
    if !["claude", "codex", "cursor", "copilot", "gemini", "kiro", "antigravity", "opencode", "aider", "devin", "windsurf", "kilo", "trae"].iter().any(|a| super::has_word(t, a)) {
        return None;
    }
    // "tell me when it is done", said in any order
    if let Some(name) = Regex::captures(&WATCHED, t).map(|c| c[1].to_string()) {
        const SMALL: &[&str] = &[
            "tell", "let", "me", "know", "inform", "notify", "ping", "alert", "remind", "when", "once", "after", "if", "as", "soon", "is", "has", "gets", "it", "its", "the", "and", "then", "i", "want", "to", "need", "keep", "an", "a", "eye", "on",
            "watch", "track", "monitor", "follow", "check", "of", "for", "over", "done", "finished", "finishes", "finish", "complete", "completed", "completes", "ready", "through", "with", "work", "job", "task", "his", "her", "wait", "till", "until",
            "give", "shout", "be", "told", "should", "please", "you", "code", "agent", "cli", "progress", "whenever", "say", "something", "stops", "ends", "all", "working", "would", "like", "track", "up", "buzz", "call", "shout", "nudge", "wraps", "moment", "khatam", "ho", "jaye", "jaaye", "batana", "bata", "dena", "look", "can",
        ];
        const ASKS_NOW: &[&str] = &["did", "has", "is", "how", "what", "are", "does", "still", "yet", "do", "the", "it", "its", "with", "task", "work", "job", "code", "agent", "cli", "complete", "completed", "finish", "finished", "done", "ready", "working", "running", "busy", "doing", "far", "along", "status", "going", "coming", "over", "check", "on", "of", "progress", "tell", "me", "now", "gone", "through", "up", "to", "stuck", "about", "started",
            "where", "at", "any", "update", "updates", "news", "from", "give", "an", "a", "show", "see", "let", "know", "if", "whether", "so", "got", "kya", "kar", "raha", "hai", "ka", "batao", "kaam", "ho", "gaya", "khatam", "report", "check", "'s", "i", "want", "can", "you",
        ];
        let w: Vec<&str> = t.split(' ').filter(|w| *w != name && !w.is_empty()).collect();
        let has = |l: &[&str]| w.iter().any(|x| l.contains(x));
        let done = has(&["done", "finished", "finishes", "finish", "complete", "completed", "completes", "ready", "over", "stops", "ends", "through", "wraps", "khatam"]) || t.contains("ho jaye") || t.contains("ho gaya");
        // "tell me if it is done" asks now, "let me know if it is done" waits
        let now = has(&["if", "whether"]) && has(&["check", "see", "tell"]) || matches!(w.first(), Some(&("check" | "see"))) && w.len() <= 2;
        if !now && w.iter().all(|x| SMALL.contains(x)) {
            let calls = has(&["tell", "inform", "notify", "ping", "alert", "remind", "told", "shout", "buzz", "call", "nudge", "say", "batana", "bata"]) || has(&["know"]);
            let waits = has(&["when", "once", "after", "soon", "whenever", "till", "until", "if", "wait", "moment", "jaye", "jaaye"]) && done;
            let eye = has(&["watch", "track", "monitor", "follow", "eye"]) || has(&["look"]) && has(&["after"]);
            if calls && waits || eye && !has(&["i"]) || eye && has(&["want", "need"]) {
                return Some(format!("tell me when {name} is done"));
            }
        }
        let first = w.first().copied().unwrap_or("");
        if w.iter().all(|x| ASKS_NOW.contains(x)) && (matches!(first, "did" | "has" | "is" | "how" | "what" | "does" | "check" | "tell" | "where" | "any" | "update" | "give" | "show" | "see" | "let" | "'s" | "status" | "kya" | "ka" | "ho" | "progress")) && (done || has(&["still", "status", "progress", "far", "going", "coming", "doing", "working", "running", "busy", "stuck", "update", "updates", "news", "got", "at", "report", "kar"]) || w.len() == 1 && first == "check" || w == ["check", "on"] || w == ["what", "did", "do"]) {
            return Some(format!("is {name} still working"));
        }
    }
    // work for it. The name of the agent comes first in the known sentence, the work keeps its words.
    static TASKS: Lazy<Vec<Regex>> = Lazy::new(|| {
        [
            format!(r"(?:ask|tell|get|have|instruct|use|put|order|request|command|prompt|trigger|kick off|start|send|message|text|let|want|need|i want|i need|i would like|let us get|let us have|direct|assign) {AGENTS}(?: it| now| started| working| going)?(?: that)?(?: (?:it|he|she) (?:should|must|has|needs))? to (?P<t>.+)"),
            format!(r"(?:use|run|start|open|put|get) {AGENTS}(?: on (?:this|it)| to work| working on (?:this|it)| for this)?(?: and)? (?P<t>{WORK})"),
            format!(r"(?:ask|tell|get|have|make|let|instruct|use|want|need) {AGENTS}(?: that)?(?: (?:it|he|she))?(?: (?:should|must|has to|needs to))? (?P<t>{WORK})"),
            format!(r"(?:go to|switch to|open|start|launch) {AGENTS} and (?:(?:ask|tell|get|have|make) (?:it|him|her|them) (?:to )?)?(?P<t>{WORK})"),
            format!(r"(?:can |could |will |would )?{AGENTS} (?:can you |could you |please |you |should |must |has to |needs to )*(?P<t>{WORK})"),
            format!(r"(?:give|assign|hand|pass|send)(?: over)? {AGENTS} (?:a |the |this |one )?(?:job|task|work)(?: of| to| for)? (?P<t>.+)"),
            format!(r"(?:give|assign|hand|pass|send)(?: over)? (?:this|it|a task|the task|the job|a job|this task|this job|this work|the work)(?: over)? to {AGENTS}(?: to| saying| that)? (?P<t>{WORK})"),
            format!(r"(?:put|get) {AGENTS} on (?:it|this|the job)(?: to)? (?P<t>{WORK})"),
            format!(r"(?:start|open|launch|run) {AGENTS} (?:and|to) (?:ask (?:it|him) to |tell (?:it|him) to |have it )?(?P<t>{WORK})"),
        ]
        .iter()
        .map(|p| rx(p))
        .collect()
    });
    static WITH: Lazy<Regex> = Lazy::new(|| rx(&format!(r"(?P<t>{WORK}) (?:with|using|in|through|via|on|by|with the help of) {AGENTS}")));
    if let Some(k) = work_for(t) {
        return Some(k);
    }
    let c = TASKS.iter().find_map(|r| r.captures(t)).or_else(|| WITH.captures(t))?;
    let task = c.name("t")?.as_str().trim_start_matches("to ");
    let name = c.get(if c.name("t")?.start() == 0 { 2 } else { 1 })?.as_str();
    // "is claude better than codex", "tell claude to me": two words at least, and not another agent
    (task.split(' ').count() >= 2 && !task.starts_with("be ") && !super::has_word(task, name)).then(|| format!("ask {name} to {task}"))
}

static WATCHED: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"\b{AGENTS}\b")).expect("agents"));

// ── songs ──

/// "On spotify play X", "find X and play it", "change the song to X", "gaana bajao X": what is to be played.
fn song_in(t: &str) -> Option<String> {
    static WAYS: Lazy<Regex> = Lazy::new(|| {
        rx(concat!(
            r"(?:(?:on|from|in|through|using|go to|open|use|ask|tell|have|make|get|let) spotify (?:and |to )?(?:play|start) (.+)",
            r"|(?:find|search|search for|look for|look up) (.+?)(?: (?:on|in) spotify)? and (?:play|start) it|(?:find|search) and play (.+)",
            r"|(?:change|switch) (?:the |this )?(?:song|track|music|it) to (?:the song )?(.+)|(?:switch|change) to (?:the )?(?:song )?(.+?) song",
            r"|(?:gaana|song|gana) (?:bajao|lagao|chalao|play karo|sunao|laga do|baja do) (.+)|mujhe (.+?)(?: gaana| song)? sunna hai|(?:start|begin) playing (.+)",
            r"|(?:hear|listen|listen to|i am in the mood to (?:listen to|hear)) (.+)|(?:give me|run|i want|i need|have|get|start|can i have) the song (.+)|(?:blast|get) (.+?)(?: playing)?|put (?:one|a|the) song (.+)",
            r"|(?:queue|queue up|throw on|chuck on|stick on|whack on|next play|sing|i want to play the song|i want to listen) (.+)|(.+?) (?:song )?(?:lagao|laga do|baja do|bajao|chala do|suna do|i want to hear)",
            r"|play (?:this|that|the|one) (?:song|track) (.+)|(?:open|start|run|switch on|turn on|cue|cue up|stream) (?:the |this |that )?(?:song|track) (.+)|(?:open|run|start|cue|put) (.+?) (?:song|gaana)(?: on)?|(?:put|start|stream|run|open|have|get)?(?: |^)?(.+?) on (?:spotify|youtube music)|(?:open|go to|start) spotify and (?:put|put on|play) (.+)",
            r"|(?:bajao|sunao|bajana|stream|cue|cue up) (.+)|(.+?) bajana|(?:the )?next song should be (.+)|(?:skip|switch|go|jump) to the song (.+)|(?:after this|now|then) play (.+)|(?:sing me|i am dying to hear|let me listen|i want to enjoy|treat me to|entertain me with) (.+)|(?:have|can i get|can we get) (.+?) playing|(?:give me|get) the song (.+?) (?:on|going|playing|started)|pop on (?:the )?song (.+)|spotify play (.+)|(.+?) (?:song|gaana))"
        ))
    });
    let c = WAYS.captures(t)?;
    let name = c.iter().skip(1).flatten().next()?.as_str().trim_start_matches("play ").trim_start_matches("the song ").trim_start_matches("some ");
    // "hear the message", "listen to what he says"
    const HEARD: &[&str] = &["message", "messages", "news", "story", "joke", "opinion", "reminders", "emails", "email", "mails", "notes", "podcast", "voice", "noise", "sound", "from", "about", "last", "previous", "next", "again", "music", "songs", "song", "something", "anything", "going", "loud", "ghost", "dictation", "typing", "timer", "alarm", "reminder", "volume", "brightness", "window", "screen", "meeting", "calendar", "ka", "ki", "file", "folder", "video", "videos", "playlist", "account", "wedding", "theme", "birthday", "national", "report", "app", "me", "help", "ready", "it"];
    // "blast X" and "get X playing" only as such
    if t.starts_with("get ") && !t.ends_with(" playing") {
        return None;
    }
    let w: Vec<&str> = name.split(' ').collect();
    // "listen human error caused the accident" calls for attention
    if t.starts_with("listen ") && !t.starts_with("listen to ") && t.split(' ').count() > 4 {
        return None;
    }
    (w.len() <= 6 && !HEARD.iter().any(|h| w.contains(h)) && !NO_NAME.contains(&w[0]) && !matches!(w[0], "you" | "what" | "how" | "is" | "was" | "his" | "her" | "a" | "an" | "every" | "each" | "which" | "good" | "nice" | "old" | "new" | "sad" | "love" | "open" | "close") && Only::Song.holds(name) && crate::intent_parser::is_music_title(name)).then(|| {
        // the player that was asked for stays: "kesariya on spotify please"
        let player = ["on spotify", "on youtube music"].into_iter().find(|p| t.ends_with(p)).map(|p| format!(" {p}")).unwrap_or_default();
        format!("play {name}{player}")
    })
}

fn song(t: &str) -> Option<String> {
    if let Some(s) = song_in(t) {
        return Some(s);
    }
    const KIND: &str = r"(?:song|songs|track|tracks|gaana|gaane|music|album|tunes)";
    static NAMED: Lazy<Regex> = Lazy::new(|| {
        rx(&format!(
            r"(?:play|put(?: on)?|start|queue(?: up)?|blast|hear|listen to|i want(?: to (?:hear|listen to|play))?|i need|let me hear|let us hear|let us have|have|get|give me|turn on|bung on|chuck on|stick on|crank up|sing|i am in the mood for|i feel like(?: listening to| hearing)?) (?:me |us )?(?:some |the |that |this |a |any |one )*(.+?) ({KIND})(?: (?:on|please|playing|going))?|play (?:me|us) (?:the |that )?(?:song |track )?(.+)|(?:play|put(?: on)?|start|hear|listen to) (?:the |that |a )?(?:song|track|album)(?: called| named)? (.+)"
        ))
    });
    static MOOD: Lazy<Regex> = Lazy::new(|| rx(r"i (?:(?:am in (?:the|a) mood for|feel like) (?:listening to|hearing|playing)|(?:want|would love|would like|need) to (?:listen to|hear)) (?:some |the )?(.+)|(?:listen to|play|hear) (.+?) on (?:the )?(?:speakers?|laptop|computer)"));
    let (name, kind) = match NAMED.captures(t) {
        Some(c) => (c.get(1).or_else(|| c.get(3)).or_else(|| c.get(4))?.as_str().to_string(), c.get(2).map(|k| k.as_str().to_string())),
        None => {
            let c = MOOD.captures(t)?;
            (c.get(1).or_else(|| c.get(2))?.as_str().to_string(), None)
        }
    };
    const NOT: &[&str] = &["good", "nice", "one", "next", "previous", "last", "another", "other", "different", "same", "first", "new", "more", "news", "story", "joke", "opinion", "from", "noise", "you", "voice", "video", "movie", "of", "to", "that", "wedding"];
    let first = name.split(' ').next().unwrap_or("");
    if !Only::Song.holds(&name) || NOT.contains(&first) || name.split(' ').count() > 6 || crate::intent_parser::is_music_title(&name) == false {
        return None;
    }
    if t.starts_with("play ") && kind.is_some() && !t.starts_with("play me ") && !t.starts_with("play that ") && !t.starts_with("play this ") && !t.starts_with("play some ") {
        return None; // the music grammar has it as it was said
    }
    if kind.is_none() && t.starts_with("i ") && NO_NAME.contains(&first) && first != "the" {
        return None;
    }
    match kind.as_deref() {
        Some("music" | "songs" | "gaane" | "tracks" | "tunes") => Some(format!("play {name} {}", if kind.as_deref() == Some("music") { "music" } else { "songs" })),
        _ => Some(format!("play {name}")),
    }
}

// ── weather ──

fn weather(t: &str) -> Option<String> {
    const NOUN: &[&str] = &["weather", "temperature", "forecast", "climate", "mausam"];
    const SKY: &[&str] = &["rain", "raining", "rainy", "snow", "snowing", "sunny", "hot", "cold", "humid", "cloudy", "windy", "umbrella", "jacket", "coat", "sweater", "raincoat", "warm", "chilly", "storm", "stormy", "pour", "pouring", "drizzle", "rains", "barish", "degrees", "garmi", "thand", "sardi", "humidity", "umbrellas"];
    const SMALL: &[&str] = &[
        "how", "what", "is", "the", "in", "of", "for", "at", "it", "there", "be", "going", "to", "will", "tell", "me", "give", "get", "check", "show", "update", "report", "outside", "outdoors", "now", "carry", "take", "need", "should", "do", "i", "if",
        "whether", "a", "an", "any", "coming", "like", "on", "this", "right", "current", "currently", "want", "know", "see", "let", "we", "chance", "chances", "much", "bring", "wear", "good", "walk", "run", "ka", "kaisa", "hai", "mein", "kya", "ho", "rahi",
        "about", "today's", "tomorrow's", "are", "possible", "expected", "say", "look", "looking", "does", "would", "feel", "really", "very", "too", "quick", "latest", "out", "my", "also", "aaj", "hogi", "have", "conditions", "condition", "details", "status", "information", "or", "not", "fall", "picnic", "enough", "go", "batao", "kitni", "kitna", "kaisi", "bahar", "nice", "ok", "okay", "fine", "bad", "can", "many", "clear", "dikhao", "us", "please", "conditions", "having", "with", "needed", "stop", "chances", "humidity", "haal", "hoga", "rahega", "shall", "umbrellas", "clothes", "freezing", "when", "wind", "speed", "level",
    ];
    const DAY: &[&str] = &["today", "tomorrow", "tonight", "morning", "evening", "afternoon", "night", "weekend", "week", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "next", "later", "coming", "day", "after", "kal"];
    // "i am going to dubai, how is the weather there"
    static THERE: Lazy<Regex> = Lazy::new(|| rx(r"(?:i am|we are|i will be|i will|we will be|i have to|i need to) (?:going|travelling|traveling|flying|driving|heading|leaving|reaching|visiting|go|travel|visit|in) ?(?:to |for )?(.+?)(?: (today|tomorrow|tonight|on \w+day|next week|this weekend))? (?:so )?((?:how|what|is|will|tell|check|do) .*(?:weather|temperature|rain|raining|cold|hot|climate|umbrella|jacket).*)"));
    if let Some(c) = THERE.captures(t).filter(|c| is_name(&c[1], 3) && (c[3].ends_with("there") || !c[3].contains(" in "))) {
        return Some(format!("search for weather in {}{}", &c[1], c.get(2).map(|d| format!(" {}", d.as_str())).unwrap_or_default()));
    }
    let w: Vec<&str> = t.split(' ').collect();
    let has = |l: &[&str]| w.iter().any(|x| l.contains(x));
    let noun = has(NOUN);
    let outside = t.contains("like outside") && w[0] == "what" || matches!(w[..], ["how", "is", "it", "outside"] | ["is", "it", "nice" | "good" | "freezing", "outside" | "out"]);
    if w.len() > 14 || !(noun || has(SKY) || outside) || has(&["here", "coffee", "water", "food"]) {
        return None;
    }
    // where: the words that are none of the above, in one piece
    let own = |x: &str| NOUN.contains(&x) || SKY.contains(&x) || SMALL.contains(&x) || DAY.contains(&x);
    let place: Vec<usize> = (0..w.len()).filter(|i| !own(w[*i])).collect();
    let one_piece = place.windows(2).all(|p| p[1] == p[0] + 1);
    if !one_piece || place.len() > 3 || place.iter().any(|i| NO_NAME.contains(&w[*i])) {
        return None;
    }
    let day_said: Vec<&str> = w.iter().copied().filter(|x| DAY.contains(x)).collect();
    // "jaipur how is the weather", "how cold is pune right now", "tonight is it going to rain"
    let asks_later = place.first() == Some(&0) && w.get(place.len()).is_some_and(|x| matches!(*x, "how" | "what" | "is" | "will"));
    // "new york", "goa": after "in/of/for/at", or straight before the noun
    if let (Some(a), Some(b)) = (place.first(), place.last()) {
        let after = *a > 0 && (matches!(w[a - 1], "in" | "of" | "for" | "at" | "to") || NOUN.contains(&w[a - 1]));
        let before = noun && w.get(b + 1).is_some_and(|x| NOUN.contains(x) || matches!(*x, "mein" | "ka" | "today's"));
        // "is mumbai raining", "how hot is mumbai today", "mumbai mein barish hai kya"
        let sky = has(&["raining", "rainy", "sunny", "cloudy", "humid", "snowing"]) || !day_said.is_empty() && has(&["hot", "cold", "warm"]) || w.starts_with(&["how", "hot", "is"]);
        let is = *a > 0 && w[a - 1] == "is" && sky && *b + 1 >= w.len() - 2;
        let mein = matches!(w.get(b + 1), Some(&("mein" | "me" | "main")));
        if !(after || before || is || mein || asks_later || w.starts_with(&["how", "cold", "is"]) || w.starts_with(&["how", "warm", "is"])) {
            return None;
        }
    }
    let wet = has(&["rain", "umbrella", "rains"]) && w.len() <= 4 && !day_said.is_empty() && !has(&["i"]) || w[0] == "when" && has(&["rain"]) && has(&["will", "stop"]) || t.starts_with("chances of rain");
    let shown_day = w.iter().take_while(|x| DAY.contains(x) || **x == "on" || **x == "this").count();
    let asks = wet || asks_later || shown_day > 0 && w.get(shown_day).is_some_and(|x| matches!(*x, "how" | "what" | "is" | "will" | "any")) || w[0] == "shall" || t.starts_with("i want the weather") || t.starts_with("i need the") || t.starts_with("can i know") || matches!(w[0], "in" | "at") && has(&["how", "what", "is", "will", "do", "does"]) || matches!(w[0], "how" | "what" | "is" | "will" | "do" | "should" | "any" | "tell" | "check" | "give" | "get" | "show" | "are" | "does" | "would" | "let") || t.starts_with("i want to know") || t.starts_with("i need to know") || t.starts_with("i want to see");
    let first_word = w.iter().take_while(|x| matches!(**x, "the" | "in" | "for") || place.iter().any(|i| w[*i] == **x)).count();
    let title = noun && !has(&["is", "will", "i"]) && (first_word < w.len());
    let kaisa = has(&["kaisa", "kaisi", "hogi", "batao", "kitni", "kitna", "kya", "hoga", "rahega"]) || t.contains("ho rahi") || w[0] == "chance" && has(&["rain"]) || t.starts_with("rain in ") && !day_said.is_empty() || t.contains("rain chances");
    let turned_round = !place.is_empty() && w[0] == "in" && has(&["is"]) && has(&["it"]) || t.ends_with("rain will be there");
    if !(asks || title || kaisa || turned_round || outside) || t.contains("what is climate") || (asks && !noun && place.is_empty() && !has(&["it", "there", "i", "rain", "any", "outside"])) {
        return None;
    }
    // "is it cold", "how much is a jacket": the sky, not the coat
    if !noun && has(&["jacket", "coat", "sweater", "raincoat", "umbrella"]) && !(has(&["need", "carry", "take", "wear", "bring"]) && has(&["i", "we"]) || has(&["umbrella", "raincoat"]) && has(&["needed"])) {
        return None;
    }
    if t.contains("how much") && !has(&["rain", "snow"]) || t.contains("climate change") {
        return None;
    }
    let city = place.iter().map(|i| w[*i]).collect::<Vec<_>>().join(" ");
    let mut day: Vec<&str> = Vec::new();
    for (i, x) in w.iter().enumerate() {
        if DAY.contains(x) || (matches!(*x, "this" | "on" | "in" | "the") && w[i + 1..].iter().find(|y| !matches!(**y, "the")).is_some_and(|y| DAY.contains(y))) {
            day.push(x);
        }
    }
    if has(&["today's", "aaj"]) {
        day = vec!["today"];
    }
    if has(&["tomorrow's", "kal"]) {
        day = vec!["tomorrow"];
    }
    let mut out = String::from("search for weather");
    if !city.is_empty() {
        out += &format!(" in {city}");
    }
    if !day.is_empty() {
        out += &format!(" {}", day.join(" "));
    }
    Some(out)
}

// ── places ──

/// Things one looks for in a town. "X in Y" is a search for a place only with one of these: "a file in downloads" is not.
const SHOPS: &[&str] = &[
    "petrol pump", "petrol station", "gas station", "fuel station", "atm", "bank", "restaurant", "hospital", "clinic", "doctor", "dentist", "pharmacy", "chemist", "medical shop", "medical store", "coffee shop", "cafe", "gym", "biryani place",
    "pizza place", "ev charging station", "charging station", "supermarket", "grocery store", "grocery shop", "hotel", "park", "bakery", "police station", "salon", "barber", "mall", "metro station", "bus stop", "bus station", "railway station", "temple",
    "mosque", "church", "school", "library", "post office", "parking", "parking spot", "dhaba", "sweet shop", "book shop", "bookshop", "bookstore", "mechanic", "garage", "puncture shop", "electronics shop", "mobile shop", "bar", "pub", "cinema", "theatre", "movie theater",
    "laundry", "dry cleaner", "tailor", "stationery shop", "vet", "toilet", "public toilet", "washroom", "airport", "gurdwara", "beach", "museum", "ice cream shop", "juice shop", "tea stall", "place to eat", "place to stay", "store", "shop",
];

fn is_shop(name: &str) -> bool {
    let one = name.strip_suffix("ies").map(|s| format!("{s}y")).or_else(|| name.strip_suffix('s').map(str::to_string)).unwrap_or_else(|| name.to_string());
    let known = |n: &str| SHOPS.iter().any(|s| n == *s || n.strip_suffix(s).is_some_and(|front| front.ends_with(' ') && front.split_whitespace().count() <= 2 && is_name(front.trim(), 2)));
    known(name) || known(&one)
}

/// "Paas mein koi petrol pump hai kya", "i need a petrol pump", "tell me where the nearest atm is": a kind of shop, and every
/// other word asks for one close by.
fn shop_wanted(t: &str) -> Option<String> {
    const HERE: &[&str] = &["paas", "aas", "nazdeek", "nazdeeki", "najdeek", "najdeeki", "nearest", "closest", "near", "nearby", "around", "close"];
    const ASK: &[&str] = &["kahan", "kidhar", "dhundo", "dhoondo", "batao", "dikhao", "where", "find", "need", "looking", "take", "show", "tell", "give", "chahiye", "hai", "which"];
    const REST: &[&str] = &["mein", "me", "koi", "kya", "yahan", "yaha", "sabse", "ke", "ka", "ki", "wala", "the", "a", "an", "is", "i", "am", "for", "to", "some", "list", "of", "good", "here", "by", "us", "any", "are", "there", "mere", "hain", "karo", "find", "mujhe", "best", "do", "know", "you"];
    let w: Vec<&str> = t.split(' ').collect();
    let ours = |x: &&&str| HERE.contains(*x) || ASK.contains(*x) || REST.contains(*x);
    let a = w.iter().take_while(ours).count();
    let b = w.len() - w[a.min(w.len())..].iter().rev().take_while(ours).count();
    let name = w.get(a..b).filter(|n| !n.is_empty() && n.len() <= 3)?.join(" ");
    let around: Vec<&str> = [&w[..a], &w[b..]].concat();
    let has = |l: &[&str]| around.iter().any(|x| l.contains(x));
    let near = has(HERE);
    // "i need a petrol pump" is enough; "i need a bank" could be anything, but where one is helps too
    let needs = around.starts_with(&["i", "need", "a"]) || around.starts_with(&["i", "need", "an"]) || around.starts_with(&["i", "need", "to", "find"]) || around.starts_with(&["i", "am", "looking", "for"]) || has(&["kahan", "kidhar", "dhundo", "dhoondo", "chahiye"]);
    let one = name.strip_suffix('s').filter(|n| is_shop(n)).unwrap_or(&name).to_string();
    let plain = SHOPS.iter().any(|s| one == *s) && !(!near && matches!(one.as_str(), "park" | "store" | "shop" | "school" | "bar" | "hotel" | "mall" | "library" | "parking"));
    (plain && (near && (has(ASK) || around.len() <= 3) || needs)).then_some(one)
}

fn place(t: &str) -> Option<String> {
    const GOOD: &str = r"(?:good |nice |best |decent |cheap |open |great |nearest |closest |nearby |top )*";
    static NEAR: Lazy<Regex> = Lazy::new(|| {
        rx(&format!(
            r"(?:(?:find|show|suggest|tell|recommend|give|get|search|look|locate|need|want|where|is|are|there|any|do you know|know|i|am|looking|for|me|us|can|what|which|list|about|the|a|an|some|one|out|up|closest|to|we|have|please|check|in|searching|nearest)\s)*(?:'s )?{GOOD}(?:the )?(.+?)(?: (?:is )?(?:near me|nearby|near by|around me|around here|close by|close to me|near here|here|close to here|in this area|in my area|near my (?:location|place|house)|there))?(?: (?:near|in|around|at|close to) (?:the )?(.+?)(?: area)?)?"
        ))
    });
    if let Some(shop) = shop_wanted(t) {
        return Some(format!("find a {shop} near me"));
    }
    let near_word = ["near", "nearby", "nearest", "closest", "around", "close"].iter().any(|w| super::has_word(t, w));
    if near_word || t.contains(" in ") || t.contains(" at ") {
        if let Some(c) = NEAR.captures(t) {
            let what = c[1].trim_start_matches("nearest ").trim_start_matches("closest ").to_string();
            let around = c.get(2).map(|m| m.as_str());
            let asked = near_word || !t.starts_with("i ") || t.starts_with("i am looking") || t.starts_with("i want") || t.starts_with("i need");
            // "supermarkets in banjara hills" asks; "the restaurant in pune" names one
            let ordered = !t.starts_with("the ") || near_word;
            if is_shop(&what) && asked && ordered {
                match around {
                    Some(a) if matches!(a, "me" | "here" | "my area" | "this area" | "us") => return Some(format!("find a {what} near me")),
                    Some(a) if is_name(a, 3) && !matches!(a, "sleep" | "general" | "trouble" | "town" | "school" | "hospital") && !is_shop(a) => return Some(format!("find a {what} near {a}")),
                    None if near_word => return Some(format!("find a {what} near me")),
                    _ => {}
                }
            }
        }
    }
    static ON_MAP: Lazy<Regex> = Lazy::new(|| rx(r"(?:put|mark|pin|place) (.+?) (?:on|in) (?:the |my )?(?:google )?maps?"));
    if let Some(c) = ON_MAP.captures(t).filter(|c| is_name(&c[1], 3)) {
        return Some(format!("where is {}", &c[1]));
    }
    const MAPS: &str = r"(?: (?:on|in|using|with|through) (?:the )?(?:google )?maps?)?";
    const BY: &str = r"(?: (?:by|on) (?:a |the )?(?:bus|car|bike|train|metro|cab|auto|foot|taxi|scooter|walk|walking|road|bicycle))?";
    const HOW: &str = r"(?:do i |to |can i |should i |do we |can we |will i |would i |i can |i should |i )";
    static WAY: Lazy<Vec<(Regex, bool)>> = Lazy::new(|| {
        const LEAD: &str = r"(?:(?:put|open|give|get|show|tell|find|plan|start|pull up|bring up|check|set|fetch|make|need|want|see|have|i|me|us|can|let|which|what|is|are|the|a|an|best|fastest|shortest|quickest|easiest|route|on maps|draw|turn on|begin|on|by)\s)*";
        [
            // directions said outright: any name counts
            (format!(r"{LEAD}(?:directions?|routes?|navigation)(?: (?:to take|to follow|should i take|do i take|is there|for going|to go|to reach|to get|from here|map))*(?: (?:for|to|towards|till))* (?:the way to )?(.+?){MAPS}{BY}"), false),
            (format!(r"{LEAD}(?:way|road) (?:to take )?(?:to|for|towards) (.+?){MAPS}{BY}"), true),
            (format!(r"(?:tell me |show me |do you know |i want to know |guide me )?how {HOW}?(?:go|get|reach|drive|travel|walk)(?: to| till| from here to)? (.+?)(?: from here)?{MAPS}{BY}"), true),
            (format!(r"(?:tell me |check )?how (?:long|much time|far|many minutes|many hours|many kilometers|many km|much distance)(?: (?:will|does|would|do|is|it|i|we|take|takes|need|be|the|drive|trip|journey|for|me|away|from|here))* (?:to|till|until|reach|is)(?: (?:go|get|reach|drive|travel|come|walk)(?: to| till)?)? (.+?)(?: (?:from here|take|away|far|it will take|will it take))?{BY}{MAPS}"), true),
            (format!(r"(?:how is|what is|check|show me|tell me|is there(?: any| much| heavy)?|how much) (?:the )?(?:traffic|road|jam)(?: (?:like|now|on|the|way|road|route|going|situation|jam|is there))* (?:to|till|towards|for) (.+?){BY}{MAPS}"), true),
            (format!(r"(?:tell me |check |what is )?(?:the )?distance(?: from here)? (?:to|till|until|of) (.+?)(?: from here)?{BY}{MAPS}"), true),
            (format!(r"(?:i|we) (?:have to|need to|want to|must|should|am going to|am going)(?: go to| go| reach| get to| to)? (.+?) (?:so )?(?:give|show|tell|open|put|find|get|start)(?: me)?(?: the| a)?(?: best)? (?:route|way|directions|navigation|road|map){MAPS}"), true),
            (format!(r"(?:tell me |check |show me |what is |give me )?(?:how (?:long|far|much time)|(?:the )?(?:distance|route|way|directions|drive|travel time))(?: (?:is it|is|will it take|does it take|it takes|it will take|to go|to get|to travel|to drive|do i need|by road|by car))* (from .+? to .+?|between .+? and .+?){BY}{MAPS}"), true),
            (format!(r"(?:open|start|use) (?:google )?maps (?:and )?(?:navigate|take|show|give|find|get|go|directions?|guide|bring|lead|to|for)(?: me)?(?: the)?(?: (?:way|route|directions?))?(?: to| for)? (.+?){BY}"), true),
            (format!(r"(?:start |begin )?navigat(?:e|ing) (?:to )?(.+?){MAPS}{BY}"), true),
            (format!(r"(?:set |put )?(?:the |my )?destination (?:to |as |is )?(.+?){MAPS}"), true),
            (format!(r"(?:search|map|look up|plan|trace)(?: for)?(?: the| a| my)?(?: route| way| directions)? to (.+?){MAPS}{BY}"), true),
            (format!(r"from here to (.+?)(?: how (?:do i|to|can i|should i) (?:go|get|get there|reach))?{BY}"), true),
            (r"which (?:way|road|route) (?:is|goes to|to|for|leads to) (.+)".to_string(), true),
            (format!(r"how do you (?:go|get|reach)(?: to)? (.+?){BY}"), true),
            (format!(r"(?:let us|i would like to|i want to|we want to|i need to|we need to|we have to|i have to) (?:go|drive|travel|ride|walk) to (.+?){MAPS}{BY}"), true),
            (r"(?:mujhe |hume |humein )?(.+?)(?: (?:tak|ke liye|jaane))*(?: (?:ka|ke|ki|liye))* (?:rasta|raasta|route|directions?)(?: (?:batao|dikhao|bata do|dikha do|kya hai|chahiye|please|bataiye))?".to_string(), true),
            (r"(?:mujhe |hume |humein )?(.+?) (?:jaana hai|jana hai|le chalo|le jao|kaise (?:jaye|jaaye|jaun|jaaun|jau|jayen|pahunche|pahunchu|pahunchun|jaate hain|jate hain|jaana hai|jaya jaye)|chalo)".to_string(), true),
            (r"(?:the )?(.+?) (?:how far(?: is it)?|how to (?:go|reach|get there)|kitna door hai|kaise jana hai|how long(?: will it take)?|ka rasta)".to_string(), true),
            (format!(r"(?:navigate|drive|take|get|guide|bring|lead|route)(?: me| us)?(?: to| towards| till) (.+?){MAPS}{BY}"), true),
        ]
        .iter()
        .map(|(p, strict)| (rx(p), *strict))
        .collect()
    });
    let strict_ok = |name: &str| {
        let first = name.trim_start_matches("the ").split(' ').next().unwrap_or("");
        let no: &[&str] = &["sleep", "work done", "goal", "top", "next", "point", "root", "conclusion", "bottom", "end", "mars", "moon", "sun", "heaven", "level", "agreement", "understand", "know", "learn", "do", "use", "make", "fix", "get", "stop", "start", "lose", "cook", "be", "become", "rid", "over", "better", "her", "him", "them", "you", "me", "inbox", "settings", "work", "bed", "eat", "lunch", "dinner", "previous", "last", "first", "page", "show", "tell", "open", "best", "chalo", "ghar", "every", "what", "which", "a", "an", "through", "past", "it", "your", "his"];
        !no.contains(&first) && Only::Place.holds(name)
    };
    for (r, strict) in WAY.iter() {
        let Some(c) = r.captures(t) else { continue };
        let name = c[1].trim_start_matches("to ").trim_start_matches("reach ").trim_start_matches("go to ").to_string();
        // "from noida to india gate", "to india gate from noida"
        let (from, to) = if let Some((a, b)) = name.strip_prefix("between ").and_then(|n| n.split_once(" and ")) {
            (Some(a.to_string()), b.to_string())
        } else if let Some((a, b)) = name.strip_prefix("from ").and_then(|n| n.split_once(" to ")) {
            (Some(a.to_string()), b.trim_start_matches("reach ").to_string())
        } else if let Some((b, a)) = name.split_once(" from ") {
            (Some(a.to_string()).filter(|a| a != "here"), b.to_string())
        } else {
            (None, name)
        };
        let from = from.filter(|a| a != "here");
        if to.starts_with("of ") {
            return None; // "the route of the nile"
        }
        let plain = |n: &str| n.split(' ').count() <= 5 && !n.split(' ').any(|w| NO_NAME.contains(&w) && !matches!(w, "the" | "my" | "of"));
        if !plain(&to) || from.as_deref().is_some_and(|f| !plain(f)) || (*strict || !super::has_word(t, "directions")) && !strict_ok(&to) {
            return None;
        }
        return Some(match from {
            Some(a) => format!("directions from {a} to {to}"),
            None => format!("directions to {to}"),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_and_its_work_with_small_words_around() {
        for (said, want) in [
            ("bring in gemini to clean up the build script", "ask gemini to clean up the build script"),
            ("improve the error messages give it to claude", "ask claude to improve the error messages"),
            ("delegate fixing the login bug to codex", "ask codex to fix the login bug"),
        ] {
            assert_eq!(work_for(said).as_deref(), Some(want), "{said}");
        }
        for said in ["i told claude about the wedding", "write a letter to claude", "claude wrote this code", "is codex better than claude"] {
            assert_eq!(work_for(said), None, "{said}");
        }
    }

    #[test]
    fn a_place_and_words_about_the_way() {
        for (said, want) in [
            ("tell me how far indiranagar is", "directions to indiranagar"),
            ("from home show me the route to the airport", "directions from home to the airport"),
            ("hyderabad to lulu mall route", "directions from hyderabad to lulu mall"),
        ] {
            assert_eq!(way_words(said).as_deref(), Some(want), "{said}");
        }
        for said in ["push the door", "what is the route of the nile", "how far have we come", "how long to cook rice", "the road to success is long", "which way the wind blows", "the traffic was bad"] {
            assert_eq!(way_words(said), None, "{said}");
        }
    }

    #[test]
    fn a_song_that_is_called_one() {
        assert_eq!(song("next song should be kesariya").as_deref(), Some("play kesariya"));
        assert_eq!(song("play kesariya on spotify").as_deref(), Some("play kesariya on spotify"));
        assert_eq!(song("open the song perfect").as_deref(), Some("play perfect"));
        for said in ["the wedding song", "a love song", "what is on spotify", "listen human error caused the accident"] {
            assert_eq!(song(said), None, "{said}");
        }
    }
}
