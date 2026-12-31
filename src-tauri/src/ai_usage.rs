//! AI use, one line per request: which service and model, what for, how many tokens or seconds, and how it ended.
//!
//! Numbers and fixed words only: never what was said or answered, a key, a name or an address. `usage_counter` counts
//! requests by kind for the old "Requests" figure and is unchanged; this file adds the detail that a cost needs.
//!
//! **Recording** never waits: [`Call`] is made next to the request and, when it goes out of scope (answered, refused, or
//! dropped because another service was faster), hands one record to a writer thread. If the thread cannot keep up,
//! the record is dropped, not the answer.
//!
//! **Storage**: JSON lines in `ai_usage/000001.jsonl`, `000002.jsonl`, ... A full file is followed by a new one and the
//! oldest is deleted, so the size has a limit that does not depend on the clock. A block of lines is added with a single
//! append that starts and ends with a line break: a half-written line (crash, full disk) spoils only itself, and two
//! programs writing at once cannot mix their lines.
//!
//! **The page** ([`summarize`]) reads the lines one by one and works out the costs from `ai_prices`, so a corrected price
//! also corrects the past.
//!
//! The JSON-lines ledger and the `Totals`/`Summary` shape come from `usage.rs` of github.com/yemcube/bungeejump at commit
//! bec5979 (Apache-2.0, see THIRD_PARTY_NOTICES.md), changed as described above.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::time::Duration;

use chrono::{Datelike, NaiveDate};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai_prices::{self, Price};

const DIR: &str = "ai_usage";
/// 20 MB in all: about 200,000 requests, or two years of 270 a day.
const FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_FILES: usize = 10;
/// Records waiting for the writer; more than this at once are dropped.
const QUEUE: usize = 256;
/// No line NEXUS writes is longer than about 250 bytes.
const MAX_LINE: usize = 4096;
/// 2100-01-01. A later time is a broken line, not a wrong clock.
const MAX_TIME: i64 = 4_102_444_800;
const DAY: i64 = 86_400;

fn is_zero(n: &u64) -> bool {
    *n == 0
}
fn is_false(b: &bool) -> bool {
    !*b
}
fn is_answered(o: &Outcome) -> bool {
    *o == Outcome::Answered
}

// ─── One record ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) enum Outcome {
    #[default]
    #[serde(rename = "ok")]
    Answered,
    /// The service said no (limit reached, wrong key, retired model, ...).
    #[serde(rename = "refused")]
    Refused,
    /// Nothing came back.
    #[serde(rename = "failed")]
    Failed,
    /// NEXUS stopped waiting. The service may have done the work, so it is counted, with estimated tokens.
    #[serde(rename = "stopped")]
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Record<'a> {
    /// Unix seconds.
    t: i64,
    /// Service, model, purpose.
    #[serde(borrow)]
    s: Cow<'a, str>,
    #[serde(borrow)]
    m: Cow<'a, str>,
    #[serde(borrow)]
    p: Cow<'a, str>,
    /// Input tokens, including those read from (`c`) or written to (`w`) the service's cache.
    #[serde(default, skip_serializing_if = "is_zero")]
    i: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    c: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    w: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    o: u64,
    /// Milliseconds of audio.
    #[serde(default, skip_serializing_if = "is_zero")]
    a: u64,
    /// The token counts are estimated.
    #[serde(default, skip_serializing_if = "is_false")]
    e: bool,
    #[serde(default, skip_serializing_if = "is_answered")]
    r: Outcome,
}

/// Token counts as a service reported them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Tokens {
    input: u64,
    cached: u64,
    cache_write: u64,
    output: u64,
}

