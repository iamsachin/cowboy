use axum::{extract::Query, extract::State, routing::get, Json, Router};
use chrono::{DateTime, Duration, DurationRound, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use tokio_rusqlite::{params, rusqlite::Row};

use crate::accounts::of_account;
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
        .route("/api/analytics/project-costs", get(project_costs))
        .route("/api/analytics/account-costs", get(account_costs))
        .route("/api/analytics/hours", get(hours))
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

#[derive(Serialize, Default)]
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

#[derive(Serialize, Default)]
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
struct ProjectCostPoint {
    period: String,
    project: String,
    cost: f64,
}

#[derive(Serialize)]
struct HourCount {
    /// 0 is Sunday
    weekday: u8,
    hour: u8,
    count: i64,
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
    account: Option<String>,
    granularity: Option<String>,
}

#[derive(Deserialize)]
struct TopSubagentParams {
    from: Option<String>,
    to: Option<String>,
    agent: Option<String>,
    account: Option<String>,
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

/// Tokens and costs count on the day they were used. Params: from, to, agent or NULL, account or NULL.
const USED_IN_RANGE: &str = concat!("FROM token_usage
    INNER JOIN conversations ON token_usage.conversation_id = conversations.id
    WHERE token_usage.created_at >= ?1 AND token_usage.created_at <= ?2
        AND (?3 IS NULL OR conversations.agent = ?3) AND ", of_account!("conversations", "?4"));

/// Conversations count once, on the day they started. Same params.
const STARTED_IN_RANGE: &str = concat!("FROM conversations
    WHERE conversations.created_at >= ?1 AND conversations.created_at <= ?2
        AND (?3 IS NULL OR conversations.agent = ?3) AND ", of_account!("conversations", "?4"));

const WITH_ANSWER: &str = "AND EXISTS (SELECT 1 FROM messages WHERE messages.conversation_id = conversations.id AND messages.role = 'assistant')";

/// Read back with `ModelUsage::read`.
const USAGE_SUMS: &str = "token_usage.model,
    COALESCE(SUM(token_usage.input_tokens), 0),
    COALESCE(SUM(token_usage.output_tokens), 0),
    COALESCE(SUM(token_usage.cache_read_tokens), 0),
    COALESCE(SUM(token_usage.cache_creation_tokens), 0),
    COALESCE(SUM(token_usage.cache_creation_1h_tokens), 0)";

struct ModelUsage {
    model: String,
    input: i64,
    output: i64,
    cache_read: i64,
    cache_creation: i64,
    cache_creation_1h: i64,
}

impl ModelUsage {
    /// `USAGE_SUMS` starting at column `at`
    fn read(row: &Row, at: usize) -> Result<Self, tokio_rusqlite::rusqlite::Error> {
        Ok(Self {
            model: row.get(at)?,
            input: row.get(at + 1)?,
            output: row.get(at + 2)?,
            cache_read: row.get(at + 3)?,
            cache_creation: row.get(at + 4)?,
            cache_creation_1h: row.get(at + 5)?,
        })
    }

    fn tokens(&self) -> i64 {
        self.input + self.output + self.cache_read + self.cache_creation
    }

    fn cost(&self) -> Option<pricing::CostResult> {
        pricing::calculate_cost(&self.model, self.input, self.output, self.cache_read, self.cache_creation, self.cache_creation_1h)
    }
}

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

/// SQL for the local day, week (named by its Monday) or month of a timestamp column
fn period_of(granularity: &str, column: &str) -> String {
    match granularity {
        "daily" => format!("date({column}, 'localtime')"),
        "weekly" => format!("date({column}, 'localtime', 'weekday 0', '-6 days')"),
        _ => format!("strftime('%Y-%m', {column}, 'localtime')"),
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

#[derive(Default)]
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
    account: &Option<String>,
) -> Result<PeriodStats, AppError> {
    let from = from.to_string();
    let to = to.to_string();
    let agent = agent.clone();
    let account = account.clone();

    let stats = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);

            let mut stats = PeriodStats::default();
            let mut stmt = conn.prepare(&format!("SELECT {USAGE_SUMS} {USED_IN_RANGE} GROUP BY token_usage.model"))?;
            for usage in stmt.query_map(params![from, to_inclusive, agent, account], |row| ModelUsage::read(row, 0))? {
                let usage = usage?;
                stats.total_input += usage.input;
                stats.total_output += usage.output;
                stats.total_cache_read += usage.cache_read;
                stats.total_cache_creation += usage.cache_creation;
                if let Some(cost) = usage.cost() {
                    stats.estimated_cost += cost.cost;
                    stats.total_savings += cost.savings;
                } else if usage.tokens() > 0 {
                    stats.unpriced_models.insert(usage.model);
                }
            }
            stats.active_days = conn.query_row(
                &format!("SELECT COUNT(DISTINCT date(token_usage.created_at, 'localtime')) {USED_IN_RANGE}"),
                params![from, to_inclusive, agent, account],
                |row| row.get(0),
            )?;
            stats.conversation_count = conn.query_row(
                &format!("SELECT COUNT(*) {STARTED_IN_RANGE} {WITH_ANSWER}"),
                params![from, to_inclusive, agent, account],
                |row| row.get(0),
            )?;
            Ok(stats)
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

    let stats = compute_period_stats(&state, &from, &to, &params.agent, &params.account).await?;

    // Compute prior period dates
    let from_date = chrono::NaiveDate::parse_from_str(&from, "%Y-%m-%d").unwrap_or_default();
    let to_date = chrono::NaiveDate::parse_from_str(&to, "%Y-%m-%d").unwrap_or_default();
    let period_days = (to_date - from_date).num_days();
    let prior_to_date = from_date - chrono::Duration::days(1);
    let prior_from_date = prior_to_date - chrono::Duration::days(period_days);
    let prior_from = prior_from_date.format("%Y-%m-%d").to_string();
    let prior_to = prior_to_date.format("%Y-%m-%d").to_string();

    let prior_stats = compute_period_stats(&state, &prior_from, &prior_to, &params.agent, &params.account).await?;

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
        account: None,
    };
    let (from, to) = date_params.resolve();
    let granularity = params.granularity.unwrap_or_else(|| auto_granularity(&from, &to).to_string());

    let from_c = from.clone();
    let to_c = to.clone();
    let agent = params.agent.clone();
    let account = params.account.clone();

    let points = state
        .db
        .call(move |conn| {
            let (from_c, to_inclusive) = local_day_bounds(&from_c, &to_c);
            let mut points: BTreeMap<String, TimeSeriesPoint> = BTreeMap::new();

            let mut stmt = conn.prepare(&format!(
                "SELECT {} as period, {USAGE_SUMS} {USED_IN_RANGE} GROUP BY period, token_usage.model",
                period_of(&granularity, "token_usage.created_at")
            ))?;
            let rows = stmt.query_map(params![from_c, to_inclusive, agent, account], |row| {
                Ok((row.get::<_, String>(0)?, ModelUsage::read(row, 1)?))
            })?;
            for row in rows {
                let (period, usage) = row?;
                let point = points.entry(period).or_default();
                point.input_tokens += usage.input;
                point.output_tokens += usage.output;
                point.cache_read_tokens += usage.cache_read;
                point.cache_creation_tokens += usage.cache_creation;
                point.cost += usage.cost().map_or(0.0, |c| c.cost);
            }

            let mut stmt = conn.prepare(&format!(
                "SELECT {} as period, COUNT(*) {STARTED_IN_RANGE} {WITH_ANSWER} GROUP BY period",
                period_of(&granularity, "conversations.created_at")
            ))?;
            let rows = stmt.query_map(params![from_c, to_inclusive, agent, account], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)))?;
            for row in rows {
                let (period, count) = row?;
                points.entry(period).or_default().conversation_count = count;
            }

            Ok(points.into_iter().map(|(period, point)| TimeSeriesPoint { period, ..point }).collect::<Vec<_>>())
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
    let account = params.account.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let mut stmt = conn.prepare(&format!(
                "SELECT
                    token_usage.model,
                    COUNT(DISTINCT token_usage.conversation_id),
                    COALESCE(SUM(token_usage.input_tokens) + SUM(token_usage.output_tokens) + SUM(token_usage.cache_read_tokens) + SUM(token_usage.cache_creation_tokens), 0) as total_tokens
                {USED_IN_RANGE}
                    AND token_usage.model != '<synthetic>'
                GROUP BY token_usage.model
                ORDER BY total_tokens DESC"
            ))?;
            let rows = stmt.query_map(params![from, to_inclusive, agent, account], |row| {
                Ok(ModelDistributionEntry { model: row.get(0)?, count: row.get(1)?, total_tokens: row.get(2)? })
            })?;
            rows.collect::<Result<Vec<_>, _>>()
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
            let mut stmt = conn.prepare(concat!(
                "SELECT DISTINCT project FROM conversations
                WHERE created_at >= ?1 AND created_at <= ?2 AND project IS NOT NULL AND ", of_account!("conversations", "?3"), "
                ORDER BY project",
            ))?;
            let projects: Vec<String> = stmt
                .query_map(params![from, to_inclusive, params.account], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()?;

            // Distinct agents
            let mut stmt2 = conn.prepare(concat!(
                "SELECT DISTINCT agent FROM conversations
                WHERE created_at >= ?1 AND created_at <= ?2 AND ", of_account!("conversations", "?3"), "
                ORDER BY agent",
            ))?;
            let agents: Vec<String> = stmt2
                .query_map(params![from, to_inclusive, params.account], |row| row.get(0))?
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
    let account = params.account.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let mut stmt = conn.prepare(concat!(
                "SELECT
                    tool_calls.name,
                    COUNT(*) as total,
                    SUM(CASE WHEN tool_calls.status = 'success' OR tool_calls.status = 'completed' THEN 1 ELSE 0 END) as success,
                    SUM(CASE WHEN tool_calls.status = 'error' THEN 1 ELSE 0 END) as failure,
                    SUM(CASE WHEN tool_calls.status IS NULL THEN 1 ELSE 0 END) as unknown,
                    SUM(CASE WHEN tool_calls.status = 'rejected' THEN 1 ELSE 0 END) as rejected
                FROM tool_calls
                INNER JOIN conversations ON tool_calls.conversation_id = conversations.id
                WHERE tool_calls.created_at >= ?1 AND tool_calls.created_at <= ?2
                    AND (?3 IS NULL OR conversations.agent = ?3) AND ", of_account!("conversations", "?4"), "
                GROUP BY tool_calls.name
                ORDER BY total DESC",
            ))?;
            let rows = stmt.query_map(params![from, to_inclusive, agent, account], |row| {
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
            rows.collect::<Result<Vec<_>, _>>()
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
    let account = params.account.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let mut stmt = conn.prepare(&format!(
                "SELECT date(token_usage.created_at, 'localtime') as date, COUNT(DISTINCT token_usage.conversation_id)
                {USED_IN_RANGE}
                GROUP BY date
                ORDER BY date"
            ))?;
            let rows = stmt.query_map(params![from, to_inclusive, agent, account], |row| {
                Ok(HeatmapDay { date: row.get(0)?, count: row.get(1)? })
            })?;
            rows.collect::<Result<Vec<_>, _>>()
        })
        .await?;

    Ok(Json(rows))
}

// ── Hours ─────────────────────────────────────────────────────────────

/// When the user wrote to an agent. Tool results and sub-agent prompts are stored as
/// user messages too, but nobody typed those.
async fn hours(
    State(state): State<AppState>,
    Query(params): Query<DateRangeParams>,
) -> Result<Json<Vec<HourCount>>, AppError> {
    let (from, to) = params.resolve();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let mut stmt = conn.prepare(concat!(
                "SELECT
                    CAST(strftime('%w', messages.created_at, 'localtime') AS INTEGER) as weekday,
                    CAST(strftime('%H', messages.created_at, 'localtime') AS INTEGER) as hour,
                    COUNT(*)
                FROM messages
                INNER JOIN conversations ON messages.conversation_id = conversations.id
                WHERE messages.created_at >= ?1 AND messages.created_at <= ?2
                    AND (?3 IS NULL OR conversations.agent = ?3) AND ", of_account!("conversations", "?4"), "
                    AND messages.typed
                    AND conversations.parent_conversation_id IS NULL
                GROUP BY weekday, hour",
            ))?;
            let rows = stmt.query_map(params![from, to_inclusive, params.agent, params.account], |row| {
                Ok(HourCount { weekday: row.get(0)?, hour: row.get(1)?, count: row.get(2)? })
            })?;
            rows.collect::<Result<Vec<_>, _>>()
        })
        .await?;

    Ok(Json(rows))
}

// ── Project Costs ─────────────────────────────────────────────────────

/// Cost of each project per day, week or month
async fn project_costs(
    State(state): State<AppState>,
    Query(params): Query<TimeSeriesParams>,
) -> Result<Json<Vec<ProjectCostPoint>>, AppError> {
    let (from, to) = DateRangeParams { from: params.from, to: params.to, agent: None, account: None }.resolve();
    let granularity = params.granularity.unwrap_or_else(|| auto_granularity(&from, &to).to_string());

    let points = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let mut costs: BTreeMap<(String, String), f64> = BTreeMap::new();
            let mut stmt = conn.prepare(&format!(
                "SELECT {} as period, COALESCE(conversations.project, 'Unknown') as name, {USAGE_SUMS}
                {USED_IN_RANGE}
                GROUP BY period, name, token_usage.model",
                period_of(&granularity, "token_usage.created_at")
            ))?;
            let rows = stmt.query_map(params![from, to_inclusive, params.agent, params.account], |row| {
                Ok(((row.get(0)?, row.get(1)?), ModelUsage::read(row, 2)?))
            })?;
            for row in rows {
                let (key, usage) = row?;
                *costs.entry(key).or_default() += usage.cost().map_or(0.0, |c| c.cost);
            }
            Ok(costs.into_iter().map(|((period, project), cost)| ProjectCostPoint { period, project, cost }).collect::<Vec<_>>())
        })
        .await?;

    Ok(Json(points))
}

