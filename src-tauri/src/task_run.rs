//! A larger task from a spoken sentence to the line at the end: starts the loop (`task_loop`) on a thread of its own,
//! asks the owner aloud and waits for the answer, and says what came out.
//!
//! - The turn that starts a task ends at once with "On it, sir". A question and the result come later as lines of their
//!   own, so no turn is held open and none is lost.
//! - One task at a time. "Stop", the owner's own mouse or keyboard, and Esc twice each end it.
//! - Off unless the owner turns `largerTasks` on.

use crate::memcore::offer::{self, Offer, Reply};
use crate::unmatched::Unmatched;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a question waits. The offer itself lives longer; a task that hangs on the screen should not.
const WAIT_FOR_OWNER: Duration = Duration::from_secs(90);
/// How long a line waits for the owner's own turn to end before it is said.
const WAIT_FOR_TURN: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_millis(50);

struct Running {
    stop: Arc<AtomicBool>,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
/// Where the answer to the open question goes.
static ANSWER: Mutex<Option<mpsc::Sender<Said>>> = Mutex::new(None);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Said {
    Yes,
    No,
    Words(String),
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn running() -> bool {
    lock(&RUNNING).is_some()
}

/// The owner said stop. False when nothing runs.
pub(crate) fn stop() -> bool {
    lock(&RUNNING).as_ref().map(|r| r.stop.store(true, Ordering::SeqCst)).is_some()
}

/// Holds the one place; gives it back also when the task panics.
struct Place(Arc<AtomicBool>);

impl Place {
    fn take() -> Option<Self> {
        let mut running = lock(&RUNNING);
        if running.is_some() {
            return None;
        }
        let stop = Arc::new(AtomicBool::new(false));
        *running = Some(Running { stop: stop.clone() });
        Some(Self(stop))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        *lock(&RUNNING) = None;
        *lock(&ANSWER) = None;
    }
}

/// What the owner's words mean as an answer to `question`. `None`: not an answer to a yes-or-no question. "Send it" to
/// "Shall I click Send?" is a yes: words of the question count for nothing by themselves. Pure.
fn meant(question: &str, yes_no: bool, reply: Reply, text: &str) -> Option<Said> {
    let bare = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
    match reply {
        Reply::No | Reply::Later => return Some(Said::No),
        Reply::Yes if yes_no => return Some(Said::Yes),
        _ => {}
    }
    if !yes_no {
        return (!text.trim().is_empty()).then(|| Said::Words(text.trim().to_string()));
    }
    const SMALL: &[&str] = &["yes", "yeah", "yep", "no", "nope", "not", "don't", "dont", "never", "stop", "cancel", "skip", "wait"];
    let asked = bare(question);
    let words = bare(text);
    let rest: Vec<String> = words.iter().filter(|w| SMALL.contains(&w.as_str()) || !asked.contains(w)).cloned().collect();
    if rest.len() == words.len() {
        return None;
    }
    // Only words of the question, and perhaps "it": the step said once more, if it begins with the step.
    const FILLER: &[&str] = &["it", "that", "please", "nexus", "sir", "now"];
    if rest.iter().all(|w| FILLER.contains(&w.as_str())) {
        let mut step = asked.iter().skip_while(|w| *w != "i").skip(1);
        let (deed, on) = (step.next(), step.next());
        let first = words.iter().find(|w| !FILLER.contains(&w.as_str()));
        return (first.is_some() && (first == deed || first == on)).then_some(Said::Yes);
    }
    match offer::classify(&rest.join(" ")) {
        Reply::Yes => Some(Said::Yes),
        Reply::No | Reply::Later => Some(Said::No),
        Reply::Other => None,
    }
}

/// The owner said something while the task waits for them. True: it was the answer, and the task has it.
pub(crate) fn answered(asked: &Offer, reply: Reply, text: &str) -> bool {
    let Offer::LargerTask { question, yes_no } = asked else { return false };
    let Some(said) = meant(question, *yes_no, reply, text) else { return false };
    // First the answer, then the question goes: `ask` takes a question without an answer for "the owner went on". The lock
    // is held over both, so that this cannot take away the next question.
    let mut to = lock(&ANSWER);
    let taken = to.take().is_some_and(|to| to.send(said).is_ok());
    offer::clear();
    taken
}

/// Ask with `say`, and wait for the answer. `None`: no answer, or the owner went on to something else.
fn ask(question: &str, yes_no: bool, say: &dyn Fn(&str), halted: &dyn Fn() -> bool, within: Duration) -> Option<Said> {
    let (to, from) = mpsc::channel();
    *lock(&ANSWER) = Some(to);
    let asked = Offer::LargerTask { question: question.to_string(), yes_no };
    offer::set(asked.clone(), true);
    say(question);
    let begun = Instant::now();
    let said = loop {
        match from.recv_timeout(LOOK) {
            Ok(said) => break Some(said),
            Err(mpsc::RecvTimeoutError::Disconnected) => break None,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        // Another question took its place, or the owner gave another command instead.
        if halted() || begun.elapsed() >= within || offer::peek().as_ref() != Some(&asked) {
            break from.try_recv().ok();
        }
    };
    if offer::peek().as_ref() == Some(&asked) {
        offer::clear();
    }
    *lock(&ANSWER) = None;
    said
}

/// What the rest of NEXUS made of a sentence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Heard {
    /// A command took it. That may be only its first part: "open Notepad and write milk" is a program of that name then.
    Command,
    /// It asks for something, and nobody knows how to do it.
    NoCommand,
    Talk,
    /// Something else has its own answer for it, such as "shut the laptop".
    Other,
}

/// `unmatched`: only for a sentence no command took. `nobody_else`: it is no phrase the owner taught NEXUS either.
pub(crate) fn heard(unmatched: Option<&Unmatched>, nobody_else: bool) -> Heard {
    match unmatched {
        None => Heard::Command,
        Some(Unmatched::NotUnderstood) if nobody_else => Heard::NoCommand,
        Some(Unmatched::Talk) => Heard::Talk,
        Some(_) => Heard::Other,
    }
}

/// Whether a sentence is a task for the screen, and one no command does as a whole: its result can be checked, or it has
/// several steps of which at least one is nobody's command. Pure.
pub(crate) fn wants(sentence: &str, heard: Heard) -> bool {
    use crate::task_loop::{errand_in_a_program, on_a_screen, several_errands, several_steps, understands};
    if crate::click_target::tells_a_story(&sentence.to_lowercase()) {
        return false;
    }
    match heard {
        Heard::NoCommand => understands(sentence) && on_a_screen(sentence) || several_steps(sentence, false, &has_a_command),
        // "Open chrome and set the volume to 40": no box called "volume", and every step has a command.
        Heard::Command if crate::task_loop::steps_of(sentence).iter().all(|s| has_a_command(s)) && crate::task_loop::steps_of(sentence).iter().any(|s| of_the_computer(s)) => false,
        // "Start the car, check the mirrors …" has the form of two errands, and nothing of it stands on a screen.
        Heard::Command => several_errands(sentence) && on_a_screen(sentence) || several_steps(sentence, true, &has_a_command) || swallowed(sentence),
        // "Add salt to the soup": no program is called soup.
        Heard::Talk => errand_in_a_program(sentence) && on_a_screen(sentence) || several_steps(sentence, false, &has_a_command),
        Heard::Other => false,
    }
}

/// A command took "chrome, go to youtube and search for songs" for the name of one program, and the steps are not all
/// commands that can simply run one after another.
fn swallowed(sentence: &str) -> bool {
    crate::command_center::swallowed(sentence) && crate::command_center::in_a_row(sentence).is_none()
}

/// The volume and the brightness belong to no program.
fn of_the_computer(step: &str) -> bool {
    step.split_whitespace().any(|w| ["volume", "brightness"].contains(&w.to_lowercase().trim_end_matches([',', '.'])))
}

/// One step of a sentence that a command of NEXUS does by itself, such as "set the volume to 40".
fn has_a_command(step: &str) -> bool {
    crate::intent_parser::parse_deterministic(step).is_some()
}

/// "Open the invoice": the file of that name. One called exactly so, or the only one that has all the words in its name.
/// `Err`: there are several, and nobody said which.
#[cfg(any(windows, test))]
fn document(name: &str, files: &[std::path::PathBuf]) -> Result<Option<std::path::PathBuf>, String> {
    let words = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !["the", "my", "file", "document"].contains(w)).map(String::from).collect::<Vec<_>>();
    let wanted = words(name);
    if wanted.is_empty() {
        return Ok(None);
    }
    let called = |p: &std::path::PathBuf| [p.file_stem(), p.file_name()].into_iter().flatten().any(|n| words(&n.to_string_lossy()) == wanted);
    let has = |p: &std::path::PathBuf| p.file_name().is_some_and(|n| { let n = words(&n.to_string_lossy()); wanted.iter().all(|w| n.contains(w)) });
    let exact: Vec<_> = files.iter().filter(|p| called(p)).collect();
    let fits = if exact.is_empty() { files.iter().filter(|p| has(p)).collect() } else { exact };
    match fits.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some((*one).clone())),
        _ => Err(format!("there are {} files called {name}", fits.len())),
    }
}