impl Tokens {
    /// The counts in a reply, or in one piece of a streamed reply. Every service words them differently; all are brought
    /// to "input includes the cached part, output includes the thinking". Pure.
    fn read(v: &Value) -> Option<Self> {
        let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
        let t = if let Some(u) = v.get("usageMetadata") {
            // Gemini (the live call says `responseTokenCount`)
            Tokens {
                input: n(u, "promptTokenCount").saturating_add(n(u, "toolUsePromptTokenCount")),
                cached: n(u, "cachedContentTokenCount"),
                cache_write: 0,
                output: n(u, "candidatesTokenCount").max(n(u, "responseTokenCount")).saturating_add(n(u, "thoughtsTokenCount")),
            }
        } else {
            let u = ["/usage", "/x_groq/usage", "/message/usage"].iter().find_map(|p| v.pointer(p).filter(|u| u.is_object()))?;
            if u.get("prompt_tokens").is_some() {
                // Groq, Cerebras: the prompt count includes the cached part
                Tokens {
                    input: n(u, "prompt_tokens"),
                    cached: u.get("prompt_tokens_details").map_or(0, |d| n(d, "cached_tokens")),
                    cache_write: 0,
                    output: n(u, "completion_tokens"),
                }
            } else {
                // Claude: the three input counts are separate
                let (cached, cache_write) = (n(u, "cache_read_input_tokens"), n(u, "cache_creation_input_tokens"));
                Tokens {
                    input: n(u, "input_tokens").saturating_add(cached).saturating_add(cache_write),
                    cached,
                    cache_write,
                    output: n(u, "output_tokens"),
                }
            }
        };
        (t != Tokens::default()).then_some(t)
    }

    /// A stream repeats its counts as they grow.
    fn grow(&mut self, t: Tokens) {
        self.input = self.input.max(t.input);
        self.cached = self.cached.max(t.cached);
        self.cache_write = self.cache_write.max(t.cache_write);
        self.output = self.output.max(t.output);
    }
}

/// How many bytes of text a reply holds, for the estimate. Pure.
fn reply_len(v: &Value) -> usize {
    let len = |v: &Value| v.as_str().map_or(0, str::len);
    let gemini = v.pointer("/candidates/0/content/parts").and_then(Value::as_array);
    gemini.map_or(0, |parts| parts.iter().map(|p| len(&p["text"])).sum::<usize>())
        + v.pointer("/choices/0/message/content").map_or(0, len)
        + v.get("reply_text").map_or(0, len)
}

/// The usual rule of thumb for English: four letters are one token.
fn estimate(bytes: usize) -> u64 {
    (bytes as u64).div_ceil(4)
}

/// A model name as it may be stored. The name can come from a settings field, so anything that does not look like a
/// model name (a pasted key, a sentence) becomes "other". Pure.
fn model_name(raw: &str) -> &str {
    let raw = raw.trim().trim_start_matches("models/");
    let plain = !raw.is_empty() && raw.len() <= 64 && raw.bytes().all(|b| b.is_ascii_alphanumeric() || b"./:_-".contains(&b));
    let key_like = ["gsk_", "csk-", "sk-", "sk_", "xai-", "AIza"].iter().any(|k| raw.starts_with(k))
        || raw.split(|c: char| !c.is_ascii_alphanumeric()).any(|part| part.len() > 20);
    if plain && !key_like { raw } else { "other" }
}

// ─── Recording ──────────────────────────────────────────────────────────

/// One request to an AI service. Make it next to the request, tell it what comes back; the record is written when it goes
/// out of scope, on every path out of the function. Does nothing before [`init`].
pub(crate) struct Call {
    service: &'static str,
    model: String,
    purpose: &'static str,
    at: i64,
    sent: usize,
    got: usize,
    tokens: Option<Tokens>,
    audio_ms: u64,
    outcome: Outcome,
}

pub(crate) fn call(service: &'static str, model: &str, purpose: &'static str) -> Call {
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs() as i64);
    // Until something is known, the request counts as stopped: a future that is dropped never gets to say more.
    Call { service, model: model_name(model).to_string(), purpose, at, sent: 0, got: 0, tokens: None, audio_ms: 0, outcome: Outcome::Stopped }
}

/// A question to the NEXUS server, which reports neither its model nor its tokens: both sides are estimated.
pub(crate) fn server_call(payload: &Value) -> Call {
    call("worker", "nexus-server", "server").text(payload.to_string().len())
}

impl Call {
    /// How much text goes out, for the estimate when the service sends no counts.
    pub fn text(mut self, bytes: usize) -> Self {
        self.sent = bytes;
        self
    }

    pub fn audio(mut self, ms: u64) -> Self {
        self.audio_ms = ms;
        self
    }

    /// Send the request and note how it went. The answer or error is passed on untouched.
    pub async fn send(&mut self, request: reqwest::RequestBuilder) -> reqwest::Result<reqwest::Response> {
        let answer = request.send().await;
        match &answer {
            Ok(r) => self.status(r.status().as_u16()),
            // it may well have been worked on
            Err(e) if e.is_timeout() && !e.is_connect() => {}
            Err(_) => self.outcome = Outcome::Failed,
        }
        answer
    }

