//! Tests for `ai_usage`. The totals are compared with [`slow`], a second calculation that shares no code with
//! `summarize`: it reads whole files, uses calendar dates as text, its own price list and exact fractions.

use super::*;
use std::collections::BTreeMap;

fn store(dir: &Path) -> Store {
    Store { dir: dir.to_path_buf(), file_bytes: FILE_BYTES, max_files: MAX_FILES }
}

fn at(text: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(text).unwrap().timestamp()
}

fn record(t: i64, s: &'static str, m: &'static str) -> Record<'static> {
    Record { t, s: s.into(), m: m.into(), p: "answer".into(), i: 0, c: 0, w: 0, o: 0, a: 0, e: false, r: Outcome::Answered }
}

fn line(r: &Record) -> String {
    serde_json::to_string(r).unwrap() + "\n"
}

fn no_plan() -> HashMap<String, u64> {
    HashMap::new()
}

const INDIA: i64 = 5 * 3600 + 1800;

/// New York as in 2026: UTC-5, and UTC-4 from 8 March 07:00 UTC to 1 November 06:00 UTC.
fn new_york(t: i64) -> i64 {
    if (at("2026-03-08T07:00:00Z")..at("2026-11-01T06:00:00Z")).contains(&t) { -4 * 3600 } else { -5 * 3600 }
}

/// A small fixed random generator (xorshift): the same records on every run.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}

const LANES: &[(&str, &str, &str)] = &[
    ("groq", "openai/gpt-oss-120b", "answer"),
    ("groq", "openai/gpt-oss-20b", "background"),
    ("groq", "whisper-large-v3", "command"),
    ("groq", "whisper-large-v3-turbo", "wake"),
    ("gemini", "gemini-3.5-flash-lite", "screen"),
    ("gemini", "gemini-3.8-flash", "screen"),
    ("gemini", "gemini-3.5-flash", "screen"),
    ("cerebras", "gpt-oss-120b", "answer"),
    ("deepgram", "nova-2", "command"),
    ("claude", "claude-haiku-5-5", "answer"),
    ("claude", "claude-haiku-5-5-20261015", "desktop"),
    ("worker", "nexus-server", "server"),
    ("somebody", "new-model-9", "answer"),
];

fn random_record(d: &mut Dice, t: i64) -> Record<'static> {
    let (s, m, p) = LANES[d.roll(LANES.len() as u64) as usize];
    let mut r = Record { p: p.into(), ..record(t, s, m) };
    match d.roll(20) {
        0 => r.r = Outcome::Refused,
        1 => r.r = Outcome::Failed,
        2 => (r.r, r.e) = (Outcome::Stopped, true),
        _ => {}
    }
    if matches!(r.r, Outcome::Refused | Outcome::Failed) {
        return r;
    }
    if m.starts_with("whisper") || m == "nova-2" {
        r.a = 300 + d.roll(30_000);
    } else {
        let longest = if d.roll(50) == 0 { 250_000 } else { 3_000 };
        r.i = 1 + d.roll(longest);
        r.c = d.roll(r.i);
        r.w = if s == "claude" { d.roll(r.i - r.c + 1) } else { 0 };
        r.o = d.roll(900);
        r.e |= d.roll(10) == 0;
    }
    r
}

