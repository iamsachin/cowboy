use axum::{extract::Query, extract::State, routing::get, Json, Router};
use chrono::{DateTime, Duration, DurationRound, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use tokio_rusqlite::params;

use crate::error::AppError;
use crate::extractors::{local_day_bounds, DateRangeParams};
use crate::pricing;
use crate::server::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/analytics/overview", get(overview))
        .route("/api/analytics/timeseries", get(timeseries))
        .route("/api/analytics/model-distribution", get(model_distribution))
        .route("/api/analytics/tool-stats", get(tool_stats))
        .route("/api/analytics/heatmap", get(heatmap))
        .route("/api/analytics/project-stats", get(project_stats))
        .route("/api/analytics/token-rate", get(token_rate))
        .route("/api/analytics/usage-window", get(usage_window))
        .route("/api/analytics/filters", get(filters))
        .route(
            "/api/analytics/subagents/top-conversations",
            get(top_subagent_conversations),
        )
        .route(
            "/api/analytics/subagents/recent",
            get(recent_subagents),
        )
}

// ── Response Structs ──────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OverviewStats {
    total_tokens: i64,
    total_input: i64,
    total_output: i64,
    total_cache_read: i64,
    total_cache_creation: i64,
    estimated_cost: f64,
    total_savings: f64,
    /// Models with usage but no known price; their cost is missing from `estimated_cost`.
    unpriced_models: BTreeSet<String>,
    conversation_count: i64,
    active_days: i64,
    trends: OverviewTrends,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OverviewTrends {
    tokens_trend: Option<f64>,
    cost_trend: Option<f64>,
    conversations_trend: Option<f64>,
    active_days_trend: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TimeSeriesPoint {
    period: String,
    input_tokens: i64,
    output_tokens: i64,
    cache_read_tokens: i64,
    cache_creation_tokens: i64,
    cost: f64,
    conversation_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelDistributionEntry {
    model: String,
    count: i64,
    total_tokens: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolStatsRow {
    name: String,
    total: i64,
    success: i64,
    failure: i64,
    unknown: i64,
    rejected: i64,
    avg_duration: Option<f64>,
    p95_duration: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HeatmapDay {
    date: String,
    count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectStatsRow {
    project: String,
    conversation_count: i64,
    last_active: String,
    total_tokens: i64,
    total_cost: f64,
    total_input: i64,
    total_output: i64,
    total_cache_read: i64,
    total_cache_creation: i64,
    top_models: Vec<ProjectModelEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectModelEntry {
    model: String,
    count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TokenRatePoint {
    minute: String,
    input_tokens: i64,
    output_tokens: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FiltersResponse {
    projects: Vec<String>,
    agents: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TopSubagentConversationRow {
    conversation_id: String,
    title: Option<String>,
    subagent_count: i64,
    success_count: i64,
    error_count: i64,
    interrupted_count: i64,
}

// ── Query Param Structs ───────────────────────────────────────────────

#[derive(Deserialize)]
struct TimeSeriesParams {
    from: Option<String>,
    to: Option<String>,
    agent: Option<String>,
    granularity: Option<String>,
}

#[derive(Deserialize)]
struct TopSubagentParams {
    from: Option<String>,
    to: Option<String>,
    agent: Option<String>,
    limit: Option<u32>,
}

impl TopSubagentParams {
    fn resolve(&self) -> (String, String, u32) {
        let to = self
            .to
            .clone()
            .unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string());
        let from = self.from.clone().unwrap_or_else(|| {
            (chrono::Local::now() - chrono::Duration::days(30))
                .format("%Y-%m-%d")
                .to_string()
        });
        let limit = self.limit.unwrap_or(5).min(50);
        (from, to, limit)
    }
}

// ── Helper Functions ──────────────────────────────────────────────────

fn auto_granularity(from: &str, to: &str) -> &'static str {
    let from_date = chrono::NaiveDate::parse_from_str(from, "%Y-%m-%d").unwrap_or_default();
    let to_date = chrono::NaiveDate::parse_from_str(to, "%Y-%m-%d").unwrap_or_default();
    let days = (to_date - from_date).num_days();
    if days < 14 {
        "daily"
    } else if days <= 90 {
        "weekly"
    } else {
        "monthly"
    }
}

fn compute_trend(current: f64, prior: f64) -> Option<f64> {
    if prior == 0.0 {
        None
    } else {
        Some(((current - prior) / prior) * 100.0)
    }
}

// ── Period Stats (used by overview) ───────────────────────────────────

struct PeriodStats {
    total_input: i64,
    total_output: i64,
    total_cache_read: i64,
    total_cache_creation: i64,
    estimated_cost: f64,
    total_savings: f64,
    unpriced_models: BTreeSet<String>,
    conversation_count: i64,
    active_days: i64,
}

async fn compute_period_stats(
    state: &AppState,
    from: &str,
    to: &str,
    agent: &Option<String>,
) -> Result<PeriodStats, AppError> {
    let from = from.to_string();
    let to = to.to_string();
    let agent = agent.clone();

    let stats = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);

            // Build the agent condition
            let agent_condition = if agent.is_some() {
                " AND conversations.agent = ?"
            } else {
                ""
            };

            // 1. Token totals
            let token_sql = format!(
                "SELECT
                    COALESCE(SUM(token_usage.input_tokens), 0),
                    COALESCE(SUM(token_usage.output_tokens), 0),
                    COALESCE(SUM(token_usage.cache_read_tokens), 0),
                    COALESCE(SUM(token_usage.cache_creation_tokens), 0)
                FROM token_usage
                INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                WHERE conversations.created_at >= ?1
                    AND conversations.created_at <= ?2{}",
                agent_condition
            );

            let total_input: i64;
            let total_output: i64;
            let total_cache_read: i64;
            let total_cache_creation: i64;

            if let Some(ref agent_val) = agent {
                let mut stmt = conn.prepare(&token_sql)?;
                let row = stmt.query_row(
                    params![from, to_inclusive, agent_val],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, i64>(3)?,
                        ))
                    },
                )?;
                total_input = row.0;
                total_output = row.1;
                total_cache_read = row.2;
                total_cache_creation = row.3;
            } else {
                let mut stmt = conn.prepare(&token_sql)?;
                let row = stmt.query_row(
                    params![from, to_inclusive],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, i64>(3)?,
                        ))
                    },
                )?;
                total_input = row.0;
                total_output = row.1;
                total_cache_read = row.2;
                total_cache_creation = row.3;
            }

            // 2. Conversation count (with assistant messages)
            let conv_sql = format!(
                "SELECT COUNT(*) FROM conversations
                WHERE conversations.created_at >= ?1
                    AND conversations.created_at <= ?2{}
                    AND EXISTS (SELECT 1 FROM messages WHERE messages.conversation_id = conversations.id AND messages.role = 'assistant')",
                agent_condition
            );

            let conversation_count: i64 = if let Some(ref agent_val) = agent {
                let mut stmt = conn.prepare(&conv_sql)?;
                stmt.query_row(params![from, to_inclusive, agent_val], |row| row.get(0))?
            } else {
                let mut stmt = conn.prepare(&conv_sql)?;
                stmt.query_row(params![from, to_inclusive], |row| row.get(0))?
            };

            // 3. Active days
            let days_sql = format!(
                "SELECT COUNT(DISTINCT date(conversations.created_at, 'localtime')) FROM conversations
                WHERE conversations.created_at >= ?1
                    AND conversations.created_at <= ?2{}
                    AND EXISTS (SELECT 1 FROM messages WHERE messages.conversation_id = conversations.id AND messages.role = 'assistant')",
                agent_condition
            );

            let active_days: i64 = if let Some(ref agent_val) = agent {
                let mut stmt = conn.prepare(&days_sql)?;
                stmt.query_row(params![from, to_inclusive, agent_val], |row| row.get(0))?
            } else {
                let mut stmt = conn.prepare(&days_sql)?;
                stmt.query_row(params![from, to_inclusive], |row| row.get(0))?
            };

            // 4. Per-model tokens for cost calculation
            let cost_sql = format!(
                "SELECT token_usage.model,
                    SUM(token_usage.input_tokens),
                    SUM(token_usage.output_tokens),
                    SUM(token_usage.cache_read_tokens),
                    SUM(token_usage.cache_creation_tokens),
                    SUM(token_usage.cache_creation_1h_tokens)
                FROM token_usage
                INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                WHERE conversations.created_at >= ?1
                    AND conversations.created_at <= ?2{}
                GROUP BY token_usage.conversation_id, token_usage.model",
                agent_condition
            );

            let mut estimated_cost = 0.0_f64;
            let mut total_savings = 0.0_f64;
            let mut unpriced_models = BTreeSet::new();

            if let Some(ref agent_val) = agent {
                let mut stmt = conn.prepare(&cost_sql)?;
                let rows = stmt.query_map(params![from, to_inclusive, agent_val], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, i64>(5)?,
                    ))
                })?;
                for row_result in rows {
                    let (model, inp, outp, cr, cc, cc1h) = row_result?;
                    if let Some(cost_result) = pricing::calculate_cost(&model, inp, outp, cr, cc, cc1h) {
                        estimated_cost += cost_result.cost;
                        total_savings += cost_result.savings;
                    } else if inp + outp + cr + cc > 0 {
                        unpriced_models.insert(model);
                    }
                }
            } else {
                let mut stmt = conn.prepare(&cost_sql)?;
                let rows = stmt.query_map(params![from, to_inclusive], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, i64>(5)?,
                    ))
                })?;
                for row_result in rows {
                    let (model, inp, outp, cr, cc, cc1h) = row_result?;
                    if let Some(cost_result) = pricing::calculate_cost(&model, inp, outp, cr, cc, cc1h) {
                        estimated_cost += cost_result.cost;
                        total_savings += cost_result.savings;
                    } else if inp + outp + cr + cc > 0 {
                        unpriced_models.insert(model);
                    }
                }
            }

            Ok(PeriodStats {
                total_input,
                total_output,
                total_cache_read,
                total_cache_creation,
                estimated_cost,
                total_savings,
                unpriced_models,
                conversation_count,
                active_days,
            })
        })
        .await?;

    Ok(stats)
}