    /// Sound sent or received since the request was made.
    pub fn more_audio(&mut self, ms: u64) {
        self.audio_ms = self.audio_ms.saturating_add(ms);
    }

    /// A web socket could not be opened.
    pub fn socket_error(&mut self, e: &tokio_tungstenite::tungstenite::Error) {
        self.outcome = match e {
            tokio_tungstenite::tungstenite::Error::Http(_) => Outcome::Refused,
            _ => Outcome::Failed,
        };
    }

    /// An answer that is already here, with its counts in `payload` (the live call reports each turn this way).
    pub fn counted(mut self, payload: &str) {
        self.status(200);
        self.piece(payload, None);
    }

    pub fn status(&mut self, http: u16) {
        self.outcome = if (200..300).contains(&http) { Outcome::Answered } else { Outcome::Refused };
    }

    /// The service the user chose gave no answer (an error of `thinker::send`).
    pub fn thinker_error(&mut self, error: &str) {
        match crate::thinker::said_no(error) {
            Some(true) => self.outcome = Outcome::Refused,
            Some(false) => self.outcome = Outcome::Failed,
            None => {} // it may well have been worked on
        }
    }

    /// Take the counts from the whole reply.
    pub fn reply(&mut self, v: &Value) {
        self.got += reply_len(v);
        if let Some(t) = Tokens::read(v) {
            self.tokens.get_or_insert_with(Tokens::default).grow(t);
        }
        // Gemini says which model a moving name ("gemini-flash-lite-latest") stood for
        if let Some(real) = v.get("modelVersion").and_then(Value::as_str) {
            if real != self.model && !ai_prices::rows(self.service, real).is_empty() {
                self.model = model_name(real).to_string();
            }
        }
    }

    /// One piece of a streamed reply: `payload` as it came, `text` the words found in it.
    pub fn piece(&mut self, payload: &str, text: Option<&str>) {
        self.got += text.map_or(0, str::len);
        // cheap test first: most pieces carry no counts
        if payload.contains("\"usage") {
            if let Ok(v) = serde_json::from_str::<Value>(payload) {
                let got = self.got;
                self.reply(&v);
                self.got = got;
            }
        }
    }

    fn record(&mut self) -> Record<'static> {
        let nothing_done = matches!(self.outcome, Outcome::Refused | Outcome::Failed);
        let sound = self.audio_ms > 0;
        let (tokens, estimated) = match self.tokens {
            _ if nothing_done => (Tokens::default(), false),
            Some(t) => (t, false),
            None if sound => (Tokens::default(), false),
            None => (Tokens { input: estimate(self.sent), output: estimate(self.got), ..Tokens::default() }, true),
        };
        Record {
            t: self.at,
            s: self.service.into(),
            m: std::mem::take(&mut self.model).into(),
            p: self.purpose.into(),
            i: tokens.input,
            c: tokens.cached,
            w: tokens.cache_write,
            o: tokens.output,
            a: if nothing_done { 0 } else { self.audio_ms },
            e: estimated,
            r: self.outcome,
        }
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        let writer = WRITER.lock();
        if let Some(w) = writer.as_ref() {
            let _ = w.tx.try_send(Msg::Add(self.record())); // full or gone: the answer matters, not the record
        }
    }
}

// ─── The writer thread ──────────────────────────────────────────────────

