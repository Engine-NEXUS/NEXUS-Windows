#![allow(dead_code)]

use super::types::AlertUrgency;
use tauri::{AppHandle, Emitter, Manager, Runtime};

// ─── Sentinel orb-landing payload (tracking-first contract) ───────────
// Builds the exact `orchestrator:sentinel-alert` wire shape from the Orb UI
// & Landing Specification. Pure + tested; the polling loop below only
// fills it in and emits it.

/// Deterministic brand palette for org avatars (domain-hashed fallback
/// until an organization directory exists).
const ORG_BRAND_COLORS: &[&str] = &[
    "#4285F4", "#EA4335", "#FBBC04", "#34A853", "#8E24AA", "#00ACC1", "#F4511E", "#3949AB",
];

/// Derive an organization block from a sender string
/// ("Dr. Henderson <henderson@acme.edu>" → Acme/acme.edu).
/// Fallback only — a real org directory should replace this (follow-up).
pub fn organization_from_sender(sender: &str) -> super::types::AlertOrganization {
    let email = sender
        .rfind('<')
        .and_then(|l| sender.rfind('>').map(|r| sender[l + 1..r].to_string()))
        .unwrap_or_else(|| sender.to_string());
    let domain = email
        .rfind('@')
        .map(|i| email[i + 1..].trim().to_lowercase())
        .filter(|d| !d.is_empty() && d.contains('.'))
        .unwrap_or_else(|| "unknown".to_string());
    let stem = domain.split('.').next().unwrap_or("unknown");
    let mut name_chars = stem.chars();
    let name = match name_chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + name_chars.as_str(),
        None => "Unknown".to_string(),
    };
    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let initials = if initials.len() >= 2 {
        initials
    } else {
        name.chars().take(2).collect::<String>().to_uppercase()
    };
    let hash: usize = domain.bytes().map(|b| b as usize).sum();
    super::types::AlertOrganization {
        name,
        brand_color: ORG_BRAND_COLORS[hash % ORG_BRAND_COLORS.len()].to_string(),
        avatar_fallback_initials: initials,
        domain,
    }
}

/// Build the spec payload. `deadline` is (previous, new) for deadline
/// motion, None for replies/attachments. `is_extended` defaults true —
/// direction needs date parsing (follow-up); urgency mirrors the existing
/// synthesis semantics (deadline High, reply Medium, attachment Low).
pub fn build_alert_payload(
    kind: &str,
    watch: &super::types::ThreadWatchTarget,
    sender: &str,
    snippet: &str,
    deadline: Option<(String, String)>,
    urgency: AlertUrgency,
    spoken: String,
) -> super::types::SentinelAlertPayload {
    let org = organization_from_sender(sender);
    let deadline_block = match deadline {
        Some((previous_deadline, new_deadline)) => {
            Some(super::types::AlertDeadline {
                is_extended: true,
                previous_deadline,
                new_deadline,
                urgency,
            })
        }
        None => None,
    };
    super::types::SentinelAlertPayload {
        alert_id: format!("sentinel_{kind}_{}", crate::util::unix_secs()),
        source: "Gmail".to_string(),
        account_email: watch.account_email.clone(),
        organization: org,
        context: super::types::AlertContext {
            thread_id: watch.thread_id.clone(),
            subject: watch.subject.clone(),
            sender: sender.to_string(),
            snippet: snippet.to_string(),
        },
        deadline: deadline_block,
        landing_animation: super::types::LandingAnimation {
            initial_state: "incoming_pulse".to_string(),
            docked_state: "side_pill_pill".to_string(),
            auto_collapse_after_ms: 7000,
        },
        spoken_notification: spoken,
    }
}

/// Triggers an immediate proactive check and ensures background sentinel polling loop is active.
pub fn trigger_proactive_check<R: Runtime>(app: AppHandle<R>) {
    tauri::async_runtime::spawn(async move {
        poll_sentinel_targets(&app).await;
    });
}

