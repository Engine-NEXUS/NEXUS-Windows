//! Several steps in one sentence, whether or not their result can be proven from the screen: "open Paint, choose the
//! red colour and draw a circle". The loop does them and then asks the owner to check, instead of claiming "done".
//!
//! Without this such a sentence went to the program opener, which looked for an app called "Paint, choose the red …".

use super::sentence::{tokens, Token, LINKS, POLITE, VERBS};

/// Verbs that work inside a window. The rest of `VERBS` opens, closes, plays or asks, and NEXUS has commands for those.
const INSIDE: &[&str] = &[
    "write", "type", "put", "enter", "paste", "copy", "take", "set", "change", "fill", "tick", "untick", "check", "uncheck", "add", "save", "rename",
    "move", "make", "select", "choose", "turn", "enable", "disable", "delete", "remove", "search", "click", "press", "draft", "note", "scroll", "reply",
    "forward", "download", "upload", "mark", "archive",
];
/// The same, for words the checks have no rule for.
const MORE: &[&str] = &["sort", "rotate", "draw", "multiply", "divide", "calculate", "work", "load", "crop", "resize", "highlight", "replace", "insert", "filter", "attach", "undo", "fix", "log", "sign", "run", "pick", "refresh", "zoom", "pin"];

/// What stands on a screen. A sentence must name one of these, or a program NEXUS was told to open: "make tea and write to
/// your mother" is talk. "Table" and "window" are not here, because every
/// house has them.
const ON_SCREEN: &[&str] = &[
    "app", "browser", "calculator", "cell", "chat", "column", "contacts", "chrome", "doc", "document", "downloads", "draft", "edge", "email", "excel",
    "file", "folder", "form", "browser", "photos", "slides", "cells", "columns", "files", "pages", "tabs", "link", "button", "toolbar", "desktop", "website", "clipboard", "heading", "invoice", "inbox", "mail", "notepad", "notes", "page", "paint", "paragraph", "pdf", "photo", "powerpoint",
    "row", "rows", "screen", "settings", "sheet", "site", "slide", "spreadsheet", "tab", "terminal", "editor", "text", "video", "whatsapp", "word", "zoom",
];

/// "Open your heart", "in the kitchen, take …": no program.
const HOUSE: &[&str] = &["your", "his", "her", "our", "their", "a", "an", "the", "my", "this", "that"];
/// What a command names that swallowed the next steps: "open the browser, log out of …".
const PROGRAMS: &[&str] = &["browser", "manager", "terminal", "editor", "calculator", "settings", "calendar", "player", "store", "camera", "explorer"];
/// Words that tell a story: "she opened the file and then …" never begins with a verb, but "press reporters were …" does.
const TELLS: &[&str] = &["was", "were", "is", "are", "has", "had", "became", "takes", "took", "i", "he", "she", "they", "we", "who", "why", "how", "when"];

/// Settings, boxes and things of a program that no kitchen has. With `ON_SCREEN` and `PROGRAMS`: what a task is about.
const DIGITAL: &[&str] = &[
    "wifi", "wi-fi", "bluetooth", "airplane", "aeroplane", "brightness", "dark", "theme", "notifications", "hotspot", "mode", "username", "subject", "field", "todoist", "obsidian", "notion", "github", "gitlab", "wikipedia", "discord", "signal", "instagram", "facebook", "linkedin",
    "online", "internet", "web", "google", "youtube", "amazon", "flipkart", "gmail", "outlook", "spotify", "telegram", "teams", "slack", "maps", "account", "profile", "address", "list", "task", "note", "computer", "pc", "laptop", "machine", "microsoft",
    "name", "checkbox", "option", "menu", "icon", "message", "messages", "mails", "emails", "contact", "attachment", "attachments", "documents", "recording", "screenshot", "image",
    "playlist", "password", "title", "total", "result", "formula", "report", "presentation", "reminder", "alarm", "event", "appointment", "meeting", "cart", "dialog", "popup", "recycle", "trash",
];
/// Verbs nobody uses for anything but a screen.
const DIGITAL_VERBS: &[&str] = &["type", "paste", "download", "upload", "email", "mail", "text", "message", "whatsapp", "rename", "click", "untick", "uncheck", "scroll", "google", "calculate", "archive", "save", "write", "press", "reboot", "merge"];

