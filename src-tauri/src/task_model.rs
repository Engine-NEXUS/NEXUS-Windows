//! The model side of a larger task: asks the thinker the owner chose (`thinker.rs`), and behind it the free services
//! (`router.rs`), for the next steps.
//!
//! - Addresses and numbers of people leave this computer as marks (`[MAIL_1]`) and are put back into the answer, so
//!   the model can say where they belong without ever seeing them.
//! - In privacy mode only a thinker on this computer is asked, and nothing behind it.
//! - Without any service the plain steps still go (`task_loop/finish/hand.rs`); only a question to the model fails.
//! - The loop runs on its own thread and waits here; a stop ends the wait at once.

use crate::router::ProviderKeys;
use crate::task_loop::{Answer, Model, Request, MOST_TOKENS};
use std::time::Duration;

/// Longer than one service may take (15 s in `router.rs`), so that a second one still gets its turn.
const WITHIN: Duration = Duration::from_secs(40);
const LOOK_FOR_STOP: Duration = Duration::from_millis(50);

pub(crate) struct Thinker {
    /// Why there is none to ask.
    pub(crate) missing: Option<&'static str>,
    keys: ProviderKeys,
    client: reqwest::Client,
    within: Duration,
}

/// Which services may see the screen's words. `Err` says it to the owner. Pure.
fn allowed(keys: ProviderKeys, private: bool) -> Result<ProviderKeys, &'static str> {
    if !private {
        return if keys.none() { Err("I need an AI service for that. Add a key in Settings, under Thinking") } else { Ok(keys) };
    }
    match keys.own {
        Some(own) if own.base.starts_with("http://") => Ok(ProviderKeys { own: Some(own), ..Default::default() }),
        _ => Err("Privacy mode is on, so I may only do that with a thinking service on this computer, such as Ollama"),
    }
}

/// Steps on the screen need an exact form more than deep thought. On the same eight simulated tasks this model finished
/// more than Groq's usual one (docs/changes/320). Only when the owner chose no service. Pure.
const STEPS_MODEL: &str = "qwen/qwen3.8-27b";
fn steps_first(mut keys: ProviderKeys) -> ProviderKeys {
    if keys.own.is_none() {
        keys.own = crate::thinker::groq_with(STEPS_MODEL, &keys.groq);
    }
    keys
}

impl Thinker {
    pub(crate) fn new<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Self {
        Self::with(allowed(crate::router::read_provider_keys(app), crate::commands::read_local_stt_only(app)))
    }

    fn with(allowed: Result<ProviderKeys, &'static str>) -> Self {
        let (keys, missing) = match allowed {
            Ok(keys) => (steps_first(keys), None),
            Err(why) => (ProviderKeys::default(), Some(why)),
        };
        Self { missing, keys, client: crate::router::shared_client().clone(), within: WITHIN }
    }
}