/// Start background sentinel polling loop.
pub fn start_sentinel_poller<R: Runtime>(app: AppHandle<R>) {
    tauri::async_runtime::spawn(async move {
        tracing::info!("sentinel: background proactive polling loop started");
        println!("[SENTINEL] Background proactive sentinel poller online (interval: 15s)");
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(15)).await;
            if crate::focus_mode::paused() {
                crate::focus_mode::defer_log("sentinel_poller");
                continue;
            }
            poll_sentinel_targets(&app).await;
        }
    });
}

/// Polls active targets from memory and checks for updates.
pub async fn poll_sentinel_targets<R: Runtime>(app: &AppHandle<R>) {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from(crate::app_dirs::APP_ID));

    let watches = crate::memory::load_mail_watches(&app_data_dir);
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    let active_watches: Vec<_> = watches
        .into_iter()
        .filter(|w| {
            if w.status != crate::google::types::WatchStatus::Active {
                return false;
            }
            // Synthetic local screen thread targets expire after 2 hours
            if w.thread_id.starts_with("screen_thread_") && now_ms.saturating_sub(w.created_at_ms) > 2 * 3600 * 1000 {
                return false;
            }
            true
        })
        .collect();

    if active_watches.is_empty() {
        return;
    }

    // If no Google auth is available, don't spam poll cycle lines every 15 seconds
    let has_any_token = crate::auth_vault::get_token_for_google_account(None).is_some()
        || crate::google::auth::GoogleAuth::get_access_token().is_ok()
        || !crate::auth_vault::get_google_accounts().is_empty();

    if !has_any_token {
        static NOTED_NO_AUTH: std::sync::atomic::AtomicBool =
            std::sync::atomic::AtomicBool::new(false);
        if !NOTED_NO_AUTH.swap(true, std::sync::atomic::Ordering::Relaxed) {
            println!("[SENTINEL] Note: Google account not authenticated yet. Add token in Settings or set GOOGLE_ACCESS_TOKEN. (Poller idle until connected.)");
        }
        return;
    }

    // Per-cycle header (1 line): proves the loop is alive and states the
    // workload. Per-watch stage lines below trace token → fetch → diff →
    // emit/speak so any failure is locatable from the console alone.
    println!(
        "[SENTINEL] poll cycle: {} active watch(es)",
        active_watches.len()
    );
    for watch in active_watches {
        println!(
            "[SENTINEL] watch '{}' ('{}'): checking…",
            watch.thread_id, watch.subject
        );

        let account_email_ref = watch.account_email.as_deref();
        let token_res = match crate::auth_vault::get_token_for_google_account(account_email_ref) {
            Some(t) => Ok(t),
            None => {
                if let Some(email) = account_email_ref {
                    crate::google::oauth::refresh_access_token_for(email).await
                } else {
                    crate::google::auth::GoogleAuth::get_access_token().map_err(|e| e.to_string())
                }
            }
        };

        if let Ok(token) = token_res {
            println!(
                "[SENTINEL] watch '{}': token ok → fetching Gmail thread…",
                watch.thread_id
            );
            if let Ok(client) = crate::google::client::GoogleClient::new(token) {
                let url = format!(
                    "https://gmail.googleapis.com/gmail/v1/users/me/threads/{}?format=full",
                    watch.thread_id
                );
                match client.get_json(&url).await {
                    Ok(thread_json) => {
                        println!(
                            "[SENTINEL] watch '{}': fetched thread, diffing state…",
                            watch.thread_id
                        );
                        let messages: Vec<crate::google::types::MailMessage> = thread_json
                            .get("messages")
                            .and_then(|m| m.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|msg_val| crate::google::mail::MailService::parse_message_json(msg_val).ok())
                                    .collect()
                            })
                            .unwrap_or_default();

                        let diff = crate::google::mail::MailService::diff_thread_state(&watch, &messages);
                        // Advance the baseline NOW so this change is reported
                        // once, not on every 15s poll forever.
                        if let Some(event) = &diff {
                            let new_deadline = match event {
                                crate::google::types::ThreadUpdateEvent::DeadlineChanged { new_deadline, .. } => {
                                    Some(new_deadline.as_str())
                                }
                                _ => None,
                            };
                            crate::memory::advance_mail_watch(
                                &app_data_dir,
                                &watch.watch_id,
                                messages.len(),
                                new_deadline,
                                chrono::Utc::now().timestamp_millis().max(0) as u64,
                            );
                        }
                        match diff {
                            Some(crate::google::types::ThreadUpdateEvent::DeadlineChanged { old_deadline, new_deadline, snippet }) => {
                                println!("[SENTINEL-ALERT] DEADLINE CHANGE DETECTED!");
                                println!("[SENTINEL-ALERT] Context: '{}'", snippet);
                                println!(
                                    "[SENTINEL-ALERT] New Deadline: '{}'",
                                    new_deadline
                                );

                                let spoken = format!(
                                    "Sir, update on {}: the deadline has been updated to {}.",
                                    watch.subject,
                                    new_deadline
                                );
                                // Tracking-first contract: emit the spec payload so the
                                // orb can observe/track the alert before the landing
                                // UI exists. Speech path unchanged below.
                                let payload = build_alert_payload(
                                    "deadline",
                                    &watch,
                                    &watch.sender,
                                    &snippet,
                                    Some((old_deadline.clone(), new_deadline.clone())),
                                    AlertUrgency::High,
                                    spoken.clone(),
                                );
                                let _ = app.emit("orchestrator:sentinel-alert", &payload);
                                println!("[SENTINEL-ALERT] emitted event id='{}' (deadline motion, will speak)", payload.alert_id);
                                crate::orchestrator::speak_proactive_alert(app, spoken, AlertUrgency::High, payload.alert_id.clone());
                            }
                            Some(crate::google::types::ThreadUpdateEvent::NewReply {
                                sender,
                                snippet,
                            }) => {
                                println!(
                                    "[SENTINEL] New reply in thread from '{}': '{}'",
                                    sender, snippet
                                );
                                // Tracked, not spoken (matches current behavior —
                                // only deadline changes interrupt by voice today).
                                let payload = build_alert_payload(
                                    "reply",
                                    &watch,
                                    &sender,
                                    &snippet,
                                    None,
                                    AlertUrgency::Medium,
                                    format!(
                                        "Sir, new reply from {} on {}.",
                                        sender, watch.subject
                                    ),
                                );
                                let _ = app.emit("orchestrator:sentinel-alert", &payload);
                                println!("[SENTINEL-ALERT] emitted event id='{}' (reply tracked, silent)", payload.alert_id);
                            }
                            Some(crate::google::types::ThreadUpdateEvent::AttachmentAdded { filenames }) => {
                                println!(
                                    "[SENTINEL] New attachment(s) added: {:?}",
                                    filenames
                                );
                                let payload = build_alert_payload(
                                    "attachment",
                                    &watch,
                                    &watch.sender,
                                    &filenames.join(", "),
                                    None,
                                    AlertUrgency::Low,
                                    format!(
                                        "Sir, new attachments in {}.",
                                        watch.subject
                                    ),
                                );
                                let _ = app.emit("orchestrator:sentinel-alert", &payload);
                                println!("[SENTINEL-ALERT] emitted event id='{}' (attachment tracked, silent)", payload.alert_id);
                            }
                            None => {
                                println!(
                                    "[SENTINEL] watch '{}': no changes.",
                                    watch.thread_id
                                );
                            }
                        }
                    }
                    Err(e) => {
                        println!(
                            "[SENTINEL] Gmail API query failed for thread '{}': {:?}",
                            watch.thread_id, e
                        );
                    }
                }
            }
        } else {
            // No-token skip note prints ONCE per process — the poller would
            // otherwise repeat it every 15s forever (the dominant console
            // noise when Google OAuth isn't connected yet).
            static NOTED_NO_TOKEN: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !NOTED_NO_TOKEN.swap(true, std::sync::atomic::Ordering::Relaxed) {
                println!("[SENTINEL] Note: Google account not authenticated yet. Add token in Settings or set GOOGLE_ACCESS_TOKEN. (Further skips are debug-only.)");
            } else {
                tracing::debug!("[SENTINEL] Skipping poll: no Google token.");
            }
        }
    }
}