/// Words for things that are on a screen and on paper too.
const BOTH: &[&str] = &["document", "photo", "photos", "page", "pages", "text", "word", "words", "list", "task", "note", "notes", "name", "address", "message", "messages", "report", "title", "heading", "account", "form", "mail", "link", "total", "result", "file", "folder", "image", "option", "event", "meeting", "video", "screen", "button", "row", "rows", "machine", "alarm"];
/// People at home and the places and things around them. They are no proof of talk by themselves: "email my teacher".
const AROUND: &[&str] = &[
    "teacher", "doctor", "baby", "mother", "father", "mum", "mom", "mummy", "dad", "papa", "dadi", "nani", "uncle", "aunt", "aunty", "grandma", "grandpa", "brother", "sister", "neighbour", "neighbor", "driver", "maid", "cook", "plumber", "landlord",
    "children", "kids", "school", "office", "temple", "market", "shop", "kitchen", "garden", "house", "room", "door", "gate", "roof", "shelf", "wall", "cupboard", "bag", "pocket", "drawer", "envelope", "pen", "pencil", "notebook", "rupees", "stamp",
    "wedding", "family", "party", "counter", "clerk", "guest", "guests", "nurse", "hospital", "clinic", "friend", "friends", "wife", "husband", "son", "daughter", "glue", "album", "glass", "bottle", "basket", "floor", "window",
    "table", "chair", "car", "bus", "train", "road", "bank", "court", "village", "shirt", "shoes", "tea", "food", "water", "ink", "paper", "dictionary", "onions", "tomatoes", "vegetables", "milk", "rice",
];

/// "Take a photo of the baby and show it to Dadi", "delete is a strong word": every word that could stand on a screen stands on
/// paper too, and the rest is from the house.
fn at_home(request: &str, words: &[Token]) -> bool {
    let request = request.to_lowercase();
    let to_do = ["to do list", "to-do", "todo", "microsoft to do", "shopping list"].iter().any(|l| request.contains(l));
    let file = |t: &Token| super::sentence::extension(&t.text);
    let firm = words.iter().enumerate().any(|(i, t)| {
        let begins = i == 0 || words[i - 1].pause || words[i - 1].is(LINKS) || words[i - 1].is(POLITE);
        // "… in Word", "… in my todo list"
        let program = t.is(&["word"]) && i > 0 && words[i - 1].is(&["in", "into", "to", "open", "and", "microsoft"]);
        program || t.low.contains('@') || t.quoted || file(t) || super::sentence::cell(&t.low)
            || (t.is(ON_SCREEN) || t.is(PROGRAMS) || t.is(DIGITAL)) && !t.is(BOTH)
            || begins && t.is(DIGITAL_VERBS) && !t.is(&["write", "save", "press", "mail", "message", "text"])
    });
    let tells = words.len() > 1 && words[1].is(&["is", "was", "are", "were", "has"]) && !words[0].is(&["write", "type", "add", "note", "send", "message", "text"]);
    // "start with the onions": no program is called that
    let tells = tells || words.len() > 2 && words[0].is(&["start"]) && words[1].is(&["with", "by", "from"]);
    tells || !firm && !to_do && words.iter().any(|t| t.is(AROUND))
}

/// Whether a sentence is about something on a screen at all. "Add salt to the soup", "start the car" and "send your mother
/// my love" have the form of a task, and nothing of them stands in a window.
pub(crate) fn on_a_screen(request: &str) -> bool {
    let words = tokens(request);
    if at_home(request, &words) && !split(request).iter().any(|s| opens_a_program(s)) {
        return false;
    }
    let cell = |t: &Token| {
        let digits = t.low.trim_start_matches(|c: char| c.is_ascii_lowercase());
        (1..=2).contains(&(t.low.len() - digits.len())) && !digits.is_empty() && digits.len() <= 4 && digits.chars().all(|c| c.is_ascii_digit())
    };
    let file = |t: &Token| t.low.rsplit_once('.').is_some_and(|(n, e)| !n.is_empty() && (2..=4).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()) && e.chars().any(|c| c.is_ascii_lowercase()));
    words.iter().any(|t| t.quoted || t.is(ON_SCREEN) || t.is(PROGRAMS) || t.is(DIGITAL) || cell(t) || file(t))
        || words.iter().enumerate().any(|(i, t)| t.is(DIGITAL_VERBS) && (i == 0 || words[i - 1].pause || words[i - 1].is(LINKS) || words[i - 1].is(POLITE)))
        // "set the city to Pune", "fill in Pune for the city"
        || words.first().is_some_and(|t| t.is(&["set", "change"])) && words.iter().any(|t| t.is(&["to"]))
        || words.windows(2).any(|w| w[0].is(&["fill"]) && w[1].is(&["in", "out"]))
        || split(request).iter().any(|s| opens_a_program(s))
}

