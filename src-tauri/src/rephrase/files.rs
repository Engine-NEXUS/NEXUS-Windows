//! Files and folders: which words are the name, which the folder, and what is to be done, whatever the word order. Every
//! other word of the sentence has to be one that says nothing else, or it is no request. Pure.

use super::shape;

const FOLDERS: &[&str] = &["downloads", "documents", "pictures", "photos", "videos", "music", "desktop", "download", "document"];

/// The folder as the file commands know it.
pub(super) fn folder(name: &str) -> Option<&'static str> {
    FOLDERS.iter().copied().find(|f| *f == name).map(|f| match f {
        "download" => "downloads",
        "document" => "documents",
        "photos" => "pictures",
        _ => f,
    })
}

const MARK: &[&str] = &["file", "files", "document", "documents", "doc", "pdf", "spreadsheet", "presentation", "ppt", "docx"];
/// Things that are kept as files: no need to say "file".
const PAPERS: &[&str] = &["resume", "cv", "biodata", "marksheet", "marksheets", "aadhaar", "aadhar", "passport", "invoice", "invoices", "payslip", "certificate", "certificates", "transcript", "syllabus", "thesis", "dissertation"];
const PAPER_PAIRS: &[(&str, &str)] = &[("salary", "slip"), ("offer", "letter"), ("rent", "agreement"), ("bank", "statement"), ("cover", "letter"), ("pan", "card"), ("hall", "ticket"), ("admit", "card"), ("project", "report"), ("lease", "agreement"), ("tax", "return")];

const COPY: &[&str] = &["copy", "copied", "duplicate", "back", "backup"];
const RENAME: &[&str] = &["rename", "renamed", "name", "named", "call", "called", "title", "titled", "relabel", "retitle", "naam", "names"];
const DELETE: &[&str] = &["delete", "deleted", "remove", "removed", "erase", "erased", "trash", "bin", "rid", "throw", "discard", "dump", "wipe", "uda", "hatao", "hata", "gone", "dustbin", "destroy", "trashed", "binned", "mita", "scrap"];
const MOVE: &[&str] = &["move", "moved", "shift", "shifted", "transfer", "transferred", "relocate", "drag", "drop", "cut", "send", "take", "bring", "daalo", "daal", "dalo", "dal", "rakho", "rakh", "place", "store", "put", "keep", "belongs", "should", "chuck", "stick", "save", "want", "need", "get", "location", "push", "change", "dump", "file", "toss"];
const FIND: &[&str] = &["find", "search", "look", "looking", "searching", "where", "locate", "hunt", "trace", "track", "dig", "fetch", "dhundo", "dhoondo", "dhund", "kahan", "kidhar", "which", "lost", "open", "show", "see", "get", "pull", "bring", "have", "is", "give", "kholo", "khol", "dikhao", "view", "finding", "need", "want", "check", "reach", "misplaced", "display"];
const CREATE: &[&str] = &["create", "make", "add", "set", "start", "want", "need", "give", "build", "generate", "put", "banao", "bana", "new", "open", "have", "get"];
const ALONG: &[&str] = &[
    "the", "my", "this", "that", "a", "an", "one", "of", "for", "on", "in", "into", "inside", "onto", "to", "from", "at", "over", "up", "out", "down", "as", "with", "and", "then", "also", "just", "now", "please", "it", "its", "be", "is", "me", "us", "i", "you", "we", "can", "could", "should", "must", "will", "would", "like", "let", "has",
    "have", "go", "goes", "going", "do", "not", "no", "need", "want", "any", "more", "longer", "anymore", "make", "made", "give", "given", "get", "am", "did", "cannot", "help", "tell", "if", "there", "see", "around", "under", "laptop", "computer", "pc", "system", "machine", "folder", "folders", "directory", "ko", "ka", "ki", "ke", "mein", "me",
    "main", "pe", "par", "se", "karo", "kar", "do", "kardo", "karna", "karke", "badal", "hai", "mera", "meri", "mere", "ek", "naya", "new", "side", "here", "recycle", "paste", "pasted", "move", "put", "keep", "take", "instead", "again", "somewhere", "saved", "save", "kept", "keep", "stored", "called", "named", "name", "same", "within", "using", "old", "useless",
    "location", "place", "set", "update", "switch", "change", "called", "sir", "so", "find", "search", "by", "check", "first", "quickly", "way", "right", "says", "said", "located", "sitting", "lying", "path", "exact", "stored", "are", "was", "were", "excel", "word", "sheet", "photo", "some", "mujhe", "chahiye", "wala", "kahin",
];
/// "I deleted the resume file", "who moved my file", "never", "why": nothing to do.
const TOLD: &[&str] = &[
    "who", "why", "when", "he", "she", "they", "said", "says", "yesterday", "already", "never", "was", "were", "got", "about", "after", "before", "because", "while", "how", "what", "if", "or", "but", "someone", "told", "his", "her", "their", "every", "everything", "all", "does", "has", "had", "been", "than", "by", "will", "undo", "itself", "restore", "recover",
];

