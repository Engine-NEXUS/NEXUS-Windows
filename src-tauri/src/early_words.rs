//! Read a command while it is being spoken, so that the words are (almost) there when the turn ends. The engine gets a
//! piece every 0.4 s and keeps what it worked out; in the first pause it only has the rest to do. A whole built-in
//! command also ends a turn that would have waited longer.
//!
//! Copied from Opensky (`saadkamal/opensky` at `f52d97f`, `app/speech.js`: `hear`, `decide`, `discardTranscript`, and
//! `app/complete.js`; MIT, Copyright (c) 2026 Saad Kamal and Opensky contributors; see THIRD_PARTY_NOTICES.md). Modified
//! by NEXUS: translated to Rust for its 80 ms chunks, one worker thread, and "complete" asks NEXUS's own command parser.
//!
//! Only the engine on this computer reads early: never the cloud, so it costs none of the day's requests. Nothing is
//! carried out here, and nothing waits in the audio callback.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::time::Duration;

use once_cell::sync::{Lazy, OnceCell};
use parking_lot::Mutex;

use crate::intent_parser::ParsedIntent;

/// Silent 80 ms chunks before the reading starts.
const START: u32 = 2;
/// A pause for thought must not make a slow computer read the same words again and again. It was 2: someone who speaks
/// word by word had every command read only after the end, on top of the longer pause such a turn waits for (306).
const ATTEMPTS: u32 = 5;
/// The longest recording of a command: 10 s. It was 6 s, and what was longer was read from its start after the end (306).
const LONGEST: usize = 10 * 16_000;
/// New samples before the next piece goes to the engine: 0.4 s.
const PIECE: usize = 6_400;

enum Job {
    /// Speech goes on: the samples from `at` on.
    Piece { session: u64, at: usize, samples: Vec<f32> },
    /// A pause: the whole recording so far.
    Read { session: u64, pause: u64, samples: Vec<f32> },
}

#[derive(Debug, Clone, PartialEq)]
struct Reading {
    pause: u64,
    /// Samples of the recording that were read.
    read: usize,
    /// Samples in the finished recording, known once the turn ended in this pause.
    recorded: Option<usize>,
    /// `None` while it is being read; `Err` when it could not be.
    text: Option<Result<String, ()>>,
    complete: bool,
}

struct Turn {
    session: u64,
    attempts: u32,
    /// Samples handed over as pieces since the start or the last reading.
    sent: usize,
    /// The reading of the current pause.
    reading: Option<Reading>,
}

static TURN: Lazy<Mutex<Turn>> = Lazy::new(|| Mutex::new(Turn { session: 0, attempts: 0, sent: 0, reading: None }));
static PAUSES: AtomicU64 = AtomicU64::new(1);
static TX: OnceCell<SyncSender<Job>> = OnceCell::new();
/// A piece is with the engine: the next one waits, so a slow computer gets fewer and larger pieces.
static PIECE_BUSY: AtomicBool = AtomicBool::new(false);

/// Whether to start reading in this chunk. Pure.
fn should_read(silence: u32, attempts: u32, samples: usize, already: bool) -> bool {
    silence == START && attempts < ATTEMPTS && samples <= LONGEST && !already
}

