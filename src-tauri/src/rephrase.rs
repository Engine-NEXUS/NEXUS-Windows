//! The same request in other words. Every feature has its own grammar and knows only a few sentences; the rest used to
//! end in the chat model, which can only talk ("can you pause the music", "check my email", "track Claude":
//! 397 of 915 everyday wordings, docs/changes/285). This is the one place that turns another wording into a sentence
//! the grammars know. It never does anything itself and never invents a name: what a rule keeps, the user said.
//!
//! Two steps: the words around a request are taken off ("i want you to ...", "... for me please"), then a rule for the
//! WHOLE sentence gives the known one. A sentence that only mentions a command matches no rule.
//!
//! To add a wording: put it in `tests/fixtures/wordings/wordings.txt` under its result; if that fails, widen a rule here.
//! "Type for me" stays in `typing_request.rs`.

use once_cell::sync::Lazy;
use regex::{Captures, Regex};

mod closed;
mod files;
mod heard;
mod mention;
mod named;
mod sent;
mod shape;
mod when;

/// Lower case, one spelling, short forms written out, no punctuation at the ends.
pub(crate) fn norm(text: &str) -> String {
    const SHORT: &[(&str, &str)] = &[
        ("what's", "what is"), ("whats", "what is"), ("it's", "it is"), ("i'm", "i am"), ("i'll", "i will"), ("i'd", "i would"), ("i've", "i have"),
        ("don't", "do not"), ("dont", "do not"), ("can't", "cannot"), ("let's", "let us"), ("lets", "let us"), ("who's", "who is"), ("where's", "where is"),
        ("how's", "how is"), ("when's", "when is"), ("that's", "that is"), ("there's", "there is"), ("wanna", "want to"), ("isn't", "is not"),
        ("we're", "we are"), ("they're", "they are"), ("wi-fi", "wifi"), ("e-mail", "email"), ("e-mails", "emails"),
        ("centre", "center"), ("minimise", "minimize"), ("maximise", "maximize"), ("minimising", "minimizing"), ("maximising", "maximizing"), ("minimised", "minimized"), ("maximised", "maximized"), ("analyze", "analyse"), ("summarise", "summarize"),
    ];
    let lower = text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
    // "... in what's up" is how speech-to-text writes WhatsApp
    let lower = lower.replace(" in what's up", " in whatsapp").replace(" on what's up", " on whatsapp").replace("whats app", "whatsapp").replace("what's app", "whatsapp");
    lower
        .replace('%', " percent")
        .split_whitespace()
        .map(|w| w.trim_start_matches(|c: char| matches!(c, ',' | '!' | '?' | ';' | ':' | '"' | '(' | ')')).trim_end_matches(|c: char| matches!(c, ',' | '!' | '?' | ';' | ':' | '"' | '(' | ')' | '.')))
        .filter(|w| !w.is_empty() && *w != "-")
        .map(|w| SHORT.iter().find(|(s, _)| *s == w).map_or(w, |(_, long)| long))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Words in front of a request that change nothing about it.
const LEADS: &[&str] = &[
    "hey nexus ", "nexus ", "yes ", "yeah ", "yep ", "okay ", "ok ", "alright ", "so ", "now ", "well ", "um ", "uh ", "hey ", "sir ", "please ", "kindly ",
    "just ", "simply ", "directly ", "straight away ", "actually ", "also ", "then ", "and ", "but ", "go ahead and ", "can you ", "could you ", "would you ", "will you ", "can u ", "are you able to ",
    "i want you to ", "i need you to ", "i would like you to ", "i'd like you to ", "i would love you to ", "you can ", "you should ", "you need to ", "why do not you ", "why don't you ", "try to ",
    "quickly ", "help me to ", "do me a favor and ", "now please ",
    // how people begin in India and elsewhere
    "do one thing ", "one thing ", "one more thing ", "one minute ", "one second ", "one sec ", "arre ", "arey ", "are yaar ", "bhai ", "bhaiya ", "yaar ", "boss ", "bro ", "mate ", "dude ", "buddy ", "hello ", "hi ", "can ya ", "could ya ",
    "would ya ", "you please ", "if possible ", "if you can ", "once you are free ", "when you are free ", "when you get a chance ", "when you have time ", "is it possible to ", "is it possible for you to ", "be so kind as to ", "be a dear and ", "do me a favour and ",
    "do the needful and ", "quick ", "real quick ", "excuse me ", "friend ", "i request you to ", "i am asking you to ", "may i ask you to ", "you have to ", "you must ", "you may ", "gimme a hand and ", "ah ", "oh ", "hmm ", "accha ", "acha ", "ek kaam karo ", "zara ", "suno ",
];
/// ... and the same before an order to a computer only: "see, open chrome" but not "see my point".
const BEFORE_AN_ORDER: &[&str] = &["see ", "listen ", "look ", "right ", "first ", "firstly ", "man ", "you ", "do ", "ma'am ", "madam ", "let us have you ", "right then "];
/// ... and in front of something the speaker may just as well do without NEXUS ("i want to learn rust"): taken off
/// only before a verb that is an order to a computer.
const WISHES: &[&str] = &[
    "i want to ", "i need to ", "i would like to ", "i'd like to ", "i wish to ", "let us ", "can we ", "could we ", "shall we ", "can i ", "could i ", "let me ", "it is time to ", "time to ", "may i ", "i would love to ", "i am wanting to ", "how about we ",
];
/// After these the verb is said as "opening": "would you mind opening chrome".
const POLITE: &[&str] = &["would you mind ", "do you mind ", "mind ", "how about ", "what about ", "do you mind if i ask you about ", "can you try ", "try "];
static COMPUTER_VERB: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"^(?:open|launch|close|quit|shut|restart|reboot|power|switch|turn|search|google|look up|type|dictate|pause|resume|unpause|skip|mute|unmute|lock",
        r"|minimize|maximize|scroll|merge|analyse|review|set|cancel|stop|exit|leave|enter|activate|enable|disable|start|track|monitor|send|message|whatsapp|text",
        r"|see my|see the|check|read my|listen to|hear|go to|chat with|change (?:your|the|my)|play (?:some|a|my)|use my hands?|control|take a screenshot|navigate|reopen|restore",
        r"|increase|decrease|reduce|raise|lower|approve|delete the|rename|create a (?:new )?folder|snap|hide|unmute|schedule|copy the|move (?:the|this|my)|find (?:the|my)|show|add|see (?:my|all|what)|talk to|remove the)\b",
    ))
    .expect("computer verbs")
});
/// The verbs of `COMPUTER_VERB` and the ones that need a word like "see," in front of them to be sure.
static ORDER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(concat!(
        r"^(?:increase|decrease|reduce|raise|lower|play|show|tell|remind|find|create|make|put|keep|add|schedule|book|delete|rename|move|copy|ask|get|give|bring|take|call|wake|dim|analyse|summarize|explain|read|check|open|close|do|",
        r"please|kindly|can you|could you|snap|hide|navigate|go|what is|what's|how|when|is|any|which|suggest|run|drop|fix|approve|list|draft|write|shift|translate|note|look|see|let|ping|buzz|volume|brightness|music|",
        r"display|load|execute|alert|notify|inform|text|message|focus|use|remove|cancel|end|finish|leave|kill|quit|exit|timer|alarm|reminders?|sound|audio|screen|song|songs|spotify|window|weather|directions|route|dictation|less|more|max|maximum|full|half|hold|halt|stick|bring|pull|fire|boot|execute|describe|scan|locate|instruct|assign|hand|continue|resume|pause|dismiss|let me|could|would|will)\b",
    ))
    .expect("orders")
});
/// Words behind a request that change nothing about it, whatever it says.
const TAILS: &[&str] = &[
    " please", " for me", " right now", " at the moment", " now", " sir", " nexus", " thanks", " thank you", " will you", " would you", " can you", " okay", " ok", " quickly",
    " real quick", " immediately", " right away", " if you can", " once", " na", " yaar", " bro", " mate", " ji", " da", " boss", " bhai", " would ya", " will ya", " can ya", " could you", " if possible", " fast fast", " for a second", " for a sec", " as soon as possible", " asap", " it is urgent", " urgently",
    " when you can", " when you get a chance", " ma'am", " madam", " dude", " buddy", " if you do not mind",
];
/// ... and the ones that may belong to a name or a message ("iron man", "yes or no"): taken off only where a rule for
/// the whole sentence reads what is left.
const LOOSE_TAILS: &[&str] = &[" no", " only", " itself", " man", " fast", " first", " then", " also", " too", " again please", " no no", " ya", " ha", " haan", " alright", " soon", " okay then", " na please", " completely", " totally"];

