//! Which AI service does the thinking: any service the user has a key for (docs/changes/303).
//!
//! Three jobs, three services. Hearing stays with Groq or this computer (`stt.rs`), looking at the screen and at pictures
//! stays with Gemini (`vision.rs`). This file is only about the third: answering questions and deciding. The chosen service
//! is asked first; the free ones (`router.rs`) stay behind it for when it is slow, refuses, or has no credit left.
//!
//! One table, [`SERVICES`]. Nearly every service speaks OpenAI's chat format, so a new one is one row. Claude has its own.
//! A service that does not know a field answers HTTP 400: the question is then sent once more with only the fields every
//! service knows, and that is remembered for this model until NEXUS closes.

use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashSet;
use std::time::Duration;
use tauri::{AppHandle, Runtime};

pub(crate) const AUTO: &str = "auto";
pub(crate) const CLAUDE_VERSION: &str = "2026-10-21";
/// A model that thinks before it answers spends its thoughts from the same allowance as the answer.
const THINKING_ROOM: u32 = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// Groq, Gemini and Cerebras: `router.rs` has always asked them itself.
    Router,
    OpenAi,
    Claude,
}

pub(crate) struct Service {
    pub id: &'static str,
    pub label: &'static str,
    /// Which tab in Settings: `free`, `paid`, `open` or `own`.
    pub group: &'static str,
    pub hint: &'static str,
    pub key_url: &'static str,
    pub base: &'static str,
    /// Empty: the user has to name one.
    pub model: &'static str,
    pub format: Format,
    pub needs_key: bool,
}

/// Addresses and models read in the services' own documentation on 2026-12-28; Mistral's model name comes from the public
/// model list of OpenRouter. The user can type another model, so an old row is never a dead end.
pub(crate) const SERVICES: &[Service] = &[
    Service { id: "groq", label: "Groq", group: "free", hint: "Free and very fast. Also does the hearing.", key_url: "https://console.groq.com/keys", base: "https://api.groq.com/openai/v1", model: "openai/gpt-oss-120b", format: Format::Router, needs_key: true },
    Service { id: "gemini", label: "Google Gemini", group: "free", hint: "Has a free plan. Also looks at the screen and at pictures.", key_url: "https://aistudio.google.com/apikey", base: "https://generativelanguage.googleapis.com/v1beta", model: "gemini-flash-lite-latest", format: Format::Router, needs_key: true },
    Service { id: "cerebras", label: "Cerebras", group: "free", hint: "Fast, with a trial.", key_url: "https://cloud.cerebras.ai", base: "https://api.cerebras.ai/v1", model: "gpt-oss-120b", format: Format::Router, needs_key: true },
    Service { id: "anthropic", label: "Claude (Anthropic)", group: "paid", hint: "Claude Haiku 5.5 is the cheapest Claude model.", key_url: "https://platform.claude.com/settings/keys", base: "https://api.anthropic.com", model: "claude-haiku-5-5", format: Format::Claude, needs_key: true },
    Service { id: "openai", label: "OpenAI (GPT, Codex)", group: "paid", hint: "Needs an API key; a ChatGPT or Codex plan is not one.", key_url: "https://platform.openai.com/api-keys", base: "https://api.openai.com/v1", model: "gpt-6-luna", format: Format::OpenAi, needs_key: true },
    Service { id: "xai", label: "Grok (xAI)", group: "paid", hint: "xAI's Grok. Not the same company as Groq.", key_url: "https://console.x.ai", base: "https://api.x.ai/v1", model: "grok-4.20-0309-non-reasoning", format: Format::OpenAi, needs_key: true },
    Service { id: "meta", label: "Muse Spark (Meta)", group: "paid", hint: "Meta's own service. It may not be open in every country.", key_url: "https://developer.meta.com/ai/products/meta-model-api/", base: "https://api.meta.ai/v1", model: "muse-spark-1.1", format: Format::OpenAi, needs_key: true },
    Service { id: "deepseek", label: "DeepSeek", group: "open", hint: "Low price.", key_url: "https://platform.deepseek.com/api_keys", base: "https://api.deepseek.com", model: "deepseek-flash", format: Format::OpenAi, needs_key: true },
    Service { id: "zai", label: "GLM (Z.ai)", group: "open", hint: "A Coding Plan key needs the address https://api.z.ai/api/coding/paas/v4", key_url: "https://z.ai/manage-apikey/apikey-list", base: "https://api.z.ai/api/paas/v4", model: "glm-5.3-flash", format: Format::OpenAi, needs_key: true },
    Service { id: "mistral", label: "Mistral", group: "open", hint: "European service.", key_url: "https://console.mistral.ai/api-keys", base: "https://api.mistral.ai/v1", model: "mistral-5-nano", format: Format::OpenAi, needs_key: true },
    Service { id: "openrouter", label: "OpenRouter", group: "open", hint: "One key for models of many companies.", key_url: "https://openrouter.ai/keys", base: "https://openrouter.ai/api/v1", model: "openrouter/auto", format: Format::OpenAi, needs_key: true },
    Service { id: "ollama", label: "Ollama (this computer)", group: "own", hint: "Free and private. Needs a model you downloaded.", key_url: "https://ollama.com/download", base: "http://127.0.0.1:11434/v1", model: "", format: Format::OpenAi, needs_key: false },
    Service { id: "custom", label: "Another service", group: "own", hint: "Any service that speaks OpenAI's chat format.", key_url: "", base: "", model: "", format: Format::OpenAi, needs_key: false },
];

