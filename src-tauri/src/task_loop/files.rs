//! Errands about files and folders themselves: "create a folder called Trips on the desktop and move the newest photo
//! from downloads into it". No window is needed for that, and whether it worked can be looked up on the disk.
//!
//! Here the owner's words become a job. What a phrase means on the disk, what is allowed and how it is undone is up to
//! the platform (`task_files.rs`, which goes through the action kernel like every other file command).

use super::sentence::{extension, Token, FOLDERS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    NewFolder,
    Rename,
    Move,
    Copy,
    /// Into the trash, from where it can be taken back.
    Delete,
    /// Only to be found. The loop opens it like everything else.
    Open,
}

/// A file or a folder, as the owner called it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Thing {
    /// "newest photo", "report.pdf". Empty for "it".
    pub name: String,
    /// The whole name was said: nothing that is only called something like it will do.
    pub exact: bool,
    pub is_folder: bool,
    /// "downloads". `None`: nobody said where.
    pub folder: Option<String>,
    /// What it is on the disk, as soon as that is known.
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileJob {
    pub deed: Deed,
    pub what: Thing,
    /// The folder it goes into.
    pub to: Option<Thing>,
    /// `Rename`, `NewFolder`: the new name.
    pub name: String,
}

/// One thing before and after. Neither for something that was only found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileReply {
    /// It ran. The loop looks at the disk itself before it believes it.
    Done(Vec<Moved>),
    /// Several fit. Their names.
    Which(Vec<String>),
    /// The owner has to say yes to this first, for exactly these paths.
    Ask(String, Vec<String>),
    No(String),
}

const NEWEST: &[&str] = &["newest", "latest", "last", "recent"];
/// Words for a kind of file, as `action_kernel::resolve` knows them.
const SORTS: &[&str] = &[
    "pdf", "pdfs", "image", "images", "picture", "pictures", "photo", "photos", "screenshot", "screenshots", "video", "videos", "document", "documents", "spreadsheet", "spreadsheets",
    "presentation", "presentations", "song", "songs", "zip", "zips", "file", "files",
];
const IN: &[&str] = &["in", "on", "from", "inside", "under", "at"];
const INTO: &[&str] = &["to", "into", "in", "onto", "inside"];
const CALLED: &[&str] = &["called", "named", "titled"];
const SMALL: &[&str] = &["the", "my", "a", "an", "this", "that"];

fn text(t: &[Token]) -> String {
    t.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ")
}

fn skip<'a>(mut t: &'a [Token], any: &[&str]) -> &'a [Token] {
    while t.first().is_some_and(|x| x.is(any)) {
        t = &t[1..];
    }
    t
}

/// "my documents folder", "the desktop": a folder everybody has.
fn known(t: &[Token]) -> Option<String> {
    let t = skip(t, SMALL);
    let t = t.strip_suffix(&[Token::word("folder")][..]).unwrap_or(t);
    match t {
        [one] if one.is(FOLDERS) => Some(one.low.clone()),
        _ => None,
    }
}

/// "… from downloads" at the end.
fn place(t: &[Token]) -> (&[Token], Option<String>) {
    for i in (1..t.len()).rev() {
        if t[i].is(IN) {
            if let Some(f) = known(&t[i + 1..]) {
                return (&t[..i], Some(f));
            }
            break;
        }
    }
    (t, None)
}

/// Where "… in the folder Goa" begins.
fn nested(t: &[Token]) -> Option<usize> {
    (1..t.len()).find(|&i| t[i].is(IN) && skip(&t[i + 1..], SMALL).first().is_some_and(|x| x.is(&["folder"])))
}

fn points(t: &[Token]) -> bool {
    matches!(t, [one] if one.is(&["it", "that", "them"])) || matches!(t, [a, b] if a.is(&["that", "the", "this"]) && b.is(&["folder", "file"]))
}

fn name_of(t: &[Token]) -> Option<String> {
    let quoted = t.iter().filter(|x| x.quoted).count();
    // A name has no comma in it, and nobody says one with ten words.
    let plain = !t.is_empty() && t.len() <= 7 && !t[..t.len() - 1].iter().any(|x| x.pause) && !t.iter().any(|x| x.colon);
    if quoted == 1 && t.len() == 1 { Some(t[0].text.clone()) } else { (quoted == 0 && plain).then(|| text(t)) }
}

