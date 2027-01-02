#![allow(dead_code)]

use super::types::{CalendarEvent, EventReceipt, GoogleError, NewEvent};
use chrono::DateTime;
use serde_json::Value;

/// Google Calendar domain service.
pub struct CalendarService;

impl CalendarService {
    /// Parse Google Calendar API events list response into structured `CalendarEvent` items.
    pub fn parse_events_json(json: &Value) -> Result<Vec<CalendarEvent>, GoogleError> {
        let items = json
            .get("items")
            .and_then(|v| v.as_array())
            .ok_or_else(|| GoogleError::SerializationError("Missing items array in calendar response".into()))?;

        let mut events = Vec::new();

        for item in items {
            let id = item.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
            let summary = item.get("summary").and_then(|v| v.as_str()).unwrap_or("(No title)").to_string();
            let description = item.get("description").and_then(|v| v.as_str()).map(|s| s.to_string());
            let location = item.get("location").and_then(|v| v.as_str()).map(|s| s.to_string());
            let status = item.get("status").and_then(|v| v.as_str()).unwrap_or("confirmed").to_string();

            // Start time can be dateTime or date (all-day event)
            let start_iso = item
                .pointer("/start/dateTime")
                .and_then(|v| v.as_str())
                .or_else(|| item.pointer("/start/date").and_then(|v| v.as_str()))
                .unwrap_or_default()
                .to_string();

            // End time can be dateTime or date
            let end_iso = item
                .pointer("/end/dateTime")
                .and_then(|v| v.as_str())
                .or_else(|| item.pointer("/end/date").and_then(|v| v.as_str()))
                .unwrap_or_default()
                .to_string();

            let html_link = item
                .get("htmlLink")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());

            let meet_url = item
                .get("hangoutLink")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .or_else(|| {
                    item.pointer("/conferenceData/entryPoints")
                        .and_then(|v| v.as_array())
                        .and_then(|entries| {
                            entries.iter().find_map(|ep| {
                                if ep.get("entryPointType").and_then(|v| v.as_str()) == Some("video") {
                                    ep.get("uri")
                                        .and_then(|v| v.as_str())
                                        .filter(|s| !s.is_empty())
                                        .map(|s| s.to_string())
                                } else {
                                    None
                                }
                            })
                        })
                });

            events.push(CalendarEvent {
                id,
                summary,
                description,
                start_iso,
                end_iso,
                location,
                status,
                html_link,
                meet_url,
            });
        }

        Ok(events)
    }

    /// Build JSON payload for Google Calendar event insertion.
    pub fn create_event_payload(event: &NewEvent) -> Value {
        let mut payload = serde_json::json!({
            "summary": event.summary,
            "start": {
                "dateTime": event.start_iso
            },
            "end": {
                "dateTime": event.end_iso
            }
        });

        if let Some(ref desc) = event.description {
            payload["description"] = Value::String(desc.clone());
        }

        if let Some(ref loc) = event.location {
            payload["location"] = Value::String(loc.clone());
        }

        payload
    }

    /// Parse single event receipt after creation.
    pub fn parse_event_receipt_json(json: &Value) -> Result<EventReceipt, GoogleError> {
        let event_id = json.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let summary = json.get("summary").and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let start_iso = json
            .pointer("/start/dateTime")
            .and_then(|v| v.as_str())
            .or_else(|| json.pointer("/start/date").and_then(|v| v.as_str()))
            .unwrap_or_default()
            .to_string();

        Ok(EventReceipt {
            event_id,
            summary,
            start_iso,
        })
    }

    /// Parses an ISO 8601 string into Unix epoch timestamp in seconds.
    pub fn parse_iso_to_epoch(iso: &str) -> Option<i64> {
        if let Ok(dt) = DateTime::parse_from_rfc3339(iso) {
            return Some(dt.timestamp());
        }
        // Handle date-only YYYY-MM-DD
        if let Ok(ndt) = chrono::NaiveDate::parse_from_str(iso, "%Y-%m-%d") {
            return Some(ndt.and_hms_opt(0, 0, 0)?.and_utc().timestamp());
        }
        None
    }

}