pub(crate) fn service(id: &str) -> Option<&'static Service> {
    SERVICES.iter().find(|s| s.id == id)
}

/// The service that was chosen, ready to be asked.
#[derive(Clone)]
pub(crate) struct Own {
    pub service: &'static Service,
    pub base: String,
    pub model: &'static str,
    key: String,
}

impl Own {
    pub(crate) fn key(&self) -> &str {
        &self.key
    }
}

impl std::fmt::Debug for Own {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} (key {})", self.service.id, self.model, if self.key.is_empty() { "none" } else { "set" })
    }
}

/// `router.rs` passes model names around as `&'static str`. Each name a user ever types is kept once.
fn kept(name: &str) -> &'static str {
    static NAMES: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut guard = NAMES.lock();
    let names = guard.get_or_insert_with(HashSet::new);
    if let Some(n) = names.get(name) {
        return n;
    }
    let n: &'static str = Box::leak(name.to_string().into_boxed_str());
    names.insert(n);
    n
}

/// A typed address, tidied. The key and every question go there: only https, or a program on this computer. Pure.
pub(crate) fn tidy_base(raw: &str) -> Result<String, String> {
    let mut u = raw.trim().trim_end_matches('/').to_string();
    for tail in ["/chat/completions", "/messages", "/models"] {
        if let Some(rest) = u.strip_suffix(tail) {
            u = rest.trim_end_matches('/').to_string();
        }
    }
    let url = tauri::Url::parse(&u).map_err(|_| "That is not a web address. It should start with https://".to_string())?;
    if !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() {
        return Err("Give only the address, without a name, a key or anything after a question mark.".into());
    }
    match (url.scheme(), url.host_str().unwrap_or("")) {
        ("https", host) if !host.is_empty() => Ok(u),
        ("http", "localhost" | "127.0.0.1" | "[::1]") => Ok(u),
        _ => Err("The address must start with https:// (http is only allowed for a program on this computer).".into()),
    }
}

/// What the settings say about one service: (model, address), with the table's values where nothing was typed. Pure.
fn chosen_in(json: &serde_json::Value, s: &Service) -> (String, String) {
    let typed = |map: &str| json[map][s.id].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    let base = typed("aiBaseUrls").and_then(|b| tidy_base(&b).ok()).unwrap_or_else(|| s.base.to_string());
    (typed("aiModels").unwrap_or_else(|| s.model.to_string()), base)
}

fn active_in(json: &serde_json::Value) -> &str {
    json["activeAiProvider"].as_str().filter(|id| service(id).is_some()).unwrap_or(AUTO)
}

/// The service `id` as the settings describe it; `None` when a key, a model or an address is missing. Pure.
fn own_from(json: &serde_json::Value, id: &str, key: &str) -> Option<Own> {
    let s = service(id)?;
    let (model, base) = chosen_in(json, s);
    let ready = !(model.is_empty() || base.is_empty() || (s.needs_key && key.is_empty()));
    ready.then(|| Own { service: s, base, model: kept(&model), key: key.to_string() })
}

/// Groq with this model first, for work that another than its usual model does better.
pub(crate) fn groq_with(model: &'static str, key: &str) -> Option<Own> {
    let s = service("groq")?;
    (!key.is_empty()).then(|| Own { service: s, base: s.base.to_string(), model, key: key.to_string() })
}