#[cfg(windows)]
pub(crate) use on_windows::start;
#[cfg(all(test, windows))]
pub(crate) use on_windows::{costs, open};

#[cfg(windows)]
mod on_windows {
    use super::*;
    use crate::ghost_guard::{StoppedBy, TaskGuard};
    use crate::needs_yes::Cost;
    use crate::orchestrator::{announce, has_active_request};
    use crate::task_loop::{Consent, Halt, Limits, Owner, Question, Risk};
    use tauri::{AppHandle, Manager, Runtime};

    /// Say it when the owner's own turn is over, not into it.
    fn say<R: Runtime>(app: &AppHandle<R>, line: &str) {
        let begun = Instant::now();
        while (has_active_request() || crate::tts::speech_active()) && begun.elapsed() < WAIT_FOR_TURN {
            std::thread::sleep(LOOK);
        }
        announce(app, line);
    }

    struct Aloud<R: Runtime> {
        app: AppHandle<R>,
        guard: Arc<TaskGuard>,
    }

    impl<R: Runtime> Aloud<R> {
        fn ask(&self, question: &str, yes_no: bool, halted: &dyn Fn() -> bool) -> Option<Said> {
            self.guard.asking(true);
            let said = ask(question, yes_no, &|line| say(&self.app, line), halted, WAIT_FOR_OWNER);
            self.guard.asking(false);
            said
        }
    }