struct Said<'a> {
    w: Vec<&'a str>,
    /// Words that are none of ours, as (first, behind the last).
    names: Vec<(usize, usize)>,
}

impl Said<'_> {
    fn has(&self, l: &[&str]) -> bool {
        self.w.iter().any(|x| l.contains(x))
    }
    fn next_to(&self, a: &str, b: &str) -> bool {
        self.w.windows(2).any(|p| p[0] == a && p[1] == b)
    }
    fn name(&self, i: usize) -> Option<String> {
        let (a, b) = *self.names.get(i)?;
        (b - a <= 4).then(|| self.w[a..b].join(" "))
    }
}

/// Is word `i` one of ours, or (part of) a name? A name may hold any word where the sentence says "called ..." or "to ...".
fn ours(w: &[&str], i: usize) -> bool {
    let x = w[i];
    let lists: [&[&str]; 9] = [MARK, FOLDERS, COPY, RENAME, DELETE, MOVE, FIND, CREATE, ALONG];
    lists.iter().any(|l| l.contains(&x))
}

pub(super) fn known(t: &str) -> Option<String> {
    let t = t.replace("'s ", " ");
    let w: Vec<&str> = t.split(' ').collect();
    if w.len() < 2 || w.len() > 18 {
        return None;
    }
    let paper = w.iter().any(|x| PAPERS.contains(x)) || w.windows(2).any(|p| PAPER_PAIRS.contains(&(p[0], p[1])));
    let marked = w.iter().any(|x| MARK.contains(x) && *x != "documents");
    let says_folder = w.iter().any(|x| matches!(*x, "folder" | "folders" | "directory"));
    let place = w.iter().any(|x| FOLDERS.contains(x) || matches!(*x, "laptop" | "computer" | "pc" | "system"));
    if !(marked || paper || says_folder || place) {
        return None;
    }
    let mut names: Vec<(usize, usize)> = Vec::new();
    for i in 0..w.len() {
        // "diwali photos", "wedding videos" are names, "the budget file in photos" is a place
        let whole = i > 0 && matches!(w[i], "photos" | "pictures" | "videos" | "music") && names.last().is_some_and(|n| n.1 == i) && !matches!(w.get(i + 1), Some(&("folder" | "directory" | "mein" | "me" | "main" | "pe" | "par" | "se")));
        if !ours(&w, i) || whole {
            match names.last_mut() {
                Some(n) if n.1 == i => n.1 += 1,
                _ => names.push((i, i + 1)),
            }
        }
    }
    let s = Said { w, names };
    if s.names.iter().any(|(a, b)| s.w[*a..*b].iter().any(|x| TOLD.contains(x))) {
        return None;
    }
    if says_folder && !marked && !paper {
        if let Some(k) = new_folder(&s) {
            return Some(k);
        }
    }
    if s.names.is_empty() {
        return open_folder(&s);
    }
    let named = |x: &str| super::is_app(x) || matches!(x, "explorer" | "manager" | "it");
    if !(marked || paper || place && s.names.len() == 1) || s.name(0).is_some_and(|n| named(&n)) || s.has(&["window", "app"]) {
        return None;
    }
    let (to, from) = folders(&s);
    renamed(&s, marked).or_else(|| one_file(&s, marked || paper, to, from))
}

/// The folder it goes to, and the one it is in now.
fn folders(s: &Said) -> (Option<&'static str>, Option<&'static str>) {
    let (mut to, mut from) = (None, None);
    for (i, x) in s.w.iter().enumerate() {
        let Some(f) = folder(x) else { continue };
        // "the budget document", "documents folder": only a place after "in", "to", or before "mein"
        let lead = s.w[..i].iter().rev().find(|x| !matches!(**x, "the" | "my" | "this" | "of" | "folder" | "directory"));
        let behind = s.w[i + 1..].iter().find(|x| !matches!(**x, "folder" | "directory" | "ke" | "side"));
        match (lead, behind) {
            (Some(&"from"), _) | (_, Some(&"se")) => from = Some(f),
            (Some(&("to" | "in" | "into" | "inside" | "on" | "onto" | "at" | "under" | "within" | "search")), _) => to = Some(f),
            (_, Some(&("mein" | "me" | "main" | "pe" | "par" | "ko"))) => to = Some(f),
            // "budget file documents mein"
            _ if *x != "document" && *x != "documents" && i > 0 => to = to.or(Some(f)),
            _ => {}
        }
    }
    (to, from)
}