/// "Listen, ...", "so do one thing, ...", "right, ...": what is said for attention only, with a comma behind it.
fn after_call(text: &str) -> &str {
    const CALL: &[&str] = &[
        "listen", "see", "look", "right", "first", "firstly", "ok", "okay", "so", "hey", "hi", "hello", "nexus", "sir", "madam", "ma'am", "boss", "bhai", "bhaiya", "yaar", "please", "now", "one", "more", "last", "thing", "do", "minute", "second", "sec", "moment", "actually", "also", "well",
        "yes", "yeah", "yep", "no", "sorry", "man", "dude", "bro", "mate", "buddy", "arre", "arey", "acha", "accha", "suno", "dekho", "excuse", "me", "quick", "question", "alright", "then", "and", "um", "uh", "hmm", "oh", "ah", "fine", "good", "great", "cool", "thanks", "thank", "you", "morning", "evening",
        "afternoon", "ji", "a", "just", "favour", "favor", "friend", "here", "again", "anyway", "next", "today", "my", "dear", "to", "there", "wait", "ek", "kaam", "karo",
    ];
    let mut t = text.trim();
    while let Some((head, rest)) = t.split_once(',') {
        let head = norm(head);
        if head.is_empty() || head.split(' ').count() > 5 || rest.trim().is_empty() || !head.split(' ').all(|w| CALL.contains(&w)) {
            break;
        }
        t = rest.trim();
    }
    t
}

/// The request without the words around it. Pure.
pub(crate) fn bare(text: &str) -> String {
    let t = norm(after_call(text));
    let s = unwrapped(&t, TAILS);
    s.strip_prefix("read out ").map_or_else(|| s.to_string(), |rest| format!("read {rest}"))
}

/// `t` without what stands around the request; a verb after "would you mind" becomes an order.
fn unwrapped(t: &str, tails: &[&str]) -> String {
    let mut s = t.to_string();
    loop {
        let cut = |s: &str| -> Option<String> {
            if let Some(rest) = LEADS.iter().find_map(|l| s.strip_prefix(l)) {
                return Some(rest.to_string());
            }
            if let Some(rest) = BEFORE_AN_ORDER.iter().find_map(|l| s.strip_prefix(l)).filter(|r| COMPUTER_VERB.is_match(r) || ORDER.is_match(r) || shape::is_verb(r.split(' ').next().unwrap_or(""))) {
                return Some(rest.to_string());
            }
            if let Some(rest) = WISHES.iter().find_map(|l| s.strip_prefix(l)).filter(|r| COMPUTER_VERB.is_match(r)) {
                return Some(rest.to_string());
            }
            if let Some(rest) = POLITE.iter().find_map(|l| s.strip_prefix(l)) {
                let (first, after) = rest.split_once(' ').unwrap_or((rest, ""));
                if let Some(verb) = shape::from_ing(first) {
                    return Some(format!("{verb} {after}").trim_end().to_string());
                }
                if s.starts_with("would you mind ") {
                    return Some(rest.to_string());
                }
            }
            // "the open prs in nexus": here it is the name of a repository
            let named = |rest: &str, tail: &str| tail == " nexus" && matches!(rest.rsplit(' ').next(), Some("in" | "on" | "of" | "for" | "to" | "from" | "at" | "into" | "the" | "called"));
            tails.iter().find_map(|l| s.strip_suffix(l).filter(|rest| !named(rest, l))).map(str::to_string)
        };
        match cut(&s) {
            Some(rest) => s = rest,
            None => return s,
        }
    }
}

/// Is `word` one of the words of `t`?
fn has_word(t: &str, word: &str) -> bool {
    t.split(' ').any(|w| w == word)
}

/// What a rule's name must be before the rule counts.
#[derive(Clone, Copy)]
enum Only {
    Any,
    /// An app this laptop or NEXUS knows by exactly this name.
    App,
    /// An app or a site people name without its ending.
    AppOrSite,
    /// Neither, and something one can travel to: not "the top".
    Place,
    /// A thing with a name of its own, not "my" or "this".
    Named,
    /// A coding agent NEXUS can watch.
    Agent,
    /// Something that can be played, so not "me" or "what I say".
    Song,
    /// A person, so not an agent and not a word like "me".
    Person,
}

const SITES: &[&str] = &[
    "youtube", "gmail", "github", "google", "instagram", "facebook", "twitter", "linkedin", "reddit", "netflix", "amazon", "flipkart", "chatgpt", "wikipedia",
    "stack overflow", "google drive", "google docs", "google maps", "hotstar", "prime video", "x",
];

/// Apps many people use, by the name they are called. Only so that "tally kholo" or "phonepe needs to be opened" is known to
/// be about an app; whether it is installed is found out when it is opened.
const COMMON_APPS: &[&str] = &[
    "tally", "tally prime", "tata neu", "phonepe", "phone pe", "paytm", "google pay", "gpay", "zerodha kite", "zerodha", "kite", "groww", "upstox", "swiggy", "zomato", "ola", "uber", "irctc", "flipkart", "amazon", "myntra", "meesho", "jiocinema", "hotstar", "sharechat",
    "canva", "anydesk", "teamviewer", "android studio", "postman", "docker", "docker desktop", "microsoft teams", "microsoft word", "microsoft excel", "microsoft powerpoint", "ms word", "ms excel", "onenote", "access", "publisher", "control panel", "snipping tool", "adobe reader", "acrobat",
    "acrobat reader", "premiere pro", "after effects", "illustrator", "lightroom", "capcut", "davinci resolve", "obs", "obs studio", "audacity", "blender", "autocad", "matlab", "eclipse", "intellij", "pycharm", "jupyter", "sublime text", "notepad++", "github desktop", "winrar", "signal", "messenger", "skype",
    "google meet", "webex", "trello", "asana", "jira", "evernote", "todoist", "epic games", "valorant", "roblox", "opera", "tor browser", "command prompt", "cmd", "powershell", "registry editor", "device manager", "camera", "photos", "calculator app", "clock app", "microsoft store", "arc", "linear", "unity",
];

fn is_app(name: &str) -> bool {
    !matches!(name, "help" | "support" | "website" | "documentation" | "time" | "more") && (crate::desktop_keys::is_switchable(name) || COMMON_APPS.contains(&name) || crate::app_registry::is_exact_name(name))
}

impl Only {
    fn holds(self, name: &str) -> bool {
        match self {
            Only::Any => true,
            Only::App => is_app(name),
            Only::AppOrSite => SITES.contains(&name) || is_app(name),
            Only::Place => !name.contains('.') && !name.ends_with("settings") && !name.ends_with(" tab") && !SITES.contains(&name) && !is_app(name) && crate::intent_parser::trip_place_ok(name),
            Only::Named => !matches!(name.split(' ').next().unwrap_or(""), "" | "my" | "the" | "a" | "an" | "this" | "that" | "your" | "any" | "which" | "it"),
            // "track clod": the names as speech-to-text writes them count too; the watch grammar reads them the same way
            Only::Agent => crate::agent_hooks::Agent::from_name(name).is_some() || crate::spoken_names::heard_as_agent(name).is_some(),
            Only::Song => !matches!(name.split(' ').next().unwrap_or(""), "me" | "us" | "what" | "whatever" | "this" | "that" | "him" | "her" | "them" | "you" | "your" | "my" | "i" | "it"),
            Only::Person => {
                !matches!(name, "me" | "us" | "them" | "him" | "her" | "it" | "you" | "everyone" | "nexus" | "chat")
                    && crate::agent_hooks::Agent::from_name(name).is_none()
            }
        }
    }
}