/// Once per chunk of a normal command. Returns the silence after which the turn ends: `limit`, or `shortest` when a whole
/// command was read. Never blocks.
pub(crate) fn poll(session: u64, silence: u32, limit: u32, shortest: u32, buffer: &Mutex<Vec<f32>>) -> u32 {
    let Some(tx) = TX.get() else { return limit };
    let Some(mut turn) = TURN.try_lock() else { return limit };
    if turn.session != session {
        *turn = Turn { session, attempts: 0, sent: 0, reading: None };
    }
    if silence == 0 {
        if turn.reading.take().is_some() {
            turn.sent = 0; // the speaker went on: what was read is only a part, and the engine starts again
        }
        if turn.attempts < ATTEMPTS && !PIECE_BUSY.load(SeqCst) {
            let at = turn.sent;
            let samples = {
                let b = buffer.lock();
                if b.len() > LONGEST || b.len() < at + PIECE { return limit }
                b[at..].to_vec()
            };
            let sent = at + samples.len();
            PIECE_BUSY.store(true, SeqCst);
            if tx.try_send(Job::Piece { session, at, samples }).is_ok() {
                turn.sent = sent;
            } else {
                PIECE_BUSY.store(false, SeqCst);
            }
        }
        return limit;
    }
    if should_read(silence, turn.attempts, 0, turn.reading.is_some()) {
        let samples = buffer.lock().clone();
        if should_read(silence, turn.attempts, samples.len(), false) {
            let (pause, read) = (PAUSES.fetch_add(1, SeqCst), samples.len());
            if tx.try_send(Job::Read { session, pause, samples }).is_ok() {
                turn.attempts += 1;
                turn.reading = Some(Reading { pause, read, recorded: None, text: None, complete: false });
            }
        }
    }
    if turn.reading.as_ref().is_some_and(|r| r.complete) { limit.min(shortest) } else { limit }
}

/// The turn ended with this recording: the reading of its last pause belongs to it.
pub(crate) fn ended(session: u64, recorded: usize) {
    let mut turn = TURN.lock();
    if turn.session == session {
        if let Some(r) = turn.reading.as_mut() {
            r.recorded = Some(recorded);
        }
    }
}

/// The words read early for exactly this recording, waiting for them when the engine is still at it.
pub(crate) async fn words(session: u64, recorded: usize) -> Option<String> {
    let mine = |t: &Turn| t.reading.clone().filter(|r| t.session == session && r.recorded == Some(recorded));
    let pause = mine(&TURN.lock())?.pause;
    let started = std::time::Instant::now();
    loop {
        let now = mine(&TURN.lock()).filter(|r| r.pause == pause)?;
        match now.text {
            Some(Ok(text)) if !text.trim().is_empty() => {
                tracing::info!(
                    "early-words: ready {} ms after the turn ended ({} of {recorded} samples read)",
                    started.elapsed().as_millis(),
                    now.read
                );
                return Some(text);
            }
            // Nothing read, or it failed: the whole recording gets its normal try.
            Some(_) => return None,
            None if started.elapsed() > Duration::from_secs(4) => return None,
            None => tokio::time::sleep(Duration::from_millis(8)).await,
        }
    }
}

fn pcm(samples: &[f32]) -> Vec<i16> {
    samples.iter().map(|&s| (s * 32767.0).clamp(-32768.0, 32767.0) as i16).collect()
}

fn wanted(pause: u64) -> bool {
    TURN.lock().reading.as_ref().is_some_and(|r| r.pause == pause)
}