fn new_folder(s: &Said) -> Option<String> {
    let new = s.has(&["new", "naya", "called", "named", "name", "naam", "ek", "a", "one"]);
    let asks = s.has(&["create", "make", "build", "generate", "banao", "bana"]) || new && (s.has(CREATE) || s.w[0] == "a");
    if !asks || s.names.len() != 1 || s.has(DELETE) || s.has(&["did", "made", "not", "if", "there", "where", "is", "from", "find", "search", "excel", "move", "copy"]) && !s.has(&["if possible"]) {
        return None;
    }
    let at = folders(s).0.map(|f| format!(" in {f}")).unwrap_or_default();
    let name = s.name(0)?;
    Some(format!("create a folder called {name}{}", if at == " in desktop" { " on desktop" } else { &at }))
}

/// "take me to my downloads", "documents folder please": no other word, and a folder.
fn open_folder(s: &Said) -> Option<String> {
    let mut it = s.w.iter().filter_map(|x| folder(x));
    let f = it.next()?;
    let says_folder = s.has(&["folder", "folders", "directory"]);
    // "open music", "show my pictures" may be the app
    let clear = says_folder || f == "downloads" || s.w.contains(&"documents");
    let verb = s.has(&["open", "show", "see", "go", "take", "get", "view", "look", "check", "bring", "pull", "kholo", "khol", "dikhao", "display", "need", "want", "switch"]);
    let only: &[&str] = &[
        "open", "show", "see", "go", "take", "get", "view", "look", "check", "bring", "pull", "kholo", "khol", "dikhao", "display", "need", "want", "switch", "the", "my", "me", "to", "in", "into", "up", "folder", "folders", "directory", "be", "should", "a", "have", "called", "named", "i", "let", "inside", "at", "of", "us", "karo", "kar", "do", "kardo", "please",
        "now", "just", "is", "ko", "it", "out", "over", "for", "can", "could", "you", "would", "like", "on", "laptop", "computer", "pc", "must",
    ];
    let small = s.w.iter().all(|x| only.contains(x) || FOLDERS.contains(x));
    // "is my downloads folder open" asks
    (clear && small && it.next().is_none() && (verb || says_folder && s.w.len() <= 3) && s.w[0] != "is" && !s.next_to("i", "have")).then(|| format!("open {f} folder"))
}

fn renamed(s: &Said, marked: bool) -> Option<String> {
    let (old, new) = (s.name(0)?, s.name(1)?);
    let into_folder = folders(s).0.is_some();
    let order = s.has(&["rename", "relabel", "retitle"]) || s.has(RENAME) && s.has(&["change", "give", "call", "name", "set", "make", "update", "switch", "want", "need", "should", "let", "karo", "badal", "do", "put", "get", "have"]) && !s.next_to("find", "the") || s.has(&["save"]) && s.has(&["as"]) || s.has(&["change"]) && s.has(&["to"]);
    let asks = s.has(&["where", "which", "search", "open", "did"]) || s.w[0] == "is" || s.has(DELETE) || s.has(&["copy", "move"]);
    (s.names.len() == 2 && order && !asks && !into_folder && marked && !s.next_to("i", "renamed")).then(|| format!("rename the {old} file to {new}"))
}