struct Rule {
    pattern: Regex,
    only: Only,
    /// The known sentence; `$1`, `$2` are words the user said.
    known: &'static str,
}

/// Rules for a sentence whose own words are sent on (a message): the short forms in it stay as they were said.
static MESSAGES: Lazy<Vec<Rule>> = Lazy::new(|| {
    build(&[
        (r"(?:let|tell) (\w+) (?:know )?on whatsapp (?:that )?(.+)", Only::Person, "send $1 a whatsapp message saying $2"),
        (r"let (\w+) know (?:that )?((?:i|i'm|i'll|i've|we|we're|we'll|the|my|he|she|it|they|there) .+)", Only::Person, "send $1 a whatsapp message saying $2"),
        (r"write (?:a message )?to (\w+)(?: on whatsapp)? (?:that|saying) (.+)", Only::Person, "send $1 a whatsapp message saying $2"),
        (r"(?:message|text|whatsapp) (\w+)(?: on whatsapp)? (?:that |saying )?((?:i|i'm|i'll|we|we're|he|she|the|my|please|can|are|what|where|when|how|happy|good|call|come|thanks|thank) .+)", Only::Person, "send $1 a whatsapp message saying $2"),
        (r"tell (\w+) (?:that )?((?:i|we)(?:'m|'ll|'re| am| are| will| can't| cannot| won't| have) .+)", Only::Person, "send $1 a whatsapp message saying $2"),
    ])
});

