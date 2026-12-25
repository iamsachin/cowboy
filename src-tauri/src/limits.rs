//! Claude's own usage limits, read from the file a Claude Code status line script keeps.
//! Cowboy never uses the Claude sign-in itself; without that file there are no limits to show.

use axum::{extract::Query, routing::get, Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::server::AppState;

/// Without an account in the name it holds the limits of whoever used Claude Code last.
const FILE: &str = "/tmp/claude/statusline-usage-cache";

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/limits", get(limits))
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Limit {
    /// "session" (5 hours) or "weekly"
    group: String,
    /// The model it is for; None for all models
    name: Option<String>,
    percent: f64,
    resets_at: DateTime<Utc>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Limits {
    limits: Vec<Limit>,
    updated_at: Option<DateTime<Utc>>,
}

/// The display name anywhere in a limit's scope. Its shape is not documented.
fn scope_name(scope: &Value) -> Option<String> {
    match scope {
        Value::String(s) => Some(s.clone()),
        Value::Object(o) => match o.get("display_name") {
            Some(Value::String(s)) => Some(s.clone()),
            _ => o.values().filter(|v| v.is_object()).find_map(scope_name),
        },
        _ => None,
    }
}

fn parse(text: &str) -> Vec<Limit> {
    let Ok(data) = serde_json::from_str::<Value>(text) else { return vec![] };
    let time = |v: &Value| v["resets_at"].as_str().and_then(|s| s.parse().ok());
    if let Some(list) = data["limits"].as_array() {
        return list
            .iter()
            .filter_map(|l| {
                let general = matches!(l["kind"].as_str()?, "session" | "weekly_all");
                Some(Limit {
                    group: l["group"].as_str()?.to_string(),
                    name: (!general).then(|| scope_name(&l["scope"]).unwrap_or_else(|| "Model".to_string())),
                    percent: l["percent_precise"].as_f64().or(l["percent"].as_f64())?,
                    resets_at: time(l)?,
                })
            })
            .filter(|l| matches!(l.group.as_str(), "session" | "weekly"))
            .collect();
    }
    // Answers from before the list existed
    [("session", "five_hour"), ("weekly", "seven_day")]
        .into_iter()
        .filter_map(|(group, key)| {
            let l = &data[key];
            Some(Limit { group: group.to_string(), name: None, percent: l["utilization"].as_f64()?, resets_at: time(l)? })
        })
        .collect()
}

#[derive(Deserialize)]
struct AccountParam {
    account: Option<String>,
}

/// With several accounts, each has a file of its own: `-<account>_<organization>` before `.json`.
fn file_of(account: Option<&str>) -> Option<String> {
    let Some(account) = account else { return Some(format!("{FILE}.json")) };
    let name = account.replace('/', "_");
    name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)).then(|| format!("{FILE}-{name}.json"))
}

/// The 5-hour limit still running at `now`, in whole percent
fn session_percent(limits: &[Limit], now: DateTime<Utc>) -> Option<i64> {
    limits.iter().find(|l| l.group == "session" && l.name.is_none() && l.resets_at > now).map(|l| l.percent.round() as i64)
}

/// How much of the 5-hour limit is used, for the account used last
pub async fn current_session() -> Option<i64> {
    let text = tokio::fs::read_to_string(format!("{FILE}.json")).await.ok()?;
    session_percent(&parse(&text), Utc::now())
}

async fn limits(Query(params): Query<AccountParam>) -> Json<Limits> {
    let Some(file) = file_of(params.account.as_deref()) else {
        return Json(Limits { limits: vec![], updated_at: None });
    };
    let limits = tokio::fs::read_to_string(&file).await.map(|t| parse(&t)).unwrap_or_default();
    let updated_at = tokio::fs::metadata(&file).await.and_then(|m| m.modified()).ok().map(DateTime::from);
    Json(Limits { limits, updated_at })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_limit_and_skips_what_it_does_not_know() {
        let text = r#"{"limits":[
            {"kind":"session","group":"session","percent":3,"percent_precise":2.3,"resets_at":"2026-12-25T02:40:00+00:00","scope":null},
            {"kind":"weekly_all","group":"weekly","percent":14,"resets_at":"2026-12-25T03:00:00+00:00","scope":null},
            {"kind":"weekly_scoped","group":"weekly","percent":28,"resets_at":"2026-12-25T03:00:00+00:00","scope":{"surface":null,"model":{"id":"x","display_name":"Fable"}}},
            {"kind":"weekly_scoped","group":"weekly","percent":1,"resets_at":"2026-12-25T03:00:00+00:00","scope":null},
            {"kind":"weekly_all","group":"weekly","percent":0,"resets_at":null},
            {"kind":"spend","group":"monthly","percent":5,"resets_at":"2026-12-25T03:00:00+00:00"}
        ]}"#;
        let got: Vec<_> = parse(text).into_iter().map(|l| (l.group, l.name, l.percent)).collect();
        assert_eq!(got, [
            ("session".into(), None, 2.3),
            ("weekly".into(), None, 14.0),
            ("weekly".into(), Some("Fable".into()), 28.0),
            ("weekly".to_string(), Some("Model".to_string()), 1.0),
        ]);
    }

    #[test]
    fn the_5_hour_limit_counts_until_its_reset() {
        let limits = parse(r#"{"five_hour":{"utilization":30.6,"resets_at":"2026-12-25T02:40:00+00:00"},"seven_day":{"utilization":9,"resets_at":"2026-12-28T02:40:00+00:00"}}"#);
        assert_eq!(session_percent(&limits, "2026-12-25T02:39:00Z".parse().unwrap()), Some(31));
        assert_eq!(session_percent(&limits, "2026-12-25T02:41:00Z".parse().unwrap()), None);
    }

    #[test]
    fn each_account_has_its_own_file() {
        assert_eq!(file_of(None).unwrap(), "/tmp/claude/statusline-usage-cache.json");
        assert_eq!(file_of(Some("a-1/b-2")).unwrap(), "/tmp/claude/statusline-usage-cache-a-1_b-2.json");
        assert_eq!(file_of(Some("/../x")), None);
    }

    #[test]
    fn reads_older_answers_and_survives_broken_ones() {
        let old = r#"{"five_hour":{"utilization":7.0,"resets_at":"2026-12-25T02:40:00.123+00:00"},"seven_day":null}"#;
        assert_eq!(parse(old).len(), 1);
        assert!(parse("").is_empty() && parse("[]").is_empty() && parse(r#"{"error":{}}"#).is_empty());
    }
}