fn one_file(s: &Said, is_file: bool, to: Option<&str>, from: Option<&str>) -> Option<String> {
    if s.names.len() != 1 {
        return None;
    }
    let name = s.name(0).filter(|n| !matches!(n.as_str(), "file" | "files" | "document" | "folder"))?;
    let wished = s.has(&["want", "need", "should", "must", "have", "get", "let", "can", "be", "has"]);
    // "i deleted the budget file", "the budget file is copied"
    let done = s.w.iter().any(|x| !matches!(*x, "called" | "named" | "put" | "cut" | "open" | "saved" | "stored") && shape::from_done(x).is_some());
    if s.w[0] == "did" && s.has(&["you", "we", "they"]) || s.has(&["which"]) && s.has(&["need", "want", "should"]) || s.next_to("get", "back") && !s.has(COPY) || s.has(&["back"]) && done {
        return None;
    }
    if done && !wished || s.w[0] == "do" && s.has(&["not"]) || s.next_to("do", "not") && !s.has(&["it"]) || s.next_to("i", "have") && done {
        return None;
    }
    let asks = s.w[0] == "is" || s.w[0] == "did" || s.w[0] == "do" || s.has(&["where", "which", "kahan", "kidhar"]) || s.next_to("if", "there");
    let seeks = s.has(&["find", "search", "look", "looking", "searching", "locate", "dhundo", "dhoondo", "dhund", "hunt", "trace", "track", "finding", "fetch", "dig"]);
    let at = |f: Option<&str>| f.map(|f| format!(" from {f}")).unwrap_or_default();
    let binned = s.next_to("recycle", "bin") || s.has(&["trash", "bin", "dustbin"]);
    if s.has(DELETE) && !asks && is_file {
        // a file is thrown away, not "in the trash"
        let order = binned && s.has(MOVE) || !binned || matches!(s.w[0], "trash" | "bin" | "please") || s.has(&["throw", "delete"]);
        let hopes = s.has(&["is", "gone"]) && !s.has(&["it", "should", "want", "need", "can"]);
        return (order && !hopes && !(s.has(&["found", "in"]) && binned && !s.has(MOVE) && !s.has(&["throw", "delete"]))).then(|| format!("delete the {name} file{}", at(from.or(to))));
    }
    if s.has(&["copy", "copied", "duplicate", "backup"]) || s.next_to("back", "up") {
        return to.filter(|_| !asks && !seeks).map(|to| format!("copy the {name} file{} to {to}", at(from)));
    }
    let moves = s.has(&["move", "moved", "shift", "shifted", "transfer", "transferred", "relocate", "drag", "drop", "cut", "send", "place", "store", "put", "keep", "belongs", "daalo", "daal", "dalo", "dal", "rakho", "rakh", "chuck", "stick", "toss", "push"]);
    if let Some(to) = to.filter(|_| !asks && !seeks) {
        // "i want the budget file in documents" is to have it there; "open the budget file in documents" is not
        let there = s.has(&["want", "need", "should", "take", "bring", "get", "save", "change"]) && !s.has(&["open", "see", "show", "view", "check", "is", "from", "cannot"]);
        if (is_file && (moves || there) || s.has(&["move", "shift", "transfer"])) && !s.next_to("i", "put") && !s.next_to("i", "keep") {
            return Some(format!("move the {name} file{} to {to}", at(from)));
        }
    }
    // "show me the invoice without downloading it": the rest of the sentence is no part of a name
    if moves && to.is_none() && !asks && !seeks || s.has(&["without"]) {
        return None;
    }
    let finds = asks || seeks || s.next_to("i", "cannot") || s.has(&["lost", "misplaced"]) || is_file && s.has(&["open", "show", "see", "kholo", "khol", "dikhao", "view", "pull", "bring", "get", "display", "give"]);
    let here = s.has(&["laptop", "computer", "pc", "system", "machine"]) || to.is_some() || from.is_some();
    // "is the budget document good": a question about where, or whether there is one
    let about_place = s.w[0] != "is" || s.next_to("is", "there") || to.is_some();
    let weak = s.w[0] == "do" && !s.next_to("do", "i") && !s.next_to("do", "we");
    (finds && (is_file || here && (seeks || s.has(&["where"]))) && about_place && !weak).then(|| match to.or(from) {
        Some(f) => format!("find {name} in {f}"),
        None => format!("find file {name}"),
    })
}

#[cfg(test)]
mod tests {
    use super::known;

    #[test]
    fn a_file_command_in_any_word_order() {
        for (said, want) in [
            ("take my budget file and move it to documents", "move the budget file to documents"),
            ("budget file ko documents mein daal do", "move the budget file to documents"),
            ("move the budget file from desktop to documents", "move the budget file from desktop to documents"),
            ("put a copy of the budget file on the desktop", "copy the budget file to desktop"),
            ("the offer letter file should be renamed to notes", "rename the offer letter file to notes"),
            ("budget file ka naam notes karo", "rename the budget file to notes"),
            ("the budget file is useless delete it", "delete the budget file"),
            ("throw the budget file in the recycle bin", "delete the budget file"),
            ("where did i save my resume", "find file resume"),
            ("which folder is the budget file in", "find file budget"),
            ("search downloads for the budget file", "find budget in downloads"),
            ("take me to my downloads", "open downloads folder"),
            ("on the desktop make a new folder called projects", "create a folder called projects on desktop"),
        ] {
            assert_eq!(known(said).as_deref(), Some(want), "{said}");
        }
        for none in ["i deleted the budget file", "who moved the budget file", "the budget file is in documents", "do not delete the budget file", "my resume is good", "i put the budget file in documents", "the budget file is in the trash"] {
            assert_eq!(known(none), None, "{none}");
        }
    }
}