/// The rules, tried from the top. `known` is a sentence one of the grammars already understands.
static RULES: Lazy<Vec<Rule>> = Lazy::new(|| {
    use Only::{Agent, Any, App, AppOrSite, Place};
    build(&[
        // ── apps ──
        (r"(?:get|have) (?:the )?(.+?) (?:running|open|opened|started|up)", AppOrSite, "open $1"),
        (r"let me see (?:the )?(.+?)(?: app)?", AppOrSite, "open $1"),
        (r"i (?:need|want) (?:the )?(.+?)(?: (?:open|opened|running|up|on screen))?", App, "open $1"),
        (r"(?:take me to|go to|bring me|put on|give me|show me) (?:the )?(.+?)(?: app)?", AppOrSite, "open $1"),
        (r"(?:stop|end|kill|terminate|get rid of|turn off|switch off|shut off) (?:the )?(.+?)(?: app)?", App, "close $1"),
        (r"i am (?:done|finished) with (?:the )?(.+?) (?:so )?(?:close|quit|exit) it", App, "close $1"),
        (r"i (?:do not|no longer) need (?:the )?(.+?)(?: any ?more)?(?: (?:so )?(?:please )?(?:close|quit|exit) it)?", App, "close $1"),
        // ── power ──
        (r"i am (?:done|finished) (?:for|with) (?:today|the day|now),? (?:so )?(?:shut|switch|turn|power) (?:everything|it|it all) (?:down|off)", Any, "shut down the laptop"),
        // "shut down", as speech-to-text sometimes writes it
        (r"(?:shut (?:town|dawn|done|that)|shadone|shad on|shutdown) ((?:the |my )?(?:laptop|computer|pc))", Any, "shut down $1"),
        (r"(?:do|perform|give me) a (?:restart|reboot)(?: (?:of|on) (?:the|my) (?:laptop|computer|pc))?", Any, "restart my laptop"),
        (r"(?:turn|switch) (?:it|(?:the|my) (?:laptop|computer|pc)) off and (?:back )?on(?: again)?", Any, "restart my laptop"),
        (r"(?:make|let|have) (?:the|my|this) (?:laptop|computer|pc) (?:go to )?sleep", Any, "put my laptop to sleep"),
        // ── typing: only its end; how it starts is `typing_request.rs` ──
        (r"(?:stop|end|finish|quit|turn off|exit) (?:the )?(?:writing|typing|dictation|dictating|ghost ?writer|voice typing)", Any, "stop typing"),
        (r"(?:i am|we are) (?:done|finished) (?:typing|dictating|writing|with (?:the )?(?:typing|dictation))|(?:that is|that will be) (?:enough|all) (?:typing|dictation)", Any, "stop typing"),
        // ── coding agents ──
        (r"(?:track|monitor|follow|watch|watch over|keep (?:an )?eye on|keep track of|keep watch on|keep watching) (.+?)(?: and (?:then )?(?:tell|let|notify|inform|ping|alert) me(?: know)?(?: (?:when|once|if) (?:it|he|she|that|this|\w+) (?:is|has|gets) ?(?:done|finished|complete|completed|ready|over)?)?)?", Agent, "tell me when $1 is done"),
        (r"(?:give me a shout|shout|ping me|holler|call me|warn me|buzz me|speak up|say something) (?:when|once|as soon as) (.+?) (?:is|has|gets) ?(?:done|finished|complete|completed|ready)", Agent, "tell me when $1 is done"),
        (r"(?:tell|let|notify|inform|ping|alert) me(?: know)? (?:when|once|as soon as) (?:it|that|everything|this) (?:is|has) ?(?:done|finished|complete|completed|ready)", Any, "tell me when all agents are done"),
        (r"(?:which|what|how many) (?:coding |ai )?agents (?:are|do i have|is) ?(?:running|working|active|on|busy|open|there|doing)?(?: (?:right now|at the moment|something))?", Any, NOW_ALL),
        (r"(?:what|how) (?:are|is) (?:all )?(?:my |the )?(?:coding |ai )?agents? (?:doing|going|working on|up to|getting on|coming along|running)", Any, NOW_ALL),
        (r"(?:what is )?(?:the )?(?:status|progress|state) (?:of|on) (?:all )?(?:my |the )?(?:coding |ai )?agents?|agent status|agents status", Any, NOW_ALL),
        (r"(?:show|list|tell) me (?:about )?(?:all )?(?:my |the )?(?:coding |ai |running |active )*agents|list (?:my |the |all )*agents", Any, NOW_ALL),
        (r"(?:are|is) (?:any|my|the|all) (?:of )?(?:my |the )?(?:coding |ai )?agents? (?:still )?(?:running|working|active|done|finished|busy|ready)(?: yet)?", Any, NOW_ALL),
        (r"(?:what is the )?(?:status|progress) (?:of|on) (.+)|(.+) (?:status|progress)|how (?:far|much further) is (.+)", Agent, "is $1 still working"),
        // "how is antigravity going", as speech-to-text writes it
        (r"how is (?:agent|auntie|anti|and) (?:and )?(?:i am|gravity|i'm) (?:going|doing)", Any, "is antigravity still working"),
        (r"(?:stop|quit|end|cancel) (?:watching|tracking|monitoring|following|keeping (?:an eye on|track of|watch on)) (.+)", Agent, "cancel the watch"),
        (r"(?:stop|quit|end|cancel) (?:watching|tracking|monitoring|following|keeping (?:an eye on|track of|watch on))(?: (?:it|him|that|this|them|the agents?|my agents?|all agents|all my agents))?", Any, "cancel the watch"),
        (r"what (?:are you|is being) (?:tracking|monitoring|following|keeping an eye on)|are you (?:tracking|monitoring) (?:anything|something)", Any, "what are you watching"),
        // ── music ──
        (r"(?:pause|stop|hold|turn off|switch off|shut off|cut) (?:the |this |that |my )?(?:music|song|track|playback|video|playing|tune|audio playback)|stop it playing|pause (?:it|that|this|playing)", Any, "pause"),
        (r"(?:unpause|un pause|resume)(?: (?:it|(?:the |this |that |my )?(?:music|song|track|video|playback|playing)))?|(?:continue|carry on|keep)(?: with)?(?: playing)?(?: (?:the |this |that |my )?(?:music|song|track|video|playback))|(?:continue|carry on|keep) playing|play (?:the |my )?(?:music|song|track|video) again|start (?:the )?(?:music|song|video) again", Any, "resume"),
        (r"skip(?: (?:it|ahead|(?:this|that|the)(?: (?:song|track|one))?))?|(?:change|switch) (?:the |this )?(?:song|track|music|tune)", Any, "next song"),
        (r"(?:(?:play|go to|move to|move on to|skip to|jump to|switch to|put on|give me|i want|i want to hear) )?(?:the |a )?(?:next|another|different) (?:song|track|one|tune)", Any, "next song"),
        (r"i (?:do not|really do not|hate) (?:like )?this (?:song|track|one)|not this (?:song|one)", Any, "next song"),
        (r"(?:(?:play|go to|go back to|back to|switch back to|return to) )?(?:the )?(?:previous|last|earlier) (?:song|track|tune)(?: again)?|(?:go )?(?:back )?(?:one|a) (?:song|track)(?: back)?|play (?:that|the last one) again|(?:play )?the (?:song|track|one) before(?: this| that)?(?: one)?", Any, "previous song"),
        (r"(?:listen to|hear|start|put on|play me) (some (?:music|songs?|\w+ music)|a song|my (?:music|playlist|liked songs))", Any, "play $1"),
        (r"(?:listen to|play me|put on some|hear some) (.+)", Only::Song, "play $1"),
        (r"i (?:feel like|am in the mood for|would love to|want to|would like to) ?(?:hear|hearing|listen to|listening to|playing)? ((?:some |a )?(?:\w+ )?(?:music|songs?))", Any, "play $1"),
        (r"(?:i want|i need) (?:some )?music|music please", Any, "play some music"),
        (r"(?:open|start) (spotify|youtube) and play (.+)", Any, "play $2 on $1"),
        // ── reminders ──
        (r"(?:set |put )?(?:a |an |the )?timer (?:at|for|till|until) (\d{1,2}(?:[: ]\d\d)? ?(?:am|pm|a\.m|p\.m|o'clock))", Any, "set an alarm for $1"),
        (r"remind me (?:about|of) (.+)", Any, "remind me to remember $1"),
        (r"(?:set|create|add|make) (?:a |me a )?reminder for ((?:today|tomorrow|tonight) .+)", Any, "set a reminder $1"),
        (r"((?:in|after|at|by|tomorrow|tonight) .+?) remind me (to .+)", Any, "remind me $2 $1"),
        (r"(?:do not let me forget|make sure i (?:do not forget|remember)|i must not forget|do not forget to remind me) (to .+)", Any, "remind me $1"),
        (r"i (?:need|have) (to .+?) (?:so )?remind me(?: about it| of it)?", Any, "remind me $1"),
        (r"(?:start |set |give me )?(?:a |an )?(\w+) (second|minute|hour)s? timer", Any, "set a timer for $1 $2s"),
        (r"(?:start|count down|countdown|time) (?:a (?:timer|countdown) (?:for|of) )?(\w+ (?:second|minute|hour)s?)", Any, "set a timer for $1"),
        (r"((?:set |put )?(?:an |the |my |a )?(?:alarm|reminder|timer)|wake me(?: up)?|remind me(?: to .+?)?) (?:for |in )?((?:\d+|half an?|an?|one|two|three|five|ten|fifteen|twenty|thirty|forty|forty five|sixty|ninety) (?:minutes?|hours?|seconds?)) from(?: now)?", Any, "$1 in $2"),
        // ── memory ──
        (r"(?:delete|remove|erase|clear) (?:my )?(.+?) from (?:your |the )?memory|stop remembering (?:my )?(.+)|(?:do not|you can stop) (?:remember|remembering) (?:my )?(.+)", Any, "forget my $1"),
        (r"(?:what (?:have you|did you|do you)|tell me what you|tell me everything you|show me what you|show me everything you) (?:have )?(?:remember|remembered|saved|know|stored|learned)(?: (?:about|for) me)?|what is in your memory|show (?:me )?your memory", Any, "what do you remember about me"),
        // ── web ──
        (r"(?:do|run|make) a (?:quick )?(?:google |web |internet |online )?search (?:for|on|about) (.+)", Any, "search for $1"),
        (r"(?:open|go to|start) youtube and (?:search(?: for)?|look for|look up|find) (.+)|youtube (?:search )?(?:for )?(.+)", Any, "search youtube for $1"),
        (r"(?:what is|how is|tell me|check|show me) (?:the )?(weather(?: .+)?)|(?:is it|will it) (?:going to )?(rain(?: .+)?|snow(?: .+)?)|(?:do i need an) (umbrella(?: .+)?)", Any, "search for weather $1"),
        // ── whatsapp ──
        (r"(?:show me|take me to|go to|open|bring up|pull up) (?:my |the )?(?:whatsapp )?(?:chat|conversation|messages|dm|dms) (?:with|from) (.+)", Any, "open chat with $1"),
        (r"(?:show me|take me to|go to|open|bring up|pull up) (\w+)'s (?:whatsapp )?(?:chat|conversation)", Any, "open chat with $1"),
        (r"(?:chat|talk|speak) (?:with|to) (\w+) on whatsapp", Only::Person, "open chat with $1"),
        (r"(?:check|read|show me|see) (?:my |the )?(?:new |unread |latest |last )*(?:whatsapp )?(?:messages?|texts?) (?:from|by) (\w+)(?: on whatsapp)?", Only::Person, "what did $1 say on whatsapp"),
        (r"(?:check|read|show me|open|see) (?:my |the )?(?:new |unread |latest |last )*(?:whatsapp messages?|messages?|texts?)|check (?:my )?whatsapp", Any, "read my whatsapp messages"),
        (r"(?:do i have|have i got|did i get|are there|any|is there) ?(?:any |a )?(?:new |unread )*(?:whatsapp )?(?:messages?|texts?)(?: on whatsapp| on my whatsapp)?|who (?:has )?(?:messaged|texted|written to|wrote to) me(?: on whatsapp)?", Any, "read my whatsapp messages"),
        (r"(?:did|has) (\w+) (?:message|messaged|text|texted|write to|written to|reply to|replied to|reply|replied|answer|answered|respond|responded)(?: me| to me)?(?: on whatsapp| yet)*|(?:any|do i have any|is there any) ?(?:new )?(?:messages?|word|texts?|reply) from (\w+)(?: on whatsapp)?", Only::Person, "what did $1 say on whatsapp"),
        // ── mail ──
        (r"(?:check|read|summarize|go through|look at|look through|scan|show me|see|go over)(?: me)? (?:all )?(?:my |the )?(?:new |latest |unread |important |recent )*(?:emails?|mails?|inbox|gmail)(?: inbox)?", Any, "any important emails"),
        (r"(?:do i have|have i got|did i get|are there|is there|any) ?(?:any |a )?(?:new |unread |important |urgent )*(?:emails?|mails?)(?: (?:today|for me|in my inbox))?", Any, "any important emails"),
        (r"what is (?:new )?in my (?:inbox|emails?|mail|gmail)|(?:is there )?(?:anything|something) (?:new|important|urgent) in my (?:inbox|emails?|mail)", Any, "any important emails"),
        // ── calendar ──
        (r"(?:what is|show me|tell me|read me|check) (?:on )?my (?:schedule|day|plans?|agenda|calendar|meetings|events|diary)(?: (?:like|look like|looking like|for))*(?: (today|tomorrow))?", Any, "what's on my calendar $1"),
        (r"show (?:me )?my (?:calendar|schedule|agenda)(?: for)?(?: (today|tomorrow))?", Any, "what's on my calendar $1"),
        (r"(?:what|which) (?:meetings?|events?|appointments?|calls?|plans) (?:do i have|are there|have i got|is there)(?: (?:on|for))?(?: (today|tomorrow))?", Any, "what's on my calendar $1"),
        (r"(?:do i have|have i got|are there|is there|any) ?(?:any |a |an |anything |something )?(?:meetings?|events?|appointments?|calls?|plans|planned|scheduled|on)? ?(?:on |for )?(today|tomorrow)", Any, "what's on my calendar $1"),
        (r"what (?:do i have|have i got|is planned|is scheduled|is happening|am i doing|is up)(?: (?:on|for|planned|scheduled))*(?: (today|tomorrow))?", Any, "what's on my calendar $1"),
        (r"what is on(?: for)? (today|tomorrow)", Any, "what's on my calendar $1"),
        (r"(?:am i|are we) (?:free|busy|available)(?: (today|tomorrow))?|(?:when|what|what time) is my next (?:meeting|event|appointment|call)", Any, "what's on my calendar $1"),
        (r"(?:schedule|book|set up|create|add|put|make|arrange) (?:a |an )?(?:new )?(?:calendar )?(?:event|appointment) (?:called |named |for |about |titled )?(?:the |a )?(.+)", Any, "add $1 to my calendar"),
        (r"(?:schedule|book|set up|create|add|arrange|fix) (?:a |an )?((?:meeting|call|appointment|event)(?: .+)?)", Any, "add $1 to my calendar"),
        // ── where was I ──
        (r"(?:continue|resume|start|pick up)(?: from)? where i (?:left off|stopped)|what (?:did i do|was i doing|did i work on|was i working on)(?: (?:yesterday|last time|last night|before))?|(?:give me )?(?:a )?(?:summary|recap|overview) of my (?:day|work|yesterday)", Any, "where did i leave off"),
        (r"(?:re ?open|restore|bring back|get back|open)(?: up)?(?: all)?(?: of)?(?: my| the)? (?:last|previous|old|yesterday's) (?:session|apps|windows|tasks|tabs|work|programs)", Any, "reopen my session"),
        (r"(?:re ?open|restore|bring back|get back)(?: up)?(?: all)?(?: of)?(?: my| the)? (?:session|apps|windows|tasks|tabs|work|programs|everything|stuff)(?: .*(?:yesterday|last time|before|last night|earlier|had open).*)?", Any, "reopen my session"),
        (r"open(?: up)? (?:all |everything |whatever |what |the |my |of )*(?:apps |windows |tasks |tabs |stuff |things )?(?:that )?(?:i had open |from |i had |i was using |open )+(?:yesterday|last time|before|last night|earlier)", Any, "reopen my session"),
        (r"(?:what is |show me |check |tell me |how much is )?(?:my |the )?screen ?time(?: (?:today|like|for today))?|how (?:long|much|many hours) have i (?:used|been using|been on|spent on) (?:my |the |this )?(?:laptop|computer|pc)(?: (?:today|for))?", Any, "how much screen time today"),
        (r"how (?:long|much time) (?:did i|have i|do i) (?:spend|spent|use|used)(?: on| in)? .+ (?:today|yesterday)|(?:which|what) apps? (?:did i|have i|do i) (?:use|used)(?: the)?(?: most)?(?: today)?", Any, "how much screen time today"),
        // ── classes ──
        (r"(?:what|which) (?:classes|class|lectures?|periods?) (?:do i have|is|are|have i got)(?: (?:next|now|today|tomorrow|first))*|what is my next (?:class|lecture|period)|(?:do i have|are there|any) ?(?:any |a )?(?:class|classes|lectures?)(?: (?:today|tomorrow|now))?", Any, "show my timetable"),
        (r"(?:show me|open|what is|check|tell me) (?:my |the )?(?:class|lecture|college|school)(?:es)? (?:schedule|timetable|time table|routine)", Any, "show my timetable"),
        // ── places ──
        (r"(?:navigate|drive|take me|get me|guide me) to (.+)|(?:show me|what is|tell me|find) (?:the )?(?:best |fastest |shortest |quickest )*(?:way|route|road|directions) to (.+)|i (?:need|want) to (?:go to|get to|reach) (.+)", Place, "directions to $1"),
        (r"where (?:can|could|do) i (?:get|find|buy|have|eat|drink) (?:a |an |some )?(?:good )?(.+?)(?: (?:near me|nearby|around here|here|close by))?", Any, "find $1 near me"),
        // ── modes ──
        (r"(?:(?:go|get|enter|jump|switch) ?(?:into|in|to)?|start|use|begin|enable|turn on|activate) (?:the )?ghost ?mode(?: on)?|ghost ?mode (?:on|start|please)|turn ghost ?mode on|(?:the )?ghost ?mode on", Any, "ghost mode"),
        (r"(?:get|come|go) out of ghost ?mode|(?:stop|quit|end) controlling (?:my |the |this )?(?:laptop|computer|pc|screen|mouse)|turn ghost ?mode off|ghost ?mode (?:off|stop)|(?:give me back|let go of) (?:the |my )?(?:control|mouse|laptop)", Any, "exit ghost mode"),
        (r"use my hands?|hand ?mode (?:on|start)|turn hand ?mode on|(?:go|get|enter|jump|switch) ?(?:into|in|to)? hand ?mode|(?:control|move) (?:it|the (?:mouse|cursor|laptop)) with my hands?", Any, "start hand mode"),
        (r"(?:stop|quit|end) (?:using|tracking|following|watching) my hands?|(?:get|come|go) out of hand ?mode|turn hand ?mode off|hand ?mode (?:off|stop)|(?:turn|switch) off (?:the |my )?(?:camera|hand gestures?|hand tracking)", Any, "exit hand mode"),
        (r"(?:open|show me|take me to|change|go to|see|bring up) (?:your|the|my|nexus|nexus's) (?:settings|preferences|options)|(?:open )?(?:your )?settings", Any, "open settings"),
        // ── windows and keys ──
        (r"(?:capture|screenshot|grab|snap|record) (?:a |my |the |this |of )*(?:screen ?shot|screen|this|window|page|picture)|(?:take|get|grab) (?:a |me a )?(?:quick )?(?:picture|photo|image|snap|snapshot|screen ?shot) of (?:my |the |this )?(?:screen|window|page|this)|take a screen ?grab|(?:take|grab|get|get me) (?:a |the )?(?:screen ?shot|screen ?grab)", Any, "take a screenshot"),
        (r"(?:hide|shrink down|put away) (?:this|the|this window|the window|this app)", Any, "minimize this window"),
        (r"(?:make|put) (?:this|it|the|this window|the window|this app) (?:in |into )?(?:full ?screen|fullscreen|big|full size|maximized)|(?:go )?full ?screen", Any, "maximize this window"),
        (r"(?:go|take me|switch|get) (?:back )?to (?:the |my )?desktop|clear (?:the |my )?(?:screen|desktop)|hide (?:everything|all windows|all the windows)", Any, "show desktop"),
        (r"(?:switch|change|go to|move to|jump to) (?:the |a |to the )?(?:next |other |another |different )?tabs?|(?:go )?one tab (?:right|forward)", Any, "next tab"),
        (r"(?:switch|go|move|jump) (?:back )?to (?:the )?(?:previous|last) tab|(?:go )?(?:one tab )?(?:back|left) (?:a|one) tab", Any, "previous tab"),
        (r"scroll (down|up)(?: (?:a |the |some |this |on |little |bit |more |further |page |again ))*(?: ?(?:bit|little|more|page|further|again))?|(?:go|move) (down|up)(?: a (?:bit|little))?", Any, "scroll $1"),
        (r"(?:refresh|reload)(?: (?:it|this|that|(?:this |the )?(?:page|tab|website|site|browser)))?", Any, "refresh the page"),
        (r"(?:go |take me )?back to (?:the )?(?:last|previous) (?:page|site|website)|(?:go|take me) back (?:a|one) page|previous page|last page", Any, "go back"),
        (r"copy (?:it|that|this|(?:the|this|that) (?:text|selection|line|part))", Any, "copy this"),
        (r"paste (?:it|that|this)?(?: ?(?:here|in here|in|there))?", Any, "paste"),
        (r"undo (?:what i (?:just )?(?:typed|wrote|did)|my typing|the typing)", Any, "undo"),
        (r"select (?:it all|everything|all of it|the whole thing|all the text|all text)", Any, "select all"),
        (r"(?:snap|put|move|dock|place|throw|push) (?:this|it|the|this window|the window|this app|the app) ?(?:window )?(?:to|on|onto|in|at)? ?(?:the )?(left|right)(?: (?:side|half|hand side))?(?: of (?:the |my )?screen)?", Any, "snap this window to the $1"),
        // ── files ──
        (r"(?:find|locate|look for|search for|where is|where did i (?:put|save)) (?:my |the |a )?(?:file )?(?:called |named )?([\w \-]+\.(?:pdf|docx?|xlsx?|pptx?|txt|csv|png|jpe?g|mp[34]|zip|json|md))(?: file)?", Any, "find file $1"),
        (r"(?:find|locate|look for|where is|where did i (?:put|save)) (?:my |the |a )?([\w \-]+?) (?:file|document|pdf|spreadsheet|presentation)", Only::Named, "find file $1"),
        (r"(?:restore|bring back|recover|get back|undelete) (?:the |that |my )?(?:file|folder|files)(?: .*)?|(?:put|bring) (?:that|the|my) files? back|undo (?:the |that |my )?(?:last )?(?:file )?(?:delete|deletion|move|rename|copy|file|change)(?: action)?", Any, "undo that"),
        // ── GitHub ──
        (r"(?:review|check|check out|look at|look into|explain|summarize|tell me about|analyse|go through|give me a (?:review|summary|overview) of|what is (?:in|new in)|what does|what about) (?:the )?(?:pr|pull request|pull) (?:number )?#?(\d+)(?: (?:do|change))?(?: (?:in|of|on|from|for) (?:the )?([\w./-]+)(?: (?:repo|repository))?)?", Any, "analyse pr $1 in $2"),
        (r"(?:review|check|check out|look at|explain|summarize|tell me about|analyse|what is (?:in|new in)|go through) (?:the )?(?:latest|last|newest|most recent|recent) (?:pr|pull request) (?:in|of|on|from|for) (?:the )?([\w./-]+)(?: (?:repo|repository))?", Any, "analyse the latest pr in $1"),
        (r"(?:explain|describe|summarize|break down|walk me through|tell me about|look at|go through|give me (?:a |an )?(?:summary|overview|review|breakdown|analysis) of|review|check) (?:this|the current|the open) (?:repo|repository|codebase)(?: (?:to|for) me)?|what (?:does|is) this (?:repo|repository|codebase)(?: (?:do|about|for))?", Any, "analyse this repo"),
        (r"(?:explain|describe|summarize|break down|tell me about|look at|look into|go through|give me (?:a |an )?(?:summary|overview|review|breakdown|analysis) of|review|check|check out) (?:the |my )?([\w./-]+) (?:repo|repository|codebase)", Any, "analyse $1 repo"),
        (r"what (?:does|is) (?:the |my )?([\w./-]+) (?:repo|repository|codebase)(?: (?:do|about|for))", Any, "analyse $1 repo"),
        (r"(?:show me |list |are there |is there |do i have |do we have |how many |any |what |which )+(?:the |all |any |open |my |active |pending |new )*(?:prs|pull requests|pr's|pr)(?: (?:are|do we have|is))?(?: (?:open|there|pending|active|waiting))*(?: (?:in|of|on|for) (?:the )?([\w./-]+)(?: (?:repo|repository))?)", Any, "list pull requests in $1"),
        (r"show (?:the |all |open |my )*(?:prs|pull requests) (?:in|of|on|for|from) (?:the )?([\w./-]+)", Any, "list pull requests in $1"),
        (r"merge (?:the )?(?:pr |pull request |pull )?(?:number |#)*(\d+) (?:in|of|on|into|from|for) (?:the )?([\w./-]+)", Any, "merge pr $1 in $2"),
        (r"(?:did|has|have|is|are|was|were) (?:the )?(?:latest |last )?(?:build|builds|ci|tests?|checks?|pipeline|workflows?|deployment|actions)(?: (?:pass|passed|passing|green|failing|fail|failed|red|ok|okay|done|finished|running|successful|succeed|succeeded))? (?:in|of|on|for) (?:the )?([\w./-]+)", Any, "list workflow runs in $1"),
        (r"(?:what is|show me|check|tell me|how is) (?:the )?(?:latest |last |current |recent )?(?:build|ci|tests?|checks?|pipeline|workflow|action|actions)(?: (?:status|state|runs?|results?))? (?:in|of|on|for) (?:the )?([\w./-]+)", Any, "list workflow runs in $1"),
        (r"(?:map|draw|show me|chart|visuali[sz]e|open|explain) (?:out )?(?:the |my )?architecture(?: map| diagram)?(?: (?:of|for|in) (?:this|the|my) (?:project|repo|repository|codebase|code|app))?", Any, "open architecture mapper"),
        // ── the screen ──
        (r"(?:can you |do you )?(?:see|look at|check) (?:my|the|this) screen and (?:tell|explain|say|show|help).+", Any, "analyse my screen"),
        (r"(?:can you |do you )?see (?:my|the|this) screen|what do you see(?: on (?:my|the) screen)?|(?:help me )?with (?:what is on (?:my|the) screen|this screen)|help me with this|(?:walk|take) me through (?:this|the|my) screen|(?:review|check|read|look at|go through) what is on (?:my|the) screen|what does (?:this|that|it) (?:say|mean)(?: on (?:my|the) screen)?", Any, "analyse my screen"),
        // ── notifications ──
        (r"(?:do i have|are there|is there|any|did i get|have i got|check|read|show me|see|what are) ?(?:any |a |my |the |me )?(?:new |recent |unread |latest )*(?:notifications?|alerts?)|(?:read|show me|tell me) my (?:last|latest) (?:notification|alert)|what (?:was|is|did) (?:that|the last|the) (?:notification|alert|sound|popup|pop up)(?: (?:say|about))?|(?:read|repeat) (?:me )?(?:that|the last|the) (?:notification|alert)(?: again)?|what did i miss", Any, "read my notifications"),
        (r"(?:open|show me|go to) (?:that|the last|the latest|the|this|my last) (?:notification|alert)", Any, "open the last alert"),
        (r"(?:dismiss|clear|close|remove|hide|get rid of|delete) (?:all |my |the |of |these |those )*(?:notifications|alerts)", Any, "dismiss all alerts"),
        (r"(?:dismiss|clear|close|remove|hide|get rid of) (?:that|the|this)(?: (?:notification|alert|popup|pop up|message|banner))?|dismiss it|dismiss", Any, "dismiss that alert"),
        // ── battery guard ──
        (r"(?:turn|switch) on (?:the )?battery (?:guard|protection|shutdown)|turn (?:the )?battery (?:guard|protection) on|start (?:the )?battery guard", Any, "enable the battery guard"),
        // ── settings pages Windows keeps to itself: NEXUS opens the page ──
        (r"(?:turn|switch) (?:on|off) (?:the |my )?(wifi|bluetooth)|(?:turn|switch) (?:the |my )?(wifi|bluetooth) (?:on|off)|(?:connect to|join|find|disconnect from) (?:the |a |my )?(wifi|bluetooth)(?: network)?|(?:enable|disable) (?:the |my )?(wifi|bluetooth)", Any, "open $1 settings"),
        (r"(?:turn|switch) (?:on|off) (?:the )?(night light|airplane mode|flight mode)|(?:enable|disable|start|stop) (?:the )?(night light|airplane mode|flight mode)", Any, "open $1 settings"),
        // ── how NEXUS talks ──
        (r"(?:be|talk|speak|act|sound) (?:a (?:bit|little) )?(?:more )?(?:casual|friendly|relaxed|informal)(?:ly)?", Any, "friend mode"),
        (r"(?:be|talk|speak|act|sound|go) (?:a (?:bit|little) )?(?:more |back to )?(?:formal|formally|butler mode|a butler|professional)(?: again)?", Any, "butler mode"),
        // ── nothing after all ──
        (r"(?:no )?(?:just )?leave it(?: (?:alone|be|as it is))?|(?:no )?nothing(?: (?:at all|else|really))?|(?:no )?(?:do not|never) (?:do|bother|mind)(?: (?:that|it|with that))?|(?:no )?forget (?:about )?(?:it|that)|drop it|no need|not now|it is (?:fine|okay|nothing)", Any, "never mind"),
        (r"stop (?:it|that|this)", Any, "stop"),
    ])
});

