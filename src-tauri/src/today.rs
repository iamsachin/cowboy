//! What the menu bar panel shows about today.

use axum::{extract::Query, extract::State, routing::get, Json, Router};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tokio_rusqlite::{params, rusqlite, rusqlite::Connection};

use crate::accounts::of_account;
use crate::error::AppError;
use crate::pricing;
use crate::server::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/analytics/today", get(today))
}

/// An agent that logs nothing for this long has stopped; single commands can take 10 minutes.
const LONGEST_SILENCE: Duration = Duration::minutes(15);
/// Runs of one project this close together are drawn as one.
const SAME_BAR: Duration = Duration::minutes(1);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TodayParams {
    /// Midnight in the viewer's time zone
    day_start: DateTime<Utc>,
    account: Option<String>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
struct Run {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

#[derive(Serialize)]
struct ProjectDay {
    project: String,
    runs: Vec<Run>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Step {
    name: String,
    /// What the step is about: a description, path, search or address
    detail: Option<String>,
    at: String,
    /// None while it is still going
    status: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunningChat {
    id: String,
    /// Newest first
    steps: Vec<Step>,
    /// Set when the last message is an answer without further steps
    answered_at: Option<String>,
    last_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Today {
    projects: Vec<ProjectDay>,
    /// Longest stretch an agent worked without the user writing or answering
    longest_run_ms: i64,
    /// Messages the user wrote
    messages: usize,
    commands: i64,
    commands_failed: i64,
    /// Average cost by this time of day, over the days with use in the last 30 days
    usual_cost: Option<f64>,
    running: Vec<RunningChat>,
}

struct Event {
    chat: String,
    project: String,
    at: DateTime<Utc>,
    /// The user wrote something
    typed: bool,
    /// The agent stops here until the user answers
    asks: bool,
}

/// Splits each chat (events sorted by chat, then time) into stretches the agent worked on its own.
fn split_runs(events: &[Event]) -> Vec<(&str, Run)> {
    let mut runs: Vec<(&str, Run)> = Vec::new();
    let mut last: Option<&Event> = None;
    for event in events {
        match (last, runs.last_mut()) {
            (Some(l), Some((_, run)))
                if l.chat == event.chat && !event.typed && !l.asks && event.at - l.at <= LONGEST_SILENCE =>
            {
                run.end = event.at
            }
            _ => runs.push((&event.project, Run { start: event.at, end: event.at })),
        }
        last = Some(event);
    }
    runs.retain(|(_, run)| run.end > run.start);
    runs
}

/// Joins runs that overlap or nearly touch, so time with several agents counts once per project.
fn merge(mut runs: Vec<Run>) -> Vec<Run> {
    runs.sort_by_key(|r| r.start);
    let mut merged: Vec<Run> = Vec::new();
    for run in runs {
        match merged.last_mut() {
            Some(last) if run.start - last.end <= SAME_BAR => last.end = last.end.max(run.end),
            _ => merged.push(run),
        }
    }
    merged
}

fn read_events(conn: &Connection, since: &str, account: &Option<String>) -> rusqlite::Result<Vec<Event>> {
    // Sub-agents belong to the chat that started them. Skills, summaries and notices are stored as
    // user messages, but nobody typed those.
    let mut stmt = conn.prepare(concat!(
        "WITH chats AS (
            SELECT id, COALESCE(parent_conversation_id, id) AS chat, COALESCE(project, 'Unknown') AS project, parent_conversation_id IS NULL AS top
            FROM conversations
            WHERE updated_at >= ?1 AND (project IS NULL OR project NOT IN (SELECT project FROM hidden_projects))
                AND ", of_account!("conversations", "?2"), "
        )
        SELECT chats.chat, chats.project, m.created_at,
            chats.top AND m.role = 'user' AND COALESCE(m.content, '') != ''
                AND m.content NOT LIKE '<task-notification%' AND m.content NOT LIKE '<system-reminder%'
                AND m.content NOT LIKE '<artifact-content%' AND m.content NOT LIKE '[Image: %'
                AND m.content NOT LIKE '<local-command%' AND m.content NOT LIKE '[Request interrupted%'
                AND m.content NOT LIKE 'Base directory for this skill:%'
                AND m.content NOT LIKE 'This session is being continued%',
            chats.top AND m.id IN (SELECT message_id FROM tool_calls WHERE conversation_id IN (SELECT id FROM chats) AND name IN ('AskUserQuestion', 'ExitPlanMode'))
        FROM chats JOIN messages m ON m.conversation_id = chats.id
        WHERE m.created_at >= ?1
        ORDER BY 1, 3",
    ))?;
    let rows = stmt.query_map(params![since, account], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get(3)?, r.get(4)?))
    })?;
    let mut events = Vec::new();
    for row in rows {
        let (chat, project, at, typed, asks) = row?;
        if let Ok(at) = at.parse() {
            events.push(Event { chat, project, at, typed, asks });
        }
    }
    Ok(events)
}

fn read_usual_cost(conn: &Connection, account: &Option<String>, day_start: DateTime<Utc>, now: DateTime<Utc>) -> rusqlite::Result<Option<f64>> {
    let mut stmt = conn.prepare(concat!(
        "SELECT token_usage.created_at, token_usage.model, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, cache_creation_1h_tokens
         FROM token_usage INNER JOIN conversations ON token_usage.conversation_id = conversations.id
         WHERE token_usage.created_at >= ?1 AND token_usage.created_at < ?2 AND ", of_account!("conversations", "?3"),
    ))?;
    let rows = stmt.query_map(params![stamp(day_start - Duration::days(30)), stamp(day_start), account], |r| {
        let (model, i, o, cr, cc, cc1h): (String, i64, i64, i64, i64, i64) =
            (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?);
        let cost = pricing::calculate_cost(&model, i, o, cr, cc, cc1h).map_or(0.0, |c| c.cost);
        Ok((r.get::<_, String>(0)?, cost))
    })?;
    // shortcut: days are 24 hours back from today's midnight, so one hour off across a clock change
    let mut days: BTreeMap<i64, f64> = BTreeMap::new();
    for row in rows {
        let (at, cost) = row?;
        let Ok(at) = at.parse::<DateTime<Utc>>() else { continue };
        let before = day_start - at;
        let days_ago = (before.num_milliseconds() + 86_399_999) / 86_400_000;
        let by_now = at + Duration::days(days_ago) <= now;
        *days.entry(days_ago).or_default() += if by_now { cost } else { 0.0 };
    }
    Ok((!days.is_empty()).then(|| days.values().sum::<f64>() / days.len() as f64))
}

fn read_running(conn: &Connection, account: &Option<String>) -> rusqlite::Result<Vec<RunningChat>> {
    let mut chats = conn.prepare(concat!(
        "SELECT id FROM conversations WHERE status = 'active' AND parent_conversation_id IS NULL
            AND (project IS NULL OR project NOT IN (SELECT project FROM hidden_projects)) AND ", of_account!("conversations", "?1"),
    ))?;
    let ids = chats.query_map([account], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
    let mut steps = conn.prepare(
        "SELECT name,
            CASE WHEN json_valid(input) THEN substr(COALESCE(
                json_extract(input, '$.description'), json_extract(input, '$.file_path'), json_extract(input, '$.notebook_path'),
                json_extract(input, '$.pattern'), json_extract(input, '$.query'), json_extract(input, '$.url'),
                json_extract(input, '$.skill'), json_extract(input, '$.command')), 1, 300) END,
            created_at, status
        FROM tool_calls WHERE conversation_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 10",
    )?;
    let mut last = conn.prepare(
        "SELECT created_at, role = 'assistant' AND COALESCE(content, '') != ''
            AND NOT EXISTS (SELECT 1 FROM tool_calls t WHERE t.conversation_id = ?1 AND t.message_id = m.id)
        FROM (SELECT id, role, content, created_at FROM messages WHERE conversation_id = ?1 ORDER BY created_at DESC LIMIT 1) m",
    )?;
    ids.into_iter()
        .map(|id| {
            let steps = steps
                .query_map([&id], |r| Ok(Step { name: r.get(0)?, detail: r.get(1)?, at: r.get(2)?, status: r.get(3)? }))?
                .collect::<Result<Vec<_>, _>>()?;
            let last: Option<(String, bool)> =
                last.query_map([&id], |r| Ok((r.get(0)?, r.get(1)?)))?.next().transpose()?;
            Ok(RunningChat {
                id,
                steps,
                answered_at: last.as_ref().filter(|l| l.1).map(|l| l.0.clone()),
                last_at: last.map(|l| l.0),
            })
        })
        .collect()
}

/// Same rule as `chatLines` in the panel: a chat that waits for the user is not working.
fn is_working(chat: &RunningChat, now: DateTime<Utc>) -> bool {
    if let Some(at) = &chat.answered_at {
        // Text can be logged moments before the step that follows it
        return at.parse::<DateTime<Utc>>().is_ok_and(|at| now - at <= Duration::seconds(10));
    }
    !chat.steps.first().is_some_and(|s| s.status.is_none() && matches!(s.name.as_str(), "AskUserQuestion" | "ExitPlanMode"))
}

/// Whether Claude is working in any chat that isn't hidden
pub fn any_working(conn: &Connection) -> rusqlite::Result<bool> {
    let now = Utc::now();
    Ok(read_running(conn, &None)?.iter().any(|chat| is_working(chat, now)))
}

/// The way times are stored, so they compare as text.
fn stamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

async fn today(
    State(state): State<AppState>,
    Query(TodayParams { day_start, account }): Query<TodayParams>,
) -> Result<Json<Today>, AppError> {
    let today = state
        .db
        .call(move |conn| {
            let since = stamp(day_start);
            let events = read_events(conn, &since, &account)?;
            let runs = split_runs(&events);
            let longest_run_ms = runs.iter().map(|(_, r)| (r.end - r.start).num_milliseconds()).max().unwrap_or(0);
            let mut by_project: BTreeMap<&str, Vec<Run>> = BTreeMap::new();
            for (project, run) in runs {
                by_project.entry(project).or_default().push(run);
            }
            let projects =
                by_project.into_iter().map(|(p, runs)| ProjectDay { project: p.to_string(), runs: merge(runs) }).collect();
            let (commands, commands_failed) = conn.query_row(
                concat!("SELECT
                    COUNT(CASE WHEN name = 'Bash' THEN 1 END),
                    COUNT(CASE WHEN name = 'Bash' AND status = 'error' THEN 1 END)
                FROM tool_calls
                WHERE conversation_id IN (SELECT id FROM conversations WHERE updated_at >= ?1 AND ", of_account!("conversations", "?2"), ") AND created_at >= ?1"),
                params![since, account],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            Ok::<_, rusqlite::Error>(Today {
                projects,
                longest_run_ms,
                messages: events.iter().filter(|e| e.typed).count(),
                commands,
                commands_failed,
                usual_cost: read_usual_cost(conn, &account, day_start, Utc::now())?,
                running: read_running(conn, &account)?,
            })
        })
        .await?;
    Ok(Json(today))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time: &str) -> DateTime<Utc> {
        format!("2026-11-01T{time}:00Z").parse().unwrap()
    }

    #[test]
    fn a_run_ends_when_the_user_writes_is_asked_or_nothing_happens() {
        let event = |chat: &str, time: &str, typed, asks| Event { chat: chat.into(), project: "shop".into(), at: at(time), typed, asks };
        let events = [
            event("a", "09:00", true, false),
            event("a", "09:10", false, false),
            event("a", "09:20", false, false),
            event("a", "09:22", true, false), // the user steps in
            event("a", "09:30", false, true), // and is asked something
            event("a", "09:40", false, false),
            event("a", "09:45", false, false),
            event("a", "10:30", false, false), // silent for too long
            event("b", "10:31", false, false), // another chat
            event("b", "10:40", false, false),
        ];
        let got: Vec<_> = split_runs(&events).into_iter().map(|(_, r)| (r.start, r.end)).collect();
        assert_eq!(got, [
            (at("09:00"), at("09:20")), (at("09:22"), at("09:30")),
            (at("09:40"), at("09:45")), (at("10:31"), at("10:40")),
        ]);
    }

    #[test]
    fn overlapping_runs_count_once() {
        let run = |a, b| Run { start: at(a), end: at(b) };
        assert_eq!(
            merge(vec![run("10:00", "10:30"), run("09:00", "09:30"), run("09:10", "09:20"), run("09:31", "09:40")]),
            [run("09:00", "09:40"), run("10:00", "10:30")]
        );
    }

    #[test]
    fn a_chat_that_waits_for_the_user_is_not_working() {
        let now = at("10:00");
        let chat = |step: Option<(&str, Option<&str>)>, answered: Option<i64>| RunningChat {
            id: "c".into(),
            steps: step
                .map(|(name, status)| Step { name: name.into(), detail: None, at: stamp(now), status: status.map(Into::into) })
                .into_iter()
                .collect(),
            answered_at: answered.map(|seconds| stamp(now - Duration::seconds(seconds))),
            last_at: None,
        };
        assert!(is_working(&chat(None, None), now)); // thinking
        assert!(is_working(&chat(Some(("Bash", None)), None), now));
        assert!(is_working(&chat(Some(("AskUserQuestion", Some("success"))), None), now));
        assert!(is_working(&chat(None, Some(5)), now)); // still writing
        assert!(!is_working(&chat(None, Some(11)), now));
        assert!(!is_working(&chat(Some(("AskUserQuestion", None)), None), now));
        assert!(!is_working(&chat(Some(("ExitPlanMode", None)), None), now));
    }

    #[tokio::test]
    async fn reads_todays_numbers_and_the_running_chat() {
        let dir = tempfile::tempdir().unwrap();
        let state: AppState = std::sync::Arc::new(crate::server::AppStateInner {
            db: crate::db::init_database(dir.path().join("test.db")).await.unwrap(),
            tx: tokio::sync::broadcast::channel(16).0,
            watcher: tokio::sync::Mutex::new(None),
            ingestion_status: crate::ingestion::new_shared_status(),
        });
        let now = Utc::now();
        let day_start = now - Duration::hours(3);
        let ago = move |minutes| stamp(now - Duration::minutes(minutes));
        state
            .db
            .call(move |conn| {
                for (id, project) in [("c", "shop"), ("h", "secret")] {
                    conn.execute("INSERT INTO conversations (id, agent, project, created_at, updated_at, status) VALUES (?1, 'claude-code', ?2, ?3, ?4, 'active')", [id, project, &ago(60), &ago(1)])?;
                    conn.execute("INSERT INTO messages (id, conversation_id, role, content, created_at) VALUES (?1 || '1', ?1, 'user', 'Hello', ?2)", [id, &ago(60)])?;
                    conn.execute("INSERT INTO messages (id, conversation_id, role, created_at) VALUES (?1 || '2', ?1, 'assistant', ?2)", [id, &ago(50)])?;
                }
                conn.execute("INSERT INTO messages (id, conversation_id, role, content, created_at) VALUES ('n1', 'c', 'user', '<local-command-stdout>ok', ?1), ('n2', 'c', 'user', '[Request interrupted by user]', ?1)", [ago(60)])?;
                conn.execute("INSERT INTO hidden_projects VALUES ('secret')", [])?;
                conn.execute("INSERT INTO messages (id, conversation_id, role, content, created_at) VALUES ('c3', 'c', 'assistant', 'Done', ?1)", [ago(40)])?;
                for (id, name, input, status, minutes) in [
                    ("1", "Edit", r#"{"file_path":"/a.ts"}"#, Some("success"), 50),
                    ("2", "Write", r#"{"file_path":"/a.ts"}"#, Some("success"), 49),
                    ("3", "Bash", "not json", Some("error"), 48),
                    ("4", "Bash", r#"{"command":"ls","description":"List files"}"#, None, 47),
                    ("5", "Bash", "{}", Some("error"), 600), // before today
                ] {
                    conn.execute("INSERT INTO tool_calls (id, message_id, conversation_id, name, input, status, created_at) VALUES (?1, 'c2', 'c', ?2, ?3, ?4, ?5)", params![id, name, input, status, ago(minutes)])?;
                }
                // Two earlier days, one of them only later in the day than now
                for (id, minutes) in [("u1", 24 * 60 + 60), ("u2", 2 * 24 * 60 - 60)] {
                    conn.execute("INSERT INTO token_usage (id, conversation_id, model, output_tokens, created_at) VALUES (?1, 'c', 'claude-opus-5-6', 1000000, ?2)", [id, &ago(minutes)])?;
                }
                Ok::<_, rusqlite::Error>(())
            })
            .await
            .unwrap();

        assert!(!state.db.call(|conn| any_working(conn)).await.unwrap()); // answered long ago; the other chat is hidden
        let Json(other) = today(State(state.clone()), Query(TodayParams { day_start, account: Some("w".into()) })).await.ok().unwrap();
        assert_eq!((other.projects.len(), other.commands, other.usual_cost, other.running.len()), (0, 0, None, 0));
        let Json(t) = today(State(state), Query(TodayParams { day_start, account: None })).await.ok().unwrap();
        assert_eq!(t.projects.iter().map(|p| (p.project.as_str(), p.runs.len())).collect::<Vec<_>>(), [("shop", 1)]);
        assert_eq!(t.longest_run_ms, 20 * 60_000);
        assert_eq!((t.messages, t.commands, t.commands_failed), (1, 2, 1));
        let one = pricing::calculate_cost("claude-opus-5-6", 0, 1_000_000, 0, 0, 0).unwrap().cost;
        assert!((t.usual_cost.unwrap() - one / 2.0).abs() < 1e-9);
        assert_eq!(t.running.len(), 1);
        let chat = &t.running[0];
        assert!(chat.answered_at.is_some());
        let steps: Vec<_> = chat.steps.iter().map(|s| (s.detail.as_deref(), s.status.as_deref())).collect();
        assert_eq!(steps[..2], [(Some("List files"), None), (None, Some("error"))]);
    }
}