// ─── Unit Tests ──────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_events_json() {
        let raw = serde_json::json!({
            "items": [
                {
                    "id": "event_1",
                    "summary": "Team Sync",
                    "description": "Weekly engineering check-in",
                    "start": { "dateTime": "2026-09-30T10:00:00Z" },
                    "end": { "dateTime": "2026-09-30T10:30:00Z" },
                    "location": "Meet room 4",
                    "status": "confirmed"
                },
                {
                    "id": "event_2",
                    "summary": "Doctor Appointment",
                    "start": { "date": "2026-10-01" },
                    "end": { "date": "2026-10-02" },
                    "status": "confirmed"
                }
            ]
        });

        let events = CalendarService::parse_events_json(&raw).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].summary, "Team Sync");
        assert_eq!(events[0].start_iso, "2026-09-30T10:00:00Z");
        assert_eq!(events[1].start_iso, "2026-10-01");
    }

    #[test]
    fn test_create_event_payload() {
        let new_ev = NewEvent {
            summary: "Sprint Planning".to_string(),
            description: Some("Q4 Roadmap kickoff".to_string()),
            start_iso: "2026-09-30T14:00:00Z".to_string(),
            end_iso: "2026-09-30T15:00:00Z".to_string(),
            location: Some("Conference Room A".to_string()),
        };

        let payload = CalendarService::create_event_payload(&new_ev);
        assert_eq!(payload["summary"], "Sprint Planning");
        assert_eq!(payload["start"]["dateTime"], "2026-09-30T14:00:00Z");
        assert_eq!(payload["end"]["dateTime"], "2026-09-30T15:00:00Z");
        assert_eq!(payload["description"], "Q4 Roadmap kickoff");
        assert_eq!(payload["location"], "Conference Room A");
    }

    #[test]
    fn test_parse_event_receipt_json() {
        let raw = serde_json::json!({
            "id": "ev_abc123",
            "summary": "1:1 with Manager",
            "start": { "dateTime": "2026-09-30T16:00:00Z" }
        });
        let receipt = CalendarService::parse_event_receipt_json(&raw).unwrap();
        assert_eq!(receipt.event_id, "ev_abc123");
        assert_eq!(receipt.summary, "1:1 with Manager");
        assert_eq!(receipt.start_iso, "2026-09-30T16:00:00Z");
    }

    #[test]
    fn test_rfc3339_timezone_offset_resolves_to_same_instant() {
        // 17:30 in India (+05:30) is 12:00 UTC (Z) on the same day.
        let iso_kolkata = "2026-10-20T17:30:00+05:30";
        let iso_utc = "2026-10-20T12:00:00Z";
        let epoch_kolkata = CalendarService::parse_iso_to_epoch(iso_kolkata).expect("kolkata parse");
        let epoch_utc = CalendarService::parse_iso_to_epoch(iso_utc).expect("utc parse");
        assert_eq!(epoch_kolkata, epoch_utc, "both representations must resolve to the identical instant");
        assert_eq!(epoch_kolkata, 1792497600);
    }

    #[test]
    fn test_create_event_payload_with_special_characters_and_json_escaping() {
        let special_summary = "Review \"Q&A\" & Feedback \u{1f680} café";
        let new_ev = NewEvent {
            summary: special_summary.to_string(),
            description: Some("Discussion with André & Team".to_string()),
            start_iso: "2026-10-20T17:30:00+05:30".to_string(),
            end_iso: "2026-10-20T18:30:00+05:30".to_string(),
            location: Some("Café \"Le Procope\" & Terrace".to_string()),
        };
        let payload = CalendarService::create_event_payload(&new_ev);
        assert_eq!(payload["summary"], special_summary);
        assert_eq!(payload["location"], "Café \"Le Procope\" & Terrace");

        // Assert JSON serialization escapes quotes and preserves Unicode characters properly
        let json_str = serde_json::to_string(&payload).expect("serialize payload");
        assert!(json_str.contains(r#"Review \"Q&A\" & Feedback"#));
        let roundtrip: serde_json::Value = serde_json::from_str(&json_str).expect("deserialize payload");
        assert_eq!(roundtrip["summary"], special_summary);
    }

    #[test]
    fn test_parse_events_json_links_and_fallbacks() {
        let raw = serde_json::json!({
            "items": [
                {
                    "id": "event_with_hangout",
                    "summary": "Meeting with Hangout",
                    "start": { "dateTime": "2026-09-30T10:00:00Z" },
                    "end": { "dateTime": "2026-09-30T10:30:00Z" },
                    "htmlLink": "https://www.google.com/calendar/event?eid=abc123",
                    "hangoutLink": "https://meet.google.com/aaa-bbbb-ccc",
                    "conferenceData": {
                        "entryPoints": [
                            {
                                "entryPointType": "video",
                                "uri": "https://meet.google.com/fallback-should-not-be-used"
                            }
                        ]
                    }
                },
                {
                    "id": "event_with_conference_data_fallback",
                    "summary": "Meeting with ConferenceData",
                    "start": { "dateTime": "2026-09-30T11:00:00Z" },
                    "end": { "dateTime": "2026-09-30T11:30:00Z" },
                    "htmlLink": "https://calendar.google.com/calendar/r/eventedit/xyz",
                    "conferenceData": {
                        "entryPoints": [
                            {
                                "entryPointType": "phone",
                                "uri": "tel:+123456789"
                            },
                            {
                                "entryPointType": "video",
                                "uri": "https://meet.google.com/ddd-eeee-fff"
                            }
                        ]
                    }
                },
                {
                    "id": "event_missing_links",
                    "summary": "Offline Event",
                    "start": { "dateTime": "2026-09-30T12:00:00Z" },
                    "end": { "dateTime": "2026-09-30T12:30:00Z" }
                }
            ]
        });

        let events = CalendarService::parse_events_json(&raw).unwrap();
        assert_eq!(events.len(), 3);

        // 1. htmlLink and hangoutLink present: hangoutLink is preferred over conferenceData
        assert_eq!(events[0].html_link.as_deref(), Some("https://www.google.com/calendar/event?eid=abc123"));
        assert_eq!(events[0].meet_url.as_deref(), Some("https://meet.google.com/aaa-bbbb-ccc"));

        // 2. conferenceData video entryPoint fallback
        assert_eq!(events[1].html_link.as_deref(), Some("https://calendar.google.com/calendar/r/eventedit/xyz"));
        assert_eq!(events[1].meet_url.as_deref(), Some("https://meet.google.com/ddd-eeee-fff"));

        // 3. missing fields give None
        assert_eq!(events[2].html_link, None);
        assert_eq!(events[2].meet_url, None);
    }

    #[test]
    fn test_calendar_event_serde_backwards_compatibility() {
        let legacy_json = r#"{
            "id": "legacy_ev",
            "summary": "Old Event",
            "start_iso": "2026-09-30T10:00:00Z",
            "end_iso": "2026-09-30T11:00:00Z",
            "status": "confirmed"
        }"#;
        let event: CalendarEvent = serde_json::from_str(legacy_json).expect("deserialize legacy CalendarEvent");
        assert_eq!(event.id, "legacy_ev");
        assert_eq!(event.html_link, None);
        assert_eq!(event.meet_url, None);
    }
}