/// "Which agents are running": the live state of all of them (`agent_hooks::parse_all_command`).
pub(crate) const NOW_ALL: &str = "what are all my agents doing";

fn build(rows: &[(&str, Only, &'static str)]) -> Vec<Rule> {
    rows.iter()
        .map(|(p, only, known)| Rule { pattern: Regex::new(&format!("^(?:{p})$")).expect(p), only: *only, known })
        .collect()
}

/// `$1` and `$2` are the first and second thing the sentence named, whichever way round of an "either ... or" matched.
fn fill(known: &str, c: &Captures) -> String {
    let mut said = c.iter().skip(1).flatten().map(|m| m.as_str().trim());
    let (one, two) = (said.next().unwrap_or(""), said.next().unwrap_or(""));
    let s = known.replace("$1", one).replace("$2", two);
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.strip_suffix(" in").map_or(s.clone(), str::to_string)
}

fn first(rules: &[Rule], t: &str) -> Option<String> {
    rules.iter().find_map(|r| {
        let c = r.pattern.captures(t)?;
        let name = c.iter().skip(1).flatten().next().map_or("", |m| m.as_str().trim());
        r.only.holds(name).then(|| fill(r.known, &c))
    })
}

/// The sentence a rule knows for this one, or nothing. Pure but for the list of installed apps.
pub(crate) fn known(text: &str) -> Option<String> {
    exact(text).or_else(|| by_rule(text))
}

/// The rules of this file alone.
fn by_rule(text: &str) -> Option<String> {
    if text.split_whitespace().count() > 40 {
        return None;
    }
    // a message keeps its own spelling: only the words around the request are taken off
    let as_said = as_spelled(text);
    let t = bare(text);
    first(&MESSAGES, &as_said).or_else(|| first(&RULES, &t)).or_else(|| Some(short(&t)).filter(|s| *s != t).and_then(|s| first(&RULES, &s)))
}

/// A bare sentence without the words that could also belong to a name: "keep playing itself", "open github no".
pub(crate) fn short(bare: &str) -> String {
    unwrapped(bare, &[TAILS, LOOSE_TAILS].concat())
}

fn as_spelled(text: &str) -> String {
    let as_said = after_call(text).to_lowercase().replace(['\u{2019}', '\u{2018}'], "'").replace([',', ';', ':'], "").replace("whats app", "whatsapp").replace("what's app", "whatsapp");
    unwrapped(as_said.trim_end_matches(['.', '!', '?']), &[" please"])
}

/// A request that is clear as a whole, in whatever words and order (`closed`, `named`, `sent`): asked before the grammars,
/// which read some of these as something else ("type as i talk" typed "as i talk"). None for "don't ...".
pub(crate) fn exact(text: &str) -> Option<String> {
    let n = text.split_whitespace().count();
    // "copy the photos to the desktop and delete the folder" must not become one of the two
    let two_file_orders = crate::action_kernel::voice::more_than_one_order(&bare(text)).is_some();
    if n == 0 || n > 40 || two_file_orders || refused(text) && sent::no_reminder(&bare(text)).is_none() {
        return None;
    }
    whole(text, &bare(text))
}

/// The same with the command words spelled as usual ("volumn", "whether in pune"): only for a sentence nothing understood.
pub(crate) fn exact_misheard(text: &str) -> Option<String> {
    if text.split_whitespace().count() > 30 || refused(text) {
        return None;
    }
    let usual = heard::usual(&norm(after_call(text)))?;
    whole(&usual, &bare(&usual)).or_else(|| by_rule(&usual)).or(Some(usual).filter(|u| heard::whole_order(u)))
}

/// "Remind remind me", "at elevenam": what an engine writes twice or glues together.
pub(crate) fn stutters(text: &str) -> String {
    heard::stutters(text)
}

/// The same by how it sounds ("dim the skin"): known sentences to try, in this order.
pub(crate) fn by_sound(text: &str, open_name: bool) -> Vec<String> {
    let t = short(&bare(text));
    // "is there an alarm for ten am" asks and orders nothing
    let asks = ["is there ", "are there ", "do i have ", "did i ", "was there ", "why "].iter().any(|q| norm(text).starts_with(q));
    if t.is_empty() || t.split(' ').count() > 24 || asks || refused(text) {
        return Vec::new();
    }
    let mut out = heard::by_sound(&t, open_name);
    // "open microsoft tins please": the name without the word behind it
    if open_name && t != norm(text) {
        out.push(t.clone());
    }
    if let Some(usual) = heard::usual(&t) {
        out.extend(heard::by_sound(&usual, open_name));
    }
    out
}

/// "Don't open chrome": the sentence asks for nothing to be done.
pub(crate) fn refused(text: &str) -> bool {
    sent::refused(&bare(text))
}

/// The sentence has a command word in it but asks for nothing: "whatsapp was down yesterday", "the bus stop is near my
/// house", "don't start ghost mode". `feature` is what a grammar made of it.
pub(crate) fn only_mentions(text: &str, feature: &crate::intent_parser::ParsedIntent) -> bool {
    mention::only(&bare(text), feature, refused(text))
}

fn whole(text: &str, bare: &str) -> Option<String> {
    let known = in_order(text, bare)?;
    // "open windows settings", "start settings": a page of the Windows settings, not those of NEXUS
    if known == "open settings" {
        if let Some(page) = crate::windows_settings::spoken_request(bare) {
            return Some(format!("open {page}"));
        }
        // "app settings", "browser settings": of something else, and not a page known here; the other parsers decide
        const OF_ANOTHER: &[&str] = &["app", "application", "program", "software", "browser", "laptop", "window", "tab", "task", "process", "search", "time"];
        if bare.split_once(" settings").and_then(|(before, _)| before.rsplit(' ').next()).is_some_and(|x| OF_ANOTHER.contains(&x)) {
            return None;
        }
    }
    Some(known)
}

/// The rules for whole sentences, the surest first.
fn in_order(text: &str, bare: &str) -> Option<String> {
    let short = short(bare);
    let spelled = as_spelled(text);
    if crate::typing_request::is_typing_request(text) || crate::typing_request::is_typing_request(&short) {
        return Some("type for me".into());
    }
    if let Some(known) = named::nexus_repo(&norm(text)) {
        return Some(known);
    }
    let one = |t: &str| closed::known(t).or_else(|| named::known(t));
    closed::known(&short)
        .or_else(|| sent::no_reminder(&short))
        .or_else(|| sent::reminder_after(bare))
        .or_else(|| sent::reminder(bare))
        .or_else(|| sent::alarm(&short))
        .or_else(|| sent::message(&spelled))
        .or_else(|| sent::chat(&short))
        .or_else(|| sent::event(bare))
        .or_else(|| named::known(&short))
        .or_else(|| (short != bare).then(|| named::known(bare)).flatten())
        // the same words in another order: "chrome should be closed"
        .or_else(|| shape::turned(&short).iter().find_map(|t| one(t).or_else(|| sent::chat(t)).or_else(|| t.strip_prefix("play ").filter(|song| Only::Song.holds(song) && crate::intent_parser::is_music_title(song)).map(|_| t.clone()))))
        .or_else(|| (has_word(&norm(text), "please") && short == "music").then(|| "play some music".into()))
        // an app by its name alone is a request with "please"
        .or_else(|| has_word(&norm(text), "please").then(|| short.strip_suffix(" app").unwrap_or(&short)).filter(|a| is_app(a)).map(|a| format!("open {a}")))
        .or_else(|| shape::work_in(text).and_then(|t| named::about_app(&t)))
        // "my ears are paining, lower the volume": only what needs no name, so that nothing is made of half a story
        .or_else(|| shape::after_reason(text).map(|order| self::short(&self::bare(order))).and_then(|order| closed::known(&order).or_else(|| named::about_app(&order)).or_else(|| named::known(&order).filter(|k| k.starts_with("find a ")))))
        .or_else(|| shape::without_reason(&short).and_then(closed::known))
}

/// What a clear request leaves open, as a question. "Merge pull request 12" does not say where, and a reminder can be set for
/// today or tomorrow only: "on monday at 5" used to become today at 5.
pub(crate) fn asks_back(known: &str) -> Option<String> {
    static WEEKDAY: Lazy<Regex> = Lazy::new(|| Regex::new(r"^remind me to (.+) (on (?:mon|tues|wednes|thurs|fri|satur|sun)day(?: at .+)?)$").expect("weekday"));
    if let Some(c) = WEEKDAY.captures(known) {
        return Some(format!("I can only remind you today or tomorrow, sir. To put it in your calendar, say: \"add {} {} to my calendar\".", &c[1], &c[2]));
    }
    static NO_REPO: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(merge|approve|close) pr (\d+)$").expect("no repo"));
    let c = NO_REPO.captures(known)?;
    Some(format!("In which repository, sir? Say, for example, \"{} pull request {} in nexus\".", &c[1], &c[2]))
}

/// "Please note that my locker number is 4274", "don't forget that ...": as the memory grammar knows it, with the
/// value spelled as it was said.
pub(crate) fn to_remember(text: &str) -> Option<String> {
    static SAVE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(concat!(
            r"(?i)^(?:(?:hey |ok |okay |nexus |please |can you |could you |i want you to |also |just )+)?",
            r"(?:remember|note|note down|keep in mind|do not forget|don['\u{2019}]t forget|save|store|make a note|memorise|memorize|write down)(?: this| it| the fact)?(?: that)?[:, ]+(.+ (?:is|are|as|was) .+)$",
        ))
        .expect("remember")
    });
    static AFTER: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^(my .+ is .+?)[,. ]+(?:please )?(?:remember|note|save) (?:that|this|it)\W*$").expect("remember after"));
    let t = text.trim().replace("nexus,", "nexus");
    // "save that as a skill called morning setup" names no fact (`memcore::routines`)
    static NO_FACT: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\b(?:that|this|it|these steps) as (?:a |an |my )?(?:new )?(?:skill|routine|shortcut|macro|command|workflow)\b").expect("no fact"));
    if NO_FACT.is_match(&t) {
        return None;
    }
    let c = SAVE.captures(&t).or_else(|| AFTER.captures(&t))?;
    Some(format!("remember that {}", c[1].trim()))
}