    impl<R: Runtime> Owner for Aloud<R> {
        fn confirm(&mut self, question: &Question, halted: &dyn Fn() -> bool) -> Consent {
            match self.ask(&question.spoken(), true, halted) {
                Some(Said::Yes) => Consent::Yes,
                Some(_) => Consent::No,
                None => Consent::Silent,
            }
        }

        fn answer(&mut self, question: &str, halted: &dyn Fn() -> bool) -> Option<String> {
            match self.ask(question, false, halted)? {
                Said::Words(words) => Some(words),
                Said::Yes => Some("yes".into()),
                Said::No => Some("never mind".into()),
            }
        }
    }

    /// A program by its name, or a window that is open, or a document of that name. Never the nearest guess.
    pub(crate) fn open(name: &str) -> Result<(), String> {
        let path = std::path::Path::new(name);
        if path.is_absolute() {
            return if crate::task_files::may_open(path) { open::that(path).map_err(|e| e.to_string()) } else { Err("I don't open that by myself".into()) };
        }
        let program = matches!(crate::app_registry::assess_open_target(name), crate::app_registry::OpenAssessment::Proceed(_));
        if !program && crate::windows_settings::page_for(name).is_none() {
            if let Some(w) = crate::task_desktop::open_windows().into_iter().find(|w| crate::task_loop::names(name, w)) {
                crate::app_registry::focus_window(w.id as isize);
                return Ok(());
            }
            // "open downloads": the folder everybody has, and no program of that name.
            let known = match name.trim().to_lowercase().trim_end_matches(" folder") {
                "downloads" => dirs_next::download_dir(),
                "documents" => dirs_next::document_dir(),
                "desktop" => dirs_next::desktop_dir(),
                "pictures" => dirs_next::picture_dir(),
                "music" => dirs_next::audio_dir(),
                "videos" => dirs_next::video_dir(),
                _ => None,
            };
            if let Some(folder) = known.filter(|f| f.is_dir()) {
                return open::that(folder).map_err(|e| e.to_string());
            }
            let folders: Vec<_> = [dirs_next::document_dir(), dirs_next::desktop_dir(), dirs_next::download_dir()].into_iter().flatten().collect();
            let files: Vec<_> = crate::doc_reader::scan_folders(&folders).into_iter().map(|c| c.path).collect();
            if let Some(file) = document(name, &files)? {
                return open::that(file).map_err(|e| e.to_string());
            }
        }
        crate::command_executor::resolve_and_open_app(name).and_then(|r| if r.success { Ok(()) } else { Err(r.message) })
    }