/// The second, slow calculation. Key: "all", "day 2026-12-28", "month 2026-12", "month 2026-12 model groq/...", ...
/// Value: requests, refused, failed, unpriced, estimated, input, cached, output, audio ms, cost, list price,
/// estimated ones that cost something.
fn slow(text: &str, offset: &dyn Fn(i64) -> i64, paid: &HashMap<String, u64>) -> BTreeMap<String, [u128; 12]> {
    let mut out: BTreeMap<String, [u128; 12]> = BTreeMap::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        let Some(t) = v["t"].as_i64() else { continue };
        let n = |k: &str| u128::from(v[k].as_u64().unwrap_or(0));
        let (s, m) = (v["s"].as_str().unwrap(), v["m"].as_str().unwrap());
        let ended = v["r"].as_str().unwrap_or("ok");
        let answered = ended == "ok" || ended == "stopped";
        let utc = chrono::DateTime::from_timestamp(t, 0).unwrap();
        // dollars per million tokens: input, cached, cache write, output; or per hour of audio and the billed minimum
        let long = n("i") > 100_000;
        let year = utc.format("%Y").to_string();
        let tokens: Option<[f64; 4]> = match m {
            "openai/gpt-oss-120b" => Some([0.33, 0.165, 0.33, 0.71]),
            "openai/gpt-oss-20b" => Some([0.17, 0.085, 0.17, 0.36]),
            "gemini-3.5-flash-lite" => Some([0.30, 0.03, 0.30, 2.50]),
            "gemini-3.8-flash" if year.as_str() < "2027" => Some([0.75, 0.075, 0.75, 3.75]),
            "gemini-3.8-flash" => Some([1.5, 0.15, 1.5, 7.5]),
            "gpt-oss-120b" => Some([0.35, 0.35, 0.35, 0.75]),
            "claude-haiku-5-5" | "claude-haiku-5-5-20261015" if long => Some([0.5, 0.05, 0.625, 2.5]),
            "claude-haiku-5-5" | "claude-haiku-5-5-20261015" => Some([0.1, 0.01, 0.125, 0.5]),
            _ => None,
        };
        let sound: Option<(f64, u128)> = match m {
            "whisper-large-v3" => Some((0.111, 10_000)),
            "whisper-large-v3-turbo" => Some((0.04, 10_000)),
            "nova-2" => Some((0.35, 0)),
            _ => None,
        };
        let micro = |usd: f64| (usd * 1e6).round() as u128;
        let list = if let Some(p) = tokens {
            Some((n("i") - n("c") - n("w")) * micro(p[0]) + n("c") * micro(p[1]) + n("w") * micro(p[2]) + n("o") * micro(p[3]))
        } else {
            sound.map(|(hour, least)| {
                let ms = if n("a") == 0 { 0 } else { n("a").max(least) };
                // pico-dollars = ms * micro-dollars * 1_000_000 / 3_600_000, to the nearest
                (ms * micro(hour) * 1_000_000 * 2 + 3_600_000) / (2 * 3_600_000)
            })
        };
        let has_free_plan = s == "groq" || s == "worker" || (s == "gemini" && m != "gemini-3.5-flash");
        let free = has_free_plan && !paid.get(s).is_some_and(|since| t as u64 >= *since);
        let one: [u128; 12] = [
            1,
            u128::from(ended == "refused"),
            u128::from(ended == "failed"),
            u128::from(answered && list.is_none() && !free),
            u128::from(answered && (v["e"] == true || m == "nova-2")),
            n("i"),
            n("c"),
            n("o"),
            n("a"),
            if free { 0 } else { list.unwrap_or(0) },
            list.unwrap_or(0),
            u128::from(answered && (v["e"] == true || m == "nova-2") && !free && list.unwrap_or(0) > 0),
        ];
        let local = utc.with_timezone(&chrono::FixedOffset::east_opt(offset(t) as i32).unwrap());
        let (day, month) = (local.format("day %Y-%m-%d").to_string(), local.format("month %Y-%m").to_string());
        let mut keys = vec!["all".to_string()];
        for k in [&day, &month] {
            keys.push(k.clone());
            keys.push(format!("{k} service {s}"));
            keys.push(format!("{k} model {s}/{m}"));
            keys.push(format!("{k} purpose {}", v["p"].as_str().unwrap()));
        }
        for k in keys {
            let sum = out.entry(k).or_default();
            for (a, b) in sum.iter_mut().zip(one) {
                *a += b;
            }
        }
    }
    out
}

fn as_row(t: &Totals) -> [u128; 12] {
    [t.requests, t.refused, t.failed, t.unpriced, t.estimated, t.input, t.cached, t.output, t.audio_ms, t.cost_pico, t.list_pico, t.cost_estimated]
        .map(u128::from)
}