/// "the newest pdf in downloads", "the file resume.docx on my desktop", "the folder School".
/// `said`: somebody has to have said that it is a file at all.
fn thing(t: &[Token], said: bool) -> Option<Thing> {
    if points(t) {
        return Some(Thing { is_folder: t.last().is_some_and(|x| x.is(&["folder"])), ..Thing::default() });
    }
    let (t, folder) = place(t);
    let t = skip(t, SMALL);
    let named = t.len() > 1 && t[0].is(&["folder"]);
    let is_folder = t.first().is_some_and(|x| x.is(&["folder"])) || t.last().is_some_and(|x| x.is(&["folder"])) && t.len() > 1;
    let kind = is_folder || t.first().is_some_and(|x| x.is(&["file"]));
    let t = if kind && t.first().is_some_and(|x| x.is(&["folder", "file"])) { skip(&t[1..], CALLED) } else { t };
    // "the folder New folder" is called that.
    let t = if is_folder && !named && t.len() > 1 && t.last().is_some_and(|x| x.is(&["folder"])) { &t[..t.len() - 1] } else { t };
    let name = name_of(t)?;
    // "a.txt and b.txt": two
    if t.iter().any(|x| x.is(&["and", "or", "except", "with", "i", "we", "about", "that", "which", "of", "than", "everything", "anything", "nothing"])) {
        return None;
    }
    let exact = t.last().is_some_and(|x| x.quoted || extension(&x.text)) || kind;
    let sort = t.last().is_some_and(|x| x.is(SORTS));
    let newest = t.iter().any(|x| x.is(NEWEST));
    // "the two newest photos", "the task buy milk"
    if newest && t[0].is(&["two", "three", "four", "five", "ten"]) || !t[0].quoted && t[0].is(&["task", "contact", "column", "row", "sheet", "event", "tab", "page", "playlist", "group", "chat", "list"]) {
        return None;
    }
    // "the newest pdf", "all pdfs", "the tax report pdf"
    let all = t.first().is_some_and(|x| x.is(&["all", "every"]));
    if newest && !sort || all && !sort || t.iter().skip(1).any(|x| x.is(&["first", "second", "third", "next", "previous", "oldest", "biggest", "largest", "smallest"])) || t[0].is(&["first", "second", "third", "next", "previous", "oldest", "biggest", "largest", "smallest"]) {
        return None;
    }
    // "the photo": which one, nobody said. With a folder it may be the only one there.
    if (said || folder.is_some()) || exact || (sort && newest) {
        return Some(Thing { name, exact, is_folder, folder, paths: vec![] });
    }
    None
}

/// The folder something goes into: "documents", "it", "the folder Archive on the desktop".
fn into(t: &[Token]) -> Option<Thing> {
    if let Some(f) = known(t) {
        return Some(Thing { name: f.clone(), is_folder: true, folder: Some(f), ..Thing::default() });
    }
    if points(t) {
        return Some(Thing { is_folder: true, ..Thing::default() });
    }
    thing(t, false).filter(|t| t.is_folder)
}

/// What this errand does to files, if it is about files and nothing else. `before`: the errand before it was one too, so
/// "it" means that one. `here`: the folder that was opened just before.
pub(crate) fn read(clause: &[Token], before: bool, here: Option<&str>) -> Option<FileJob> {
    let mut job = plainly(clause, before)?;
    // "open the folder Invoices and open the newest pdf": the newest in there, and that folder has no name of its own here.
    if here.is_some_and(|h| !FOLDERS.contains(&h)) && job.what.folder.is_none() && !job.what.name.is_empty() {
        return None;
    }
    if let (Some(here), None, false) = (here, &job.what.folder, job.what.name.is_empty()) {
        job.what.folder = Some(here.into());
    }
    Some(job)
}