    pub(crate) fn costs(name: &str) -> Option<Risk> {
        match crate::needs_yes::costs(name)? {
            Cost::Pay => Some(Risk::Pay),
            Cost::Delete => Some(Risk::Delete),
            Cost::Send => Some(Risk::Send),
            Cost::Agree => Some(Risk::Other),
            Cost::End => Some(Risk::PowerOff),
            // Moving and renaming can be undone.
            Cost::Move => None,
        }
    }

    /// Start `sentence`. The line is what NEXUS says right now.
    pub(crate) fn start<R: Runtime>(app: &AppHandle<R>, sentence: String) -> String {
        let mut model = crate::task_model::Thinker::new(app);
        // Without a service only what NEXUS understands by itself.
        if let Some(why) = model.missing.filter(|_| !crate::task_loop::understands(&sentence)) {
            return format!("{why}, sir.");
        }
        let Some(place) = Place::take() else {
            return "I'm still busy with the last one, sir. Say stop to end it.".into();
        };
        crate::needs_yes::get_ready();
        let app = app.clone();
        let started = std::thread::Builder::new().name("larger-task".into()).spawn(move || {
            let stop = place.0.clone();
            let guard = Arc::new(TaskGuard::new());
            let hand = guard.clone();
            let (dir, said) = (app.path().app_data_dir().ok(), sentence.clone());
            let tools = crate::task_desktop::Tools {
                files: Box::new(move |job, sure| match &dir {
                    Some(dir) => crate::task_files::work(dir, &said, job, sure),
                    None => crate::task_loop::FileReply::No("I can't open my data folder".into()),
                }),
                open: Box::new(open),
                costs: Box::new(costs),
                halted: Box::new(move || {
                    if stop.load(Ordering::SeqCst) {
                        return Some(Halt::Said);
                    }
                    hand.stopped().map(|by| match by {
                        StoppedBy::EscTwice => Halt::Said,
                        StoppedBy::Hand => Halt::Hand,
                    })
                }),
            };
            let line = match crate::task_desktop::Screen::new(tools) {
                Err(why) => format!("I can't read the screen, sir: {why}."),
                Ok(mut screen) => {
                    let mut owner = Aloud { app: app.clone(), guard: guard.clone() };
                    let report = crate::task_loop::run(&sentence, Limits::default(), &mut screen, &mut model, &mut owner);
                    // No words of the screen in the log.
                    tracing::info!(
                        "larger task: steps={} rounds={} tokens={}+{} ms={} done={}",
                        report.steps.len(), report.rounds, report.tokens_in, report.tokens_out, report.ms,
                        matches!(report.end, crate::task_loop::End::Done(_))
                    );
                    report.spoken()
                }
            };
            drop(guard);
            drop(place);
            say(&app, &line);
        });
        match started {
            Ok(_) => "On it, sir.".into(),
            Err(e) => format!("I couldn't start that, sir: {e}."),
        }
    }
}