/// Every figure of the page against the slow calculation. Returns how many figures were compared.
fn compare(got: &Summary, text: &str, offset: &dyn Fn(i64) -> i64, paid: &HashMap<String, u64>) -> usize {
    let want = slow(text, offset, paid);
    let mut checked = 0;
    let mut same = |key: String, t: &Totals| {
        assert_eq!(as_row(t), want.get(&key).copied().unwrap_or_default(), "{key}");
        checked += 12;
    };
    same("all".into(), &got.all);
    for d in &got.days {
        same(format!("day {}", d.name), &d.totals);
    }
    for m in &got.months {
        same(format!("month {}", m.name), &m.totals);
    }
    let last = |list: &[Named]| list.last().unwrap().name.clone();
    for (period, name) in [(&got.today, format!("day {}", last(&got.days))), (&got.month, format!("month {}", last(&got.months)))] {
        same(name.clone(), &period.totals);
        let mut parts = 0;
        for s in &period.services {
            same(format!("{name} service {}", s.service), &s.totals);
            for m in &s.models {
                same(format!("{name} model {}/{}", s.service, m.name), &m.totals);
            }
            parts += 1 + s.models.len();
        }
        for p in &period.purposes {
            same(format!("{name} purpose {}", p.name), &p.totals);
        }
        parts += period.purposes.len();
        // nothing is missing from the page either
        assert_eq!(parts, want.keys().filter(|k| k.starts_with(&format!("{name} "))).count(), "{name}");
    }
    checked
}

fn all_text(dir: &Path) -> String {
    files(dir).iter().map(|(_, p)| String::from_utf8_lossy(&std::fs::read(p).unwrap()).into_owned()).collect()
}

// ─── Large and damaged data ──────────────────────────────────────────────

#[test]
fn a_year_of_records_from_several_writers_matches_a_separate_calculation() {
    let tmp = tempfile::tempdir().unwrap();
    let (from, now) = (at("2025-12-30T00:00:00Z"), at("2026-12-28T19:10:00Z"));
    // four writers, each with its own handle, as four programs would have
    std::thread::scope(|scope| {
        for w in 0..4u64 {
            let dir = tmp.path();
            scope.spawn(move || {
                let (store, mut dice) = (store(dir), Dice(77 + w));
                let mut block = String::new();
                for n in 0..26_000i64 {
                    block += &line(&random_record(&mut dice, from + (now - from) * n / 26_000));
                    if dice.roll(20) == 0 {
                        store.append(&block).unwrap();
                        block.clear();
                    }
                }
                store.append(&block).unwrap();
            });
        }
    });
    let text = all_text(tmp.path());
    assert_eq!(text.lines().filter(|l| !l.is_empty()).count(), 104_000, "no line was lost or mixed");
    assert!(files(tmp.path()).len() >= 3, "it went over several files");

    let paid: HashMap<String, u64> = [("groq".to_string(), at("2026-06-15T12:00:00Z") as u64)].into();
    let (text, dir, paid, free) = (&text, tmp.path(), &paid, &no_plan());
    // each zone and plan on its own thread: the slow calculation takes seconds
    std::thread::scope(|scope| {
        let check = |zone: &'static str, offset: fn(i64) -> i64, today: &'static str, plan| {
            scope.spawn(move || {
                let got = summarize(dir, now, offset, plan);
                assert_eq!((got.unreadable, got.future), (0, 0), "{zone}");
                assert_eq!(got.days.last().unwrap().name, today, "{zone}");
                assert_eq!(got.bytes, text.len() as u64);
                assert!(compare(&got, text, &offset, plan) > 500, "{zone}");
                assert!(got.all.cost_pico > 0 && got.all.list_pico > got.all.cost_pico);
            });
        };
        check("UTC", |_| 0, "2026-12-28", free);
        check("India", |_| INDIA, "2026-12-29", paid);
        check("New York", new_york, "2026-12-28", free);
        check("Samoa", |_| -11 * 3600, "2026-12-28", paid);
    });
}

