//! Requests for which Claude had to read a large part of the conversation again at the full price,
//! because it was no longer in the prompt cache.

use axum::{extract::Query, extract::State, routing::get, Json, Router};
use serde::Serialize;
use tokio_rusqlite::rusqlite::{Connection, Error, ToSql};

use crate::accounts::of_account;
use crate::error::AppError;
use crate::extractors::{local_day_bounds, DateRangeParams};
use crate::pricing;
use crate::server::AppState;

/// Smaller amounts happen all the time and cost little.
const LARGE: i64 = 50_000;

#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    /// Nothing was sent for longer than the cache lasts
    Break,
    /// Each model has its own cache
    Model,
    Unknown,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reread {
    pub message_id: Option<String>,
    pub at: String,
    /// When the request before was made
    pub previous_at: String,
    pub reason: Reason,
    pub gap_minutes: i64,
    /// How long the cache lasted: 5 or 60 minutes
    pub cache_minutes: i64,
    pub tokens: i64,
    /// What reading them again cost, and what it costs from the cache. None for an unknown model.
    pub cost: Option<f64>,
    pub cached_cost: Option<f64>,
}

/// The re-reads of the conversations that `conversations` selects, a list or subquery of ids.
/// After a compaction the text is new, so reading it is not reading again.
pub fn find(conn: &Connection, conversations: &str, params: &[&dyn ToSql]) -> Result<Vec<Reread>, Error> {
    let mut stmt = conn.prepare(&format!(
        "WITH requests AS (
            SELECT conversation_id, message_id, model, created_at AS at,
                cache_creation_tokens AS written, cache_read_tokens AS cached, cache_creation_1h_tokens AS written_1h,
                LAG(created_at) OVER w AS previous_at, LAG(model) OVER w AS previous_model,
                LAG(input_tokens + cache_read_tokens + cache_creation_tokens) OVER w AS previous_size,
                LAG(cache_creation_1h_tokens) OVER w AS previous_1h
            FROM token_usage WHERE conversation_id IN ({conversations})
            WINDOW w AS (PARTITION BY conversation_id ORDER BY created_at, rowid)
        )
        SELECT message_id, previous_at, model, model = previous_model,
            CAST(ROUND((julianday(at) - julianday(previous_at)) * 1440) AS INTEGER),
            previous_1h > 0 OR written_1h * 2 > written, written_1h * 2 > written,
            MIN(written, previous_size - cached), at
        FROM requests r
        WHERE written >= {LARGE} AND previous_size - cached >= {LARGE}
            AND NOT EXISTS (SELECT 1 FROM compaction_events e WHERE e.conversation_id = r.conversation_id
                AND julianday(e.timestamp) BETWEEN julianday(previous_at) - 1.0 / 1440 AND julianday(at) + 1.0 / 1440)
        ORDER BY at"
    ))?;
    let rows = stmt.query_map(params, |row| {
        let model: String = row.get(2)?;
        let gap_minutes: i64 = row.get(4)?;
        let cache_minutes = if row.get(5)? { 60 } else { 5 };
        let tokens: i64 = row.get(7)?;
        let written_1h = if row.get(6)? { tokens } else { 0 };
        let cost = |cached, written| pricing::calculate_cost(&model, 0, 0, cached, written, written_1h).map(|c| c.cost);
        Ok(Reread {
            message_id: row.get(0)?,
            at: row.get(8)?,
            previous_at: row.get(1)?,
            reason: if gap_minutes >= cache_minutes {
                Reason::Break
            } else if row.get(3)? {
                Reason::Unknown
            } else {
                Reason::Model
            },
            gap_minutes,
            cache_minutes,
            tokens,
            cost: cost(0, tokens),
            cached_cost: cost(tokens, 0),
        })
    })?;
    rows.collect()
}

#[derive(Serialize)]
struct Breaks {
    count: usize,
    /// What the breaks cost on top
    extra: f64,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/analytics/breaks", get(breaks))
}

