//! IPC for the "AI use and cost" page of the settings (`AiCostPage.tsx`): the figures of `ai_usage` with the price list of
//! `ai_prices`. Reading 100,000 records takes about a tenth of a second, so it runs on a blocking thread.

use std::collections::HashMap;

use serde::Serialize;

use crate::ai_prices::{self, Price};
use crate::ai_usage::{self, LimitUse, Summary};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Page {
    #[serde(flatten)]
    summary: Summary,
    /// The user's own setting `aiPaidSince`.
    paid_since: HashMap<String, u64>,
    prices: &'static [Price],
    /// The day the price pages were read.
    prices_checked: &'static str,
}

/// Where the service itself said how many requests are left, that is more exact than NEXUS's own count (another app may use
/// the same key). A limit on tokens or seconds that is closer to its end stays. Pure.
fn with_reported(mut limits: Vec<LimitUse>, left: impl Fn(&str, &str) -> Option<(u32, u32)>) -> Vec<LimitUse> {
    for l in &mut limits {
        let Some((left, limit)) = left(&l.service, &l.model).filter(|(_, limit)| *limit > 0) else { continue };
        let (used, limit) = (u64::from(limit.saturating_sub(left)), u64::from(limit));
        if l.unit == "requests" || used as u128 * l.limit as u128 > l.used as u128 * limit as u128 {
            *l = LimitUse { unit: "requests", used, limit, reported: true, ..l.clone() };
        }
    }
    limits
}

/// IPC: everything the page shows.
#[tauri::command]
pub(crate) async fn ai_usage_summary<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<Page, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paid_since = crate::commands::get_settings(app).map(|s| s.ai_paid_since).unwrap_or_default();
        let dir = ai_usage::dir_up_to_date().ok_or("AI use is not being recorded")?;
        let mut summary = ai_usage::summarize(&dir, chrono::Utc::now().timestamp(), ai_usage::local_offset, &paid_since);
        summary.limits = with_reported(summary.limits, crate::cloud_refusals::requests_left);
        Ok(Page { summary, paid_since, prices: ai_prices::PRICES, prices_checked: ai_prices::CHECKED })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// IPC: delete every record of AI use. The page asks first.
#[tauri::command]
pub(crate) async fn ai_usage_clear() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(ai_usage::clear).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_service_reports_replaces_the_own_count() {
        let l = |unit, used, limit| LimitUse { service: "groq".into(), model: "m".into(), unit, used, limit, reported: false };
        let shown = |own, left| {
            let l = with_reported(vec![own], |_, _| left).remove(0);
            (l.unit, l.used, l.limit, l.reported)
        };
        assert_eq!(shown(l("requests", 3, 100), Some((40, 100))), ("requests", 60, 100, true));
        assert_eq!(shown(l("tokens", 150_000, 200_000), Some((40, 100))), ("tokens", 150_000, 200_000, false), "the tokens run out first");
        assert_eq!(shown(l("tokens", 20_000, 200_000), Some((40, 100))), ("requests", 60, 100, true));
        assert_eq!(shown(l("requests", 3, 100), None), ("requests", 3, 100, false));
        assert_eq!(shown(l("requests", 3, 100), Some((0, 0))), ("requests", 3, 100, false));
    }

    #[test]
    fn the_page_has_the_names_the_screen_reads() {
        let page = Page { summary: Summary::default(), paid_since: HashMap::new(), prices: ai_prices::PRICES, prices_checked: ai_prices::CHECKED };
        let v = serde_json::to_value(&page).unwrap();
        for key in ["today", "month", "days", "months", "all", "since", "limits", "unreadable", "future", "bytes", "maxBytes", "paidSince", "prices", "pricesChecked"] {
            assert!(v.get(key).is_some(), "{key}");
        }
        for key in ["service", "model", "from", "overPrompt", "rates", "free", "limit", "approx", "source", "note"] {
            assert!(v["prices"][0].get(key).is_some(), "{key}");
        }
        assert_eq!(v["prices"][0]["rates"]["input"], 100_000, "Claude Haiku 5.5: $0.10 per million tokens");
    }
}