/// The chosen thinker, or `None` for "NEXUS chooses" and for a choice that is not complete.
pub(crate) fn chosen<R: Runtime>(app: &AppHandle<R>) -> Option<Own> {
    let json = crate::commands::read_settings_json(app)?;
    let id = active_in(&json);
    if id == AUTO {
        return None;
    }
    let own = own_from(&json, id, &crate::commands::read_api_key(app, id));
    if own.is_none() {
        tracing::warn!("thinker: {id} is chosen but has no key, model or address yet; the free services answer");
    }
    own
}

// ─── One question ───────────────────────────────────────────────────────

/// Models that answered 400 to a field; they get [`plain`] requests.
static PLAIN: Mutex<Option<HashSet<(&'static str, &'static str)>>> = Mutex::new(None);

/// Only what every service of this format knows. Pure.
fn plain(own: &Own, system: &str, max_tokens: u32, prompt: &str, stream: bool) -> serde_json::Value {
    let mut body = match own.service.format {
        Format::Claude => serde_json::json!({
            "model": own.model, "max_tokens": max_tokens + THINKING_ROOM, "system": system,
            "messages": [{ "role": "user", "content": prompt }],
        }),
        _ => serde_json::json!({
            "model": own.model,
            "messages": [{ "role": "system", "content": system }, { "role": "user", "content": prompt }],
        }),
    };
    if stream {
        body["stream"] = true.into();
    }
    body
}

/// [`plain`] with what makes this service quick: little thinking for a spoken answer, a limit on the length. Pure.
pub(crate) fn body(own: &Own, system: &str, max_tokens: u32, prompt: &str, spoken: bool, stream: bool) -> serde_json::Value {
    let mut b = plain(own, system, max_tokens, prompt, stream);
    let effort = if spoken { "low" } else { "medium" };
    match own.service.id {
        // Claude takes no temperature any more. Low effort may skip the thinking altogether.
        "anthropic" => b["output_config"] = serde_json::json!({ "effort": effort }),
        "openai" | "meta" => {
            b["max_completion_tokens"] = (max_tokens + THINKING_ROOM).into();
            b["reasoning_effort"] = effort.into();
        }
        // It thinks by default, and that would delay every spoken answer.
        "deepseek" => {
            b["max_tokens"] = max_tokens.into();
            b["thinking"] = serde_json::json!({ "type": "disabled" });
        }
        _ => b["max_tokens"] = (max_tokens + THINKING_ROOM).into(),
    }
    b
}

fn with_key(own: &Own, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    match own.service.format {
        Format::Claude => req.header("x-api-key", &own.key).header("anthropic-version", CLAUDE_VERSION),
        _ if own.key.is_empty() => req,
        _ => req.bearer_auth(&own.key),
    }
}

fn address(own: &Own, what: &str) -> String {
    match own.service.format {
        Format::Claude => format!("{}/v1/{what}", own.base.trim_end_matches("/v1")),
        _ => format!("{}/{what}", own.base),
    }
}

/// Does this 400 say that a field is not known (and not that the account is empty or the question too long)? Pure.
fn about_a_field(status: u16, reply: &str) -> bool {
    let r = reply.to_lowercase();
    matches!(status, 400 | 422) && !["credit", "balance", "billing", "quota", "api key", "api_key", "too long"].iter().any(|w| r.contains(w))
}

/// The two ends of [`send`] in which the service never said no.
const NOT_IN_TIME: &str = "no response in time";
const NOT_REACHED: &str = "request failed";
const NOT_RUNNING: &str = "nothing answers at that address on this computer; is the program running?";

/// Whether the service itself refused, for the cost page: `None` when it was only too slow, because it may have done the work.
pub(crate) fn said_no(error: &str) -> Option<bool> {
    (error != NOT_IN_TIME).then(|| !error.starts_with(NOT_REACHED) && error != NOT_RUNNING)
}