/// "What is my locker number", "do you know my locker number": the words the value was saved under.
pub(crate) fn to_recall(text: &str) -> Option<String> {
    static ASK: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"^(?:(?:next )?(?:is |says )?)?(?:what is|what was|what are|tell me|do you (?:know|remember)(?: what)?|what did i (?:say|tell you)|remind me what|where is|when is) my (.+?)(?: (?:is|was|again))*$").expect("recall")
    });
    ASK.captures(&bare(text)).map(|c| c[1].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_around_a_request_are_taken_off() {
        for (said, left) in [
            ("Can you please pause the music for me?", "pause the music"),
            ("Yes, shut down the laptop.", "shut down the laptop"),
            ("I want you to open Chrome right now", "open chrome"),
            ("let's open chrome", "open chrome"),
            ("okay nexus, go ahead and merge PR 24 in zync please", "merge pr 24 in zync"),
        ] {
            assert_eq!(bare(said), left, "{said}");
        }
        for same in ["i want to learn rust", "let us play cricket", "i need to sleep", "can we be friends"] {
            assert_eq!(bare(same), same);
        }
    }

    /// The pages are opened on Windows only, so the wordings test cannot see a wrong rule here on Linux.
    #[test]
    fn a_page_of_the_windows_settings_stays_that_page() {
        use crate::windows_settings::{page_for, spoken_request, PAGES};
        let mut wrong = Vec::new();
        let names = PAGES.iter().flat_map(|p| p.aliases).copied().chain(["windows", "pc", "computer", "system"]);
        for name in names {
            for said in [format!("open {name} settings"), format!("open the {name} settings"), format!("show me {name} settings"), format!("take me to {name} settings"), format!("{name} settings"), format!("open {name}"), format!("yeah. open {name} settings")] {
                let Some(page) = spoken_request(&said).as_deref().and_then(page_for) else { continue };
                for made in [exact(&said), known(&said)].into_iter().flatten() {
                    if spoken_request(&made).as_deref().and_then(page_for).map(|p| p.uri) != Some(page.uri) {
                        wrong.push(format!("{said:?} is {} and became {made:?}", page.uri));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} go wrong:\n{}", wrong.len(), wrong.join("\n"));
        for said in ["open display settings", "open windows settings", "open taskbar settings", "open battery settings", "show me the screen settings", "open app settings", "open browser settings", "show me the time settings"] {
            assert_ne!(exact(said).as_deref(), Some("open settings"), "{said}");
        }
        assert_eq!(exact("taskbar settings kholo").as_deref(), Some("open taskbar settings"));
        assert_eq!(exact("could you get the settings open").as_deref(), Some("open settings"));
    }

    #[test]
    fn a_name_is_only_ever_one_that_was_said() {
        assert_eq!(known("track codex and tell me when it's done").as_deref(), Some("tell me when codex is done"));
        assert_eq!(known("track my parcel"), None, "not an agent");
        assert_eq!(known("tell claude i will be late"), None, "an agent is not a contact");
        assert_eq!(known("text mom that I'll be late").as_deref(), Some("send mom a whatsapp message saying i'll be late"));
    }

    #[test]
    fn what_is_to_be_remembered_keeps_its_spelling() {
        for said in ["Keep in mind that my locker is A42", "please remember that my locker is A42", "Make a note that my locker is A42.", "my locker is A42, remember that"] {
            assert!(to_remember(said).unwrap().starts_with("remember that my locker is A42"), "{said}");
        }
        assert_eq!(to_remember("note the time"), None);
        assert_eq!(to_recall("What's my locker number?").as_deref(), Some("locker number"));
        assert_eq!(to_recall("do you remember my locker number").as_deref(), Some("locker number"));
        assert_eq!(to_recall("what is the capital of france"), None);
    }
}