fn deed(t: &Token) -> bool {
    t.is(VERBS) || t.is(MORE)
}

/// The steps, each beginning with its verb. Empty when the sentence does not begin with one.
pub(crate) fn split(request: &str) -> Vec<String> {
    let all = tokens(request);
    let from = all.iter().take_while(|t| t.is(POLITE)).count();
    let mut all = all[from.min(all.len())..].to_vec();
    // "In Word, make the heading bold": Word is opened first.
    if all.len() > 2 && all[0].is(&["in", "inside"]) {
        if let Some(e) = (1..4.min(all.len() - 1)).find(|&e| deed(&all[e + 1])).filter(|&e| !(1..=e).any(|k| all[k].is(HOUSE))) {
            all[0] = Token::word("open");
            all[e].pause = true;
        }
    }
    let all = &all[..];
    if !all.first().is_some_and(deed) {
        return vec![];
    }
    let mut out: Vec<Vec<&Token>> = vec![vec![]];
    for (i, t) in all.iter().enumerate() {
        let linked = i > 0 && (all[i - 1].pause || all[i - 1].is(LINKS));
        if linked && deed(t) {
            out.push(vec![]);
        }
        if let Some(last) = out.last_mut() {
            last.push(t);
        }
    }
    out.into_iter()
        .map(|mut step| {
            while step.last().is_some_and(|t| t.is(LINKS)) {
                step.pop();
            }
            step.iter().map(|t| if t.quoted { format!("\"{}\"", t.text) } else { t.text.clone() }).collect::<Vec<_>>().join(" ")
        })
        .collect()
}

/// "Open Paint, …": a program by its name. "Open your heart" and "open the shop" name none NEXUS could know.
fn opens_a_program(step: &str) -> bool {
    let words = tokens(step);
    words.len() > 1 && words[0].is(&["open", "launch", "start"]) && !words[1].is(&["your", "his", "her", "our", "their", "a", "an", "the", "with", "from", "by", "at", "up", "it", "them"])
}

/// A command took the whole sentence for the name of one thing: "open chrome, go to youtube and search for songs" opens no
/// program called "chrome, go to youtube and …". `taken`: what it took.
pub(crate) fn swallowed(request: &str, taken: &str) -> bool {
    let steps = split(request);
    let tells = |step: &str| step.split_whitespace().nth(1).is_some_and(|w| TELLS.contains(&w.to_lowercase().as_str()));
    // "start with the onions and then add the tomatoes"
    let home = at_home(request, &tokens(request)) && !steps.iter().any(|s| opens_a_program(s));
    if !(2..=12).contains(&steps.len()) || home || steps.iter().any(|s| tells(s)) {
        return false;
    }
    let plain = |t: &str| t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>().join(" ");
    let taken = format!(" {} ", plain(taken));
    let first = tokens(&steps[0]);
    let program = first.len() > 1
        && first[0].is(&["open", "launch", "start", "close", "quit", "exit"])
        && (!first[1].is(HOUSE) || first.iter().any(|t| t.is(PROGRAMS)));
    let screen = first.iter().any(|t| t.is(ON_SCREEN));
    (program || screen) && steps[1..].iter().all(|s| taken.contains(&format!(" {} ", plain(s))))
}