// ── Handlers ──────────────────────────────────────────────────────────

async fn overview(
    State(state): State<AppState>,
    Query(params): Query<DateRangeParams>,
) -> Result<Json<OverviewStats>, AppError> {
    let (from, to) = params.resolve();

    let stats = compute_period_stats(&state, &from, &to, &params.agent).await?;

    // Compute prior period dates
    let from_date = chrono::NaiveDate::parse_from_str(&from, "%Y-%m-%d").unwrap_or_default();
    let to_date = chrono::NaiveDate::parse_from_str(&to, "%Y-%m-%d").unwrap_or_default();
    let period_days = (to_date - from_date).num_days();
    let prior_to_date = from_date - chrono::Duration::days(1);
    let prior_from_date = prior_to_date - chrono::Duration::days(period_days);
    let prior_from = prior_from_date.format("%Y-%m-%d").to_string();
    let prior_to = prior_to_date.format("%Y-%m-%d").to_string();

    let prior_stats = compute_period_stats(&state, &prior_from, &prior_to, &params.agent).await?;

    let current_total_tokens = stats.total_input + stats.total_output + stats.total_cache_read + stats.total_cache_creation;
    let prior_total_tokens = prior_stats.total_input + prior_stats.total_output + prior_stats.total_cache_read + prior_stats.total_cache_creation;

    Ok(Json(OverviewStats {
        total_tokens: current_total_tokens,
        total_input: stats.total_input,
        total_output: stats.total_output,
        total_cache_read: stats.total_cache_read,
        total_cache_creation: stats.total_cache_creation,
        estimated_cost: stats.estimated_cost,
        total_savings: stats.total_savings,
        unpriced_models: stats.unpriced_models,
        conversation_count: stats.conversation_count,
        active_days: stats.active_days,
        trends: OverviewTrends {
            tokens_trend: compute_trend(current_total_tokens as f64, prior_total_tokens as f64),
            cost_trend: compute_trend(stats.estimated_cost, prior_stats.estimated_cost),
            conversations_trend: compute_trend(
                stats.conversation_count as f64,
                prior_stats.conversation_count as f64,
            ),
            active_days_trend: compute_trend(
                stats.active_days as f64,
                prior_stats.active_days as f64,
            ),
        },
    }))
}