// ── Account Costs ─────────────────────────────────────────────────────

#[derive(Serialize)]
struct AccountCost {
    account: String,
    cost: f64,
}

async fn account_costs(
    State(state): State<AppState>,
    Query(params): Query<DateRangeParams>,
) -> Result<Json<Vec<AccountCost>>, AppError> {
    let (from, to) = params.resolve();
    let costs = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let mut costs: BTreeMap<String, f64> = BTreeMap::new();
            let mut stmt = conn.prepare(&format!(
                "SELECT conversations.account, {USAGE_SUMS} {USED_IN_RANGE} AND conversations.account IS NOT NULL
                GROUP BY conversations.account, token_usage.model"
            ))?;
            let rows = stmt.query_map(params![from, to_inclusive, params.agent, params.account], |row| {
                Ok((row.get(0)?, ModelUsage::read(row, 1)?))
            })?;
            for row in rows {
                let (account, usage) = row?;
                *costs.entry(account).or_default() += usage.cost().map_or(0.0, |c| c.cost);
            }
            Ok(costs.into_iter().map(|(account, cost)| AccountCost { account, cost }).collect::<Vec<_>>())
        })
        .await?;

    Ok(Json(costs))
}

// ── Project Stats ─────────────────────────────────────────────────────

async fn project_stats(
    State(state): State<AppState>,
    Query(params): Query<DateRangeParams>,
) -> Result<Json<Vec<ProjectStatsRow>>, AppError> {
    let (from, to) = params.resolve();
    let agent = params.agent.clone();
    let account = params.account.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            let mut projects: HashMap<Option<String>, ProjectStatsRow> = HashMap::new();

            let mut stmt = conn.prepare(&format!(
                "SELECT conversations.project, COUNT(DISTINCT token_usage.conversation_id), MAX(token_usage.created_at), {USAGE_SUMS}
                {USED_IN_RANGE}
                GROUP BY conversations.project, token_usage.model"
            ))?;
            let rows = stmt.query_map(params![from, to_inclusive, agent, account], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get::<_, String>(2)?, ModelUsage::read(row, 3)?))
            })?;
            for row in rows {
                let (project, count, last_used, usage) = row?;
                let stats = projects.entry(project).or_default();
                stats.total_input += usage.input;
                stats.total_output += usage.output;
                stats.total_cache_read += usage.cache_read;
                stats.total_cache_creation += usage.cache_creation;
                stats.total_tokens += usage.tokens();
                stats.total_cost += usage.cost().map_or(0.0, |c| c.cost);
                stats.last_active = last_used.max(std::mem::take(&mut stats.last_active));
                stats.top_models.push(ProjectModelEntry { model: usage.model, count });
            }

            let mut stmt = conn.prepare(&format!(
                "SELECT conversations.project, COUNT(*), MAX(conversations.created_at) {STARTED_IN_RANGE} GROUP BY conversations.project"
            ))?;
            let rows = stmt.query_map(params![from, to_inclusive, agent, account], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get::<_, String>(2)?))
            })?;
            for row in rows {
                let (project, count, last_started) = row?;
                let stats = projects.entry(project).or_default();
                stats.conversation_count = count;
                stats.last_active = last_started.max(std::mem::take(&mut stats.last_active));
            }

            let mut rows: Vec<_> = projects
                .into_iter()
                .map(|(project, mut stats)| {
                    stats.project = project.unwrap_or_else(|| "Unknown".to_string());
                    stats.top_models.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.model.cmp(&b.model)));
                    stats
                })
                .collect();
            rows.sort_by(|a, b| b.conversation_count.cmp(&a.conversation_count).then_with(|| a.project.cmp(&b.project)));
            Ok(rows)
        })
        .await?;

    Ok(Json(rows))
}