impl Model for Thinker {
    fn ask(&mut self, request: &Request, halted: &dyn Fn() -> bool) -> Result<Answer, String> {
        if let Some(why) = self.missing {
            return Err(why.into());
        }
        let (mut user, marks) = crate::pii_filter::mask(&request.user);
        if let Some((mark, _)) = marks.first() {
            user.push_str(&format!("\n{mark} and the like stand for real values. Write them exactly like that."));
        }
        let answer = tauri::async_runtime::block_on(async {
            let ask = crate::router::route_with_system(request.system, &user, MOST_TOKENS, &self.keys, &self.client);
            let stopped = async {
                while !halted() {
                    tokio::time::sleep(LOOK_FOR_STOP).await;
                }
            };
            tokio::select! {
                biased;
                () = stopped => Err("stopped".to_string()),
                answer = tokio::time::timeout(self.within, ask) => match answer {
                    Err(_) => Err("no answer in time".to_string()),
                    Ok(None) => Err("no service answered".to_string()),
                    Ok(Some(a)) => Ok(a),
                },
            }
        })?;
        Ok(Answer { text: crate::pii_filter::unmask(&answer.text, &marks), tokens: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::mpsc;
    use std::time::Instant;

    /// A service on this computer that answers once with `says` and hands back what it was asked.
    fn service(says: Option<&'static str>) -> (Thinker, mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let Ok(mut conn) = conn else { return };
                let mut got = Vec::new();
                let mut buf = [0u8; 4096];
                let whole = |got: &[u8]| {
                    let text = String::from_utf8_lossy(got).to_string();
                    let length = text.to_lowercase().split("content-length: ").nth(1).and_then(|r| r.split("\r\n").next()?.parse::<usize>().ok());
                    text.split_once("\r\n\r\n").is_some_and(|(_, body)| length.is_some_and(|l| body.len() >= l))
                };
                while !whole(&got) {
                    match conn.read(&mut buf) {
                        Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
                        _ => break,
                    }
                }
                if got.is_empty() {
                    continue; // only a look whether somebody is there
                }
                let _ = tx.send(String::from_utf8_lossy(&got).to_string());
                match says {
                    Some(says) => {
                        let body = serde_json::json!({ "choices": [{ "message": { "content": says } }] }).to_string();
                        let _ = write!(conn, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
                    }
                    None => std::thread::sleep(Duration::from_secs(20)),
                }
            }
        });
        let keys = ProviderKeys { own: Some(crate::thinker::test_own("custom", &base, "test-model")), ask_refused: true, ..Default::default() };
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        (Thinker { missing: None, keys, client, within: Duration::from_secs(10) }, rx)
    }

    fn request(user: &str) -> Request {
        Request { system: "one step", user: user.into() }
    }

    #[test]
    fn an_address_never_leaves_and_comes_back_in_the_answer() {
        let (mut model, asked) = service(Some("type 4 \"[MAIL_1]\" -> value 4 \"[MAIL_1]\""));
        let answer = model.ask(&request("TASK: email ann@example.com saying hi"), &|| false).unwrap();
        assert_eq!(answer.text, "type 4 \"ann@example.com\" -> value 4 \"ann@example.com\"");
        let sent = asked.recv().unwrap();
        assert!(!sent.contains("ann@example.com"), "{sent}");
        assert!(sent.contains("[MAIL_1]") && sent.contains("one step"), "{sent}");
    }

    #[test]
    fn a_stop_ends_the_wait_at_once() {
        let (mut model, _asked) = service(None);
        let begun = Instant::now();
        let got = model.ask(&request("TASK: open Notepad"), &|| begun.elapsed() > Duration::from_millis(300));
        assert!(got.is_err());
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
    }

    #[test]
    fn a_service_that_never_answers_is_given_up() {
        let (mut model, _asked) = service(None);
        model.within = Duration::from_millis(400);
        let begun = Instant::now();
        assert_eq!(model.ask(&request("TASK: open Notepad"), &|| false).unwrap_err(), "no answer in time");
        assert!(begun.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn the_model_for_steps_goes_first_unless_the_owner_chose_one() {
        let keys = steps_first(ProviderKeys { groq: "k".into(), ..Default::default() });
        assert_eq!(keys.own.as_ref().map(|o| (o.service.id, o.model)), Some(("groq", STEPS_MODEL)));
        let own = crate::thinker::test_own("openai", "https://api.openai.com/v1", "m");
        assert_eq!(steps_first(ProviderKeys { groq: "k".into(), own: Some(own), ..Default::default() }).own.unwrap().service.id, "openai");
        assert!(steps_first(ProviderKeys { gemini: "k".into(), ..Default::default() }).own.is_none());
    }

    /// In privacy mode, or without a key, nothing goes out: the question ends here.
    #[test]
    fn without_a_service_nothing_is_asked() {
        let cloud = ProviderKeys { groq: "k".into(), ..Default::default() };
        for none in [allowed(ProviderKeys::default(), false), allowed(cloud, true)] {
            let mut t = Thinker::with(none);
            assert!(t.keys.none() && t.missing.is_some());
            assert_eq!(t.ask(&request("hello"), &|| false).err().as_deref(), t.missing);
        }
    }

    #[test]
    fn privacy_mode_asks_only_this_computer() {
        let local = || crate::thinker::test_own("ollama", "http://127.0.0.1:11434/v1", "m");
        let cloud = || crate::thinker::test_own("openai", "https://api.openai.com/v1", "m");
        let keys = |own| ProviderKeys { groq: "k".into(), gemini: "k".into(), cerebras: "k".into(), own: Some(own), ..Default::default() };
        let left = allowed(keys(local()), true).unwrap();
        assert!(left.own.is_some() && left.groq.is_empty() && left.gemini.is_empty() && left.cerebras.is_empty());
        assert!(allowed(keys(cloud()), true).is_err());
        assert!(allowed(ProviderKeys { groq: "k".into(), ..Default::default() }, true).is_err());
        assert!(allowed(keys(cloud()), false).is_ok());
        assert!(allowed(ProviderKeys::default(), false).is_err(), "no service at all");
    }
}