#[test]
fn damaged_files_lose_only_the_damaged_lines() {
    let tmp = tempfile::tempdir().unwrap();
    let now = at("2026-12-28T12:00:00Z");
    let (store, mut dice) = (store(tmp.path()), Dice(5));
    let mut whole = String::new();
    for n in 0..500 {
        let l = line(&random_record(&mut dice, now - n * 5_000));
        whole += &l;
        store.append(&l).unwrap();
        let path = files(tmp.path()).last().unwrap().1.clone();
        let mut f = std::fs::OpenOptions::new().append(true).open(path).unwrap();
        // what a crash, a full disk or a power cut leaves behind
        match n % 50 {
            7 => f.write_all(&l.as_bytes()[1..l.len() / 2]).unwrap(),
            13 => f.write_all(&[0u8; 9_000]).unwrap(),
            21 => f.write_all(b"\xff\xfe\x80 not text").unwrap(),
            34 => f.write_all(b"{\"t\":\"yesterday\",\"s\":1}").unwrap(),
            42 => f.write_all(b"{\"t\":-5,\"s\":\"groq\",\"m\":\"x\",\"p\":\"answer\"}").unwrap(),
            _ => {}
        }
    }
    let got = summarize(tmp.path(), now, |_| INDIA, &no_plan());
    assert_eq!(got.unreadable, 50, "ten of each kind of damage");
    assert_eq!(got.all.requests, 500);
    compare(&got, &whole, &|_| INDIA, &no_plan());

    // cut the file anywhere: only the line that was cut is gone
    let path = files(tmp.path())[0].1.clone();
    let bytes = std::fs::read(&path).unwrap();
    for _ in 0..40 {
        let cut = dice.roll(bytes.len() as u64) as usize;
        std::fs::write(&path, &bytes[..cut]).unwrap();
        let whole_lines = String::from_utf8_lossy(&bytes[..cut]).into_owned();
        let left = summarize(tmp.path(), now, |_| 0, &no_plan());
        store.append(&line(&record(now, "groq", "whisper-large-v3"))).unwrap();
        let after = summarize(tmp.path(), now, |_| 0, &no_plan());
        assert_eq!(after.all.requests, left.all.requests + 1, "the next record is safe after a cut at {cut}");
        assert!(left.all.requests as usize + 1 >= whole_lines.matches("}\n").count().saturating_sub(50));
    }
}

#[test]
fn an_empty_or_missing_folder_is_an_empty_page() {
    let tmp = tempfile::tempdir().unwrap();
    let got = summarize(&tmp.path().join("nothing"), at("2026-01-01T00:00:00Z"), |_| 0, &no_plan());
    assert_eq!((got.all.requests, got.days.len(), got.months.len(), got.since), (0, 30, 12, None));
    assert_eq!((got.months[0].name.as_str(), got.months[11].name.as_str()), ("2025-02", "2026-01"));
    std::fs::write(tmp.path().join("000001.jsonl"), "").unwrap();
    std::fs::write(tmp.path().join("notes.jsonl"), "{}").unwrap();
    assert_eq!(summarize(tmp.path(), 1, |_| 0, &no_plan()).unreadable, 0, "files of another name are left alone");
}

// ─── Clocks ──────────────────────────────────────────────────────────────

#[test]
fn a_day_begins_at_local_midnight_also_in_india_and_when_the_clocks_change() {
    let tmp = tempfile::tempdir().unwrap();
    // 18:29:59 UTC is 23:59:59 in India, 18:30 is the next day
    for t in ["2026-12-27T18:29:59Z", "2026-12-27T18:30:00Z", "2026-12-28T18:29:59Z", "2026-12-28T18:30:00Z"] {
        store(tmp.path()).append(&line(&record(at(t), "groq", "whisper-large-v3"))).unwrap();
    }
    let india = summarize(tmp.path(), at("2026-12-28T10:00:00Z"), |_| INDIA, &no_plan());
    assert_eq!((india.today.totals.requests, india.future), (2, 1), "one record is from tomorrow");
    let utc = summarize(tmp.path(), at("2026-12-28T10:00:00Z"), |_| 0, &no_plan());
    assert_eq!(utc.today.totals.requests, 2);

    // New York, 1 November 2026: the day has 25 hours
    let tmp = tempfile::tempdir().unwrap();
    let midnight = at("2026-11-01T04:00:00Z");
    for hour in -1..=25 {
        store(tmp.path()).append(&line(&record(midnight + hour * 3600, "groq", "whisper-large-v3"))).unwrap();
    }
    let day = summarize(tmp.path(), midnight + 24 * 3600, new_york, &no_plan());
    assert_eq!((day.today.totals.requests, day.future), (25, 1));
}