async fn breaks(State(state): State<AppState>, Query(params): Query<DateRangeParams>) -> Result<Json<Breaks>, AppError> {
    let (from, to) = params.resolve();
    let (from, to) = local_day_bounds(&from, &to);
    let found = state
        .db
        .call(move |conn| {
            let used = concat!(
                "SELECT t.conversation_id FROM token_usage t JOIN conversations c ON c.id = t.conversation_id
                 WHERE t.created_at >= ?1 AND t.created_at <= ?2 AND (?3 IS NULL OR c.agent = ?3) AND ",
                of_account!("c", "?4")
            );
            let mut found = find(conn, used, &[&from, &to, &params.agent, &params.account])?;
            // The request itself has to be in these days, not only its conversation
            found.retain(|r| r.reason == Reason::Break && r.at >= from && r.at <= to);
            Ok::<_, Error>(found)
        })
        .await?;
    let extra = found.iter().filter_map(|r| Some(r.cost? - r.cached_cost?)).sum();
    Ok(Json(Breaks { count: found.len(), extra }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minute: i64) -> String {
        (chrono::DateTime::UNIX_EPOCH + chrono::Duration::minutes(minute)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    }

    async fn db(dir: &tempfile::TempDir) -> tokio_rusqlite::Connection {
        let db = crate::db::init_database(dir.path().join("test.db")).await.unwrap();
        db.call(|conn| {
            conn.execute("INSERT INTO conversations (id, agent, created_at, updated_at) VALUES ('c', 'claude-code', ?1, ?1)", [at(0)])?;
            conn.execute("INSERT INTO messages (id, conversation_id, role, created_at) VALUES ('m', 'c', 'assistant', ?1)", [at(0)])
        })
        .await
        .unwrap();
        db
    }

    /// Requests as (minute, model, from the cache, written, of these for 1 hour)
    async fn reasons(requests: &'static [(i64, &str, i64, i64, i64)], compaction: Option<i64>) -> Vec<(Reason, i64, i64)> {
        let dir = tempfile::tempdir().unwrap();
        db(&dir).await.call(move |conn| {
            for (minute, model, cached, written, written_1h) in requests {
                conn.execute(
                    "INSERT INTO token_usage (id, conversation_id, message_id, model, cache_read_tokens, cache_creation_tokens, cache_creation_1h_tokens, created_at)
                     VALUES (?1, 'c', 'm', ?2, ?3, ?4, ?5, ?1)",
                    (at(*minute), model, cached, written, written_1h),
                )?;
            }
            if let Some(minute) = compaction {
                conn.execute("INSERT INTO compaction_events (id, conversation_id, timestamp, created_at) VALUES ('e', 'c', ?1, ?1)", [at(minute)])?;
            }
            let found = find(conn, "?1", &[&"c"])?;
            Ok::<_, Error>(found.into_iter().map(|r| (r.reason, r.gap_minutes, r.tokens)).collect())
        })
        .await
        .unwrap()
    }

    const OPUS: &str = "claude-opus-5-6";

    #[tokio::test]
    async fn a_break_counts_only_when_it_was_longer_than_the_cache_lasts() {
        assert_eq!(reasons(&[(0, OPUS, 0, 300_000, 300_000), (130, OPUS, 10_000, 295_000, 295_000)], None).await, [(Reason::Break, 130, 290_000)]);
        assert_eq!(reasons(&[(0, OPUS, 0, 300_000, 300_000), (30, OPUS, 0, 300_000, 300_000)], None).await, [(Reason::Unknown, 30, 300_000)]);
        assert_eq!(reasons(&[(0, OPUS, 0, 300_000, 0), (30, OPUS, 0, 300_000, 0)], None).await, [(Reason::Break, 30, 300_000)]);
        assert_eq!(reasons(&[(0, OPUS, 0, 300_000, 0), (1, "claude-sonnet-5-6", 0, 300_000, 0)], None).await, [(Reason::Model, 1, 300_000)]);
    }

    #[tokio::test]
    async fn new_text_small_amounts_and_compactions_are_no_re_reads() {
        // A first request, and a large file that was added
        assert_eq!(reasons(&[(0, OPUS, 0, 300_000, 0), (1, OPUS, 300_000, 90_000, 0)], None).await, []);
        assert_eq!(reasons(&[(0, OPUS, 0, 40_000, 0), (90, OPUS, 0, 41_000, 0)], None).await, []);
        assert_eq!(reasons(&[(0, OPUS, 0, 300_000, 0), (90, OPUS, 0, 60_000, 0)], Some(89)).await, []);
    }

    #[tokio::test]
    async fn the_total_counts_breaks_on_their_own_day() {
        let dir = tempfile::tempdir().unwrap();
        let db = db(&dir).await;
        db.call(|conn| {
            conn.execute_batch(
                "INSERT INTO token_usage (id, conversation_id, message_id, model, cache_read_tokens, cache_creation_tokens, cache_creation_1h_tokens, created_at) VALUES
                    ('1', 'c', 'm', 'claude-opus-5-6', 0, 1000000, 1000000, '2026-01-05T12:00:00.000Z'),
                    ('2', 'c', 'm', 'claude-opus-5-6', 0, 1000000, 1000000, '2026-01-08T12:00:00.000Z');",
            )
        })
        .await
        .unwrap();
        let state: AppState = std::sync::Arc::new(crate::server::AppStateInner {
            db,
            tx: tokio::sync::broadcast::channel(16).0,
            watcher: tokio::sync::Mutex::new(None),
            ingestion_status: crate::ingestion::new_shared_status(),
        });
        for (query, count) in [("from=2026-01-08&to=2026-01-08", 1), ("from=2026-01-05&to=2026-01-06", 0), ("from=2026-01-08&to=2026-01-08&account=other", 0)] {
            let params = Query::try_from_uri(&format!("/?{query}").parse().unwrap()).unwrap();
            let Json(total) = breaks(State(state.clone()), params).await.ok().unwrap();
            assert_eq!(total.count, count, "{query}");
            // Written for an hour at twice the input price of $4, instead of read from the cache
            assert!(if count == 0 { total.extra == 0.0 } else { total.extra > 7.0 && total.extra < 8.0 }, "{}", total.extra);
        }
    }
}