/// At least two steps, one of them inside a window and unknown to every command (`known`), about something on a screen.
/// `took`: a command took the sentence, so a program it opens may have any name.
pub(crate) fn several(request: &str, took: bool, known: &dyn Fn(&str) -> bool) -> bool {
    if crate::click_target::tells_a_story(&request.to_lowercase()) {
        return false;
    }
    let steps = split(request);
    // "Open Word, then I will tell you": the verb of a story, or a question, follows.
    let tells = |step: &str| step.split_whitespace().nth(1).is_some_and(|w| TELLS.contains(&w.to_lowercase().as_str()));
    if steps.len() < 2 || steps.len() > 12 || steps.iter().any(|s| tells(s)) {
        return false;
    }
    // "Take the timetable file and put it in documents" moves a file, and NEXUS does that without the screen.
    let words = tokens(request);
    if at_home(request, &words) && !steps.iter().any(|s| opens_a_program(s)) {
        return false;
    }
    let moves_a_file = steps.len() == 2
        && words.iter().any(|t| t.is(&["file", "folder"]))
        && steps[0].to_lowercase().starts_with("take ")
        && steps[1].to_lowercase().starts_with("put it in");
    if moves_a_file {
        return false;
    }
    let names = || words.iter().any(|t| t.is(ON_SCREEN) || t.is(&["screen", "cell"]));
    let inside = |step: &&String| {
        let verb = step.split_whitespace().next().unwrap_or("").to_lowercase();
        INSIDE.contains(&verb.as_str()) || MORE.contains(&verb.as_str())
    };
    (names() || took && steps.iter().any(|s| opens_a_program(s))) && steps.iter().filter(inside).any(|s| !known(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_is_cut_at_its_verbs() {
        assert_eq!(split("Nexus, open paint, choose the red colour and draw a circle"), ["open paint", "choose the red colour", "draw a circle"]);
        assert_eq!(split("open notepad and write bread and milk"), ["open notepad", "write bread and milk"]);
        assert!(split("she opened the shop and closed it").is_empty());
    }

    #[test]
    fn a_kitchen_is_no_screen() {
        for talk in [
            "send your mother my love and tell her I am fine",
            "add salt to the soup and stir it well",
            "start the car, check the mirrors and drive slowly",
            "close the shop, lock the gate and bring the keys",
            "open the tap, fill the bucket and close it again",
            "turn left at the temple and then go straight for two minutes",
            "go to the market, buy onions and come back soon",
            "check the oven and take the cake out",
            "delete is a strong word",
            "start with the onions and then add the tomatoes",
            "delete the word impossible from your dictionary",
            "fill the form in blue ink and sign at the bottom",
            "take a photo of the baby and show it to dadi",
            "write your name on the notebook and give it to the teacher",
            "bring the document to the office and sign it there",
            "open an account at the post office and put in a thousand rupees",
        ] {
            assert!(!on_a_screen(talk), "{talk}");
        }
        for task in ["open inkscape and write hello", "put 12 into B4", "type hello", "open report.pdf", "turn on bluetooth", "set the first name to Mia", "text Ann that I am late", "write call the plumber in notepad", "email the document to my teacher", "add milk and rice to my shopping list", "write buy onions in notepad", "move bank.pdf to documents"] {
            assert!(on_a_screen(task), "{task}");
        }
    }

    #[test]
    fn steps_no_command_knows_are_a_task() {
        let nobody = |_: &str| false;
        assert!(several("open inkscape, choose the red colour and draw a circle", true, &nobody));
        assert!(several("sort this table by price and copy the cheapest one into notepad", false, &nobody));
        // one step, talk, and steps NEXUS has commands for
        assert!(!several("open paint", true, &nobody));
        assert!(!several("make tea and write to your mother", false, &nobody));
        for talk in ["set the table and add two more chairs", "take the bus and find a seat near the window", "open your heart and take it easy", "move on and fill your days with good people"] {
            assert!(!several(talk, true, &nobody) && !several(talk, false, &nobody), "{talk}");
        }
        assert!(!several("open chrome and set the volume to 40", true, &|s| s.starts_with("set the volume")));
        assert!(!several("open chrome and play music", true, &nobody));
        assert!(swallowed("open chrome, go to youtube and search for old songs", "chrome, go to youtube and search for old songs"));
        assert!(swallowed("open the browser, log out of facebook and close the tab", "browser, log out of facebook and close the tab"));
        assert!(!swallowed("open chrome and go to youtube", "chrome"), "the command took its own part only");
        for talk in ["open your books, read page ten and then close them", "close your eyes and take a deep breath", "open the door and take the dog out", "close the door and turn the light off"] {
            let taken = talk.split_once(' ').map_or("", |(_, t)| t);
            assert!(!swallowed(talk, taken), "{talk}");
        }
        assert!(!several("press reporters were waiting and take photos were nice of the page", true, &|_| true));
    }
}
