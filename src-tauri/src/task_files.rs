//! Files and folders for larger tasks (`task_loop::FileJob`): which one a phrase means, and the work itself through the
//! action kernel. So the same rules hold as for "move the pdfs to documents": only folders the owner allowed, nothing is
//! written over, deleting goes into NEXUS's own trash after a yes, and "undo that" takes it back.
//!
//! Without a folder it is looked for where people keep things (`PLACES`). What fits twice is asked, never guessed.

use crate::action_kernel::files::{self, Ctx, Request};
use crate::action_kernel::policy::Decision;
use crate::action_kernel::resolve::{self, Candidate, Resolved};
use crate::action_kernel::{Origin, Outcome, Tool};
use crate::task_loop::{Deed, FileJob, FileReply, Moved, Thing};
use std::path::{Path, PathBuf};

const PLACES: &[&str] = &["downloads", "desktop", "documents"];
/// What may be opened because it is the newest one. No program, no script and no file with macros.
const SAFE: &[&str] = &[
    "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "csv", "xls", "xlsx", "ods", "ppt", "pptx", "odp", "jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "tiff", "mp4", "mkv", "mov", "avi",
    "webm", "wmv", "mp3", "wav", "flac", "m4a", "aac", "ogg",
];

/// May this be opened by its path? A folder, or a file that only shows something.
pub(crate) fn may_open(path: &Path) -> bool {
    path.is_absolute() && (path.is_dir() || path.is_file() && path.extension().is_some_and(|e| SAFE.contains(&e.to_string_lossy().to_lowercase().as_str())))
}

pub(crate) fn there(path: &str) -> Option<bool> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Some(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(false),
        Err(_) => None,
    }
}

/// Do it, with the rules and the journal in `dir`. `said`: the owner's sentence, for the journal.
pub(crate) fn work(dir: &Path, said: &str, job: &FileJob, sure: bool) -> FileReply {
    use crate::action_kernel::policy;
    let policy = policy::load(dir);
    if !policy.enabled {
        return FileReply::No("file commands are switched off in the Command Hub".into());
    }
    let env = policy::PolicyEnv::detect(dir);
    let roots = policy::effective_roots(&policy);
    let ctx = Ctx { dir, policy: &policy, env: &env, roots: &roots, now: chrono::Utc::now().timestamp(), phrase: said, origin: Origin::UserVoice };
    let folder = |name: &str| resolve::resolve_folder(name, &policy, &roots);
    work_in(&ctx, &folder, job, sure)
}

fn plain(why: &str) -> String {
    why.replace(", sir", "").trim_end_matches('.').to_string()
}