#[cfg(not(windows))]
pub(crate) fn start<R: tauri::Runtime>(_app: &tauri::AppHandle<R>, _sentence: String) -> String {
    "Larger tasks work on Windows only, sir.".into()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const SEND: &str = "Shall I press \"Send\" in Mail to Anna?";

    fn says(text: &str) -> Option<Said> {
        meant(SEND, true, offer::classify(text), text)
    }

    pub(crate) fn taken(said: &str) -> bool {
        let unmatched = crate::intent_parser::parse_deterministic(said).is_none().then(|| crate::unmatched::classify(said));
        let nobody_else = unmatched == Some(Unmatched::NotUnderstood);
        wants(said, heard(unmatched.as_ref(), nobody_else))
    }

    /// The commands NEXUS has keep their sentences, and talk stays talk.
    #[test]
    fn no_known_command_becomes_a_larger_task() {
        let files = [
            include_str!("../tests/fixtures/wordings/wordings.txt"),
            include_str!("../tests/fixtures/wordings/unseen.txt"),
            include_str!("../tests/fixtures/wordings/unseen-2.txt"),
            include_str!("../tests/fixtures/wordings/bulk.txt"),
            include_str!("../tests/fixtures/wordings/mentions.txt"),
        ];
        let wrong: Vec<&str> = files.into_iter().flat_map(crate::wordings::groups).map(|(_, said)| said).filter(|said| taken(said)).collect();
        assert!(wrong.is_empty(), "{} commands are taken away:\n{}", wrong.len(), wrong.join("\n"));
    }

    /// `NEXUS_WORDINGS`: how many of these sentences become a larger task, and which do not.
    #[test]
    #[ignore]
    fn how_many_reach_the_loop() {
        let text = std::fs::read_to_string(std::env::var("NEXUS_WORDINGS").expect("NEXUS_WORDINGS")).expect("file");
        let all: Vec<&str> = crate::wordings::groups(&text).into_iter().map(|(_, said)| said).collect();
        let not: Vec<&str> = all.iter().copied().filter(|said| !taken(said)).collect();
        println!("{} of {} reach the loop. Not:\n{}", all.len() - not.len(), all.len(), not.join("\n"));
    }

    /// Sentences that did the wrong thing or nothing on 2027-01-02.
    #[test]
    fn several_steps_are_not_one_name() {
        for task in [
            "open chrome, go to youtube and search for lata mangeshkar songs",
            "reply to the last mail from Ramesh saying I agree, and then close outlook",
            "find the invoice from airtel in my mail and download it",
            "open the browser, log out of facebook and close the tab",
            "in word, make the heading bold and save the document",
            "open vs code, open the terminal and run the tests",
            "open google maps, search for the nearest petrol pump and start directions",
            "open the task manager and close the program that uses the most memory",
            "open telegram and forward the last message from Dev to Nisha",
        ] {
            // A larger task, or commands NEXUS has, one after another.
            assert!(taken(task) || crate::command_center::in_a_row(task).is_some(), "{task}");
        }
        for other in [
            "put the kettle on and cut some lemon please",
            "copy your sister and she will be angry, then mum will shout",
            "open your books, read page ten and then close them, said the teacher",
            "open chrome and set the volume to 40",
            "open chrome, set the volume to 40 and open notepad",
            "open spotify and play some music",
            "send your mother my love and tell her I am fine",
            "add salt to the soup and stir it well",
            "start the car, check the mirrors and drive slowly",
            "close the shop, lock the gate and bring the keys",
            "turn left at the temple and then go straight for two minutes",
        ] {
            assert!(!taken(other), "{other}");
        }
    }

    #[test]
    fn a_yes_is_a_yes_also_with_the_step_said_again() {
        for yes in ["yes", "Yes, please.", "go ahead", "yes send it", "Send it.", "Nexus, send it"] {
            assert_eq!(says(yes), Some(Said::Yes), "{yes}");
        }
    }

    #[test]
    fn a_no_is_never_a_yes() {
        for no in ["no", "no don't send it", "don't send it", "do not send", "not now", "stop", "never send that", "cancel"] {
            assert_eq!(says(no), Some(Said::No), "{no}");
        }
    }

    #[test]
    fn another_sentence_is_no_answer() {
        for other in ["what time is it", "open chrome", "send it to Ben instead", "Anna", "in", "is that the right mail"] {
            assert_ne!(says(other), Some(Said::Yes), "{other}");
        }
        assert_eq!(says("open chrome"), None);
    }

    #[test]
    fn an_open_question_takes_the_owners_words() {
        let q = "Which Anna, Anna Berg or Anna Vogt?";
        assert_eq!(meant(q, false, offer::classify("Anna Vogt"), "Anna Vogt"), Some(Said::Words("Anna Vogt".into())));
        assert_eq!(meant(q, false, offer::classify("never mind"), "never mind"), Some(Said::No));
    }

    #[test]
    fn a_document_is_opened_by_its_name_and_never_guessed() {
        let files: Vec<std::path::PathBuf> = ["Invoice 2041.pdf", "budget.xlsx", "budget old.xlsx", "notes.txt", "notes.docx"].iter().map(std::path::PathBuf::from).collect();
        let found = |name: &str| document(name, &files).map(|f| f.map(|f| f.to_string_lossy().into_owned()));
        assert_eq!(found("the invoice"), Ok(Some("Invoice 2041.pdf".into())));
        assert_eq!(found("budget"), Ok(Some("budget.xlsx".into())));
        assert_eq!(found("budget old.xlsx"), Ok(Some("budget old.xlsx".into())));
        assert_eq!(found("receipt"), Ok(None));
        assert_eq!(found("the file"), Ok(None));
        assert!(found("notes").is_err());
        assert_eq!(found("notes.txt"), Ok(Some("notes.txt".into())));
    }

    /// The question, the answer and the places are shared by the whole program; one test walks through all of it.
    #[test]
    fn a_question_waits_for_its_answer_and_ends_in_every_case() {
        // The question is the process-wide offer, which other tests set and clear in parallel.
        let _g = offer::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let long = Duration::from_secs(20);
        // answered
        let answers = |text: &'static str| {
            move |_: &str| {
                std::thread::spawn(move || {
                    std::thread::sleep(LOOK);
                    let asked = offer::peek().expect("the question is open");
                    answered(&asked, offer::classify(text), text);
                });
            }
        };
        assert_eq!(ask(SEND, true, &answers("yes"), &|| false, long), Some(Said::Yes));
        assert_eq!(offer::peek(), None, "a second yes finds nothing");
        assert_eq!(ask(SEND, true, &answers("no"), &|| false, long), Some(Said::No));
        // stopped, silent, and dropped for another command
        assert_eq!(ask(SEND, true, &|_| {}, &|| true, long), None);
        assert_eq!(ask(SEND, true, &|_| {}, &|| false, LOOK), None);
        assert_eq!(offer::peek(), None, "a late yes finds nothing");
        assert_eq!(ask(SEND, true, &|_| offer::clear(), &|| false, long), None);
        // One task at a time, and stop reaches it.
        assert!(!stop());
        let place = Place::take().expect("free");
        assert!(running() && Place::take().is_none());
        assert!(stop() && place.0.load(Ordering::SeqCst));
        drop(place);
        assert!(!running());
    }

    /// The answer used to come after the question was taken away. A task that looked in between took the owner's yes for
    /// silence. Seen on Windows on 2027-01-01.
    #[test]
    fn an_answer_is_never_lost_between_two_looks() {
        let _g = offer::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        let asked = Offer::LargerTask { question: SEND.to_string(), yes_no: true };
        for round in 0..2_000 {
            let (to, from) = mpsc::channel();
            *lock(&ANSWER) = Some(to);
            offer::set(asked.clone(), true);
            let owner = std::thread::spawn({
                let asked = asked.clone();
                move || answered(&asked, offer::classify("yes"), "yes")
            });
            while offer::peek().is_some() {
                std::hint::spin_loop();
            }
            assert_eq!(from.try_recv().ok(), Some(Said::Yes), "round {round}: the question is gone, so the answer must be here");
            assert!(owner.join().unwrap());
        }
    }

    #[test]
    fn only_a_request_that_can_be_checked_starts_a_task() {
        assert!(wants("write a mail to anna that says I am late", Heard::NoCommand));
        assert!(!wants("write a mail to anna that says I am late", Heard::Command));
        assert!(!wants("be happy", Heard::NoCommand));
    }
}