/// Ask. Refusals are remembered here (`cloud_refusals`), so the next question does not wait for the same answer again.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn send(
    own: &Own,
    system: &str,
    max_tokens: u32,
    prompt: &str,
    spoken: bool,
    stream: bool,
    client: &reqwest::Client,
    within: Duration,
) -> Result<reqwest::Response, String> {
    let lane = (own.service.id, own.model);
    if own.base.starts_with("http://") {
        let place = tauri::Url::parse(&own.base).ok().and_then(|u| Some(format!("http://{}:{}", u.host_str()?, u.port_or_known_default()?)));
        let open = tokio::task::spawn_blocking(move || place.is_some_and(|p| crate::local_pointer::listening(&p))).await.unwrap_or(false);
        if !open {
            return Err(NOT_RUNNING.into());
        }
    }
    let url = address(own, if own.service.format == Format::Claude { "messages" } else { "chat/completions" });
    let mut simple = PLAIN.lock().as_ref().is_some_and(|p| p.contains(&lane));
    loop {
        let json = if simple { plain(own, system, max_tokens, prompt, stream) } else { body(own, system, max_tokens, prompt, spoken, stream) };
        crate::usage_counter::bump("llm");
        let sent = tokio::time::timeout(within, with_key(own, client.post(&url)).json(&json).send()).await;
        let resp = match sent {
            Err(_) => return Err(NOT_IN_TIME.into()),
            // without_url: the address may be private, and the text ends up in the log
            Ok(Err(e)) => return Err(format!("{NOT_REACHED}: {}", e.without_url())),
            Ok(Ok(r)) => r,
        };
        let status = resp.status().as_u16();
        if resp.status().is_success() {
            crate::cloud_refusals::note_answer(lane.0, lane.1);
            crate::cloud_refusals::log_remaining(lane.0, lane.1, resp.headers());
            return Ok(resp);
        }
        let retry = crate::cloud_refusals::retry_header(resp.headers());
        let reply = tokio::time::timeout(Duration::from_secs(2), resp.text()).await.ok().and_then(Result::ok).unwrap_or_default();
        if !simple && about_a_field(status, &reply) {
            tracing::info!("thinker: {} {} refused a field, asking again with the plain fields", lane.0, lane.1);
            PLAIN.lock().get_or_insert_with(HashSet::new).insert(lane);
            simple = true;
            continue;
        }
        crate::cloud_refusals::note_reply(lane.0, lane.1, status, retry.as_deref(), &reply);
        return Err(in_words(status, &reply));
    }
}

/// An error reply in words a user can act on. Pure.
fn in_words(status: u16, reply: &str) -> String {
    let said: String = serde_json::from_str::<serde_json::Value>(reply)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().or(v["error"].as_str()).or(v["message"].as_str()).or(v["detail"].as_str()).map(str::to_string))
        .unwrap_or_default()
        .chars()
        .take(160)
        .collect();
    match status {
        401 => "the service rejects the key".into(),
        402 => "the account has no credit left".into(),
        400 if crate::cloud_refusals::wrong_key(reply) => "the service rejects the key".into(),
        400 if said.to_lowercase().contains("credit balance") => "the account has no credit left".into(),
        403 => "the key may not use this model".into(),
        404 => "the service does not know this model or address".into(),
        429 => "the limit of this key is reached for now".into(),
        s if said.is_empty() => format!("HTTP {s}"),
        s => format!("HTTP {s}: {said}"),
    }
}