/// `NEXUS_NO_EARLY_WORDS=1` turns it off, to measure what it saves.
pub(crate) fn start<R: tauri::Runtime>(app: tauri::AppHandle<R>) {
    if std::env::var_os("NEXUS_NO_EARLY_WORDS").is_some() {
        return;
    }
    let (tx, rx) = sync_channel::<Job>(3);
    let worker = std::thread::Builder::new().name("early-words".into()).spawn(move || {
        // Whether this turn is read by the engine on this computer: asked once a turn.
        let mut local = (0u64, false);
        // How much of which turn the engine has.
        let mut has = (0u64, 0usize);
        while let Ok(job) = rx.recv() {
            let (Job::Piece { session, .. } | Job::Read { session, .. }) = &job;
            if local.0 != *session {
                local = (*session, crate::stt::reads_locally(&app));
            }
            let (session, pause, samples) = match job {
                Job::Piece { session, at, samples } => {
                    if local.1 && (at == 0 || has == (session, at)) {
                        let sent = tauri::async_runtime::block_on(crate::stt::listen(session, at, &pcm(&samples), false));
                        has = if sent.is_ok() { (session, at + samples.len()) } else { (0, 0) };
                    }
                    PIECE_BUSY.store(false, SeqCst);
                    continue;
                }
                Job::Read { session, pause, samples } => (session, pause, samples),
            };
            let at = if has.0 == session && has.1 <= samples.len() { has.1 } else { 0 };
            has = (0, 0); // a reading ends the engine's turn
            if !wanted(pause) {
                continue;
            }
            let samples = pcm(&samples);
            let read = if !local.1 {
                Err(())
            } else if !crate::stt::worth_reading(&samples) {
                Ok(String::new())
            } else {
                tauri::async_runtime::block_on(async {
                    match crate::stt::listen(session, at, &samples[at..], true).await {
                        Ok(text) => Ok(text),
                        Err(e) => {
                            tracing::info!("early-words: {e}; reading the whole recording");
                            crate::stt::read_early(&samples).await.map_err(|_| ())
                        }
                    }
                })
            };
            let complete = read.as_ref().is_ok_and(|t| complete(t));
            if let Some(r) = TURN.lock().reading.as_mut().filter(|r| r.pause == pause) {
                r.text = Some(read);
                r.complete = complete;
            }
        }
    });
    if worker.is_ok() {
        let _ = TX.set(tx);
    }
}

/// Are these words a whole built-in command, so that no longer pause is needed? This only decides how long to wait; it
/// never runs anything. What can go on ("search for ...", "click ...", "remind me ...") waits, and so does everything for
/// the AI.
fn complete(text: &str) -> bool {
    match crate::intent_parser::parse_deterministic(text).map(|r| r.intent) {
        Some(ParsedIntent::OpenApp { target }) => crate::app_registry::lookup_strict(&target).is_some(),
        Some(ParsedIntent::Greeting { .. } | ParsedIntent::NeedMoreInfo { .. } | ParsedIntent::StartDictation) | None => false,
        Some(ParsedIntent::NluResult { intent, slots, .. })
            if [crate::desktop_keys::LABEL, crate::laptop::LABEL, crate::window_actions::LABEL, "system_minimize_window", "system_maximize_window"]
                .contains(&intent.as_str())
                || (intent == crate::screen_numbers::LABEL && slots["act"] != "click")
                || (intent == crate::screen_point::LABEL && slots["act"] == "clear") =>
        {
            true
        }
        Some(_) => !takes_more(text),
    }
}