// ── Token Rate ────────────────────────────────────────────────────────

async fn token_rate(
    State(state): State<AppState>,
    Query(AccountParam { account }): Query<AccountParam>,
) -> Result<Json<Vec<TokenRatePoint>>, AppError> {
    let rows = state
        .db
        .call(move |conn| {
            let mut stmt = conn.prepare(concat!(
                "SELECT
                    strftime('%Y-%m-%dT%H:%M', token_usage.created_at) as minute,
                    COALESCE(SUM(token_usage.input_tokens), 0) as input_tokens,
                    COALESCE(SUM(token_usage.output_tokens), 0) as output_tokens
                FROM token_usage
                INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                WHERE token_usage.created_at >= strftime('%Y-%m-%dT%H:%M:%S', 'now', '-60 minutes')
                    AND ", of_account!("conversations", "?1"), "
                GROUP BY minute
                ORDER BY minute",
            ))?;

            let rows: Vec<TokenRatePoint> = stmt
                .query_map([account], |row| {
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

#[derive(Serialize, Debug, PartialEq)]
struct UsagePoint {
    at: DateTime<Utc>,
    cost: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageWindowResponse {
    current: Option<UsageWindow>,
    /// Cost so far in the current window, every 5 minutes with use
    points: Vec<UsagePoint>,
    /// Most expensive earlier window in the last 30 days
    peak_cost: f64,
    /// Of all accounts together, because the budget is for all of them
    month_cost: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsageWindowParams {
    /// Start of the month in the viewer's time zone
    month_start: DateTime<Utc>,
    account: Option<String>,
}

#[derive(Deserialize)]
struct AccountParam {
    account: Option<String>,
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

/// Running total of the cost since `start`, with one point for every 5 minutes with use.
fn cost_points(rows: &[(DateTime<Utc>, i64, f64)], start: DateTime<Utc>) -> Vec<UsagePoint> {
    let mut points: Vec<UsagePoint> = Vec::new();
    let mut total = 0.0;
    for (at, _, cost) in rows.iter().filter(|r| r.0 >= start) {
        total += cost;
        let slot = at.duration_trunc(Duration::minutes(5)).unwrap_or(*at);
        match points.last_mut() {
            Some(p) if p.at >= slot => *p = UsagePoint { at: *at, cost: total },
            _ => points.push(UsagePoint { at: *at, cost: total }),
        }
    }
    points
}

async fn usage_window(
    State(state): State<AppState>,
    Query(params): Query<UsageWindowParams>,
) -> Result<Json<UsageWindowResponse>, AppError> {
    let now = Utc::now();
    let since = params.month_start.min(now - Duration::days(30));
    let month_start = params.month_start;
    let (rows, month_cost): (Vec<(DateTime<Utc>, i64, f64)>, f64) = state
        .db
        .call(move |conn| {
            let mut stmt = conn.prepare(concat!(
                "SELECT token_usage.created_at, token_usage.model, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, cache_creation_1h_tokens,
                    ?2 IS NULL OR conversations.account = ?2
                 FROM token_usage INNER JOIN conversations ON token_usage.conversation_id = conversations.id
                 WHERE token_usage.created_at >= ?1 AND ", of_account!("conversations", "NULL"), "
                 ORDER BY token_usage.created_at",
            ))?;
            let rows = stmt
                .query_map(params![since.format("%Y-%m-%dT%H:%M:%S").to_string(), params.account], |r| {
                    let (model, i, o, cr, cc, cc1h): (String, i64, i64, i64, i64, i64) =
                        (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?);
                    let cost = pricing::calculate_cost(&model, i, o, cr, cc, cc1h).map_or(0.0, |c| c.cost);
                    Ok((r.get::<_, String>(0)?, i + o + cr + cc, cost, r.get::<_, Option<bool>>(7)? == Some(true)))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let mut month_cost = 0.0;
            let mut in_view = Vec::new();
            for (at, tokens, cost, of_account) in rows {
                let Ok(at) = at.parse::<DateTime<Utc>>() else { continue };
                if at >= month_start {
                    month_cost += cost;
                }
                if of_account {
                    in_view.push((at, tokens, cost));
                }
            }
            Ok((in_view, month_cost))
        })
        .await?;

    let mut windows = group_windows(rows.iter().copied());
    let current = windows.pop_if(|w| w.end > now);
    let points = current.as_ref().map_or(vec![], |w| cost_points(&rows, w.start));
    let peak_cost = windows.iter().map(|w| w.cost).fold(0.0, f64::max);
    Ok(Json(UsageWindowResponse { current, points, peak_cost, month_cost }))
}

// ── Top Sub-agent-heavy Conversations (IMPR-9) ────────────────────────

async fn top_subagent_conversations(
    State(state): State<AppState>,
    Query(params): Query<TopSubagentParams>,
) -> Result<Json<Vec<TopSubagentConversationRow>>, AppError> {
    let (from, to, limit) = params.resolve();
    let agent = params.agent.clone();
    let account = params.account.clone();

    let rows = state
        .db
        .call(move |conn| {
            let (from, to_inclusive) = local_day_bounds(&from, &to);
            // Count sub-agent tool_calls per parent conversation, plus status breakdown
            // from json_extract(subagent_summary, '$.status').
            // Filter: only Task/Agent tool_calls with a linked subagent_conversation_id
            // (the link succeeded — this matches the "sub-agents spawned" definition).
            // Date range is on the parent conversation's created_at.
            let sql = concat!(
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
                    AND c.created_at >= ?1
                    AND c.created_at <= ?2
                    AND (?3 IS NULL OR c.agent = ?3) AND ", of_account!("c", "?4"), "
                GROUP BY c.id
                HAVING subagent_count > 0
                ORDER BY subagent_count DESC, c.created_at DESC
                LIMIT ?5",
            );

            let rows = conn
                .prepare(sql)?
                .query_map(params![from, to_inclusive, agent, account, limit as i64], |row| {
                    Ok(TopSubagentConversationRow {
                        conversation_id: row.get(0)?,
                        title: row.get(1)?,
                        subagent_count: row.get(2)?,
                        success_count: row.get(3)?,
                        error_count: row.get(4)?,
                        interrupted_count: row.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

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
            let mut stmt = conn.prepare(concat!(
                "SELECT tc.conversation_id,
                        tc.id,
                        COALESCE(json_extract(tc.input, '$.description'),
                                 substr(COALESCE(json_extract(tc.input, '$.prompt'), ''), 1, 80),
                                 'Subagent') AS description,
                        json_extract(tc.subagent_summary, '$.status') AS status,
                        tc.created_at
                 FROM tool_calls tc INNER JOIN conversations c ON c.id = tc.conversation_id
                 WHERE ", of_account!("c", "NULL"), " AND tc.name IN ('Task', 'Agent')
                   AND tc.subagent_conversation_id IS NOT NULL
                 ORDER BY tc.created_at DESC
                 LIMIT ?",
            ))?;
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

    #[test]
    fn adds_up_the_cost_every_five_minutes() {
        let at = |t: &str| format!("2026-11-01T{t}Z").parse::<DateTime<Utc>>().unwrap();
        let rows = [(at("08:59:00"), 1, 9.0), (at("09:01:00"), 1, 1.0), (at("09:04:00"), 1, 2.0), (at("09:06:00"), 1, 4.0)];
        assert_eq!(cost_points(&rows, at("09:00:00")), [
            UsagePoint { at: at("09:04:00"), cost: 3.0 },
            UsagePoint { at: at("09:06:00"), cost: 7.0 },
        ]);
    }

    #[tokio::test]
    async fn usage_counts_on_its_own_day_and_conversations_on_their_first() {
        let dir = tempfile::tempdir().unwrap();
        let state: AppState = std::sync::Arc::new(crate::server::AppStateInner {
            db: crate::db::init_database(dir.path().join("test.db")).await.unwrap(),
            tx: tokio::sync::broadcast::channel(16).0,
            watcher: tokio::sync::Mutex::new(None),
            ingestion_status: crate::ingestion::new_shared_status(),
        });
        // One conversation, 10 minutes before and after midnight on this Mac
        let at = |day, h, m| chrono::TimeZone::with_ymd_and_hms(&chrono::Local, 2026, 3, day, h, m, 0).unwrap()
            .with_timezone(&Utc).to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let (before, after) = (at(10, 23, 50), at(11, 0, 10));
        let before_midnight = before.clone();
        state
            .db
            .call(move |conn| {
                conn.execute("INSERT INTO conversations (id, agent, project, created_at, updated_at) VALUES ('c', 'claude-code', 'shop', ?1, ?2)", [&before, &after])?;
                conn.execute("INSERT INTO messages (id, conversation_id, role, created_at) VALUES ('m', 'c', 'assistant', ?1)", [&before])?;
                conn.execute("INSERT INTO conversations (id, agent, project, created_at, updated_at, parent_conversation_id) VALUES ('sub', 'codex', 'shop', '2020-01-01', '2020-01-01', 'c')", [])?;
                for (id, conversation, content) in [("typed", "c", Some("Hello")), ("tool result", "c", None), ("empty", "c", Some("")), ("sub-agent prompt", "sub", Some("Look"))] {
                    conn.execute("INSERT INTO messages (id, conversation_id, role, content, created_at, typed) VALUES (?1, ?2, 'user', ?3, ?4, ?5)", params![id, conversation, content, &after, id == "typed" || conversation == "sub"])?;
                }
                conn.execute("INSERT INTO tool_calls (id, message_id, conversation_id, name, created_at) VALUES ('t', 'm', 'c', 'Bash', ?1)", [&after])?;
                for (id, tokens, at) in [("1", 1000, &before), ("2", 3000, &after)] {
                    conn.execute(
                        "INSERT INTO token_usage (id, conversation_id, model, output_tokens, created_at) VALUES (?1, 'c', 'claude-opus-5-6', ?2, ?3)",
                        params![id, tokens, at],
                    )?;
                }
                Ok::<_, tokio_rusqlite::rusqlite::Error>(())
            })
            .await
            .unwrap();

        let range = |from: &str, to: &str| DateRangeParams { from: Some(from.into()), to: Some(to.into()), agent: None, account: None };
        let (first, second) = (("2026-03-10", "2026-03-10"), ("2026-03-11", "2026-03-11"));
        let mut costs = vec![];
        for ((from, to), tokens, conversations) in [(first, 1000, 1), (second, 3000, 0), ((first.0, second.1), 4000, 1)] {
            let Json(o) = overview(State(state.clone()), Query(range(from, to))).await.ok().unwrap();
            assert_eq!((o.total_tokens, o.conversation_count), (tokens, conversations));
            let Json(p) = project_stats(State(state.clone()), Query(range(from, to))).await.ok().unwrap();
            assert_eq!((p.len(), p[0].total_tokens, p[0].conversation_count, p[0].total_cost), (1, tokens, conversations, o.estimated_cost));
            let Json(tools) = tool_stats(State(state.clone()), Query(range(from, to))).await.ok().unwrap();
            assert_eq!(tools.len(), usize::from(to == second.1)); // the tool ran after midnight
            costs.push(o.estimated_cost);
        }
        assert!(costs[0] > 0.0 && (costs[0] + costs[1] - costs[2]).abs() < 1e-9);

        let params = TimeSeriesParams { from: Some(first.0.into()), to: Some(second.1.into()), agent: Some("claude-code".into()), account: None, granularity: Some("daily".into()) };
        let Json(series) = timeseries(State(state.clone()), Query(params)).await.ok().unwrap();
        let got: Vec<_> = series.iter().map(|p| (p.period.as_str(), p.output_tokens, p.conversation_count)).collect();
        assert_eq!(got, [("2026-03-10", 1000, 1), ("2026-03-11", 3000, 0)]);

        let Json(days) = heatmap(State(state.clone()), Query(range(first.0, second.1))).await.ok().unwrap();
        assert_eq!(days.iter().map(|d| (d.date.as_str(), d.count)).collect::<Vec<_>>(), [("2026-03-10", 1), ("2026-03-11", 1)]);

        // The same days split by project add up to the same cost
        let params = TimeSeriesParams { from: Some(first.0.into()), to: Some(second.1.into()), agent: None, account: None, granularity: Some("daily".into()) };
        let Json(split) = project_costs(State(state.clone()), Query(params)).await.ok().unwrap();
        let got: Vec<_> = split.iter().map(|p| (p.period.as_str(), p.project.as_str(), p.cost)).collect();
        assert_eq!(got, [("2026-03-10", "shop", costs[0]), ("2026-03-11", "shop", costs[1])]);

        // Only the message typed just after midnight on Wednesday counts
        let Json(typed) = hours(State(state.clone()), Query(range(first.0, second.1))).await.ok().unwrap();
        assert_eq!(typed.iter().map(|h| (h.weekday, h.hour, h.count)).collect::<Vec<_>>(), [(3, 0, 1)]);

        let other = DateRangeParams { agent: Some("codex".into()), ..range(first.0, second.1) };
        let Json(o) = overview(State(state.clone()), Query(other)).await.ok().unwrap();
        assert_eq!((o.total_tokens, o.conversation_count, o.active_days), (0, 0, 0));

        // All accounts, one of them, the other one, and all while the first is hidden
        state.db.call(|c| c.execute_batch("UPDATE conversations SET account = 'p'; INSERT INTO accounts (id, name) VALUES ('p', 'P'), ('w', 'W');")).await.unwrap();
        for (account, hidden, tokens) in [(None, false, 4000), (Some("p"), false, 4000), (Some("w"), false, 0), (None, true, 0)] {
            state.db.call(move |c| c.execute("UPDATE accounts SET hidden = ?1 WHERE id = 'p'", [hidden])).await.unwrap();
            let of = || DateRangeParams { account: account.map(String::from), ..range(first.0, second.1) };
            let Json(o) = overview(State(state.clone()), Query(of())).await.ok().unwrap();
            assert_eq!(o.total_tokens, tokens);
            let used = usize::from(tokens > 0);
            let Json(list) = filters(State(state.clone()), Query(of())).await.ok().unwrap();
            let Json(typed) = hours(State(state.clone()), Query(of())).await.ok().unwrap();
            let Json(tools) = tool_stats(State(state.clone()), Query(of())).await.ok().unwrap();
            let Json(costs) = account_costs(State(state.clone()), Query(of())).await.ok().unwrap();
            assert_eq!((list.projects.len(), typed.len(), tools.len(), costs.len()), (used, used, used, used));
        }
        state.db.call(|c| c.execute("UPDATE accounts SET hidden = 0", [])).await.unwrap();

        // The window is the account's own, the month is everybody's
        let month_start = before_midnight.parse().unwrap();
        for (account, windows) in [("p", true), ("w", false)] {
            let query = UsageWindowParams { month_start, account: Some(account.into()) };
            let Json(u) = usage_window(State(state.clone()), Query(query)).await.ok().unwrap();
            assert_eq!((u.peak_cost > 0.0, u.month_cost > 0.0), (windows, true));
        }
        for query in [AccountParam { account: None }, AccountParam { account: Some("p".into()) }] {
            assert!(token_rate(State(state.clone()), Query(query)).await.is_ok());
        }
        let top = TopSubagentParams { from: None, to: None, agent: None, account: Some("p".into()), limit: None };
        assert!(top_subagent_conversations(State(state.clone()), Query(top)).await.is_ok());
        assert!(recent_subagents(State(state), Query(RecentSubagentParams { limit: None })).await.is_ok());
    }
}
