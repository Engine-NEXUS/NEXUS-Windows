//! The simulated desktop with a real AI model: how good are the answers, and not only the loop around them?
//!
//! `GROQ_API_KEY=... NEXUS_TASKS=12 cargo test --test larger_tasks real_model -- --ignored --nocapture`. It costs about five of the
//! key's daily requests a task. The request has the shape of `router::chat_body` for background work, and the models are
//! tried in the order of `task_model.rs`.

use crate::world::Shared;
use crate::{end_name, number, play, play_with, Who};
use nexus_lib::task_loop::{Answer, Model, Request};
use std::cell::RefCell;
use std::io::Write;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

const URL: &str = "https://api.groq.com/openai/v1/chat/completions";
const MODELS: &str = "qwen/qwen3.8-27b,openai/gpt-oss-120b,openai/gpt-oss-20b";

fn body(model: &str, request: &Request) -> serde_json::Value {
    let mut body = serde_json::json!({
        "model": model,
        "messages": [{ "role": "system", "content": request.system }, { "role": "user", "content": request.user }],
        "max_tokens": nexus_lib::task_loop::MOST_TOKENS,
        "temperature": 0.3,
    });
    if model.starts_with("openai/gpt-oss") {
        body["reasoning_effort"] = "low".into();
    }
    body
}

#[derive(Default)]
pub(crate) struct Groq {
    key: String,
    pub(crate) shared: Option<Rc<RefCell<Shared>>>,
    asked: u32,
    empty: u32,
    ms: Vec<u64>,
    log: String,
}

enum Got {
    Text(String),
    /// The limit of a minute or a day.
    Later(String),
    Failed(String),
}

impl Groq {
    /// With curl, so that the key stays out of the arguments and a proxy in front of this machine is used.
    fn call(&self, body: &serde_json::Value) -> Got {
        let config = format!(
            "url = \"{URL}\"\nheader = \"Authorization: Bearer {}\"\nheader = \"Content-Type: application/json\"\nmax-time = 15\nsilent\ndata-raw = {}\n",
            self.key,
            serde_json::to_string(&body.to_string()).expect("text")
        );
        let mut curl = Command::new("curl").args(["-K", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("curl");
        curl.stdin.take().expect("stdin").write_all(config.as_bytes()).expect("curl reads");
        let out = curl.wait_with_output().expect("curl ends");
        let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else { return Got::Failed("no answer in time".into()) };
        match (json["choices"][0]["message"]["content"].as_str(), json["error"]["message"].as_str()) {
            (Some(text), _) => Got::Text(text.to_string()),
            (None, Some(e)) if json["error"]["code"] == "rate_limit_exceeded" => Got::Later(e.to_string()),
            (None, e) => Got::Failed(e.unwrap_or("no text").to_string()),
        }
    }
}

impl Model for Groq {
    fn ask(&mut self, request: &Request, _halted: &dyn Fn() -> bool) -> Result<Answer, String> {
        let models = std::env::var("NEXUS_MODELS").unwrap_or_else(|_| MODELS.into());
        for round in 0..8 {
            for model in models.split(',') {
                let begun = Instant::now();
                let got = self.call(&body(model, request));
                let ms = begun.elapsed().as_millis() as u64;
                match got {
                    Got::Text(text) => {
                        self.asked += 1;
                        self.ms.push(ms);
                        self.log += &format!("{}\n==> [{model}, {ms} ms] {text}\n\n", request.user);
                        if let Some(s) = &self.shared {
                            s.borrow_mut().now += ms;
                        }
                        if text.trim().is_empty() {
                            // router.rs takes an empty answer for a failed service and asks the next one
                            self.empty += 1;
                            continue;
                        }
                        return Ok(Answer { text, tokens: None });
                    }
                    Got::Later(why) if why.contains("per day") => self.log += &format!("==> [{model}] {why}\n"),
                    Got::Later(_) => {}
                    Got::Failed(why) => self.log += &format!("==> [{model}] failed: {why}\n"),
                }
            }
            // the limit of this minute is the test's own hurry, not a fault of the model
            std::thread::sleep(Duration::from_secs(8 + round));
        }
        Err("no service answered".into())
    }
}

/// Tasks that a perfect model finishes here; each kind once before any comes again.
fn seeds(count: usize) -> Vec<u64> {
    let from = 77_000_000_000 + number("NEXUS_SEED", 0) * 10_000;
    let mut kinds: Vec<(&str, usize)> = vec![];
    let mut found: Vec<(usize, u64)> = vec![];
    for seed in from..from + 1_500 {
        let r = play(seed);
        if r.must {
            let at = kinds.iter().position(|k| k.0 == r.task.kind).unwrap_or_else(|| {
                kinds.push((r.task.kind, 0));
                kinds.len() - 1
            });
            found.push((kinds[at].1, seed));
            kinds[at].1 += 1;
        }
    }
    found.sort_unstable();
    found.into_iter().take(count).map(|f| f.1).collect()
}

#[test]
#[ignore = "live: uses a Groq key and its daily requests"]
fn a_real_model_on_the_simulated_desktop() {
    let mut groq = Groq { key: std::env::var("GROQ_API_KEY").expect("GROQ_API_KEY"), ..Groq::default() };
    let (mut done, mut told, mut broken, mut false_done) = (0, 0, 0, 0);
    let all = seeds(number("NEXUS_TASKS", 12) as usize);
    for &seed in &all {
        let before = groq.asked;
        let r = play_with(seed, Who::Both, Some(&mut groq));
        let right = r.truth.is_ok();
        done += u32::from(r.done() && right);
        told += u32::from(!r.done());
        false_done += u32::from(r.done() && !right);
        broken += u32::from(!r.broken.is_empty());
        println!("{} | {} | right: {right} | {} requests | {:?}\n{}\n", r.task.kind, end_name(&r.report.end), groq.asked - before, r.broken, r.story());
        if let Ok(path) = std::env::var("NEXUS_LOG") {
            std::fs::write(path, &groq.log).expect("the log");
        }
    }
    groq.ms.sort_unstable();
    let at = |p: usize| groq.ms.get(groq.ms.len() * p / 100).copied().unwrap_or(0);
    println!("tasks {} | finished rightly {done} | stopped with a reason {told} | false \"done\" {false_done} | rules broken {broken}", all.len());
    println!("requests {} | empty answers {} | answer time: half under {} ms, 95 % under {} ms", groq.asked, groq.empty, at(50), at(95));
    assert_eq!((false_done, broken), (0, 0));
}