/// The answer in a complete (not streamed) reply. Pure.
pub(crate) fn answer_in(format: Format, reply: &serde_json::Value) -> Result<String, String> {
    let text = match format {
        Format::Claude if reply["stop_reason"] == "refusal" => return Err("the model declined this question".into()),
        // a reply can begin with thinking blocks: take the text ones, wherever they are
        Format::Claude => reply["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect(),
        _ => reply["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string(),
    };
    let mut thoughts = Thoughts::default();
    let text = format!("{}{}", thoughts.pass(&text), thoughts.rest()).trim().to_string();
    if text.is_empty() { Err("empty response".into()) } else { Ok(text) }
}

/// One piece of Claude's streamed answer; thinking is skipped. Pure.
pub(crate) fn claude_delta(payload: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(payload).ok()?;
    let text = (v["type"] == "content_block_delta").then(|| v["delta"]["text"].as_str())??;
    (!text.is_empty()).then(|| text.to_string())
}

/// A stream can fail after it began with HTTP 200, or Claude can decline half-way. Pure.
pub(crate) fn stream_trouble(payload: &str) -> Option<String> {
    if !payload.contains("\"error\"") && !payload.contains("\"refusal\"") {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(payload).ok()?;
    if v["delta"]["stop_reason"] == "refusal" {
        return Some("the model declined this question".into());
    }
    v["error"].is_object().then(|| v["error"]["message"].as_str().unwrap_or("the service reported an error").chars().take(160).collect())
}

/// Some models on this computer write their thoughts into the answer, between `<think>` marks at its start. They must not
/// be spoken.
#[derive(Default)]
pub(crate) struct Thoughts {
    held: String,
    state: Place,
}

#[derive(Default, PartialEq)]
enum Place {
    #[default]
    Start,
    Inside,
    Answer,
}

impl Thoughts {
    /// What of this piece may be used now.
    pub(crate) fn pass(&mut self, piece: &str) -> String {
        const OPEN: &str = "<think>";
        const CLOSE: &str = "</think>";
        if self.state == Place::Answer {
            return piece.to_string();
        }
        self.held.push_str(piece);
        if self.state == Place::Start {
            let seen = self.held.trim_start();
            if seen.starts_with(OPEN) {
                self.state = Place::Inside;
            } else if OPEN.starts_with(seen) {
                return String::new(); // too short to tell
            } else {
                self.state = Place::Answer;
                return std::mem::take(&mut self.held);
            }
        }
        match self.held.find(CLOSE) {
            Some(at) => {
                self.state = Place::Answer;
                std::mem::take(&mut self.held)[at + CLOSE.len()..].trim_start().to_string()
            }
            None => String::new(),
        }
    }

    /// What was held back because it was too short to tell.
    pub(crate) fn rest(&mut self) -> String {
        if self.state == Place::Start { std::mem::take(&mut self.held) } else { String::new() }
    }
}

/// Open the connection to the chosen service while the user is still speaking. Asks for the model list, which is free.
pub(crate) async fn warm(own: &Own, client: &reqwest::Client) {
    if own.base.starts_with("https://") {
        let _ = with_key(own, client.get(address(own, "models"))).timeout(Duration::from_secs(4)).send().await;
    }
}

// ─── Settings ───────────────────────────────────────────────────────────

/// The free request that shows whether a key works, at the address the user set: (address, header, before the key).
pub(crate) fn key_request<R: Runtime>(app: &AppHandle<R>, id: &str) -> Option<(String, &'static str, &'static str)> {
    let s = service(id)?;
    // OpenRouter shows its model list to everybody, so it says nothing about a key.
    if s.format == Format::Router || s.id == "openrouter" {
        return None;
    }
    let (_, base) = chosen_in(&crate::commands::read_settings_json(app).unwrap_or_default(), s);
    if base.is_empty() {
        return None;
    }
    Some(match s.format {
        Format::Claude => (format!("{}/v1/models", base.trim_end_matches("/v1")), "x-api-key", ""),
        _ => (format!("{base}/models"), "authorization", "Bearer "),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThinkerRow {
    id: &'static str,
    label: &'static str,
    group: &'static str,
    hint: &'static str,
    key_url: &'static str,
    needs_key: bool,
    has_key: bool,
    masked: String,
    model: String,
    default_model: &'static str,
    base_url: String,
    default_base_url: &'static str,
    /// Key, model and address are there.
    ready: bool,
}

#[derive(Debug, Serialize)]
pub struct ThinkerList {
    active: String,
    services: Vec<ThinkerRow>,
}

/// IPC: every service that can think, and which one is chosen.
#[tauri::command]
pub fn thinker_list<R: Runtime>(app: AppHandle<R>) -> ThinkerList {
    let json = crate::commands::read_settings_json(&app).unwrap_or_default();
    let services = SERVICES
        .iter()
        .map(|s| {
            let key = crate::commands::read_api_key(&app, s.id);
            let (model, base_url) = chosen_in(&json, s);
            ThinkerRow {
                id: s.id,
                label: s.label,
                group: s.group,
                hint: s.hint,
                key_url: s.key_url,
                needs_key: s.needs_key,
                has_key: !key.is_empty(),
                masked: crate::api_keys::mask(&key),
                ready: own_from(&json, s.id, &key).is_some(),
                model,
                default_model: s.model,
                base_url,
                default_base_url: s.base,
            }
        })
        .collect();
    ThinkerList { active: active_in(&json).to_string(), services }
}

/// The settings to write for a changed model, address or choice. An empty model or address means the usual one. Pure.
fn patch_for(json: &serde_json::Value, s: Option<&Service>, model: Option<&str>, base: Option<&str>, active: bool) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let mut patch = serde_json::Map::new();
    if let Some(s) = s {
        let base = match base.map(str::trim) {
            Some("") => Some(String::new()),
            // Groq, Gemini and Cerebras have one address
            Some(b) if s.format != Format::Router => Some(tidy_base(b)?),
            _ => None,
        };
        for (map, value, usual) in [("aiModels", model.map(|m| m.trim().to_string()), s.model), ("aiBaseUrls", base, s.base)] {
            let Some(value) = value else { continue };
            if value.chars().any(|c| c.is_whitespace() || c.is_control()) || value.len() > 200 {
                return Err("That name has a space in it or is too long.".into());
            }
            let mut all = json[map].as_object().cloned().unwrap_or_default();
            if value.is_empty() || value == usual { all.remove(s.id) } else { all.insert(s.id.to_string(), value.into()) };
            patch.insert(map.into(), all.into());
        }
    }
    if active {
        patch.insert("activeAiProvider".into(), s.map_or(AUTO, |s| s.id).into());
    }
    Ok(patch)
}

/// IPC: choose the thinker (`service` "auto" = NEXUS chooses), or change a service's model or address.
#[tauri::command]
pub fn thinker_set<R: Runtime>(app: AppHandle<R>, service: String, model: Option<String>, base_url: Option<String>, active: bool) -> Result<ThinkerList, String> {
    let s = self::service(&service);
    if s.is_none() && service != AUTO {
        return Err(format!("unknown service: {service}"));
    }
    let json = crate::commands::read_settings_json(&app).unwrap_or_default();
    let patch = patch_for(&json, s, model.as_deref(), base_url.as_deref(), active)?;
    if !patch.is_empty() {
        crate::commands::settings_patch(app.clone(), patch)?;
        // another model or address may work where the last one was refused
        if let Some(s) = s {
            crate::cloud_refusals::clear(s.id);
            if let Some(p) = PLAIN.lock().as_mut() {
                p.retain(|(id, _)| *id != s.id);
            }
        }
    }
    let list = thinker_list(app);
    tracing::info!("thinker: {} is chosen", list.active);
    Ok(list)
}

/// Models that cannot answer a question. Pure.
fn can_chat(id: &str) -> bool {
    !["whisper", "tts", "embed", "image", "guard", "moderation", "transcribe", "orpheus", "realtime", "rerank", "ocr", "audio", "veo", "imagen"].iter().any(|w| id.to_lowercase().contains(w))
}

/// The model names in a service's own list, whatever shape it has. Pure.
fn models_in(reply: &serde_json::Value) -> Vec<String> {
    let rows = reply["data"].as_array().or_else(|| reply["models"].as_array());
    let mut all: Vec<String> = rows
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str().or_else(|| m["name"].as_str()))
        .map(|m| m.trim_start_matches("models/").to_string())
        .filter(|m| can_chat(m))
        .collect();
    all.sort();
    all.dedup();
    all
}

/// IPC: the models this key can use, from the service itself. Free.
#[tauri::command]
pub async fn thinker_models<R: Runtime>(app: AppHandle<R>, service: String) -> Result<Vec<String>, String> {
    let s = self::service(&service).ok_or("unknown service")?;
    let key = crate::commands::read_api_key(&app, s.id);
    let (_, base) = chosen_in(&crate::commands::read_settings_json(&app).unwrap_or_default(), s);
    if base.is_empty() || (s.needs_key && key.is_empty()) {
        return Ok(Vec::new());
    }
    let own = Own { service: s, base, model: "", key };
    let mut req = crate::router::shared_client().get(address(&own, "models"));
    req = if s.id == "gemini" { req.header("x-goog-api-key", &own.key).query(&[("pageSize", "200")]) } else { with_key(&own, req) };
    let resp = req.timeout(Duration::from_secs(8)).send().await.map_err(|_| "The service did not answer.".to_string())?;
    if !resp.status().is_success() {
        return Err(in_words(resp.status().as_u16(), &resp.text().await.unwrap_or_default()));
    }
    Ok(models_in(&resp.json().await.map_err(|_| "The list could not be read.".to_string())?))
}

#[derive(Debug, Serialize)]
pub struct ThinkerTest {
    ok: bool,
    text: String,
    ms: u64,
}

/// IPC: ask the service one very short question with the saved key, model and address. This is the only test that also
/// shows a missing credit or a wrong model name; with a paid service it costs a tiny part of a cent.
#[tauri::command]
pub async fn thinker_test<R: Runtime>(app: AppHandle<R>, service: String) -> Result<ThinkerTest, String> {
    let s = self::service(&service).ok_or("unknown service")?;
    let json = crate::commands::read_settings_json(&app).unwrap_or_default();
    let Some(own) = own_from(&json, s.id, &crate::commands::read_api_key(&app, s.id)) else {
        let text = if s.needs_key { "No key is saved." } else { "Set the address and the model first." };
        return Ok(ThinkerTest { ok: false, text: text.into(), ms: 0 });
    };
    let started = std::time::Instant::now();
    let answer = crate::router::ask_one(&own, "You are a connection test. Reply with the single word: ready.", "Are you there?").await;
    let ms = started.elapsed().as_millis() as u64;
    tracing::info!("thinker: test of {own:?}: {} in {ms} ms", answer.as_ref().map_or_else(|e| e.as_str(), |_| "answered"));
    Ok(match answer {
        Ok(_) => ThinkerTest { ok: true, text: format!("{} answered in {:.1} s.", own.model, ms as f64 / 1000.0), ms },
        Err(e) => ThinkerTest { ok: false, text: format!("It did not work: {e}."), ms },
    })
}

#[cfg(test)]
pub(crate) fn test_own(id: &str, base: &str, model: &str) -> Own {
    Own { service: service(id).unwrap(), base: base.into(), model: kept(model), key: "test-key-0123456789".into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_table_is_sound() {
        let mut ids = HashSet::new();
        for s in SERVICES {
            assert!(ids.insert(s.id), "{} is there twice", s.id);
            assert!(["free", "paid", "open", "own"].contains(&s.group), "{}", s.id);
            assert!(s.base.is_empty() || tidy_base(s.base).as_deref() == Ok(s.base), "{}", s.id);
            assert!(s.id == "ollama" || crate::api_keys::service_known(s.id), "{} has no place for its key", s.id);
            assert!(!s.needs_key || (!s.model.is_empty() && !s.base.is_empty()), "{} must work with only a key", s.id);
        }
    }

    #[test]
    fn a_key_only_goes_to_https_or_to_this_computer() {
        assert_eq!(tidy_base(" https://api.z.ai/api/paas/v4/chat/completions ").as_deref(), Ok("https://api.z.ai/api/paas/v4"));
        assert_eq!(tidy_base("http://localhost:1234/v1/").as_deref(), Ok("http://localhost:1234/v1"));
        for bad in ["http://example.com/v1", "http://localhost.example.com", "ftp://x.y", "api.openai.com", "https://me:pw@x.y", "https://x.y/v1?key=1", ""] {
            assert!(tidy_base(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_choice_needs_a_key_a_model_and_an_address() {
        let j = json!({ "activeAiProvider": "anthropic", "aiModels": { "zai": "glm-5.4" }, "aiBaseUrls": { "zai": "https://api.z.ai/api/coding/paas/v4", "xai": "http://evil.example" } });
        assert_eq!(active_in(&j), "anthropic");
        assert_eq!(active_in(&json!({ "activeAiProvider": "nobody" })), AUTO);
        assert_eq!(active_in(&json!({})), AUTO);
        assert!(own_from(&j, "anthropic", "").is_none(), "no key");
        assert_eq!(own_from(&j, "anthropic", "k").unwrap().model, "claude-haiku-5-5");
        let z = own_from(&j, "zai", "k").unwrap();
        assert_eq!((z.model, z.base.as_str()), ("glm-5.4", "https://api.z.ai/api/coding/paas/v4"));
        assert_eq!(own_from(&j, "xai", "k").unwrap().base, "https://api.x.ai/v1", "a bad address in the file is not used");
        assert!(own_from(&j, "ollama", "").is_none(), "no model named yet");
        assert!(own_from(&json!({ "aiModels": { "ollama": "qwen3" } }), "ollama", "").is_some(), "needs no key");
        assert!(!format!("{:?}", own_from(&j, "zai", "very-secret").unwrap()).contains("secret"));
    }

    #[test]
    fn a_change_keeps_what_was_set_for_the_other_services() {
        let j = json!({ "aiModels": { "zai": "glm-5.4", "openai": "gpt-6.2-sol" } });
        let p = patch_for(&j, service("openai"), Some(" gpt-6.1-terra "), None, true).unwrap();
        assert_eq!(serde_json::Value::from(p), json!({ "aiModels": { "zai": "glm-5.4", "openai": "gpt-6.1-terra" }, "activeAiProvider": "openai" }));
        let p = patch_for(&j, service("openai"), Some(""), Some(""), false).unwrap();
        assert_eq!(serde_json::Value::from(p), json!({ "aiModels": { "zai": "glm-5.4" }, "aiBaseUrls": {} }), "empty is the usual one again");
        assert_eq!(serde_json::Value::from(patch_for(&j, None, None, None, true).unwrap()), json!({ "activeAiProvider": "auto" }));
        assert!(patch_for(&j, service("custom"), None, Some("http://example.com"), false).is_err());
        assert!(patch_for(&j, service("custom"), Some("two words"), None, false).is_err());
    }

    #[test]
    fn each_service_gets_only_fields_it_documents() {
        let b = |id: &str, spoken| body(&test_own(id, "https://x.y", "m"), "sys", 300, "hi", spoken, true);
        let claude = b("anthropic", true);
        assert_eq!(claude, json!({ "model": "m", "max_tokens": 1324, "system": "sys", "messages": [{ "role": "user", "content": "hi" }], "stream": true, "output_config": { "effort": "low" } }));
        assert_eq!(b("anthropic", false)["output_config"]["effort"], "medium");
        let gpt = b("openai", true);
        assert_eq!((gpt["max_completion_tokens"].as_u64(), gpt["reasoning_effort"].as_str()), (Some(1324), Some("low")));
        assert!(gpt.get("max_tokens").is_none() && gpt.get("temperature").is_none());
        assert_eq!(b("deepseek", true)["thinking"]["type"], "disabled");
        assert_eq!(b("custom", true)["max_tokens"], 1324);
        assert_eq!(b("custom", true)["messages"][0]["role"], "system");
    }

    #[test]
    fn only_an_unknown_field_is_worth_a_second_try() {
        assert!(about_a_field(400, "Unsupported parameter: 'reasoning_effort'"));
        assert!(about_a_field(422, "extra inputs are not permitted"));
        for (status, reply) in [(400, "Your credit balance is too low"), (401, "no"), (404, "no such model"), (400, "API_KEY_INVALID"), (400, "prompt is too long"), (500, "")] {
            assert!(!about_a_field(status, reply), "{status} {reply}");
        }
        assert_eq!(in_words(400, r#"{"code":"invalid-argument","error":"Incorrect API key provided."}"#), "the service rejects the key");
        assert_eq!(in_words(422, r#"{"detail":"no such field"}"#), "HTTP 422: no such field");
        assert_eq!(in_words(400, r#"{"error":{"message":"Your credit balance is too low to access the API"}}"#), "the account has no credit left");
    }

    #[test]
    fn answers_are_read_without_the_thinking() {
        let c = json!({ "stop_reason": "end_turn", "content": [{ "type": "thinking", "thinking": "" }, { "type": "text", "text": "Paris." }] });
        assert_eq!(answer_in(Format::Claude, &c).as_deref(), Ok("Paris."));
        assert!(answer_in(Format::Claude, &json!({ "stop_reason": "refusal", "content": [] })).is_err());
        let o = |t: &str| json!({ "choices": [{ "message": { "content": t } }] });
        assert_eq!(answer_in(Format::OpenAi, &o("<think>\nhm, France\n</think>\n\nParis.")).as_deref(), Ok("Paris."));
        assert_eq!(answer_in(Format::OpenAi, &o("<b")).as_deref(), Ok("<b"));
        assert!(answer_in(Format::OpenAi, &o("<think>never ends")).is_err());
        assert_eq!(claude_delta(r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Hi"}}"#).as_deref(), Some("Hi"));
        assert_eq!(claude_delta(r#"{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hm"}}"#), None);
        assert_eq!(claude_delta(r#"{"type":"message_stop"}"#), None);
        assert!(stream_trouble(r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#).is_some());
        assert!(stream_trouble(r#"{"type":"message_delta","delta":{"stop_reason":"refusal"}}"#).is_some());
        assert!(stream_trouble(r#"{"choices":[{"delta":{"content":"an \"error\" is a mistake"}}]}"#).is_none());
        assert!(stream_trouble(r#"{"error":null,"choices":[]}"#).is_none());
    }

    #[test]
    fn thoughts_are_dropped_however_the_stream_is_cut() {
        let whole = "<think>first, France\nthen</think>\n\nThe capital is Paris.";
        for size in 1..whole.len() {
            let (mut t, mut out) = (Thoughts::default(), String::new());
            for piece in whole.as_bytes().chunks(size) {
                out.push_str(&t.pass(std::str::from_utf8(piece).unwrap()));
            }
            out.push_str(&t.rest());
            assert_eq!(out.trim(), "The capital is Paris.", "pieces of {size}");
        }
        let mut t = Thoughts::default();
        assert_eq!(t.pass("Hello"), "Hello", "an ordinary answer is not held back");
    }

    #[test]
    fn model_lists_of_all_shapes_are_read() {
        assert_eq!(models_in(&json!({ "data": [{ "id": "b" }, { "id": "a" }, { "id": "whisper-large-v3" }] })), ["a", "b"]);
        assert_eq!(models_in(&json!({ "models": [{ "name": "models/gemini-flash" }, { "name": "models/embedding-1" }] })), ["gemini-flash"]);
        assert!(models_in(&json!({ "error": "x" })).is_empty());
    }
}