// ─── Unit Tests ──────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn watch_fixture() -> crate::google::types::ThreadWatchTarget {
        crate::google::types::ThreadWatchTarget {
            watch_id: "w1".into(),
            thread_id: "screen_thread_1790701281".into(),
            account_email: Some("official.lakshya.chitkul@gmail.com".into()),
            initial_history_id: None,
            sender: "Dr. Henderson <henderson@acme.edu>".into(),
            subject: "Final Submission Guidelines & Deadline Extension".into(),
            initial_deadline_raw: Some("Friday 5:00 PM".into()),
            message_count: 3,
            created_at_ms: 1790701281000,
            last_checked_ms: 1790701281000,
            status: crate::google::types::WatchStatus::Active,
        }
    }

    /// Organization fallback derivation from the sender string.
    #[test]
    fn test_organization_from_sender() {
        let org = organization_from_sender("Dr. Henderson <henderson@acme.edu>");
        assert_eq!(org.domain, "acme.edu");
        assert_eq!(org.name, "Acme");
        assert_eq!(org.avatar_fallback_initials.len(), 2);
        assert!(org.brand_color.starts_with('#'));
        // Plain sender without email → unknown fallback, never panics.
        let org = organization_from_sender("Dr. Henderson");
        assert_eq!(org.domain, "unknown");
    }

    /// Wire shape matches the Orb UI & Landing Specification exactly —
    /// the TS interface mirrors these keys 1:1.
    #[test]
    fn test_alert_payload_wire_shape() {
        let watch = watch_fixture();
        let p = build_alert_payload(
            "deadline",
            &watch,
            &watch.sender,
            "The submission portal will remain open until Monday 9:00 AM.",
            Some(("Friday 5:00 PM".into(), "Monday 9:00 AM".into())),
            AlertUrgency::High,
            "Sir, update on Final Submission Guidelines: the deadline has been updated to Monday 9:00 AM.".into(),
        );
        assert!(p.alert_id.starts_with("sentinel_deadline_"));
        assert_eq!(p.source, "Gmail");
        assert_eq!(
            p.account_email.as_deref(),
            Some("official.lakshya.chitkul@gmail.com")
        );
        let v = serde_json::to_value(&p).unwrap();
        for key in [
            "alert_id", "source", "account_email", "organization", "context",
            "deadline", "landing_animation", "spoken_notification",
        ] {
            assert!(v.get(key).is_some(), "missing top-level key {key}");
        }
        assert_eq!(v["organization"]["domain"], "acme.edu");
        assert_eq!(v["context"]["thread_id"], "screen_thread_1790701281");
        assert_eq!(v["deadline"]["new_deadline"], "Monday 9:00 AM");
        assert_eq!(v["deadline"]["is_extended"], true);
        assert_eq!(v["landing_animation"]["auto_collapse_after_ms"], 7000);
        assert_eq!(v["landing_animation"]["initial_state"], "incoming_pulse");
    }

    /// Urgency mapping mirrors synthesis semantics: deadline High,
    /// reply Medium (tracked, not spoken), attachment Low.
    #[test]
    fn test_alert_urgency_mapping() {
        let watch = watch_fixture();
        let d = build_alert_payload(
            "deadline", &watch, &watch.sender, "s",
            Some(("a".into(), "b".into())), AlertUrgency::High, "s".into(),
        );
        assert_eq!(d.deadline.as_ref().unwrap().urgency, AlertUrgency::High);
        let r = build_alert_payload(
            "reply", &watch, "mom", "s", None, AlertUrgency::Medium, "s".into(),
        );
        assert!(r.deadline.is_none());
        let a = build_alert_payload(
            "attachment", &watch, &watch.sender, "f.pdf", None,
            AlertUrgency::Low, "s".into(),
        );
        assert!(a.deadline.is_none());
    }
}