enum Msg {
    Add(Record<'static>),
    /// Answer when everything before it is on disk.
    Flush(SyncSender<()>),
    Clear(SyncSender<Result<(), String>>),
}

struct Writer {
    tx: SyncSender<Msg>,
    dir: PathBuf,
}

static WRITER: Mutex<Option<Writer>> = Mutex::new(None);

/// Start recording into `app_data_dir`. Call once at startup.
pub(crate) fn init(app_data_dir: &Path) {
    let store = Store { dir: app_data_dir.join(DIR), file_bytes: FILE_BYTES, max_files: MAX_FILES };
    let (tx, rx) = sync_channel(QUEUE);
    let dir = store.dir.clone();
    let started = std::thread::Builder::new().name("ai-usage".into()).stack_size(256 * 1024).spawn(move || write_loop(&store, &rx));
    match started {
        Ok(_) => *WRITER.lock() = Some(Writer { tx, dir }),
        Err(e) => tracing::warn!("ai_usage: no writer thread, AI use is not recorded: {e}"),
    }
}

fn write_loop(store: &Store, rx: &Receiver<Msg>) {
    let mut lines = String::new();
    let mut warned = false;
    let mut save = |lines: &mut String| {
        if let Err(e) = store.append(lines) {
            if !std::mem::replace(&mut warned, true) {
                tracing::warn!("ai_usage: could not save: {e}");
            }
        }
        lines.clear();
    };
    while let Ok(first) = rx.recv() {
        // take what else is waiting, so a burst is one write
        let mut next = Some(first);
        while let Some(msg) = next {
            match msg {
                Msg::Add(r) => {
                    if let Ok(line) = serde_json::to_string(&r) {
                        lines.push_str(&line);
                        lines.push('\n');
                    }
                }
                Msg::Flush(done) => {
                    save(&mut lines);
                    let _ = done.try_send(());
                }
                Msg::Clear(done) => {
                    lines.clear();
                    let _ = done.try_send(store.clear().map_err(|e| e.to_string()));
                }
            }
            next = rx.try_recv().ok();
        }
        save(&mut lines);
    }
}

fn ask<T>(make: impl FnOnce(SyncSender<T>) -> Msg, wait: Duration) -> Option<T> {
    let tx = WRITER.lock().as_ref()?.tx.clone();
    let (done, answer) = sync_channel(1);
    tx.send(make(done)).ok()?;
    answer.recv_timeout(wait).ok()
}

/// Where the records are, once everything recorded so far is on disk. `None` before [`init`].
pub(crate) fn dir_up_to_date() -> Option<PathBuf> {
    let _ = ask(Msg::Flush, Duration::from_millis(100));
    WRITER.lock().as_ref().map(|w| w.dir.clone())
}

/// Delete every record. An error means that some may still be there.
pub(crate) fn clear() -> Result<(), String> {
    ask(Msg::Clear, Duration::from_secs(5)).unwrap_or_else(|| Err("the records could not be reached".into()))
}

// ─── Files ──────────────────────────────────────────────────────────────

struct Store {
    dir: PathBuf,
    file_bytes: u64,
    max_files: usize,
}

/// The record files in `dir`, oldest first.
fn files(dir: &Path) -> Vec<(u64, PathBuf)> {
    let mut found: Vec<(u64, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let stem = path.file_name()?.to_str()?.strip_suffix(".jsonl")?;
            let all_digits = !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_digit());
            Some((stem.parse().ok().filter(|_| all_digits)?, path))
        })
        .collect();
    found.sort();
    found
}

impl Store {
    /// Add complete lines. One write call, begun and ended with a line break (see the top of the file).
    fn append(&self, lines: &str) -> std::io::Result<()> {
        if lines.is_empty() {
            return Ok(());
        }
        std::fs::create_dir_all(&self.dir)?;
        let mut all = files(&self.dir);
        let last = all.last().map_or(0, |(n, _)| *n);
        let size = all.last().and_then(|(_, p)| p.metadata().ok()).map_or(0, |m| m.len());
        if last == 0 || size + lines.len() as u64 > self.file_bytes {
            // another program may have started the same next file: then both add to it
            let path = self.dir.join(format!("{:06}.jsonl", last + 1));
            all.push((last + 1, path));
        }
        let Some((_, path)) = all.last() else { return Ok(()) };
        let block = format!("\n{lines}");
        std::fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(block.as_bytes())?;
        for (_, old) in all.iter().take(all.len().saturating_sub(self.max_files)) {
            let _ = std::fs::remove_file(old);
        }
        Ok(())
    }

    fn clear(&self) -> std::io::Result<()> {
        for (_, path) in files(&self.dir) {
            match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }
}

// ─── The figures for the page ───────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Totals {
    pub requests: u64,
    pub refused: u64,
    pub failed: u64,
    /// Requests whose token counts or price are estimated.
    pub estimated: u64,
    /// The estimated ones that cost something: `cost_pico` is exact when this is 0.
    pub cost_estimated: u64,
    /// Answered requests whose price is unknown: not part of `cost_pico`.
    pub unpriced: u64,
    pub input: u64,
    pub cached: u64,
    pub output: u64,
    pub audio_ms: u64,
    /// What is paid, in pico-dollars: 0 on a free plan.
    pub cost_pico: u64,
    /// The same at the published prices, as if there were no free plan.
    pub list_pico: u64,
}