async fn timeseries(
    State(state): State<AppState>,
    Query(params): Query<TimeSeriesParams>,
) -> Result<Json<Vec<TimeSeriesPoint>>, AppError> {
    let date_params = DateRangeParams {
        from: params.from,
        to: params.to,
        agent: params.agent.clone(),
    };
    let (from, to) = date_params.resolve();
    let granularity = params
        .granularity
        .as_deref()
        .unwrap_or_else(|| auto_granularity(&from, &to));

    // A week is named by its Monday
    let period_sql = match granularity {
        "daily" => "date(conversations.created_at, 'localtime')",
        "weekly" => "date(conversations.created_at, 'localtime', 'weekday 0', '-6 days')",
        _ => "strftime('%Y-%m', conversations.created_at, 'localtime')",
    };

    let from_c = from.clone();
    let to_c = to.clone();
    let agent = params.agent.clone();

    let points = state
        .db
        .call(move |conn| {
            let (from_c, to_inclusive) = local_day_bounds(&from_c, &to_c);
            let agent_condition = if agent.is_some() {
                " AND conversations.agent = ?"
            } else {
                ""
            };

            let sql = format!(
                "SELECT
                    {} as period,
                    token_usage.model,
                    SUM(token_usage.input_tokens) as input_tokens,
                    SUM(token_usage.output_tokens) as output_tokens,
                    SUM(token_usage.cache_read_tokens) as cache_read_tokens,
                    SUM(token_usage.cache_creation_tokens) as cache_creation_tokens,
                    COUNT(DISTINCT token_usage.conversation_id) as conversation_count,
                    SUM(token_usage.cache_creation_1h_tokens)
                FROM token_usage
                INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                WHERE conversations.created_at >= ?1
                    AND conversations.created_at <= ?2{}
                GROUP BY period, token_usage.model
                ORDER BY period",
                period_sql, agent_condition
            );

            let mut stmt = conn.prepare(&sql)?;

            let rows: Vec<(String, String, i64, i64, i64, i64, i64, i64)> = if let Some(ref agent_val) = agent {
                let mapped = stmt.query_map(params![from_c, to_inclusive, agent_val], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, i64>(7)?,
                    ))
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            } else {
                let mapped = stmt.query_map(params![from_c, to_inclusive], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, i64>(7)?,
                    ))
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            };

            // Aggregate per-model rows into per-period rows
            let mut period_map: HashMap<String, TimeSeriesPoint> = HashMap::new();

            for (period, model, inp, outp, cr, cc, conv_count, cc1h) in rows {
                let cost_result = pricing::calculate_cost(&model, inp, outp, cr, cc, cc1h);
                let cost = cost_result.map(|c| c.cost).unwrap_or(0.0);

                let entry = period_map.entry(period.clone()).or_insert(TimeSeriesPoint {
                    period,
                    input_tokens: 0,
                    output_tokens: 0,
                    cache_read_tokens: 0,
                    cache_creation_tokens: 0,
                    cost: 0.0,
                    conversation_count: 0,
                });
                entry.input_tokens += inp;
                entry.output_tokens += outp;
                entry.cache_read_tokens += cr;
                entry.cache_creation_tokens += cc;
                entry.cost += cost;
                entry.conversation_count += conv_count;
            }

            let mut result: Vec<TimeSeriesPoint> = period_map.into_values().collect();
            result.sort_by(|a, b| a.period.cmp(&b.period));
            Ok(result)
        })
        .await?;

    Ok(Json(points))
}