#[test]
fn a_wrong_clock_deletes_nothing_and_is_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let small = Store { dir: tmp.path().to_path_buf(), file_bytes: 2_000, max_files: 4 };
    let now = at("2026-12-28T12:00:00Z");
    for t in [now, at("2041-01-01T00:00:00Z"), 60, now + 60, now - 40 * DAY] {
        small.append(&line(&record(t, "groq", "whisper-large-v3"))).unwrap();
    }
    let got = summarize(tmp.path(), now, |_| 0, &no_plan());
    assert_eq!((got.all.requests, got.today.totals.requests, got.future), (5, 2, 1));
    assert_eq!(got.since.as_deref(), Some("1970-01-01"));
    assert_eq!(got.months[10].totals.requests, 1);
}

#[test]
fn the_size_has_a_limit_and_the_newest_records_stay() {
    let tmp = tempfile::tempdir().unwrap();
    let small = Store { dir: tmp.path().to_path_buf(), file_bytes: 4_000, max_files: 3 };
    for n in 1..=1_000 {
        small.append(&line(&record(n, "groq", "whisper-large-v3"))).unwrap();
    }
    let all = files(tmp.path());
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|(_, p)| p.metadata().unwrap().len() <= 4_000));
    let text = all_text(tmp.path());
    let times: Vec<i64> = text.lines().filter(|l| !l.is_empty()).map(|l| serde_json::from_str::<Record>(l).unwrap().t).collect();
    assert_eq!(times.last(), Some(&1_000));
    assert!(times.windows(2).all(|w| w[1] == w[0] + 1), "no gap");
}

// ─── Prices ──────────────────────────────────────────────────────────────

fn page(records: &[Record], now: i64, paid: &HashMap<String, u64>) -> Summary {
    let tmp = tempfile::tempdir().unwrap();
    store(tmp.path()).append(&records.iter().map(line).collect::<String>()).unwrap();
    summarize(tmp.path(), now, |_| 0, paid)
}

const USD: u64 = 1_000_000_000_000;

#[test]
fn haiku_costs_what_the_price_page_says() {
    let now = at("2026-12-28T12:00:00Z");
    let mut r = Record { i: 100_000, o: 1_000_000, ..record(now, "claude", "claude-haiku-5-5") };
    assert_eq!(page(&[r.clone()], now, &no_plan()).all.cost_pico, USD / 100 + USD / 2, "$0.10 and $0.50 per million");
    (r.i, r.o) = (1_000_000, 0);
    assert_eq!(page(&[r.clone()], now, &no_plan()).all.cost_pico, USD / 2, "a prompt over 100,000 tokens costs $0.50 per million");
    (r.i, r.c, r.w) = (100_000, 60_000, 40_000);
    assert_eq!(page(&[r], now, &no_plan()).all.cost_pico, 60_000 * 10_000 + 40_000 * 125_000, "cache read and cache write");
}

#[test]
fn an_unknown_model_is_unknown_and_never_free() {
    let now = at("2026-12-28T12:00:00Z");
    for (s, m) in [("claude", "claude-haiku-6"), ("claude", "claude-haiku-5-5-mini"), ("groq", "llama-9"), ("gemini", "gemini-3.5-flash"), ("x", "y")] {
        let got = page(&[Record { i: 10, ..record(now, s, m) }], now, &no_plan()).all;
        assert_eq!((got.unpriced, got.cost_pico), (1, 0), "{m}");
    }
}