fn work_in(ctx: &Ctx, folder: &dyn Fn(&str) -> Option<PathBuf>, job: &FileJob, sure: bool) -> FileReply {
    let sources = if job.deed == Deed::NewFolder { vec![] } else {
        match find(&job.what, folder) {
            Ok(all) => all,
            Err(reply) => return reply,
        }
    };
    let whole = |p: &Path| p.to_string_lossy().to_string();
    if job.deed == Deed::Open {
        return match sources.as_slice() {
            [one] if may_open(one) => FileReply::Done(vec![Moved { from: None, to: Some(whole(one)) }]),
            [one] => FileReply::No(format!("{} is a program or something else I don't open by myself", name_of(one))),
            _ => FileReply::No("I can only open one file at a time".into()),
        };
    }
    let dest_dir = match &job.to {
        None => None,
        Some(to) => match find(to, folder) {
            Ok(all) if all.len() == 1 && all[0].is_dir() => Some(all[0].clone()),
            Ok(_) => return FileReply::No("I don't know which folder it goes into".into()),
            Err(FileReply::Which(names)) => return FileReply::No(format!("more than one folder is called {}: {}", to.name, names.join(", "))),
            Err(reply) => return reply,
        },
    };
    let mut new_name = (!job.name.is_empty()).then(|| job.name.clone());
    if let (Deed::Rename, [one], Some(name)) = (job.deed, sources.as_slice(), &mut new_name) {
        // "rename resume.docx to letter": it stays a Word file.
        if let (false, Some(e)) = (one.is_dir() || name.contains('.'), one.extension()) {
            *name = format!("{name}.{}", e.to_string_lossy());
        }
    } else if job.deed == Deed::Rename {
        return FileReply::No("I can only rename one thing at a time".into());
    }
    let tool = match job.deed {
        Deed::NewFolder => Tool::CreateFolder,
        Deed::Rename => Tool::Rename,
        Deed::Move => Tool::Move,
        Deed::Copy => Tool::Copy,
        Deed::Delete => Tool::Delete,
        Deed::Open => Tool::Find,
    };
    let plan = match files::plan(ctx, &Request { tool, sources: sources.clone(), dest_dir, new_name }) {
        Ok(p) => p,
        Err(r) => return FileReply::No(plain(&r.spoken)),
    };
    match &plan.verdict.decision {
        Decision::Deny(why) => return FileReply::No(plain(why)),
        Decision::Ask(_) if !sure => return FileReply::Ask(question(job, &sources), sources.iter().map(|p| whole(p)).collect()),
        // Deleting is asked about even where a rule of the owner allows it: a whole task runs without anybody watching.
        Decision::Allow if !sure && tool == Tool::Delete => return FileReply::Ask(question(job, &sources), sources.iter().map(|p| whole(p)).collect()),
        _ => {}
    }
    let receipt = files::execute(ctx, &plan, sure);
    if receipt.outcome != Outcome::Verified {
        return FileReply::No(plain(&receipt.spoken));
    }
    let from: Vec<Option<String>> = sources.iter().map(|p| Some(whole(p))).collect();
    let to: Vec<Option<String>> = plan.dests().iter().map(|p| Some(whole(p))).collect();
    let n = from.len().max(to.len());
    FileReply::Done((0..n).map(|i| Moved { from: from.get(i).cloned().flatten(), to: to.get(i).cloned().flatten() }).collect())
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// "delete old.txt from Downloads": with the real names, so the owner hears what goes.
fn question(job: &FileJob, sources: &[PathBuf]) -> String {
    let names: Vec<String> = sources.iter().take(4).map(|p| name_of(p)).collect();
    let more = if sources.len() > names.len() { format!(" and {} more", sources.len() - names.len()) } else { String::new() };
    let of = sources.first().and_then(|p| p.parent()).map(name_of).unwrap_or_default();
    let list = format!("{}{more}", names.join(", "));
    match job.deed {
        Deed::Rename => format!("rename {list} to {}", job.name),
        Deed::NewFolder => format!("create the folder {}", job.name),
        Deed::Move | Deed::Copy => format!("{} {list} from {of}", if job.deed == Deed::Move { "move" } else { "copy" }),
        Deed::Delete => format!("delete {list} from {of}"),
        Deed::Open => format!("open {list}"),
    }
}

/// What a phrase means on the disk. `Err`: nothing, or more than one.
fn find(t: &Thing, folder: &dyn Fn(&str) -> Option<PathBuf>) -> Result<Vec<PathBuf>, FileReply> {
    if !t.paths.is_empty() {
        return Ok(t.paths.iter().map(PathBuf::from).collect());
    }
    // "documents": the folder itself
    if t.is_folder && t.folder.as_deref() == Some(t.name.as_str()) {
        return folder(&t.name).map(|f| vec![f]).ok_or_else(|| FileReply::No(format!("I don't know a folder called {} that I may use", t.name)));
    }
    let places: Vec<PathBuf> = match &t.folder {
        Some(f) => vec![folder(f).ok_or_else(|| FileReply::No(format!("I don't know a folder called {f} that I may use")))?],
        None => PLACES.iter().filter_map(|f| folder(f)).collect(),
    };
    let here = || t.folder.as_ref().map_or("Downloads, Desktop or Documents".to_string(), |f| f.clone());
    let mut all: Vec<Candidate> = places.iter().flat_map(|p| resolve::list_folder(p)).filter(|c| !t.is_folder || c.is_dir).collect();
    all.sort_by(|a, b| b.modified.cmp(&a.modified));
    let wanted = t.name.to_lowercase();
    let stem = |c: &Candidate| c.name.to_lowercase().rsplit_once('.').filter(|_| !c.is_dir).map_or(c.name.to_lowercase(), |(s, _)| s.to_string());
    let mut hits: Vec<&Candidate> = all.iter().filter(|c| c.name.to_lowercase() == wanted).collect();
    if hits.is_empty() {
        hits = all.iter().filter(|c| stem(c) == wanted).collect();
    }
    if hits.is_empty() && !t.exact {
        let mut q = resolve::parse_object(&t.name);
        q.dirs_only |= t.is_folder;
        // Nothing but "the file": no name at all.
        if q.exts.is_empty() && q.tokens.is_empty() && q.name_prefix.is_none() && !q.dirs_only {
            return Err(FileReply::No(format!("\"{}\" does not say which file", t.name)));
        }
        if q.newest {
            hits = all.iter().filter(|c| resolve::matches_query(c, &q) && (q.dirs_only || !c.is_dir)).take(1).collect();
        } else if q.plural {
            let [place] = places.as_slice() else { return Err(FileReply::No(format!("say in which folder {} are", t.name))) };
            return match resolve::resolve(place, &q) {
                Resolved::Found(c) if !c.iter().any(|c| c.is_dir) => Ok(c.into_iter().map(|c| c.path).collect()),
                Resolved::None => Err(FileReply::No(format!("there are no {} in {}", t.name, here()))),
                _ => Err(FileReply::No(format!("\"{}\" is too much at once", t.name))),
            };
        } else {
            hits = all.iter().filter(|c| resolve::matches_query(c, &q)).collect();
        }
    }
    match hits.as_slice() {
        [] => Err(FileReply::No(format!("I found no {} in {}", t.name, here()))),
        [one] => Ok(vec![one.path.clone()]),
        more if more.iter().skip(1).any(|c| c.name == more[0].name) => {
            Err(FileReply::No(format!("there is more than one {}; say in which folder", more[0].name)))
        }
        more => Err(FileReply::Which(more.iter().take(resolve::AMBIGUOUS_NAMES).map(|c| c.name.clone()).collect())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_kernel::paths::test_dir;
    use crate::action_kernel::policy::test_env;
    use crate::task_loop::read_file_job;
    use std::time::{Duration, SystemTime};

    struct Disk {
        home: PathBuf,
        env: crate::action_kernel::policy::PolicyEnv,
        policy: crate::action_kernel::policy::Policy,
        roots: Vec<PathBuf>,
    }

    impl Disk {
        fn new(name: &str) -> Self {
            let root = test_dir(name);
            let (env, policy, _) = test_env(&root);
            let home = env.home.clone();
            let roots: Vec<PathBuf> = ["Downloads", "Desktop", "Documents", "Pictures"].iter().map(|f| {
                std::fs::create_dir_all(home.join(f)).unwrap();
                crate::action_kernel::paths::canonical(&home.join(f)).unwrap()
            }).collect();
            Self { home, env, policy, roots }
        }

        fn put(&self, path: &str, age: u64) {
            let p = self.home.join(path);
            std::fs::write(&p, path).unwrap();
            std::fs::OpenOptions::new().write(true).open(&p).unwrap().set_modified(SystemTime::now() - Duration::from_secs(age)).unwrap();
        }

        fn there(&self, path: &str) -> bool {
            self.home.join(path).exists()
        }

        /// The sentence, read and done. `sure`: the owner says yes when asked.
        fn run(&self, said: &str, sure: bool) -> FileReply {
            let job = read_file_job(said).unwrap_or_else(|| panic!("not understood: {said}"));
            self.job(&job, sure)
        }

        fn job(&self, job: &FileJob, sure: bool) -> FileReply {
            let dir = self.home.parent().unwrap().join("nexusdata");
            let ctx = Ctx { dir: &dir, policy: &self.policy, env: &self.env, roots: &self.roots, now: 1, phrase: "test", origin: Origin::UserVoice };
            let roots = self.roots.clone();
            let folder = move |name: &str| roots.iter().find(|r| name_of(r).eq_ignore_ascii_case(name)).cloned();
            work_in(&ctx, &folder, job, sure)
        }
    }

    #[test]
    fn folders_are_made_and_files_moved_copied_and_renamed() {
        let d = Disk::new("task_files_a");
        d.put("Downloads/old.jpg", 500);
        d.put("Downloads/beach.jpg", 5);
        d.put("Downloads/report.pdf", 50);
        d.put("Downloads/report old.pdf", 60);
        d.put("Documents/budget.xlsx", 50);
        d.put("Desktop/resume.docx", 50);
        assert!(matches!(d.run("create a folder called Goa Trip on the desktop", false), FileReply::Done(m) if m.len() == 1));
        assert!(d.there("Desktop/Goa Trip"));
        // the newest, and the exact name before one that only contains it
        assert!(matches!(d.run("move the newest photo from downloads to pictures", false), FileReply::Done(_)));
        assert!(d.there("Pictures/beach.jpg") && !d.there("Downloads/beach.jpg") && d.there("Downloads/old.jpg"));
        assert!(matches!(d.run("move report.pdf from downloads to the desktop", false), FileReply::Done(_)));
        assert!(d.there("Desktop/report.pdf") && d.there("Downloads/report old.pdf"));
        assert!(matches!(d.run("copy budget.xlsx from documents to the desktop", false), FileReply::Done(_)));
        assert!(d.there("Desktop/budget.xlsx") && d.there("Documents/budget.xlsx"));
        // the ending stays, the capitals of the new name too
        assert!(matches!(d.run("rename the file resume.docx on my desktop to Letter Kavya", false), FileReply::Done(_)));
        assert!(d.there("Desktop/Letter Kavya.docx") && !d.there("Desktop/resume.docx"));
        assert!(matches!(d.run("rename the folder Goa Trip on the desktop to Goa", false), FileReply::Done(_)));
        assert!(d.there("Desktop/Goa"));
        assert!(matches!(d.run("move report old.pdf to the folder Goa on the desktop", false), FileReply::Done(_)));
        assert!(d.there("Desktop/Goa/report old.pdf"));
    }

    #[test]
    fn nothing_is_guessed_written_over_or_deleted_without_a_yes() {
        let d = Disk::new("task_files_b");
        d.put("Downloads/bill may.pdf", 50);
        d.put("Downloads/bill june.pdf", 50);
        d.put("Downloads/setup.exe", 1);
        d.put("Downloads/notes.txt", 9);
        d.put("Desktop/notes.txt", 9);
        assert!(matches!(d.run("open the bill pdf in downloads", false), FileReply::Which(n) if n.len() == 2));
        assert!(matches!(d.run("move gone.pdf from downloads to the desktop", false), FileReply::No(_)));
        assert!(matches!(d.run("open setup.exe in downloads", false), FileReply::No(_)));
        // both places have one of that name
        assert!(matches!(d.run("move notes.txt to documents", false), FileReply::No(_)));
        assert!(matches!(d.run("rename bill may.pdf in downloads to bill june.pdf", false), FileReply::No(_)));
        assert!(d.there("Downloads/bill may.pdf"));
        // a name that leaves the folder
        assert!(matches!(d.run("rename bill may.pdf in downloads to \"..\\\\..\\\\x.pdf\"", false), FileReply::No(_)));
        let FileReply::Ask(q, paths) = d.run("delete bill may.pdf from downloads", false) else { panic!("no question") };
        assert!(q.contains("bill may.pdf") && paths.len() == 1 && d.there("Downloads/bill may.pdf"));
        assert!(matches!(d.run("delete bill may.pdf from downloads", true), FileReply::Done(_)));
        assert!(!d.there("Downloads/bill may.pdf") && d.there("Downloads/bill june.pdf"));
    }

    #[test]
    fn the_newest_document_is_found_and_no_program() {
        let d = Disk::new("task_files_c");
        d.put("Downloads/a.pdf", 50);
        d.put("Desktop/b.pdf", 5);
        d.put("Downloads/c.pdf", 500);
        let FileReply::Done(m) = d.run("open the newest pdf", false) else { panic!() };
        assert!(m[0].to.as_deref().is_some_and(|p| p.ends_with("b.pdf")) && there(m[0].to.as_deref().unwrap()) == Some(true));
        for said in ["open my latest pdf", "open the newest pdf file", "open the most recent pdf"] {
            assert!(matches!(d.run(said, false), FileReply::Done(m) if m[0].to.as_deref().is_some_and(|p| p.ends_with("b.pdf"))), "{said}");
        }
        let FileReply::Done(m) = d.run("open the latest pdf in downloads", false) else { panic!() };
        assert!(m[0].to.as_deref().is_some_and(|p| p.ends_with("a.pdf")));
        assert!(!may_open(Path::new("relative.pdf")));
    }

    #[test]
    fn many_at_once_only_from_one_folder() {
        let d = Disk::new("task_files_d");
        d.put("Downloads/a.pdf", 50);
        d.put("Downloads/b.pdf", 5);
        d.put("Downloads/c.txt", 500);
        assert!(read_file_job("move all pdfs to documents").is_none());
        assert!(matches!(d.run("move all pdfs from downloads to documents", false), FileReply::Done(m) if m.len() == 2));
        assert!(d.there("Documents/a.pdf") && d.there("Documents/b.pdf") && d.there("Downloads/c.txt"));
    }
}