fn plainly(clause: &[Token], before: bool) -> Option<FileJob> {
    let (verb, body) = clause.split_first()?;
    let job = |deed, what: Thing, to, name: String| {
        let back = |t: &Thing| t.name.is_empty() && t.paths.is_empty();
        let to: Option<Thing> = to;
        (before || !(back(&what) && deed != Deed::NewFolder || to.as_ref().is_some_and(back))).then_some(FileJob { deed, what, to, name })
    };
    // "in file explorer" is wherever that stands just now.
    let screen = (1..clause.len()).any(|i| clause[i].is(IN) && skip(&clause[i + 1..], &["the", "file", "windows"]).first().is_some_and(|x| x.is(&["explorer"])));
    match verb.low.as_str() {
        _ if verb.quoted || screen => None,
        "create" | "make" | "add" => {
            let t = skip(body, &["a", "an", "the", "new", "me", "another"]);
            let t = t.strip_prefix(&[Token::word("folder")][..])?;
            // "… on the desktop called Trips"
            let called = t.iter().position(|x| x.is(CALLED));
            let (name, folder) = match called {
                Some(c) if c > 0 => (&t[c + 1..], Some(into(t[..c].split_first().filter(|(a, _)| a.is(IN) || a.is(INTO))?.1)?)),
                _ => {
                    let t = if called == Some(0) { &t[1..] } else { t };
                    let (name, folder) = place(t);
                    match folder {
                        Some(_) if nested(name).is_some() => {
                            let i = nested(name)?;
                            (&name[..i], Some(into(&t[i + 1..])?))
                        }
                        Some(f) => (name, Some(Thing { name: f.clone(), is_folder: true, folder: Some(f), ..Thing::default() })),
                        // "… inside it"
                        // "… inside the folder Goa"
                        None if nested(name).is_some() => {
                            let i = nested(name)?;
                            (&name[..i], Some(into(&t[i + 1..])?))
                        }
                        None if name.len() > 2 && points(&name[name.len() - 1..]) && name[name.len() - 2].is(&["in", "inside"]) => (&name[..name.len() - 2], Some(Thing { is_folder: true, ..Thing::default() })),
                        None => (name, None),
                    }
                }
            };
            if called.is_none() && folder.is_none() && !name.iter().any(|x| x.quoted) || name.iter().any(|x| x.is(&["for", "with"])) {
                return None;
            }
            let folder = folder.unwrap_or(Thing { name: "documents".into(), is_folder: true, folder: Some("documents".into()), ..Thing::default() });
            job(Deed::NewFolder, Thing::default(), Some(folder), name_of(name)?)
        }
        "rename" => {
            let mut to = (1..body.len()).filter(|&i| body[i].is_to());
            let at = to.next().filter(|_| to.next().is_none())?;
            let (name, folder) = place(&body[at + 1..]);
            let mut what = thing(&body[..at], true)?;
            what.folder = what.folder.or(folder);
            job(Deed::Rename, what, None, name_of(name)?)
        }
        // "change the name of scan.pdf in downloads to …"
        "change" => {
            let t = skip(body, &["the"]).strip_prefix(&[Token::word("name")][..]).and_then(|t| t.strip_prefix(&[Token::word("of")][..]))?;
            let named = t.iter().any(|x| extension(&x.text) || x.is(&["file", "folder"]));
            let again: Vec<Token> = std::iter::once(Token::word("rename")).chain(t.iter().cloned()).collect();
            named.then(|| plainly(&again, before)).flatten()
        }
        "move" | "copy" => {
            // "… to the folder Hiring in documents": not at "in".
            let at = (1..body.len()).find(|&i| body[i].is(INTO) && into(&body[i + 1..]).is_some() && thing(&body[..i], false).is_some())?;
            // "copy the total from the budget to the desktop" is no file.
            let what = thing(&body[..at], false)?;
            let deed = if verb.is(&["move"]) { Deed::Move } else { Deed::Copy };
            job(deed, what, into(&body[at + 1..]), String::new())
        }
        "delete" | "remove" => {
            let what = thing(body, false).filter(|t| t.folder.is_some() || t.name.is_empty())?;
            job(Deed::Delete, what, None, String::new())
        }
        // "put the newest pdf from downloads in it"
        "put" => {
            let at = (1..body.len()).find(|&i| body[i].is(INTO) && into(&body[i + 1..]).is_some() && thing(&body[..i], false).is_some())?;
            let what = thing(&body[..at], false).filter(|w| !body[..at].iter().any(|t| t.quoted) && (w.exact || body[0].is(&["all"]) || w.name.split(' ').any(|w| NEWEST.contains(&w.to_lowercase().as_str()))))?;
            job(Deed::Move, what, into(&body[at + 1..]), String::new())
        }
        "open" | "show" => {
            let what = thing(skip(body, &["me", "us"]), false)?;
            let newest = what.name.split(' ').any(|w| NEWEST.contains(&w.to_lowercase().as_str()));
            // "open the folder Photos", "open report.pdf": as before, by its name. Only what has to be looked up is a job.
            (what.name.is_empty() || newest || what.folder.is_some()).then_some(())?;
            job(Deed::Open, what, None, String::new())
        }
        _ => None,
    }
}

impl Thing {
    fn say(&self) -> String {
        if let [one] = self.paths.as_slice() {
            return last(one).to_string();
        }
        if self.name.is_empty() { "it".into() } else { self.name.clone() }
    }
}

/// What a window that shows it is called: the name without its ending. A plain name stays as it is.
pub(crate) fn bare(name: &str) -> &str {
    let path = name.starts_with('/') || name.get(1..3) == Some(":\\") || name.starts_with("\\\\");
    if !path {
        return name;
    }
    let name = last(name);
    name.rsplit_once('.').filter(|(s, e)| !s.is_empty() && e.len() <= 5).map_or(name, |(s, _)| s)
}

/// The name at the end of a path.
pub(crate) fn last(path: &str) -> &str {
    path.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(path)
}

impl FileJob {
    /// What is so when it worked.
    pub(crate) fn describe(&self) -> String {
        let to = self.to.as_ref().map(Thing::say).unwrap_or_default();
        let what = self.what.say();
        match self.deed {
            Deed::NewFolder => format!("the folder {} is in {to}", self.name),
            Deed::Rename => format!("{what} is renamed to {}", self.name),
            Deed::Move => format!("{what} is moved to {to}"),
            Deed::Copy => format!("{what} is copied to {to}"),
            Deed::Delete => format!("{what} is deleted"),
            Deed::Open => format!("{what} is open"),
        }
    }

    /// The step, as the report and a question name it.
    pub(crate) fn step(&self) -> String {
        let to = self.to.as_ref().map(Thing::say).unwrap_or_default();
        let what = self.what.say();
        match self.deed {
            Deed::NewFolder => format!("create the folder {} in {to}", self.name),
            Deed::Rename => format!("rename {what} to {}", self.name),
            Deed::Move => format!("move {what} to {to}"),
            Deed::Copy => format!("copy {what} to {to}"),
            Deed::Delete => format!("delete {what}"),
            Deed::Open => format!("find {what}"),
        }
    }
}