#[test]
fn a_free_plan_costs_nothing_until_the_day_the_user_pays() {
    let now = at("2026-12-28T12:00:00Z");
    let r = |t| Record { a: 3_000, ..record(t, "groq", "whisper-large-v3-turbo") };
    let two = [r(now - 100), r(now)];
    let least = 111_111_111; // ten seconds at $0.04 an hour
    let free = page(&two, now, &no_plan());
    assert_eq!((free.all.cost_pico, free.all.list_pico, free.all.unpriced), (0, 2 * least, 0));
    assert_eq!((free.limits[0].used, free.limits[0].limit, free.limits[0].unit), (2, 100, "requests"));
    let paid = page(&two, now, &[("groq".to_string(), now as u64)].into());
    assert_eq!(paid.all.cost_pico, least);
    assert!(paid.limits.is_empty(), "no free limit on a paid plan");
}

#[test]
fn the_free_limit_shows_what_runs_out_first() {
    let now = at("2026-12-28T12:00:00Z");
    let big = Record { i: 150_000, c: 50_000, o: 10_000, ..record(now - DAY + 1, "groq", "openai/gpt-oss-120b") };
    let old = Record { t: now - DAY, ..big.clone() };
    let refused = Record { r: Outcome::Refused, ..record(now, "groq", "openai/gpt-oss-120b") };
    let got = page(&[old, big, refused], now, &no_plan());
    assert_eq!(got.limits.len(), 1);
    assert_eq!((got.limits[0].unit, got.limits[0].used, got.limits[0].limit), ("tokens", 110_000, 200_000), "cached tokens do not count");
}

#[test]
fn the_table_is_complete_and_in_order() {
    for p in ai_prices::PRICES {
        assert!(p.source.starts_with("https://"), "{}: every price names its page", p.model);
        assert!(p.from.is_empty() || NaiveDate::parse_from_str(p.from, "%Y-%m-%d").is_ok());
        assert!(p.rates.is_some() || !p.note.is_empty(), "{}: say why there is no price", p.model);
        assert!(!p.approx || !p.note.is_empty(), "{}: say what is approximate", p.model);
        let rows = ai_prices::rows(p.service, p.model);
        assert!(rows.windows(2).all(|w| (w[0].from, w[0].over_prompt) < (w[1].from, w[1].over_prompt)), "{}", p.model);
        assert!(ai_prices::pick(&rows, "2020-01-01", 1).is_some(), "{}: old records have a price", p.model);
    }
    let day = |d, prompt| ai_prices::pick(&ai_prices::rows("gemini", "gemini-3.8-flash"), d, prompt).unwrap().rates.unwrap().input;
    assert_eq!((day("2026-12-31", 1), day("2027-01-01", 1)), (750_000, 1_500_000));
}

#[test]
fn absurd_numbers_do_not_overflow() {
    let now = at("2026-12-28T12:00:00Z");
    let r = Record { i: u64::MAX, o: u64::MAX, ..record(now, "claude", "claude-haiku-5-5") };
    let s = Record { a: u64::MAX, i: u64::MAX, ..record(now, "groq", "whisper-large-v3") };
    let got = page(&[r.clone(), r, s.clone(), s], now, &no_plan());
    assert_eq!((got.all.requests, got.all.cost_pico), (4, u64::MAX));
}

// ─── What the services send back ─────────────────────────────────────────

fn read(v: Value) -> (u64, u64, u64, u64) {
    let t = Tokens::read(&v).unwrap_or_default();
    (t.input, t.cached, t.cache_write, t.output)
}

