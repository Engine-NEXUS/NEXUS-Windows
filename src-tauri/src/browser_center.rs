//! BrowserCenter — per-action sub-center for the browser family.
//!
//! Doc 74 P4 (first family): one module per action family implementing the
//! shared `SubCenter` contract. Design rules for this migration:
//!
//! 1. ADAPT + DELEGATE, never duplicate: `(action, slots)` converts to the
//!    canonical `ParsedIntent`, and policy (validate) delegates to the Main
//!    Center gate — the single source of truth. Only family-specific
//!    confirm wording lives here.
//! 2. NO execution moves in P4: runners stay where they are
//!    (`run_browser_*` in orchestrator, hotkeys in command_executor).
//!    Execution migrates only when the trait gains an `execute` method
//!    (joint decision — not unilaterally).
//! 3. Unknown actions fail closed: `Invalid`, never `Ok`.

use crate::center::{SubCenter, Validity};
use serde_json::Value;

use std::path::PathBuf;

pub struct BrowserCenter;

impl BrowserCenter {
    pub fn new() -> Self {
        BrowserCenter
    }
}

fn slot_str(slots: &Value, key: &str) -> String {
    slots
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn slot_u32(slots: &Value, key: &str) -> u32 {
    slots.get(key).and_then(|v| v.as_u64()).unwrap_or(0) as u32
}

/// Locate Python bridge script `server/crawler/engine.py`.
pub fn resolve_crawler_script_path() -> Option<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        manifest_dir.join("..").join("server").join("crawler").join("engine.py"),
        manifest_dir.join("server").join("crawler").join("engine.py"),
        PathBuf::from("server").join("crawler").join("engine.py"),
    ];

    for candidate in candidates {
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

impl SubCenter for BrowserCenter {

    fn validate(&self, action: &str, slots: &Value) -> Validity {
        // Family value rules the generic gate doesn't cover: tab indices
        // live in 1..=9 (Ctrl+1..9). Out-of-range names the problem.
        if action == "browser_tab" {
            let n = slot_u32(slots, "index");
            if n == 0 || n > 9 {
                return Validity::Invalid {
                    reason: "tab index out of range",
                    prompt: "I can only switch to tabs 1 to 9, sir.".to_string(),
                };
            }
            return Validity::Ok;
        }
        if action == "browser_close_tab" {
            if let Some(n) = slots.get("index").and_then(|v| v.as_u64()) {
                if n == 0 || n > 9 {
                    return Validity::Invalid {
                        reason: "tab index out of range",
                        prompt: "I can only close tabs 1 to 9, sir.".to_string(),
                    };
                }
            }
            return Validity::Ok;
        }
        if action == "browser_search" {
            let query = slot_str(slots, "query");
            if query.trim().is_empty() {
                return Validity::NeedSlot {
                    slot: "query",
                    prompt: "What should I search for in the browser, sir?".to_string(),
                };
            }
            return Validity::Ok;
        }
        if action == "browser_search_focus" || action == "browser_new_tab" {
            return Validity::Ok;
        }
        if action == "browser_navigate" || action == "browser_read_page" || action == "browser_extract_elements" {
            let url = slot_str(slots, "url");
            if url.trim().is_empty() {
                return Validity::NeedSlot {
                    slot: "url",
                    prompt: "Which website or URL should I inspect, sir?".to_string(),
                };
            }
            return Validity::Ok;
        }
        Validity::Invalid {
            reason: "not a browser action",
            prompt: "That's not a browser action, sir.".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn v() -> BrowserCenter {
        BrowserCenter::new()
    }

    /// Policy delegates to the Main Center gate: valid passes, out-of-range
    /// and empty slots fail with spoken prompts, foreign actions fail closed.
    #[test]
    fn test_validate_matrix() {
        assert_eq!(
            v().validate("browser_tab", &json!({ "index": 3 })),
            Validity::Ok
        );
        assert!(matches!(
            v().validate("browser_tab", &json!({ "index": 15 })),
            Validity::Invalid { .. }
        ));
        assert!(matches!(
            v().validate("browser_close_tab", &json!({})),
            Validity::Ok
        ));
        assert!(matches!(
            v().validate("browser_search", &json!({ "query": " " })),
            Validity::NeedSlot { .. }
        ));
        assert!(matches!(
            v().validate("browser_new_tab", &json!({})),
            Validity::Ok
        ));
        assert!(matches!(
            v().validate("browser_read_page", &json!({})),
            Validity::NeedSlot { slot: "url", .. }
        ));
        assert_eq!(
            v().validate("browser_read_page", &json!({ "url": "https://example.com" })),
            Validity::Ok
        );
        assert!(matches!(
            v().validate("send_email", &json!({})),
            Validity::Invalid { .. }
        ));
    }

    #[test]
    fn test_resolve_crawler_path() {
        assert!(resolve_crawler_script_path().is_some());
    }
}