impl Totals {
    fn add(&mut self, d: &Totals) {
        let sum = |a: &mut u64, b: u64| *a = a.saturating_add(b);
        sum(&mut self.requests, d.requests);
        sum(&mut self.refused, d.refused);
        sum(&mut self.failed, d.failed);
        sum(&mut self.estimated, d.estimated);
        sum(&mut self.cost_estimated, d.cost_estimated);
        sum(&mut self.unpriced, d.unpriced);
        sum(&mut self.input, d.input);
        sum(&mut self.cached, d.cached);
        sum(&mut self.output, d.output);
        sum(&mut self.audio_ms, d.audio_ms);
        sum(&mut self.cost_pico, d.cost_pico);
        sum(&mut self.list_pico, d.list_pico);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Named {
    pub name: String,
    pub totals: Totals,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ServiceUse {
    pub service: String,
    pub totals: Totals,
    pub models: Vec<Named>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Period {
    pub totals: Totals,
    pub services: Vec<ServiceUse>,
    pub purposes: Vec<Named>,
}

/// How much of a free plan's daily limit is used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct LimitUse {
    pub service: String,
    pub model: String,
    /// "requests", "tokens" or "seconds": the one closest to its limit.
    pub unit: &'static str,
    pub used: u64,
    pub limit: u64,
    /// The service itself said so with its last answer, instead of NEXUS counting the last 24 hours.
    pub reported: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Summary {
    pub today: Period,
    pub month: Period,
    /// The last 30 days, oldest first ("2026-12-28").
    pub days: Vec<Named>,
    /// The last 12 months, oldest first ("2026-12").
    pub months: Vec<Named>,
    pub all: Totals,
    /// Day of the oldest record.
    pub since: Option<String>,
    pub limits: Vec<LimitUse>,
    /// Damaged lines that were skipped.
    pub unreadable: u64,
    /// Requests dated after today (the clock was wrong when they were made).
    pub future: u64,
    pub bytes: u64,
    pub max_bytes: u64,
}

const DAYS: i64 = 30;
const MONTHS: i64 = 12;

fn date(day: i64) -> NaiveDate {
    let from_year_one = i32::try_from(day + 719_163).unwrap_or(0);
    NaiveDate::from_num_days_from_ce_opt(from_year_one).unwrap_or_default()
}

fn month_of(day: i64) -> i64 {
    let d = date(day);
    i64::from(d.year()) * 12 + i64::from(d.month0())
}

/// Turns a time into a local day. Asking the system for the offset is slow and changes twice a year at most, so it is
/// asked for the two ends of each UTC day and, only when they differ, for the exact time.
struct LocalDays<F> {
    offset: F,
    utc_day: i64,
    same_all_day: Option<i64>,
}

impl<F: Fn(i64) -> i64> LocalDays<F> {
    fn new(offset: F) -> Self {
        Self { offset, utc_day: i64::MIN, same_all_day: None }
    }

    fn day(&mut self, t: i64) -> i64 {
        let utc_day = t.div_euclid(DAY);
        if utc_day != self.utc_day {
            let (a, b) = ((self.offset)(utc_day * DAY), (self.offset)(utc_day * DAY + DAY - 1));
            self.utc_day = utc_day;
            self.same_all_day = (a == b).then_some(a);
        }
        (t + self.same_all_day.unwrap_or_else(|| (self.offset)(t))).div_euclid(DAY)
    }
}

/// Seconds east of UTC on this computer at the time `t`.
pub(crate) fn local_offset(t: i64) -> i64 {
    use chrono::{Offset, TimeZone};
    chrono::Local.timestamp_opt(t, 0).single().map_or(0, |d| i64::from(d.offset().fix().local_minus_utc()))
}

/// What is added up for one model.
struct ModelSum {
    service: String,
    model: String,
    rows: Vec<&'static Price>,
    today: Totals,
    month: Totals,
    /// Requests, tokens (cached ones do not count toward Groq's limit) and milliseconds in the last 24 hours.
    last_day: (u64, u64, u64),
}

#[derive(Default)]
struct PurposeSum {
    today: Totals,
    month: Totals,
}

/// Read every record and add it up. `now` is Unix seconds, `offset` the time zone, `paid_since` the services the user
/// pays for although they have a free plan (since when, Unix seconds). Memory stays small: one line at a time.
pub(crate) fn summarize(dir: &Path, now: i64, offset: impl Fn(i64) -> i64, paid_since: &HashMap<String, u64>) -> Summary {
    let mut clock = LocalDays::new(offset);
    let today = clock.day(now);
    let this_month = month_of(today);
    let mut out = Summary { max_bytes: FILE_BYTES * MAX_FILES as u64, ..Summary::default() };
    let mut days = vec![Totals::default(); DAYS as usize];
    let mut months = vec![Totals::default(); MONTHS as usize];
    let mut models: Vec<ModelSum> = Vec::new();
    let mut model_at: HashMap<String, HashMap<String, usize>> = HashMap::new();
    let mut purposes: HashMap<String, PurposeSum> = HashMap::new();
    let mut first_day: Option<i64> = None;
    // the day of the record before: its month and its UTC date text
    let (mut day_seen, mut month_seen) = (today, this_month);
    let (mut utc_seen, mut utc_text) = (i64::MIN, String::new());

    let mut line = Vec::new();
    for (_, path) in files(dir) {
        let Ok(file) = std::fs::File::open(path) else { continue };
        let mut reader = std::io::BufReader::with_capacity(64 * 1024, file);
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(n) => out.bytes += n as u64,
            }
            let text = line.trim_ascii();
            if text.is_empty() {
                continue;
            }
            let record = if text.len() > MAX_LINE { None } else { serde_json::from_slice::<Record>(text).ok() };
            let Some(r) = record.filter(|r| (1..MAX_TIME).contains(&r.t)) else {
                out.unreadable += 1;
                continue;
            };

            let slot = match model_at.get(r.s.as_ref()).and_then(|m| m.get(r.m.as_ref())) {
                Some(slot) => *slot,
                None => {
                    model_at.entry(r.s.to_string()).or_default().insert(r.m.to_string(), models.len());
                    models.push(ModelSum {
                        rows: ai_prices::rows(&r.s, &r.m),
                        service: r.s.to_string(),
                        model: r.m.to_string(),
                        today: Totals::default(),
                        month: Totals::default(),
                        last_day: (0, 0, 0),
                    });
                    models.len() - 1
                }
            };
            let sum = &mut models[slot];

            let utc = r.t.div_euclid(DAY);
            if utc != utc_seen {
                utc_seen = utc;
                utc_text = date(utc).to_string();
            }
            let paid = paid_since.get(r.s.as_ref()).is_some_and(|since| r.t >= *since as i64);
            let one = figures(&r, ai_prices::pick(&sum.rows, &utc_text, r.i), paid);

            let day = clock.day(r.t);
            if day != day_seen {
                day_seen = day;
                month_seen = month_of(day);
            }
            out.all.add(&one);
            out.future += u64::from(day > today);
            first_day = Some(first_day.map_or(day, |d| d.min(day)));
            if let Some(d) = usize::try_from(today - day).ok().and_then(|ago| days.get_mut(ago)) {
                d.add(&one);
            }
            if let Some(m) = usize::try_from(this_month - month_seen).ok().and_then(|ago| months.get_mut(ago)) {
                m.add(&one);
            }
            let (is_today, is_month) = (day == today, month_seen == this_month);
            if is_today || is_month {
                if !purposes.contains_key(r.p.as_ref()) {
                    purposes.insert(r.p.to_string(), PurposeSum::default());
                }
                if let Some(p) = purposes.get_mut(r.p.as_ref()) {
                    if is_today {
                        p.today.add(&one);
                        sum.today.add(&one);
                    }
                    if is_month {
                        p.month.add(&one);
                        sum.month.add(&one);
                    }
                }
            }
            if r.t > now - DAY && r.t <= now && matches!(r.r, Outcome::Answered | Outcome::Stopped) {
                let (requests, tokens, ms) = &mut sum.last_day;
                *requests += 1;
                *tokens = tokens.saturating_add(r.i.saturating_sub(r.c)).saturating_add(r.o);
                *ms = ms.saturating_add(r.a);
            }
        }
        line.shrink_to(MAX_LINE); // a damaged file can hold one huge line
    }

    out.today = period(&models, &purposes, |m| &m.today, |p| &p.today);
    out.month = period(&models, &purposes, |m| &m.month, |p| &p.month);
    out.days = (0..DAYS).rev().map(|ago| Named { name: date(today - ago).to_string(), totals: days[ago as usize].clone() }).collect();
    out.months = (0..MONTHS)
        .rev()
        .map(|ago| {
            let m = this_month - ago;
            Named { name: format!("{:04}-{:02}", m.div_euclid(12), m.rem_euclid(12) + 1), totals: months[ago as usize].clone() }
        })
        .collect();
    out.since = first_day.map(|d| date(d).to_string());
    out.limits = models
        .iter()
        .filter(|m| paid_since.get(&m.service).is_none_or(|since| now < *since as i64))
        .filter_map(limit_use)
        .collect();
    let share = |a: &LimitUse, b: &LimitUse| a.used as u128 * b.limit as u128;
    out.limits.sort_by(|a, b| share(b, a).cmp(&share(a, b)).then_with(|| a.model.cmp(&b.model)));
    out
}

/// One request as totals to add. Pure.
fn figures(r: &Record, price: Option<&Price>, paid: bool) -> Totals {
    let answered = matches!(r.r, Outcome::Answered | Outcome::Stopped);
    let list = price.and_then(|p| p.rates).map(|rates| ai_prices::cost(&rates, r.i, r.c, r.w, r.o, r.a));
    let free = price.is_some_and(|p| p.free) && !paid;
    let cost_pico = if free { 0 } else { list.unwrap_or(0) };
    let estimated = answered && (r.e || price.is_some_and(|p| p.approx));
    Totals {
        requests: 1,
        refused: u64::from(r.r == Outcome::Refused),
        failed: u64::from(r.r == Outcome::Failed),
        estimated: u64::from(estimated),
        cost_estimated: u64::from(estimated && cost_pico > 0),
        unpriced: u64::from(answered && list.is_none() && !free),
        input: r.i,
        cached: r.c,
        output: r.o,
        audio_ms: r.a,
        cost_pico,
        list_pico: list.unwrap_or(0),
    }
}

/// The free limit this model is closest to; `None` when it has none or was not used.
fn limit_use(m: &ModelSum) -> Option<LimitUse> {
    let limit = m.rows.first().filter(|p| p.free)?.limit;
    let (requests, tokens, ms) = m.last_day;
    [("requests", requests, limit.requests), ("tokens", tokens, limit.tokens), ("seconds", ms.div_ceil(1000), limit.audio_secs)]
        .into_iter()
        .filter(|(_, _, limit)| *limit > 0 && requests > 0)
        // the first one wins a tie
        .reduce(|a, b| if b.1 as u128 * a.2 as u128 > a.1 as u128 * b.2 as u128 { b } else { a })
        .map(|(unit, used, limit)| LimitUse { service: m.service.clone(), model: m.model.clone(), unit, used, limit, reported: false })
}

/// The breakdown for today or this month, the most expensive first, then the most used.
fn period(
    models: &[ModelSum],
    purposes: &HashMap<String, PurposeSum>,
    of_model: impl Fn(&ModelSum) -> &Totals,
    of_purpose: impl Fn(&PurposeSum) -> &Totals,
) -> Period {
    let first = |a: &Totals, b: &Totals| (b.cost_pico, b.list_pico, b.requests).cmp(&(a.cost_pico, a.list_pico, a.requests));
    let named = |name: &str, totals: &Totals| Named { name: name.to_string(), totals: totals.clone() };
    let mut out = Period::default();
    for m in models.iter().filter(|m| of_model(m).requests > 0) {
        let t = of_model(m);
        out.totals.add(t);
        let at = out.services.iter().position(|s| s.service == m.service).unwrap_or_else(|| {
            out.services.push(ServiceUse { service: m.service.clone(), ..ServiceUse::default() });
            out.services.len() - 1
        });
        out.services[at].totals.add(t);
        out.services[at].models.push(named(&m.model, t));
    }
    for s in &mut out.services {
        s.models.sort_by(|a, b| first(&a.totals, &b.totals).then_with(|| a.name.cmp(&b.name)));
    }
    out.services.sort_by(|a, b| first(&a.totals, &b.totals).then_with(|| a.service.cmp(&b.service)));
    out.purposes = purposes.iter().filter(|(_, p)| of_purpose(p).requests > 0).map(|(name, p)| named(name, of_purpose(p))).collect();
    out.purposes.sort_by(|a, b| first(&a.totals, &b.totals).then_with(|| a.name.cmp(&b.name)));
    out
}

#[cfg(test)]
#[path = "ai_usage_tests.rs"]
pub(crate) mod tests;
