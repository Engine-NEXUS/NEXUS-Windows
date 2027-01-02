//! SystemCenter — Sub-Center for Windows Desktop UI Automation & Control Inspection.
//!
//! Derived from Microsoft UFO (UI-Focused Agent for Windows OS), providing
//! native Windows UI Automation (UIA) tree walking, control filtering,
//! active window management, and interactive element inspection.

use crate::center::{SubCenter, Validity};
use serde_json::Value;
use std::path::PathBuf;

pub struct SystemCenter;

impl SystemCenter {
    pub fn new() -> Self {
        SystemCenter
    }
}

impl Default for SystemCenter {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn slot_str(slots: &Value, key: &str) -> String {
    slots
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

impl SubCenter for SystemCenter {

    fn validate(&self, action: &str, slots: &Value) -> Validity {
        match action {
            "system_focus_app" | "focus_app" => {
                let target = slot_str(slots, "target");
                let app = slot_str(slots, "app");
                let title = slot_str(slots, "title");
                if target.is_empty() && app.is_empty() && title.is_empty() {
                    Validity::NeedSlot {
                        slot: "app",
                        prompt: "Which application window should I bring to focus, sir?".to_string(),
                    }
                } else {
                    Validity::Ok
                }
            }
            "system_click_element" | "click_element" => {
                let element = slot_str(slots, "element");
                let name = slot_str(slots, "name");
                let has_x = slots.get("x").and_then(|v| v.as_f64()).is_some();
                let has_y = slots.get("y").and_then(|v| v.as_f64()).is_some();

                if element.is_empty() && name.is_empty() && !(has_x && has_y) {
                    Validity::NeedSlot {
                        slot: "element",
                        prompt: "Which UI element or button should I click, sir?".to_string(),
                    }
                } else {
                    Validity::Ok
                }
            }
            "system_inspect_window" | "system_minimize_window" | "system_maximize_window" => {
                Validity::Ok
            }
            _ => Validity::Ok,
        }
    }
}

/// Locate Python bridge script `server/ufo/uia_engine.py`.
pub fn resolve_ufo_script_path() -> Option<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        manifest_dir.join("..").join("server").join("ufo").join("uia_engine.py"),
        manifest_dir.join("server").join("ufo").join("uia_engine.py"),
        PathBuf::from("server").join("ufo").join("uia_engine.py"),
    ];

    for candidate in candidates {
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use crate::center::SubCenter;

    #[test]
    fn test_system_center_validate_focus() {
        let center = SystemCenter::new();
        // Missing target
        let v1 = center.validate("system_focus_app", &json!({}));
        assert!(matches!(v1, Validity::NeedSlot { slot: "app", .. }));

        // With target
        let v2 = center.validate("system_focus_app", &json!({ "app": "notepad" }));
        assert_eq!(v2, Validity::Ok);
    }

    #[test]
    fn test_system_center_validate_click() {
        let center = SystemCenter::new();
        // Missing element
        let v1 = center.validate("system_click_element", &json!({}));
        assert!(matches!(v1, Validity::NeedSlot { slot: "element", .. }));

        // Named element
        let v2 = center.validate("system_click_element", &json!({ "name": "Submit" }));
        assert_eq!(v2, Validity::Ok);

        // Coordinates
        let v3 = center.validate("system_click_element", &json!({ "x": 100.0, "y": 200.0 }));
        assert_eq!(v3, Validity::Ok);
    }

    #[test]
    fn test_system_center_resolve_script_path() {
        let path = resolve_ufo_script_path();
        assert!(path.is_some(), "UFO script path should resolve in workspace");
    }
}