#[test]
fn token_counts_of_every_service_are_understood() {
    use serde_json::json;
    let groq = json!({"prompt_tokens": 90, "completion_tokens": 12, "prompt_tokens_details": {"cached_tokens": 64}});
    assert_eq!(read(json!({ "usage": groq })), (90, 64, 0, 12));
    assert_eq!(read(json!({ "choices": [], "usage": null, "x_groq": {"id": "r", "usage": groq} })), (90, 64, 0, 12));
    let gemini = json!({"promptTokenCount": 1_200, "cachedContentTokenCount": 200, "candidatesTokenCount": 30, "thoughtsTokenCount": 70});
    assert_eq!(read(json!({ "usageMetadata": gemini })), (1_200, 200, 0, 100), "thinking is billed as output");
    let claude = json!({"input_tokens": 10, "cache_read_input_tokens": 500, "cache_creation_input_tokens": 40, "output_tokens": 7});
    assert_eq!(read(json!({ "usage": claude })), (550, 500, 40, 7), "Claude counts the cached part separately");
    for nothing in [json!({}), json!({"usage": null}), json!({"usage": {"prompt_tokens": 0}}), json!("text"), json!({"x_groq": {"id": "r"}})] {
        assert_eq!(Tokens::read(&nothing), None);
    }
}

#[test]
fn without_counts_they_are_estimated_and_a_refusal_costs_nothing() {
    let mut c = call("cerebras", "gpt-oss-120b", "answer").text(401);
    c.status(200);
    c.piece(r#"{"choices":[{"delta":{"content":"Hi there"}}]}"#, Some("Hi there"));
    let r = c.record();
    assert_eq!((r.i, r.o, r.e, r.r), (101, 2, true, Outcome::Answered));

    let mut c = call("cerebras", "gpt-oss-120b", "answer").text(400);
    c.status(429);
    let r = c.record();
    assert_eq!((r.i, r.o, r.e, r.r), (0, 0, false, Outcome::Refused));

    let r = call("groq", "openai/gpt-oss-20b", "answer").text(400).record();
    assert_eq!((r.i, r.e, r.r), (100, true, Outcome::Stopped), "dropped while waiting: another service was faster");

    let mut c = call("gemini", "gemini-flash-lite-latest", "screen").text(9_999);
    c.status(200);
    for p in [r#"{"usageMetadata":{"promptTokenCount":50},"modelVersion":"gemini-3.5-flash-lite"}"#, r#"{"usageMetadata":{"promptTokenCount":50,"candidatesTokenCount":9}}"#] {
        c.piece(p, Some("words"));
    }
    let r = c.record();
    assert_eq!((r.i, r.o, r.e, r.m.as_ref()), (50, 9, false, "gemini-3.5-flash-lite"), "counts in a stream grow, they are not added");
}

#[test]
fn a_record_holds_numbers_and_fixed_words_only() {
    for key in ["gsk_abc", "AIzaSyA-1234", "sk-ant-api03", "0123456789abcdef0123456789abcdef", "my model", "", "é", &"a-".repeat(40)] {
        assert_eq!(model_name(key), "other", "{key}");
    }
    for name in ["openai/gpt-oss-120b", "gemini-3.5-flash-lite", "claude-haiku-5-5-20261015", "whisper-large-v3-turbo", "canopylabs/orpheus-v1-english"] {
        assert_eq!(model_name(name), name);
    }
    let mut c = call("groq", "openai/gpt-oss-120b", "answer").text(20);
    c.status(200);
    c.reply(&serde_json::json!({"id": "SECRET", "choices": [{"message": {"content": "SECRET"}}], "usage": {"prompt_tokens": 4}}));
    assert!(!serde_json::to_string(&c.record()).unwrap().contains("SECRET"));
}

// ─── The writer thread ───────────────────────────────────────────────────

/// Tests that record through the process-wide writer hold this. Recording stops when it goes.
pub(crate) struct Recording {
    tmp: tempfile::TempDir,
    _one_at_a_time: parking_lot::MutexGuard<'static, ()>,
}
impl Drop for Recording {
    fn drop(&mut self) {
        let _ = dir_up_to_date();
        *WRITER.lock() = None;
    }
}
pub(crate) fn recording() -> Recording {
    static ONE: Mutex<()> = Mutex::new(());
    let guard = ONE.lock();
    let tmp = tempfile::tempdir().unwrap();
    init(tmp.path());
    Recording { tmp, _one_at_a_time: guard }
}

/// Everything recorded so far, sorted, as "groq whisper-large-v3 command: 0 in, 0 out, 1500 ms, Answered".
pub(crate) fn recorded() -> Vec<String> {
    let mut all: Vec<_> = all_text(&dir_up_to_date().unwrap())
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_str::<Record>(l).unwrap())
        .map(|r| {
            let about = if r.e { "about " } else { "" };
            format!("{} {} {}: {about}{} in, {} out, {} ms, {:?}", r.s, r.m, r.p, r.i, r.o, r.a, r.r)
        })
        .collect();
    all.sort();
    all
}