async fn model_distribution(
    State(state): State<AppState>,
    Query(params): Query<DateRangeParams>,
) -> Result<Json<Vec<ModelDistributionEntry>>, AppError> {
    let (from, to) = params.resolve();
    let agent = params.agent.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let agent_condition = if agent.is_some() {
                " AND conversations.agent = ?"
            } else {
                ""
            };

            let sql = format!(
                "SELECT
                    token_usage.model,
                    COUNT(DISTINCT token_usage.conversation_id) as count,
                    COALESCE(SUM(token_usage.input_tokens) + SUM(token_usage.output_tokens) + SUM(token_usage.cache_read_tokens) + SUM(token_usage.cache_creation_tokens), 0) as total_tokens
                FROM token_usage
                INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                WHERE conversations.created_at >= ?1
                    AND conversations.created_at <= ?2{}
                    AND token_usage.model != '<synthetic>'
                GROUP BY token_usage.model
                ORDER BY total_tokens DESC",
                agent_condition
            );

            let mut stmt = conn.prepare(&sql)?;

            let rows: Vec<ModelDistributionEntry> = if let Some(ref agent_val) = agent {
                let mapped = stmt.query_map(params![from, to_inclusive, agent_val], |row| {
                    Ok(ModelDistributionEntry {
                        model: row.get(0)?,
                        count: row.get(1)?,
                        total_tokens: row.get(2)?,
                    })
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            } else {
                let mapped = stmt.query_map(params![from, to_inclusive], |row| {
                    Ok(ModelDistributionEntry {
                        model: row.get(0)?,
                        count: row.get(1)?,
                        total_tokens: row.get(2)?,
                    })
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            };

            Ok(rows)
        })
        .await?;

    Ok(Json(rows))
}

async fn filters(
    State(state): State<AppState>,
    Query(params): Query<DateRangeParams>,
) -> Result<Json<FiltersResponse>, AppError> {
    let (from, to) = params.resolve();

    let response = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);

            // Distinct projects (non-null)
            let mut stmt = conn.prepare(
                "SELECT DISTINCT project FROM conversations
                WHERE created_at >= ?1 AND created_at <= ?2 AND project IS NOT NULL
                ORDER BY project",
            )?;
            let projects: Vec<String> = stmt
                .query_map(params![from, to_inclusive], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;

            // Distinct agents
            let mut stmt2 = conn.prepare(
                "SELECT DISTINCT agent FROM conversations
                WHERE created_at >= ?1 AND created_at <= ?2
                ORDER BY agent",
            )?;
            let agents: Vec<String> = stmt2
                .query_map(params![&from, &to_inclusive], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;

            Ok(FiltersResponse { projects, agents })
        })
        .await?;

    Ok(Json(response))
}

// ── Tool Stats ────────────────────────────────────────────────────────

async fn tool_stats(
    State(state): State<AppState>,
    Query(params): Query<DateRangeParams>,
) -> Result<Json<Vec<ToolStatsRow>>, AppError> {
    let (from, to) = params.resolve();
    let agent = params.agent.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let agent_condition = if agent.is_some() {
                " AND conversations.agent = ?"
            } else {
                ""
            };

            let sql = format!(
                "SELECT
                    tool_calls.name,
                    COUNT(*) as total,
                    SUM(CASE WHEN tool_calls.status = 'success' OR tool_calls.status = 'completed' THEN 1 ELSE 0 END) as success,
                    SUM(CASE WHEN tool_calls.status = 'error' THEN 1 ELSE 0 END) as failure,
                    SUM(CASE WHEN tool_calls.status IS NULL THEN 1 ELSE 0 END) as unknown,
                    SUM(CASE WHEN tool_calls.status = 'rejected' THEN 1 ELSE 0 END) as rejected
                FROM tool_calls
                INNER JOIN conversations ON tool_calls.conversation_id = conversations.id
                WHERE conversations.created_at >= ?1
                    AND conversations.created_at <= ?2{}
                GROUP BY tool_calls.name
                ORDER BY total DESC",
                agent_condition
            );

            let mut stmt = conn.prepare(&sql)?;

            let rows: Vec<ToolStatsRow> = if let Some(ref agent_val) = agent {
                let mapped = stmt.query_map(params![from, to_inclusive, agent_val], |row| {
                    Ok(ToolStatsRow {
                        name: row.get(0)?,
                        total: row.get(1)?,
                        success: row.get(2)?,
                        failure: row.get(3)?,
                        unknown: row.get(4)?,
                        rejected: row.get(5)?,
                        avg_duration: None,
                        p95_duration: None,
                    })
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            } else {
                let mapped = stmt.query_map(params![from, to_inclusive], |row| {
                    Ok(ToolStatsRow {
                        name: row.get(0)?,
                        total: row.get(1)?,
                        success: row.get(2)?,
                        failure: row.get(3)?,
                        unknown: row.get(4)?,
                        rejected: row.get(5)?,
                        avg_duration: None,
                        p95_duration: None,
                    })
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            };

            Ok(rows)
        })
        .await?;

    Ok(Json(rows))
}

// ── Heatmap ───────────────────────────────────────────────────────────

async fn heatmap(
    State(state): State<AppState>,
    Query(params): Query<DateRangeParams>,
) -> Result<Json<Vec<HeatmapDay>>, AppError> {
    let (from, to) = params.resolve();
    let agent = params.agent.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let agent_condition = if agent.is_some() {
                " AND conversations.agent = ?"
            } else {
                ""
            };

            let sql = format!(
                "SELECT
                    date(conversations.created_at, 'localtime') as date,
                    COUNT(*) as count
                FROM conversations
                WHERE conversations.created_at >= ?1
                    AND conversations.created_at <= ?2{}
                GROUP BY date
                ORDER BY date",
                agent_condition
            );

            let mut stmt = conn.prepare(&sql)?;

            let rows: Vec<HeatmapDay> = if let Some(ref agent_val) = agent {
                let mapped = stmt.query_map(params![from, to_inclusive, agent_val], |row| {
                    Ok(HeatmapDay {
                        date: row.get(0)?,
                        count: row.get(1)?,
                    })
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            } else {
                let mapped = stmt.query_map(params![from, to_inclusive], |row| {
                    Ok(HeatmapDay {
                        date: row.get(0)?,
                        count: row.get(1)?,
                    })
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            };

            Ok(rows)
        })
        .await?;

    Ok(Json(rows))
}

// ── Project Stats ─────────────────────────────────────────────────────

async fn project_stats(
    State(state): State<AppState>,
    Query(params): Query<DateRangeParams>,
) -> Result<Json<Vec<ProjectStatsRow>>, AppError> {
    let (from, to) = params.resolve();
    let agent = params.agent.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let agent_condition = if agent.is_some() {
                " AND conversations.agent = ?"
            } else {
                ""
            };

            // Main query: per-project aggregation
            let main_sql = format!(
                "SELECT
                    conversations.project,
                    COUNT(DISTINCT conversations.id) as conversation_count,
                    MAX(conversations.created_at) as last_active,
                    COALESCE(SUM(token_usage.input_tokens), 0) as total_input,
                    COALESCE(SUM(token_usage.output_tokens), 0) as total_output,
                    COALESCE(SUM(token_usage.cache_read_tokens), 0) as total_cache_read,
                    COALESCE(SUM(token_usage.cache_creation_tokens), 0) as total_cache_creation
                FROM conversations
                LEFT JOIN token_usage ON token_usage.conversation_id = conversations.id
                WHERE conversations.created_at >= ?1
                    AND conversations.created_at <= ?2{}
                GROUP BY conversations.project
                ORDER BY conversation_count DESC",
                agent_condition
            );

            let mut main_stmt = conn.prepare(&main_sql)?;

            struct ProjectRow {
                project: Option<String>,
                conversation_count: i64,
                last_active: String,
                total_input: i64,
                total_output: i64,
                total_cache_read: i64,
                total_cache_creation: i64,
            }

            let project_rows: Vec<ProjectRow> = if let Some(ref agent_val) = agent {
                let mapped = main_stmt.query_map(params![from, to_inclusive, agent_val], |row| {
                    Ok(ProjectRow {
                        project: row.get(0)?,
                        conversation_count: row.get(1)?,
                        last_active: row.get(2)?,
                        total_input: row.get(3)?,
                        total_output: row.get(4)?,
                        total_cache_read: row.get(5)?,
                        total_cache_creation: row.get(6)?,
                    })
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            } else {
                let mapped = main_stmt.query_map(params![from, to_inclusive], |row| {
                    Ok(ProjectRow {
                        project: row.get(0)?,
                        conversation_count: row.get(1)?,
                        last_active: row.get(2)?,
                        total_input: row.get(3)?,
                        total_output: row.get(4)?,
                        total_cache_read: row.get(5)?,
                        total_cache_creation: row.get(6)?,
                    })
                })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            };

            // For each project, get per-model cost and top models
            let mut results: Vec<ProjectStatsRow> = Vec::new();

            for pr in &project_rows {
                let project_name = pr.project.as_deref().unwrap_or("Unknown");

                // Per-model tokens for cost calculation
                let cost_sql = if pr.project.is_some() {
                    format!(
                        "SELECT token_usage.model,
                            SUM(token_usage.input_tokens),
                            SUM(token_usage.output_tokens),
                            SUM(token_usage.cache_read_tokens),
                            SUM(token_usage.cache_creation_tokens),
                    SUM(token_usage.cache_creation_1h_tokens)
                        FROM token_usage
                        INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                        WHERE conversations.created_at >= ?1
                            AND conversations.created_at <= ?2{}
                            AND conversations.project = ?{}
                        GROUP BY token_usage.model",
                        agent_condition,
                        if agent.is_some() { "4" } else { "3" }
                    )
                } else {
                    format!(
                        "SELECT token_usage.model,
                            SUM(token_usage.input_tokens),
                            SUM(token_usage.output_tokens),
                            SUM(token_usage.cache_read_tokens),
                            SUM(token_usage.cache_creation_tokens),
                    SUM(token_usage.cache_creation_1h_tokens)
                        FROM token_usage
                        INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                        WHERE conversations.created_at >= ?1
                            AND conversations.created_at <= ?2{}
                            AND conversations.project IS NULL
                        GROUP BY token_usage.model",
                        agent_condition
                    )
                };

                let mut total_cost = 0.0_f64;
                {
                    let mut cost_stmt = conn.prepare(&cost_sql)?;
                    let cost_rows: Vec<(String, i64, i64, i64, i64, i64)> = if pr.project.is_some() {
                        if let Some(ref agent_val) = agent {
                            let mapped = cost_stmt.query_map(
                                params![from, to_inclusive, agent_val, pr.project.as_ref().unwrap()],
                                |row| {
                                    Ok((
                                        row.get::<_, String>(0)?,
                                        row.get::<_, i64>(1)?,
                                        row.get::<_, i64>(2)?,
                                        row.get::<_, i64>(3)?,
                                        row.get::<_, i64>(4)?,
                                        row.get::<_, i64>(5)?,
                                    ))
                                },
                            )?;
                            mapped.collect::<Result<Vec<_>, _>>()?
                        } else {
                            let mapped = cost_stmt.query_map(
                                params![from, to_inclusive, pr.project.as_ref().unwrap()],
                                |row| {
                                    Ok((
                                        row.get::<_, String>(0)?,
                                        row.get::<_, i64>(1)?,
                                        row.get::<_, i64>(2)?,
                                        row.get::<_, i64>(3)?,
                                        row.get::<_, i64>(4)?,
                                        row.get::<_, i64>(5)?,
                                    ))
                                },
                            )?;
                            mapped.collect::<Result<Vec<_>, _>>()?
                        }
                    } else if let Some(ref agent_val) = agent {
                        let mapped = cost_stmt.query_map(
                            params![from, to_inclusive, agent_val],
                            |row| {
                                Ok((
                                    row.get::<_, String>(0)?,
                                    row.get::<_, i64>(1)?,
                                    row.get::<_, i64>(2)?,
                                    row.get::<_, i64>(3)?,
                                    row.get::<_, i64>(4)?,
                                    row.get::<_, i64>(5)?,
                                ))
                            },
                        )?;
                        mapped.collect::<Result<Vec<_>, _>>()?
                    } else {
                        let mapped = cost_stmt.query_map(
                            params![from, to_inclusive],
                            |row| {
                                Ok((
                                    row.get::<_, String>(0)?,
                                    row.get::<_, i64>(1)?,
                                    row.get::<_, i64>(2)?,
                                    row.get::<_, i64>(3)?,
                                    row.get::<_, i64>(4)?,
                                    row.get::<_, i64>(5)?,
                                ))
                            },
                        )?;
                        mapped.collect::<Result<Vec<_>, _>>()?
                    };

                    for (model, inp, outp, cr, cc, cc1h) in cost_rows {
                        if let Some(cost_result) = pricing::calculate_cost(&model, inp, outp, cr, cc, cc1h) {
                            total_cost += cost_result.cost;
                        }
                    }
                }

                // Top models per project
                let top_models_sql = if pr.project.is_some() {
                    format!(
                        "SELECT token_usage.model,
                            COUNT(DISTINCT token_usage.conversation_id) as count
                        FROM token_usage
                        INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                        WHERE conversations.created_at >= ?1
                            AND conversations.created_at <= ?2{}
                            AND conversations.project = ?{}
                        GROUP BY token_usage.model
                        ORDER BY count DESC",
                        agent_condition,
                        if agent.is_some() { "4" } else { "3" }
                    )
                } else {
                    format!(
                        "SELECT token_usage.model,
                            COUNT(DISTINCT token_usage.conversation_id) as count
                        FROM token_usage
                        INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                        WHERE conversations.created_at >= ?1
                            AND conversations.created_at <= ?2{}
                            AND conversations.project IS NULL
                        GROUP BY token_usage.model
                        ORDER BY count DESC",
                        agent_condition
                    )
                };

                let top_models: Vec<ProjectModelEntry> = {
                    let mut tm_stmt = conn.prepare(&top_models_sql)?;
                    let tm_rows: Vec<ProjectModelEntry> = if pr.project.is_some() {
                        if let Some(ref agent_val) = agent {
                            let mapped = tm_stmt.query_map(
                                params![from, to_inclusive, agent_val, pr.project.as_ref().unwrap()],
                                |row| {
                                    Ok(ProjectModelEntry {
                                        model: row.get(0)?,
                                        count: row.get(1)?,
                                    })
                                },
                            )?;
                            mapped.collect::<Result<Vec<_>, _>>()?
                        } else {
                            let mapped = tm_stmt.query_map(
                                params![from, to_inclusive, pr.project.as_ref().unwrap()],
                                |row| {
                                    Ok(ProjectModelEntry {
                                        model: row.get(0)?,
                                        count: row.get(1)?,
                                    })
                                },
                            )?;
                            mapped.collect::<Result<Vec<_>, _>>()?
                        }
                    } else if let Some(ref agent_val) = agent {
                        let mapped = tm_stmt.query_map(
                            params![from, to_inclusive, agent_val],
                            |row| {
                                Ok(ProjectModelEntry {
                                    model: row.get(0)?,
                                    count: row.get(1)?,
                                })
                            },
                        )?;
                        mapped.collect::<Result<Vec<_>, _>>()?
                    } else {
                        let mapped = tm_stmt.query_map(
                            params![from, to_inclusive],
                            |row| {
                                Ok(ProjectModelEntry {
                                    model: row.get(0)?,
                                    count: row.get(1)?,
                                })
                            },
                        )?;
                        mapped.collect::<Result<Vec<_>, _>>()?
                    };
                    tm_rows
                };

                results.push(ProjectStatsRow {
                    project: project_name.to_string(),
                    conversation_count: pr.conversation_count,
                    last_active: pr.last_active.clone(),
                    total_tokens: pr.total_input + pr.total_output + pr.total_cache_read + pr.total_cache_creation,
                    total_cost,
                    total_input: pr.total_input,
                    total_output: pr.total_output,
                    total_cache_read: pr.total_cache_read,
                    total_cache_creation: pr.total_cache_creation,
                    top_models,
                });
            }

            Ok(results)
        })
        .await?;

    Ok(Json(rows))
}

// ── Token Rate ────────────────────────────────────────────────────────

async fn token_rate(
    State(state): State<AppState>,
) -> Result<Json<Vec<TokenRatePoint>>, AppError> {
    let rows = state
        .db
        .call(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT
                    strftime('%Y-%m-%dT%H:%M', token_usage.created_at) as minute,
                    COALESCE(SUM(token_usage.input_tokens), 0) as input_tokens,
                    COALESCE(SUM(token_usage.output_tokens), 0) as output_tokens
                FROM token_usage
                WHERE token_usage.created_at >= strftime('%Y-%m-%dT%H:%M:%S', 'now', '-60 minutes')
                GROUP BY minute
                ORDER BY minute",
            )?;

            let rows: Vec<TokenRatePoint> = stmt
                .query_map([], |row| {
                    Ok(TokenRatePoint {
                        minute: row.get(0)?,
                        input_tokens: row.get(1)?,
                        output_tokens: row.get(2)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            Ok(rows)
        })
        .await?;

    Ok(Json(rows))
}

// ── 5-hour usage windows ──────────────────────────────────────────────

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct UsageWindow {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    tokens: i64,
    cost: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageWindowResponse {
    current: Option<UsageWindow>,
    /// Most expensive earlier window in the last 30 days
    peak_cost: f64,
    month_cost: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsageWindowParams {
    /// Start of the month in the viewer's time zone
    month_start: DateTime<Utc>,
}

/// Group usage (oldest first) into 5-hour windows. A window opens at the top of the hour of the
/// first message after the previous one ended. This estimates Claude's limit window; the logs
/// don't record the real one.
fn group_windows(rows: impl IntoIterator<Item = (DateTime<Utc>, i64, f64)>) -> Vec<UsageWindow> {
    let mut windows: Vec<UsageWindow> = Vec::new();
    for (at, tokens, cost) in rows {
        match windows.last_mut() {
            Some(w) if at < w.end => {
                w.tokens += tokens;
                w.cost += cost;
            }
            _ => {
                let start = at.duration_trunc(Duration::hours(1)).unwrap_or(at);
                windows.push(UsageWindow { start, end: start + Duration::hours(5), tokens, cost });
            }
        }
    }
    windows
}

async fn usage_window(
    State(state): State<AppState>,
    Query(params): Query<UsageWindowParams>,
) -> Result<Json<UsageWindowResponse>, AppError> {
    let now = Utc::now();
    let since = params.month_start.min(now - Duration::days(30));
    let rows: Vec<(DateTime<Utc>, i64, f64)> = state
        .db
        .call(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT created_at, model, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, cache_creation_1h_tokens
                 FROM token_usage WHERE created_at >= ?1 ORDER BY created_at",
            )?;
            let rows = stmt
                .query_map([since.format("%Y-%m-%dT%H:%M:%S").to_string()], |r| {
                    let (model, i, o, cr, cc, cc1h): (String, i64, i64, i64, i64, i64) =
                        (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?);
                    let cost = pricing::calculate_cost(&model, i, o, cr, cc, cc1h).map_or(0.0, |c| c.cost);
                    Ok((r.get::<_, String>(0)?, i + o + cr + cc, cost))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows
                .into_iter()
                .filter_map(|(at, tokens, cost)| Some((at.parse().ok()?, tokens, cost)))
                .collect())
        })
        .await?;

    let month_cost = rows.iter().filter(|r| r.0 >= params.month_start).map(|r| r.2).sum();
    let mut windows = group_windows(rows);
    let current = windows.pop_if(|w| w.end > now);
    let peak_cost = windows.iter().map(|w| w.cost).fold(0.0, f64::max);
    Ok(Json(UsageWindowResponse { current, peak_cost, month_cost }))
}

// ── Top Sub-agent-heavy Conversations (IMPR-9) ────────────────────────

async fn top_subagent_conversations(
    State(state): State<AppState>,
    Query(params): Query<TopSubagentParams>,
) -> Result<Json<Vec<TopSubagentConversationRow>>, AppError> {
    let (from, to, limit) = params.resolve();
    let agent = params.agent.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let agent_condition = if agent.is_some() {
                " AND c.agent = ?"
            } else {
                ""
            };

            // Count sub-agent tool_calls per parent conversation, plus status breakdown
            // from json_extract(subagent_summary, '$.status').
            // Filter: only Task/Agent tool_calls with a linked subagent_conversation_id
            // (the link succeeded — this matches the "sub-agents spawned" definition).
            // Date range is on the parent conversation's created_at.
            // Placeholders are bare `?` (not numbered) so bind order matches source
            // position: [from, to_inclusive, agent?, limit] — mirrors tool_stats pattern.
            let sql = format!(
                "SELECT
                    c.id,
                    c.title,
                    COUNT(tc.id) AS subagent_count,
                    SUM(CASE WHEN json_extract(tc.subagent_summary, '$.status') = 'success'     THEN 1 ELSE 0 END) AS success_count,
                    SUM(CASE WHEN json_extract(tc.subagent_summary, '$.status') = 'error'       THEN 1 ELSE 0 END) AS error_count,
                    SUM(CASE WHEN json_extract(tc.subagent_summary, '$.status') = 'interrupted' THEN 1 ELSE 0 END) AS interrupted_count
                FROM conversations c
                INNER JOIN tool_calls tc ON tc.conversation_id = c.id
                WHERE c.parent_conversation_id IS NULL
                    AND tc.name IN ('Task', 'Agent')
                    AND tc.subagent_conversation_id IS NOT NULL
                    AND (c.project IS NULL OR c.project NOT IN (SELECT project FROM hidden_projects))
                    AND c.created_at >= ?
                    AND c.created_at <= ?{}
                GROUP BY c.id
                HAVING subagent_count > 0
                ORDER BY subagent_count DESC, c.created_at DESC
                LIMIT ?",
                agent_condition
            );

            let rows: Vec<TopSubagentConversationRow> = if let Some(ref agent_val) = agent {
                let mut stmt = conn.prepare(&sql)?;
                let mapped = stmt.query_map(
                    params![from, to_inclusive, agent_val, limit as i64],
                    |row| {
                        Ok(TopSubagentConversationRow {
                            conversation_id: row.get(0)?,
                            title: row.get(1)?,
                            subagent_count: row.get(2)?,
                            success_count: row.get(3)?,
                            error_count: row.get(4)?,
                            interrupted_count: row.get(5)?,
                        })
                    },
                )?;
                mapped.collect::<Result<Vec<_>, _>>()?
            } else {
                let mut stmt = conn.prepare(&sql)?;
                let mapped =
                    stmt.query_map(params![from, to_inclusive, limit as i64], |row| {
                        Ok(TopSubagentConversationRow {
                            conversation_id: row.get(0)?,
                            title: row.get(1)?,
                            subagent_count: row.get(2)?,
                            success_count: row.get(3)?,
                            error_count: row.get(4)?,
                            interrupted_count: row.get(5)?,
                        })
                    })?;
                mapped.collect::<Result<Vec<_>, _>>()?
            };

            Ok(rows)
        })
        .await?;

    Ok(Json(rows))
}

// ── IMPR-10: Recent sub-agents (for command palette) ─────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecentSubagentRow {
    conversation_id: String,
    tool_call_id: String,
    description: String,
    status: Option<String>,
    timestamp: String,
}

#[derive(Deserialize)]
struct RecentSubagentParams {
    limit: Option<u32>,
}

async fn recent_subagents(
    State(state): State<AppState>,
    Query(params): Query<RecentSubagentParams>,
) -> Result<Json<Vec<RecentSubagentRow>>, AppError> {
    let limit = params.limit.unwrap_or(100).min(500) as i64;

    let rows: Vec<RecentSubagentRow> = state
        .db
        .call(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT tc.conversation_id,
                        tc.id,
                        COALESCE(json_extract(tc.input, '$.description'),
                                 substr(COALESCE(json_extract(tc.input, '$.prompt'), ''), 1, 80),
                                 'Subagent') AS description,
                        json_extract(tc.subagent_summary, '$.status') AS status,
                        tc.created_at
                 FROM tool_calls tc
                 WHERE tc.name IN ('Task', 'Agent')
                   AND tc.subagent_conversation_id IS NOT NULL
                 ORDER BY tc.created_at DESC
                 LIMIT ?",
            )?;
            let mapped = stmt.query_map(params![limit], |row| {
                Ok(RecentSubagentRow {
                    conversation_id: row.get(0)?,
                    tool_call_id: row.get(1)?,
                    description: row.get::<_, Option<String>>(2)?.unwrap_or_else(|| "Subagent".to_string()),
                    status: row.get::<_, Option<String>>(3)?,
                    timestamp: row.get(4)?,
                })
            })?;
            mapped.collect::<Result<Vec<_>, _>>()
        })
        .await?;

    Ok(Json(rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_usage_into_five_hour_windows() {
        let at = |t: &str| format!("2026-11-01T{t}Z").parse::<DateTime<Utc>>().unwrap();
        let windows = group_windows([
            (at("09:40:00"), 10, 1.0),
            (at("13:59:59"), 10, 2.0),
            (at("14:00:00"), 10, 4.0), // first window ended at 14:00
            (at("22:15:00"), 10, 8.0),
        ]);
        let got: Vec<_> = windows.iter().map(|w| (w.start, w.cost)).collect();
        assert_eq!(got, [(at("09:00:00"), 3.0), (at("14:00:00"), 4.0), (at("22:00:00"), 8.0)]);
        assert_eq!(windows[0].end, at("14:00:00"));
        assert_eq!(windows[0].tokens, 20);
    }
}