/// Can this command go on? It is read again with a word behind it that nobody says: when that word becomes part of the
/// command (a name, a text, a song), the speaker may still be in the middle of it. The same for a number at the end
/// ("remind me at five" ... "thirty").
fn takes_more(text: &str) -> bool {
    const NOBODY_SAYS: &str = "zorblax";
    let said = text.trim().trim_end_matches(['.', '!', '?', ',']);
    let last = said.rsplit(' ').next().unwrap_or("").to_lowercase();
    const NUMBERS: &str = " one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety hundred and ";
    if last.chars().any(|c| c.is_ascii_digit()) || NUMBERS.contains(&format!(" {last} ")) {
        return true;
    }
    ["", "in ", "to ", "for ", "about "].iter().any(|link| {
        crate::intent_parser::parse_deterministic(&format!("{said} {link}{NOBODY_SAYS}"))
            .is_some_and(|r| format!("{:?}", r.intent).to_lowercase().contains(NOBODY_SAYS))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_commands_are_told_from_the_start_of_one() {
        for t in ["show desktop", "volume up", "Close everything.", "minimize the window", "show numbers", "put this in the top right corner"] {
            assert!(complete(t), "{t}");
        }
        for t in ["click", "click the second", "search for", "remind me to", "type hello", "send a message to", "what is the", "tell me about france", "open the", "play kesariya", "play kesariya on spotify in", "remind me to call mom", "set an alarm for seven", ""] {
            assert!(!complete(t), "{t}");
        }
    }

    #[test]
    fn a_pause_is_read_once_and_only_a_few_times_in_a_turn() {
        assert!(should_read(2, 0, 16_000, false));
        assert!(!should_read(1, 0, 16_000, false));
        assert!(!should_read(3, 0, 16_000, false));
        assert!(should_read(2, 4, 16_000, false), "speaking word by word");
        assert!(!should_read(2, 5, 16_000, false));
        assert!(!should_read(2, 0, LONGEST + 1, false));
        assert!(!should_read(2, 0, 16_000, true));
    }

    /// One test, because the turn is process-wide.
    #[test]
    fn words_belong_to_the_pause_they_were_read_in() {
        let (tx, rx) = sync_channel(3);
        TX.set(tx).unwrap();
        let buffer = Mutex::new(vec![0.1f32; 16_000]);
        let read = |text: &str, whole: bool| {
            let pause = loop {
                match rx.try_recv().unwrap() {
                    Job::Read { pause, .. } => break pause,
                    Job::Piece { .. } => PIECE_BUSY.store(false, SeqCst),
                }
            };
            let mut t = TURN.lock();
            let r = t.reading.as_mut().filter(|r| r.pause == pause).unwrap();
            r.text = Some(Ok(text.into()));
            r.complete = whole;
        };
        let words = |s, n| tauri::async_runtime::block_on(words(s, n));

        // A whole command shortens the patient wait, and its words are used.
        assert_eq!(poll(7, 1, 10, 5, &buffer), 10);
        assert_eq!(poll(7, 2, 10, 5, &buffer), 10);
        read("show desktop", true);
        assert_eq!(poll(7, 3, 10, 5, &buffer), 5);
        ended(7, 20_000);
        assert_eq!(words(7, 20_000).as_deref(), Some("show desktop"));
        assert_eq!(words(7, 30_000), None, "another recording (joined with an earlier one)");
        assert_eq!(words(8, 20_000), None, "another turn");

        // The speaker goes on: the first half is forgotten.
        poll(9, 2, 5, 5, &buffer);
        read("open", false);
        assert_eq!(poll(9, 0, 5, 5, &buffer), 5);
        ended(9, 20_000);
        assert_eq!(words(9, 20_000), None);

        // Nothing heard: the normal reading of the whole recording decides.
        poll(9, 2, 5, 5, &buffer);
        read(" ", false);
        ended(9, 20_000);
        assert_eq!(words(9, 20_000), None);

        // While someone speaks the engine gets each sample once, one piece at a time.
        while rx.try_recv().is_ok() {}
        PIECE_BUSY.store(false, SeqCst);
        let piece = || match rx.try_recv() {
            Ok(Job::Piece { session, at, samples }) => Some((session, at, samples.len())),
            _ => None,
        };
        poll(11, 0, 5, 5, &buffer);
        assert_eq!(piece(), Some((11, 0, 16_000)));
        buffer.lock().resize(30_000, 0.1);
        poll(11, 0, 5, 5, &buffer);
        assert_eq!(piece(), None, "the engine is still at the first one");
        PIECE_BUSY.store(false, SeqCst);
        poll(11, 0, 5, 5, &buffer);
        assert_eq!(piece(), Some((11, 16_000, 14_000)));
        PIECE_BUSY.store(false, SeqCst);
        buffer.lock().resize(31_000, 0.1);
        poll(11, 0, 5, 5, &buffer);
        assert_eq!(piece(), None, "too little to be worth it");
        // A pause is read; after it the engine starts again from the first sample.
        poll(11, 2, 5, 5, &buffer);
        assert!(matches!(rx.try_recv(), Ok(Job::Read { session: 11, .. })));
        poll(11, 0, 5, 5, &buffer);
        assert_eq!(piece(), Some((11, 0, 31_000)));
        PIECE_BUSY.store(false, SeqCst);
        buffer.lock().resize(LONGEST + 1, 0.1);
        poll(11, 0, 5, 5, &buffer);
        assert_eq!(piece(), None, "no short command");
    }
}
