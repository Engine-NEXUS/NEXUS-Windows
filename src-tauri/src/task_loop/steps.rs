//! Several steps in one sentence, whether or not their result can be proven from the screen: "open Paint, choose the
//! red colour and draw a circle". The loop does them and then asks the owner to check, instead of claiming "done".
//!
//! Without this such a sentence went to the program opener, which looked for an app called "Paint, choose the red …".

use super::sentence::{tokens, Token, LINKS, POLITE, VERBS};

/// Verbs that work inside a window. The rest of `VERBS` opens, closes, plays or asks, and NEXUS has commands for those.
const INSIDE: &[&str] = &[
    "write", "type", "put", "enter", "paste", "copy", "take", "set", "change", "fill", "tick", "untick", "check", "uncheck", "add", "save", "rename",
    "move", "make", "select", "choose", "turn", "enable", "disable", "delete", "remove", "search", "click", "press", "draft", "note", "scroll",
];
/// The same, for words the checks have no rule for.
const MORE: &[&str] = &["sort", "rotate", "draw", "multiply", "divide", "calculate", "work", "load", "crop", "resize", "highlight", "replace", "insert", "filter", "attach", "undo", "fix"];

/// What stands on a screen. A sentence must name one of these, or a program NEXUS was told to open: "make tea and write to
/// your mother" is talk. "Table" and "window" are not here, because every
/// house has them.
const ON_SCREEN: &[&str] = &[
    "app", "browser", "calculator", "cell", "chat", "column", "contacts", "chrome", "doc", "document", "downloads", "draft", "edge", "email", "excel",
    "file", "folder", "form", "browser", "photos", "slides", "cells", "columns", "files", "pages", "tabs", "link", "button", "toolbar", "desktop", "website", "clipboard", "heading", "invoice", "inbox", "mail", "notepad", "notes", "page", "paint", "paragraph", "pdf", "photo", "powerpoint",
    "row", "rows", "screen", "settings", "sheet", "site", "slide", "spreadsheet", "tab", "text", "video", "whatsapp", "word", "zoom",
];

/// Words that tell a story: "she opened the file and then …" never begins with a verb, but "press reporters were …" does.
const TELLS: &[&str] = &["was", "were", "is", "are", "has", "had", "became", "takes", "took", "i", "he", "she", "they", "we", "who", "why", "how", "when"];

fn deed(t: &Token) -> bool {
    t.is(VERBS) || t.is(MORE)
}

/// The steps, each beginning with its verb. Empty when the sentence does not begin with one.
pub(crate) fn split(request: &str) -> Vec<String> {
    let all = tokens(request);
    let from = all.iter().take_while(|t| t.is(POLITE)).count();
    let all = &all[from.min(all.len())..];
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
    words.len() > 1 && words[0].is(&["open", "launch", "start"]) && !words[1].is(&["your", "his", "her", "our", "their", "a", "an", "the"])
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
        assert!(!several("press reporters were waiting and take photos were nice of the page", true, &|_| true));
    }
}