#[tokio::test]
async fn a_request_is_recorded_however_it_ends() {
    let _recording = recording();
    let (base, _requests, stop) = crate::memcore::test_http::start_mock_server(|req| {
        let body = if req.contains("/gemini") {
            r#"{"candidates":[{"content":{"parts":[{"text":"Hi"}]}}],"usageMetadata":{"promptTokenCount":300,"candidatesTokenCount":5,"thoughtsTokenCount":20},"modelVersion":"gemini-3.5-flash-lite"}"#
        } else if req.contains("/server") {
            r#"{"reply_text":"It is noon."}"#
        } else {
            std::thread::sleep(Duration::from_millis(400));
            "{}"
        };
        (if req.contains("/busy") { 503 } else { 200 }, vec![("Content-Type", "application/json".to_string())], body.to_string())
    });
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    {
        let mut c = call("gemini", "gemini-flash-lite-latest", "screen").text(10);
        let answer = c.send(client.post(format!("{base}/gemini"))).await.unwrap().json::<Value>().await.unwrap();
        c.reply(&answer);
    }
    {
        let mut c = server_call(&serde_json::json!({"text": "what time is it"}));
        let answer = c.send(client.post(format!("{base}/server"))).await.unwrap().json::<Value>().await.unwrap();
        c.reply(&answer);
    }
    assert_eq!(call("a", "refused", "answer").send(client.post(format!("{base}/busy"))).await.unwrap().status(), 503, "the reply is passed on");
    assert!(call("b", "slow", "answer").text(40).send(client.post(format!("{base}/slow")).timeout(Duration::from_millis(50))).await.is_err());
    assert!(call("c", "nobody-there", "answer").text(40).send(client.post("http://127.0.0.1:9/")).await.is_err());
    // another service was faster and the request is dropped half-way
    let mut dropped = call("d", "overtaken", "answer").text(40);
    let _ = tokio::time::timeout(Duration::from_millis(50), dropped.send(client.post(format!("{base}/slow")))).await;
    drop(dropped);
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(
        recorded(),
        [
            "a refused answer: 0 in, 0 out, 0 ms, Refused",
            "b slow answer: about 10 in, 0 out, 0 ms, Stopped",
            "c nobody-there answer: 0 in, 0 out, 0 ms, Failed",
            "d overtaken answer: about 10 in, 0 out, 0 ms, Stopped",
            "gemini gemini-3.5-flash-lite screen: 300 in, 25 out, 0 ms, Answered",
            "worker nexus-server server: about 7 in, 3 out, 0 ms, Answered",
        ]
    );
}

#[test]
fn records_reach_the_disk_and_clear_removes_them_all() {
    let _recording = recording();
    for _ in 0..50 {
        call("groq", "whisper-large-v3", "command").audio(1_500).status(200);
    }
    assert_eq!(recorded().len(), 50);
    clear().unwrap();
    assert!(recorded().is_empty());
    call("groq", "whisper-large-v3", "command").audio(1_500).status(200);
    assert_eq!(recorded().len(), 1, "recording goes on after clearing");
}

#[test]
fn a_disk_that_cannot_be_written_never_holds_up_an_answer() {
    let on = recording();
    std::fs::write(on.tmp.path().join(DIR), "a file where the folder should be").unwrap();
    let started = std::time::Instant::now();
    for _ in 0..20_000 {
        call("groq", "whisper-large-v3", "command").status(200);
    }
    assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    assert!(dir_up_to_date().is_some());
}
