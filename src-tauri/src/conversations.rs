use axum::{
    extract::{Path, Query, State},
    routing::{get, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use tokio_rusqlite::rusqlite::params;

use crate::accounts::of_account;
use crate::error::AppError;
use crate::file_changes::{self, FileMatch};
use crate::extractors::local_day_bounds;
use crate::pricing::{self, CostResult};
use crate::server::AppState;

// ── Route Registration ──────────────────────────────────────────────

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/analytics/conversations/{id}", get(conversation_detail))
        .route("/api/analytics/conversations", get(conversation_list))
        .route("/api/conversations/{id}/star", put(star).delete(unstar))
        .route("/api/conversations/{id}/resume", get(resume_command))
        .route("/api/hidden-projects", get(hidden_projects))
        .route("/api/hidden-projects/{project}", put(hide_project).delete(show_project))
}

// ── Query Params ────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct ConversationListParams {
    pub from: Option<String>,
    pub to: Option<String>,
    pub page: Option<u32>,
    pub limit: Option<u32>,
    pub sort: Option<String>,
    pub order: Option<String>,
    pub agent: Option<String>,
    pub account: Option<String>,
    pub project: Option<String>,
    pub search: Option<String>,
    /// Only conversations that changed this file
    pub file: Option<String>,
    /// Filter by parent_conversation_id link.
    /// `Some("primary")` or `None` (default): only top-level conversations (back-compat).
    /// `Some("subagent")`: only sub-agent conversations.
    /// `Some("all")`: no filter (both primary and sub-agents, flat).
    pub kind: Option<String>,
    /// `true`: only starred conversations.
    pub starred: Option<bool>,
}

// ── Response Structs ────────────────────────────────────────────────

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConversationRow {
    pub id: String,
    pub date: String,
    pub agent: String,
    pub title: Option<String>,
    pub project: Option<String>,
    pub model: Option<String>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_creation_tokens: i64,
    pub cost: Option<f64>,
    pub savings: Option<f64>,
    pub is_active: bool,
    pub has_compaction: bool,
    pub starred: bool,
    pub account: Option<String>,
    pub parent_conversation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<ChildConversationRow>>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ChildConversationRow {
    pub id: String,
    pub date: String,
    pub agent: String,
    pub title: Option<String>,
    pub project: Option<String>,
    pub model: Option<String>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_creation_tokens: i64,
    pub cost: Option<f64>,
    pub savings: Option<f64>,
    pub is_active: bool,
    pub has_compaction: bool,
    pub starred: bool,
    pub account: Option<String>,
    pub parent_conversation_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationListResponse {
    pub rows: Vec<ConversationRow>,
    pub total: i64,
    pub page: u32,
    pub limit: u32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SearchConversationRow {
    pub id: String,
    pub date: String,
    pub agent: String,
    pub title: Option<String>,
    pub project: Option<String>,
    pub model: Option<String>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_creation_tokens: i64,
    pub cost: Option<f64>,
    pub savings: Option<f64>,
    pub is_active: bool,
    pub has_compaction: bool,
    pub starred: bool,
    pub account: Option<String>,
    pub parent_conversation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<ChildConversationRow>>,
    pub snippet: Option<String>,
    /// Files that fit the search, the most changed ones first
    pub files: Vec<crate::file_changes::ChangedFile>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchConversationListResponse {
    pub rows: Vec<SearchConversationRow>,
    pub total: i64,
    pub page: u32,
    pub limit: u32,
    pub query: String,
}

// ── Conversation Detail Response Structs ────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationDetailResponse {
    pub conversation: ConversationInfo,
    pub messages: Vec<MessageRow>,
    pub tool_calls: Vec<ToolCallRow>,
    pub token_summary: TokenSummary,
    pub token_usage_by_message: HashMap<String, MessageTokenUsage>,
    pub compaction_events: Vec<CompactionEvent>,
    /// Cost of each linked sub-agent, by its conversation id
    pub subagent_costs: HashMap<String, f64>,
    pub rereads: Vec<crate::rereads::Reread>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationInfo {
    pub id: String,
    pub agent: String,
    pub project: Option<String>,
    pub title: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub model: Option<String>,
    pub first_message_at: Option<String>,
    pub last_message_at: Option<String>,
    pub parent_conversation_id: Option<String>,
    pub parent_title: Option<String>,
    pub is_active: bool,
    pub starred: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRow {
    pub id: String,
    pub role: String,
    pub content: Option<String>,
    pub thinking: Option<String>,
    pub created_at: String,
    pub model: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallRow {
    pub id: String,
    pub message_id: String,
    pub name: String,
    pub input: Option<serde_json::Value>,
    pub output: Option<serde_json::Value>,
    pub status: Option<String>,
    pub duration: Option<i64>,
    pub created_at: String,
    pub subagent_conversation_id: Option<String>,
    pub subagent_summary: Option<serde_json::Value>,
    pub subagent_link_attempted: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenSummary {
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_creation_tokens: i64,
    pub cost: Option<f64>,
    pub savings: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageTokenUsage {
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_creation_tokens: i64,
    pub cost: Option<f64>,
    /// The part of `cost` for what Claude wrote
    pub output_cost: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionEvent {
    pub id: String,
    pub timestamp: String,
    pub summary: Option<String>,
    pub tokens_before: Option<i64>,
    pub tokens_after: Option<i64>,
}

// ── Internal structs for query results ──────────────────────────────

struct RawConvRow {
    id: String,
    date: String,
    agent: String,
    title: Option<String>,
    project: Option<String>,
    model: Option<String>,
    input_tokens: i64,
    output_tokens: i64,
    cache_read_tokens: i64,
    cache_creation_tokens: i64,
    is_active: bool,
    has_compaction: bool,
    starred: bool,
    parent_conversation_id: Option<String>,
    account: Option<String>,
}

struct PerModelTokenRow {
    conversation_id: String,
    model: String,
    input_tokens: i64,
    output_tokens: i64,
    cache_read_tokens: i64,
    cache_creation_tokens: i64,
    cache_creation_1h_tokens: i64,
}

// ── Conversation List Handler ───────────────────────────────────────

async fn conversation_list(
    State(state): State<AppState>,
    Query(params): Query<ConversationListParams>,
) -> Result<Json<serde_json::Value>, AppError> {
    let from = params.from.unwrap_or_else(|| {
        (chrono::Local::now() - chrono::Duration::days(30))
            .format("%Y-%m-%d")
            .to_string()
    });
    let to = params.to.unwrap_or_else(|| {
        chrono::Local::now().format("%Y-%m-%d").to_string()
    });
    let page = params.page.unwrap_or(1);
    let limit = params.limit.unwrap_or(20);
    let sort = params.sort.unwrap_or_else(|| "date".to_string());
    let order = params.order.unwrap_or_else(|| "desc".to_string());
    let agent = params.agent;
    let account = params.account;
    let project = params.project;
    let search = params.search;
    // Files by an exact path, or by the search text
    let wanted_file = params.file.map(FileMatch::Path).or_else(|| search.clone().map(FileMatch::Search));
    let kind = params.kind;
    let starred_only = params.starred.unwrap_or(false);

    let (from, to_with_time) = local_day_bounds(&from, &to);
    let is_cost_sort = sort == "cost";
    let offset = ((page - 1) * limit) as i64;

    // Clone values for the closure
    let from_c = from.clone();
    let to_c = to_with_time.clone();
    let agent_c = agent.clone();
    let project_c = project.clone();
    let search_c = search.clone();
    let sort_c = sort.clone();
    let order_c = order.clone();
    let kind_c = kind.clone();
    let wanted_file_c = wanted_file.clone();

    // Main query: conversation rows + total count + per-model tokens
    let (rows, total, per_model_tokens) = state
        .db
        .call(move |conn| {
            // Build WHERE clause dynamically
            let mut conditions = vec![
                "c.created_at >= ?".to_string(),
                "c.created_at <= ?".to_string(),
            ];
            let mut bind_values: Vec<Box<dyn tokio_rusqlite::rusqlite::types::ToSql>> = vec![
                Box::new(from_c.clone()),
                Box::new(to_c.clone()),
            ];

            if let Some(ref agent_val) = agent_c {
                conditions.push("c.agent = ?".to_string());
                bind_values.push(Box::new(agent_val.clone()));
            }
            conditions.push(of_account!("c", "?").to_string());
            bind_values.push(Box::new(account.clone()));
            bind_values.push(Box::new(account));
            if let Some(ref project_val) = project_c {
                conditions.push("c.project = ?".to_string());
                bind_values.push(Box::new(project_val.clone()));
            } else {
                conditions.push("(c.project IS NULL OR c.project NOT IN (SELECT project FROM hidden_projects))".to_string());
            }
            if starred_only {
                conditions.push("c.id IN (SELECT conversation_id FROM starred_conversations)".to_string());
            }

            // Search filter — LIKE on title/project/model/messages plus FTS on subagent_fts (IMPR-6).
            if let Some(ref search_val) = search_c {
                let pattern = format!("%{}%", search_val);
                // FTS5 prefix-match query: lowercase + escape double-quotes by stripping them.
                // (FTS5 phrase syntax: "term"* matches term-prefixed tokens.)
                let fts_query = format!(
                    "\"{}\"*",
                    search_val.to_lowercase().replace('"', "")
                );
                conditions.push(format!(
                    "(c.title LIKE ? OR c.project LIKE ? OR c.model LIKE ? \
                      OR c.id IN (SELECT DISTINCT conversation_id FROM messages WHERE content LIKE ?) \
                      OR c.id IN (SELECT DISTINCT tc.conversation_id FROM tool_calls tc \
                                  JOIN subagent_fts s ON s.tool_call_id = tc.id \
                                  WHERE s.content MATCH ?) \
                      OR c.id IN ({}))",
                    file_changes::conversations(&FileMatch::Search(String::new()))
                ));
                bind_values.push(Box::new(pattern.clone()));
                bind_values.push(Box::new(pattern.clone()));
                bind_values.push(Box::new(pattern.clone()));
                bind_values.push(Box::new(pattern));
                bind_values.push(Box::new(fts_query));
                bind_values.push(Box::new(search_val.clone()));
            }
            if let Some(ref file @ FileMatch::Path(ref path)) = wanted_file_c {
                conditions.push(format!("c.id IN ({})", file_changes::conversations(file)));
                bind_values.push(Box::new(path.clone()));
            }

            // Filter by kind: primary (default, back-compat) / subagent / all.
            // Unknown values fall through to primary-only for safety.
            match kind_c.as_deref() {
                Some("all") => {} // no parent filter
                Some("subagent") => {
                    conditions.push("c.parent_conversation_id IS NOT NULL".to_string());
                }
                Some("primary") | None | Some(_) => {
                    conditions.push("c.parent_conversation_id IS NULL".to_string());
                }
            }
            conditions.push("EXISTS (SELECT 1 FROM messages WHERE messages.conversation_id = c.id AND messages.role = 'assistant')".to_string());

            let where_clause = conditions.join(" AND ");

            // Map sort field to SQL expression
            let sort_expr = match sort_c.as_str() {
                "date" => "c.created_at".to_string(),
                "updated" => "c.updated_at".to_string(),
                "agent" => "c.agent".to_string(),
                "project" => "c.project".to_string(),
                "model" => "c.model".to_string(),
                "title" => "c.title".to_string(),
                "inputTokens" => "COALESCE(SUM(tu.input_tokens), 0) + COALESCE(SUM(tu.output_tokens), 0)".to_string(),
                "cacheReadTokens" => "COALESCE(SUM(tu.cache_read_tokens), 0)".to_string(),
                "cost" => "c.created_at".to_string(), // Cost sort happens in Rust
                _ => "c.created_at".to_string(),
            };

            let nullable_columns = ["agent", "project", "model", "title"];
            let is_nullable = nullable_columns.contains(&sort_c.as_str());

            let order_dir = if order_c == "asc" { "ASC" } else { "DESC" };

            let order_clause = if is_nullable {
                format!(
                    "CASE WHEN {} IS NULL THEN 1 ELSE 0 END ASC, {} {}",
                    sort_expr, sort_expr, order_dir
                )
            } else {
                format!("{} {}", sort_expr, order_dir)
            };

            let pagination_clause = if is_cost_sort {
                String::new()
            } else {
                format!("LIMIT {} OFFSET {}", limit, offset)
            };

            let sql = format!(
                "SELECT
                    c.id,
                    c.created_at as date,
                    c.agent,
                    c.title,
                    c.project,
                    c.model,
                    COALESCE(SUM(tu.input_tokens), 0) as input_tokens,
                    COALESCE(SUM(tu.output_tokens), 0) as output_tokens,
                    COALESCE(SUM(tu.cache_read_tokens), 0) as cache_read_tokens,
                    COALESCE(SUM(tu.cache_creation_tokens), 0) as cache_creation_tokens,
                    CASE WHEN c.status = 'active' THEN 1 ELSE 0 END as is_active,
                    EXISTS (SELECT 1 FROM compaction_events WHERE compaction_events.conversation_id = c.id) as has_compaction,
                    c.parent_conversation_id,
                    EXISTS (SELECT 1 FROM starred_conversations s WHERE s.conversation_id = c.id) as starred,
                    c.account
                FROM conversations c
                LEFT JOIN token_usage tu ON tu.conversation_id = c.id
                WHERE {}
                GROUP BY c.id
                ORDER BY {}
                {}",
                where_clause, order_clause, pagination_clause
            );

            let params_refs: Vec<&dyn tokio_rusqlite::rusqlite::types::ToSql> =
                bind_values.iter().map(|b| b.as_ref()).collect();

            let mut stmt = conn.prepare(&sql)?;
            let rows: Vec<RawConvRow> = stmt
                .query_map(params_refs.as_slice(), |row| {
                    Ok(RawConvRow {
                        id: row.get(0)?,
                        date: row.get(1)?,
                        agent: row.get(2)?,
                        title: row.get(3)?,
                        project: row.get(4)?,
                        model: row.get(5)?,
                        input_tokens: row.get(6)?,
                        output_tokens: row.get(7)?,
                        cache_read_tokens: row.get(8)?,
                        cache_creation_tokens: row.get(9)?,
                        is_active: row.get::<_, i64>(10)? == 1,
                        has_compaction: row.get::<_, i64>(11)? == 1,
                        parent_conversation_id: row.get(12)?,
                        starred: row.get(13)?,
                        account: row.get(14)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            // Total count query with same filters
            let count_sql = format!(
                "SELECT count(*) FROM conversations c WHERE {}",
                where_clause
            );
            let total: i64 = conn.query_row(
                &count_sql,
                params_refs.as_slice(),
                |row| row.get(0),
            )?;

            // Per-model token query for cost calculation
            let conv_ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
            let per_model_tokens = if !conv_ids.is_empty() {
                let placeholders: String = conv_ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
                let pm_sql = format!(
                    "SELECT conversation_id, model, SUM(input_tokens) as input_tokens, SUM(output_tokens) as output_tokens, SUM(cache_read_tokens) as cache_read_tokens, SUM(cache_creation_tokens) as cache_creation_tokens, SUM(cache_creation_1h_tokens)
                     FROM token_usage
                     WHERE conversation_id IN ({})
                     GROUP BY conversation_id, model",
                    placeholders
                );
                let pm_params: Vec<&dyn tokio_rusqlite::rusqlite::types::ToSql> =
                    conv_ids.iter().map(|s| s as &dyn tokio_rusqlite::rusqlite::types::ToSql).collect();
                let mut pm_stmt = conn.prepare(&pm_sql)?;
                let result = pm_stmt
                    .query_map(pm_params.as_slice(), |row| {
                        Ok(PerModelTokenRow {
                            conversation_id: row.get(0)?,
                            model: row.get(1)?,
                            input_tokens: row.get(2)?,
                            output_tokens: row.get(3)?,
                            cache_read_tokens: row.get(4)?,
                            cache_creation_tokens: row.get(5)?,
                            cache_creation_1h_tokens: row.get(6)?,
                        })
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                result
            } else {
                vec![]
            };

            Ok((rows, total, per_model_tokens))
        })
        .await?;

    // Build cost map from per-model tokens
    let mut cost_by_conv: HashMap<String, (f64, f64)> = HashMap::new();
    for pm in &per_model_tokens {
        if let Some(cr) = pricing::calculate_cost(
            &pm.model,
            pm.input_tokens,
            pm.output_tokens,
            pm.cache_read_tokens,
            pm.cache_creation_tokens,
            pm.cache_creation_1h_tokens,
        ) {
            let entry = cost_by_conv.entry(pm.conversation_id.clone()).or_insert((0.0, 0.0));
            entry.0 += cr.cost;
            entry.1 += cr.savings;
        }
    }

    // Fetch children and their costs in a second db.call()
    let parent_ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
    let from_c2 = from.clone();
    let to_c2 = to_with_time.clone();
    let agent_c2 = agent.clone();

    let (child_rows, child_per_model_tokens) = if !parent_ids.is_empty() {
        state.db.call(move |conn| {
            let mut conditions = vec![
                "c.created_at >= ?".to_string(),
                "c.created_at <= ?".to_string(),
            ];
            let mut bind_values: Vec<Box<dyn tokio_rusqlite::rusqlite::types::ToSql>> = vec![
                Box::new(from_c2),
                Box::new(to_c2),
            ];

            if let Some(ref agent_val) = agent_c2 {
                conditions.push("c.agent = ?".to_string());
                bind_values.push(Box::new(agent_val.clone()));
            }

            // Children of current page parents
            let placeholders: String = parent_ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
            conditions.push(format!("c.parent_conversation_id IN ({})", placeholders));
            for pid in &parent_ids {
                bind_values.push(Box::new(pid.clone()));
            }

            conditions.push("EXISTS (SELECT 1 FROM messages WHERE messages.conversation_id = c.id AND messages.role = 'assistant')".to_string());

            let where_clause = conditions.join(" AND ");

            let sql = format!(
                "SELECT
                    c.id,
                    c.created_at as date,
                    c.agent,
                    c.title,
                    c.project,
                    c.model,
                    COALESCE(SUM(tu.input_tokens), 0) as input_tokens,
                    COALESCE(SUM(tu.output_tokens), 0) as output_tokens,
                    COALESCE(SUM(tu.cache_read_tokens), 0) as cache_read_tokens,
                    COALESCE(SUM(tu.cache_creation_tokens), 0) as cache_creation_tokens,
                    CASE WHEN c.status = 'active' THEN 1 ELSE 0 END as is_active,
                    EXISTS (SELECT 1 FROM compaction_events WHERE compaction_events.conversation_id = c.id) as has_compaction,
                    c.parent_conversation_id,
                    EXISTS (SELECT 1 FROM starred_conversations s WHERE s.conversation_id = c.id) as starred,
                    c.account
                FROM conversations c
                LEFT JOIN token_usage tu ON tu.conversation_id = c.id
                WHERE {}
                GROUP BY c.id
                ORDER BY c.created_at ASC",
                where_clause
            );

            let params_refs: Vec<&dyn tokio_rusqlite::rusqlite::types::ToSql> =
                bind_values.iter().map(|b| b.as_ref()).collect();

            let mut stmt = conn.prepare(&sql)?;
            let child_rows: Vec<RawConvRow> = stmt
                .query_map(params_refs.as_slice(), |row| {
                    Ok(RawConvRow {
                        id: row.get(0)?,
                        date: row.get(1)?,
                        agent: row.get(2)?,
                        title: row.get(3)?,
                        project: row.get(4)?,
                        model: row.get(5)?,
                        input_tokens: row.get(6)?,
                        output_tokens: row.get(7)?,
                        cache_read_tokens: row.get(8)?,
                        cache_creation_tokens: row.get(9)?,
                        is_active: row.get::<_, i64>(10)? == 1,
                        has_compaction: row.get::<_, i64>(11)? == 1,
                        parent_conversation_id: row.get(12)?,
                        starred: row.get(13)?,
                        account: row.get(14)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            // Per-model tokens for children
            let child_ids: Vec<String> = child_rows.iter().map(|r| r.id.clone()).collect();
            let child_pm = if !child_ids.is_empty() {
                let cph: String = child_ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
                let pm_sql = format!(
                    "SELECT conversation_id, model, SUM(input_tokens), SUM(output_tokens), SUM(cache_read_tokens), SUM(cache_creation_tokens), SUM(cache_creation_1h_tokens)
                     FROM token_usage WHERE conversation_id IN ({}) GROUP BY conversation_id, model",
                    cph
                );
                let pm_params: Vec<&dyn tokio_rusqlite::rusqlite::types::ToSql> =
                    child_ids.iter().map(|s| s as &dyn tokio_rusqlite::rusqlite::types::ToSql).collect();
                let mut pm_stmt = conn.prepare(&pm_sql)?;
                let result = pm_stmt
                    .query_map(pm_params.as_slice(), |row| {
                        Ok(PerModelTokenRow {
                            conversation_id: row.get(0)?,
                            model: row.get(1)?,
                            input_tokens: row.get(2)?,
                            output_tokens: row.get(3)?,
                            cache_read_tokens: row.get(4)?,
                            cache_creation_tokens: row.get(5)?,
                            cache_creation_1h_tokens: row.get(6)?,
                        })
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                result
            } else {
                vec![]
            };

            Ok((child_rows, child_pm))
        })
        .await?
    } else {
        (vec![], vec![])
    };

    // Add child costs to cost map. With kind=all a child can also be a row of its own, already priced above.
    let listed: HashSet<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    for pm in child_per_model_tokens.iter().filter(|pm| !listed.contains(pm.conversation_id.as_str())) {
        if let Some(cr) = pricing::calculate_cost(
            &pm.model,
            pm.input_tokens,
            pm.output_tokens,
            pm.cache_read_tokens,
            pm.cache_creation_tokens,
            pm.cache_creation_1h_tokens,
        ) {
            let entry = cost_by_conv.entry(pm.conversation_id.clone()).or_insert((0.0, 0.0));
            entry.0 += cr.cost;
            entry.1 += cr.savings;
        }
    }

    // Group children by parent
    let mut children_map: HashMap<String, Vec<RawConvRow>> = HashMap::new();
    for child in child_rows {
        if let Some(ref pid) = child.parent_conversation_id {
            children_map.entry(pid.clone()).or_default().push(child);
        }
    }

    // Build ConversationRow objects
    let build_conv_row = |raw: &RawConvRow, children: Option<Vec<ChildConversationRow>>| -> ConversationRow {
        let cost_data = cost_by_conv.get(&raw.id);
        ConversationRow {
            id: raw.id.clone(),
            date: raw.date.clone(),
            agent: raw.agent.clone(),
            title: raw.title.clone(),
            project: raw.project.clone(),
            model: raw.model.clone(),
            input_tokens: raw.input_tokens,
            output_tokens: raw.output_tokens,
            cache_read_tokens: raw.cache_read_tokens,
            cache_creation_tokens: raw.cache_creation_tokens,
            cost: cost_data.map(|c| c.0),
            savings: cost_data.map(|c| c.1),
            is_active: raw.is_active,
            has_compaction: raw.has_compaction,
            starred: raw.starred,
            account: raw.account.clone(),
            parent_conversation_id: raw.parent_conversation_id.clone(),
            parent_title: None,
            children,
        }
    };

    let build_child_conv_row = |raw: &RawConvRow| -> ChildConversationRow {
        let cost_data = cost_by_conv.get(&raw.id);
        ChildConversationRow {
            id: raw.id.clone(),
            date: raw.date.clone(),
            agent: raw.agent.clone(),
            title: raw.title.clone(),
            project: raw.project.clone(),
            model: raw.model.clone(),
            input_tokens: raw.input_tokens,
            output_tokens: raw.output_tokens,
            cache_read_tokens: raw.cache_read_tokens,
            cache_creation_tokens: raw.cache_creation_tokens,
            cost: cost_data.map(|c| c.0),
            savings: cost_data.map(|c| c.1),
            is_active: raw.is_active,
            has_compaction: raw.has_compaction,
            starred: raw.starred,
            account: raw.account.clone(),
            parent_conversation_id: raw.parent_conversation_id.clone(),
        }
    };

    // Each result shows where the search text or the file was found
    if let Some(wanted_file) = wanted_file {
        let search_term = search.unwrap_or_default();
        let search_term_c = search_term.clone();

        // Fetch snippets for all conversation IDs
        let conv_ids_for_snippets: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
        let (snippets, mut files) = if !conv_ids_for_snippets.is_empty() {
            state.db.call(move |conn| {
                let files = file_changes::changed_in(conn, &wanted_file, &conv_ids_for_snippets)?;
                let mut snippet_map: HashMap<String, Option<String>> = HashMap::new();
                if search_term_c.is_empty() {
                    return Ok((snippet_map, files));
                }
                for cid in &conv_ids_for_snippets {
                    let result: Option<String> = conn
                        .query_row(
                            "SELECT content FROM messages WHERE conversation_id = ? AND content LIKE ? LIMIT 1",
                            params![cid, format!("%{}%", search_term_c)],
                            |row| row.get(0),
                        )
                        .ok();
                    let snippet = result.and_then(|content| extract_snippet(&content, &search_term_c, 100));
                    snippet_map.insert(cid.clone(), snippet);
                }
                Ok((snippet_map, files))
            })
            .await?
        } else {
            Default::default()
        };

        let mut search_rows: Vec<SearchConversationRow> = rows
            .iter()
            .map(|raw| {
                let child_convs = children_map.remove(&raw.id).map(|children| {
                    children
                        .iter()
                        .map(|c| build_child_conv_row(c))
                        .collect::<Vec<_>>()
                });
                let children = match child_convs {
                    Some(ref v) if v.is_empty() => None,
                    other => other,
                };
                let base = build_conv_row(raw, children);
                let snippet = snippets.get(&raw.id).cloned().flatten();

                SearchConversationRow {
                    id: base.id,
                    date: base.date,
                    agent: base.agent,
                    title: base.title,
                    project: base.project,
                    model: base.model,
                    input_tokens: base.input_tokens,
                    output_tokens: base.output_tokens,
                    cache_read_tokens: base.cache_read_tokens,
                    cache_creation_tokens: base.cache_creation_tokens,
                    cost: base.cost,
                    savings: base.savings,
                    is_active: base.is_active,
                    has_compaction: base.has_compaction,
                    starred: base.starred,
                    account: base.account,
                    parent_conversation_id: base.parent_conversation_id,
                    parent_title: base.parent_title,
                    children: base.children,
                    snippet,
                    files: files.remove(&raw.id).unwrap_or_default(),
                }
            })
            .collect();

        // Cost sort in Rust
        if is_cost_sort {
            let sort_dir: f64 = if order == "asc" { 1.0 } else { -1.0 };
            search_rows.sort_by(|a, b| {
                match (a.cost, b.cost) {
                    (None, None) => std::cmp::Ordering::Equal,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (Some(ac), Some(bc)) => {
                        let diff = (ac - bc) * sort_dir;
                        if diff < 0.0 {
                            std::cmp::Ordering::Less
                        } else if diff > 0.0 {
                            std::cmp::Ordering::Greater
                        } else {
                            std::cmp::Ordering::Equal
                        }
                    }
                }
            });
            let start = offset as usize;
            let end = std::cmp::min(start + limit as usize, search_rows.len());
            let paginated = if start < search_rows.len() {
                search_rows[start..end].to_vec()
            } else {
                vec![]
            };
            return Ok(Json(serde_json::to_value(SearchConversationListResponse {
                rows: paginated,
                total,
                page,
                limit,
                query: search_term,
            })?));
        }

        return Ok(Json(serde_json::to_value(SearchConversationListResponse {
            rows: search_rows,
            total,
            page,
            limit,
            query: search_term,
        })?));
    }

    // Non-search path
    let mut conversation_rows: Vec<ConversationRow> = rows
        .iter()
        .map(|raw| {
            let child_convs = children_map.remove(&raw.id).map(|children| {
                children
                    .iter()
                    .map(|c| build_child_conv_row(c))
                    .collect::<Vec<_>>()
            });
            let children = match child_convs {
                Some(ref v) if v.is_empty() => None,
                other => other,
            };
            build_conv_row(raw, children)
        })
        .collect();

    // Cost sort in Rust
    if is_cost_sort {
        let sort_dir: f64 = if order == "asc" { 1.0 } else { -1.0 };
        conversation_rows.sort_by(|a, b| {
            match (a.cost, b.cost) {
                (None, None) => std::cmp::Ordering::Equal,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (Some(_), None) => std::cmp::Ordering::Less,
                (Some(ac), Some(bc)) => {
                    let diff = (ac - bc) * sort_dir;
                    if diff < 0.0 {
                        std::cmp::Ordering::Less
                    } else if diff > 0.0 {
                        std::cmp::Ordering::Greater
                    } else {
                        std::cmp::Ordering::Equal
                    }
                }
            }
        });
        let start = offset as usize;
        let end = std::cmp::min(start + limit as usize, conversation_rows.len());
        let paginated = if start < conversation_rows.len() {
            conversation_rows[start..end].to_vec()
        } else {
            vec![]
        };
        return Ok(Json(serde_json::to_value(ConversationListResponse {
            rows: paginated,
            total,
            page,
            limit,
        })?));
    }

    Ok(Json(serde_json::to_value(ConversationListResponse {
        rows: conversation_rows,
        total,
        page,
        limit,
    })?))
}

// ── Search Snippet Extraction ───────────────────────────────────────

fn extract_snippet(content: &str, search_term: &str, context_chars: usize) -> Option<String> {
    let lower_content = content.to_lowercase();
    let lower_term = search_term.to_lowercase();
    let lower_idx = lower_content.find(&lower_term)?;

    // Map the match offset from the lowercased string back to a byte offset
    // in `content`. ASCII-only lowercasing preserves offsets, but some Unicode
    // lowercasings change byte widths (e.g. 'İ' → "i\u{307}"), so walk both
    // strings together and convert via char boundaries.
    let match_start = map_byte_offset_to_original(&lower_content, content, lower_idx)?;
    let match_end = map_byte_offset_to_original(
        &lower_content,
        content,
        lower_idx + lower_term.len(),
    )?;

    // Expand context by bytes, then snap to the nearest char boundary so we
    // never slice inside a multi-byte codepoint (e.g. box-drawing chars).
    let raw_start = match_start.saturating_sub(context_chars);
    let raw_end = std::cmp::min(content.len(), match_end + context_chars);
    let start = floor_char_boundary(content, raw_start);
    let end = ceil_char_boundary(content, raw_end);

    let mut snippet = String::new();
    if start > 0 {
        snippet.push_str("...");
    }
    snippet.push_str(&content[start..match_start]);
    snippet.push_str("<mark>");
    snippet.push_str(&content[match_start..match_end]);
    snippet.push_str("</mark>");
    snippet.push_str(&content[match_end..end]);
    if end < content.len() {
        snippet.push_str("...");
    }

    Some(snippet)
}

fn floor_char_boundary(s: &str, mut i: usize) -> usize {
    if i >= s.len() {
        return s.len();
    }
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn ceil_char_boundary(s: &str, mut i: usize) -> usize {
    if i >= s.len() {
        return s.len();
    }
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

fn map_byte_offset_to_original(lower: &str, original: &str, lower_offset: usize) -> Option<usize> {
    if lower_offset == 0 {
        return Some(0);
    }
    // Walk both strings char-by-char until we reach `lower_offset` in `lower`.
    // Advance `original` one char per lowercased char we consume. This handles
    // the common case where lowercasing is 1:1 per char even if byte widths
    // differ slightly; for exotic locales where lowercase expands one char to
    // many, we fall back to lower_offset (best-effort — we still snap to a
    // char boundary before slicing).
    let mut lower_pos = 0usize;
    let mut orig_chars = original.char_indices();
    for (_, lc) in lower.char_indices() {
        if lower_pos >= lower_offset {
            break;
        }
        lower_pos += lc.len_utf8();
        orig_chars.next();
    }
    match orig_chars.next() {
        Some((byte_idx, _)) => Some(byte_idx),
        None => Some(original.len()),
    }
}

// ── Conversation Detail Handler ─────────────────────────────────────

async fn conversation_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ConversationDetailResponse>, AppError> {
    let conv_id = id.clone();

    let result = state
        .db
        .call(move |conn| {
            // 1. Fetch conversation row
            let conv = conn.query_row(
                "SELECT id, agent, project, title, created_at, updated_at, model, status, parent_conversation_id FROM conversations WHERE id = ?",
                params![conv_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,    // id
                        row.get::<_, String>(1)?,    // agent
                        row.get::<_, Option<String>>(2)?, // project
                        row.get::<_, Option<String>>(3)?, // title
                        row.get::<_, String>(4)?,    // created_at
                        row.get::<_, String>(5)?,    // updated_at
                        row.get::<_, Option<String>>(6)?, // model
                        row.get::<_, String>(7)?,    // status
                        row.get::<_, Option<String>>(8)?, // parent_conversation_id
                    ))
                },
            );

            let conv = match conv {
                Ok(c) => c,
                Err(tokio_rusqlite::rusqlite::Error::QueryReturnedNoRows) => {
                    return Ok(None);
                }
                Err(e) => return Err(e.into()),
            };

            let (c_id, c_agent, c_project, c_title, c_created_at, c_updated_at, c_model, c_status, c_parent_id) = conv;

            // 2. Fetch messages
            let mut msg_stmt = conn.prepare(
                "SELECT id, role, content, thinking, created_at, model FROM messages WHERE conversation_id = ? ORDER BY created_at"
            )?;
            let messages: Vec<MessageRow> = msg_stmt
                .query_map(params![c_id], |row| {
                    Ok(MessageRow {
                        id: row.get(0)?,
                        role: row.get(1)?,
                        content: row.get(2)?,
                        thinking: row.get(3)?,
                        created_at: row.get(4)?,
                        model: row.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            // 3. Fetch tool calls
            let mut tc_stmt = conn.prepare(
                "SELECT id, message_id, name, input, output, status, duration, created_at, subagent_conversation_id, subagent_summary, subagent_link_attempted FROM tool_calls WHERE conversation_id = ? ORDER BY created_at"
            )?;
            let tool_calls: Vec<ToolCallRow> = tc_stmt
                .query_map(params![c_id], |row| {
                    let input_str: Option<String> = row.get(3)?;
                    let output_str: Option<String> = row.get(4)?;
                    let subagent_summary_str: Option<String> = row.get(9)?;
                    let subagent_link_attempted: i64 = row.get(10)?;

                    let input = input_str.and_then(|s| serde_json::from_str(&s).ok());
                    // Most results are plain text, not JSON
                    let output = output_str.map(|s| serde_json::from_str(&s).unwrap_or(serde_json::Value::String(s)));
                    let subagent_summary = subagent_summary_str.and_then(|s| serde_json::from_str(&s).ok());

                    Ok(ToolCallRow {
                        id: row.get(0)?,
                        message_id: row.get(1)?,
                        name: row.get(2)?,
                        input,
                        output,
                        status: row.get(5)?,
                        duration: row.get(6)?,
                        created_at: row.get(7)?,
                        subagent_conversation_id: row.get(8)?,
                        subagent_summary,
                        subagent_link_attempted: subagent_link_attempted != 0,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            // 4. Token summary grouped by model
            let mut ts_stmt = conn.prepare(
                "SELECT model, SUM(input_tokens) as input_tokens, SUM(output_tokens) as output_tokens, SUM(cache_read_tokens) as cache_read_tokens, SUM(cache_creation_tokens) as cache_creation_tokens, SUM(cache_creation_1h_tokens) FROM token_usage WHERE conversation_id = ? GROUP BY model"
            )?;

            struct TokenModelRow {
                model: String,
                input_tokens: i64,
                output_tokens: i64,
                cache_read_tokens: i64,
                cache_creation_tokens: i64,
                cache_creation_1h_tokens: i64,
            }

            let token_rows: Vec<TokenModelRow> = ts_stmt
                .query_map(params![c_id], |row| {
                    Ok(TokenModelRow {
                        model: row.get(0)?,
                        input_tokens: row.get(1)?,
                        output_tokens: row.get(2)?,
                        cache_read_tokens: row.get(3)?,
                        cache_creation_tokens: row.get(4)?,
                        cache_creation_1h_tokens: row.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let mut total_input: i64 = 0;
            let mut total_output: i64 = 0;
            let mut total_cache_read: i64 = 0;
            let mut total_cache_creation: i64 = 0;
            let mut total_cost: f64 = 0.0;
            let mut total_savings: f64 = 0.0;
            let mut has_cost = false;

            for tr in &token_rows {
                total_input += tr.input_tokens;
                total_output += tr.output_tokens;
                total_cache_read += tr.cache_read_tokens;
                total_cache_creation += tr.cache_creation_tokens;

                if let Some(cr) = pricing::calculate_cost(
                    &tr.model,
                    tr.input_tokens,
                    tr.output_tokens,
                    tr.cache_read_tokens,
                    tr.cache_creation_tokens,
                    tr.cache_creation_1h_tokens,
                ) {
                    has_cost = true;
                    total_cost += cr.cost;
                    total_savings += cr.savings;
                }
            }

            // 5. Per-message token usage
            let mut pm_stmt = conn.prepare(
                "SELECT message_id, model, SUM(input_tokens), SUM(output_tokens), SUM(cache_read_tokens), SUM(cache_creation_tokens), SUM(cache_creation_1h_tokens) FROM token_usage WHERE conversation_id = ? AND message_id IS NOT NULL GROUP BY message_id"
            )?;

            let mut token_usage_by_message: HashMap<String, MessageTokenUsage> = HashMap::new();
            let per_msg_rows = pm_stmt.query_map(params![c_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })?;

            for row_result in per_msg_rows {
                let (msg_id, model, inp, out, cr, cc, cc1h) = row_result?;
                let cost_result = pricing::calculate_cost(&model, inp, out, cr, cc, cc1h);
                token_usage_by_message.insert(
                    msg_id,
                    MessageTokenUsage {
                        input_tokens: inp,
                        output_tokens: out,
                        cache_read_tokens: cr,
                        cache_creation_tokens: cc,
                        cost: cost_result.map(|c| c.cost),
                        output_cost: pricing::calculate_cost(&model, 0, out, 0, 0, 0).map(|c| c.cost),
                    },
                );
            }

            // 6. Compaction events
            let mut ce_stmt = conn.prepare(
                "SELECT id, timestamp, summary, tokens_before, tokens_after FROM compaction_events WHERE conversation_id = ? ORDER BY timestamp"
            )?;
            let compaction_events: Vec<CompactionEvent> = ce_stmt
                .query_map(params![c_id], |row| {
                    Ok(CompactionEvent {
                        id: row.get(0)?,
                        timestamp: row.get(1)?,
                        summary: row.get(2)?,
                        tokens_before: row.get(3)?,
                        tokens_after: row.get(4)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            // Cost of the sub-agents this conversation started, at their own models' prices
            let mut sc_stmt = conn.prepare(
                "SELECT conversation_id, model, SUM(input_tokens), SUM(output_tokens), SUM(cache_read_tokens), SUM(cache_creation_tokens), SUM(cache_creation_1h_tokens)
                 FROM token_usage
                 WHERE conversation_id IN (SELECT subagent_conversation_id FROM tool_calls WHERE conversation_id = ?)
                 GROUP BY conversation_id, model"
            )?;
            let mut subagent_costs: HashMap<String, f64> = HashMap::new();
            let mut sc_rows = sc_stmt.query(params![c_id])?;
            while let Some(r) = sc_rows.next()? {
                let model: String = r.get(1)?;
                if let Some(c) = pricing::calculate_cost(&model, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?) {
                    *subagent_costs.entry(r.get(0)?).or_default() += c.cost;
                }
            }

            let rereads = crate::rereads::find(conn, "?1", &[&c_id])?;

            let starred: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM starred_conversations WHERE conversation_id = ?)",
                params![c_id],
                |r| r.get(0),
            )?;

            // 7. First/last message times
            let first_message_at = messages.first().map(|m| m.created_at.clone()).unwrap_or_else(|| c_created_at.clone());
            let last_message_at = messages.last().map(|m| m.created_at.clone()).unwrap_or_else(|| c_updated_at.clone());

            // 8. Parent title lookup
            let parent_title = if let Some(ref pid) = c_parent_id {
                conn.query_row(
                    "SELECT title FROM conversations WHERE id = ?",
                    params![pid],
                    |row| row.get::<_, Option<String>>(0),
                )
                .ok()
                .flatten()
            } else {
                None
            };

            let response = ConversationDetailResponse {
                conversation: ConversationInfo {
                    id: c_id,
                    agent: c_agent,
                    project: c_project,
                    title: c_title,
                    created_at: c_created_at,
                    updated_at: c_updated_at,
                    model: c_model,
                    first_message_at: Some(first_message_at),
                    last_message_at: Some(last_message_at),
                    parent_conversation_id: c_parent_id,
                    parent_title,
                    is_active: c_status == "active",
                    starred,
                },
                messages,
                tool_calls,
                token_summary: TokenSummary {
                    input_tokens: total_input,
                    output_tokens: total_output,
                    cache_read_tokens: total_cache_read,
                    cache_creation_tokens: total_cache_creation,
                    cost: if has_cost { Some(total_cost) } else { None },
                    savings: if has_cost { Some(total_savings) } else { None },
                },
                token_usage_by_message,
                rereads,
                compaction_events,
                subagent_costs,
            };

            Ok(Some(response))
        })
        .await?;

    match result {
        Some(response) => Ok(Json(response)),
        None => Err(AppError::NotFound("Conversation not found".to_string())),
    }
}

// ── Stars and hidden projects ───────────────────────────────────────

/// Runs one write that takes a single text value, then tells every open window to refresh its lists.
async fn write_one(state: &AppState, sql: &'static str, value: String) -> Result<Json<serde_json::Value>, AppError> {
    state.db.call(move |conn| Ok(conn.execute(sql, [value])?)).await?;
    crate::websocket::broadcast_event(state, "system:full-refresh", None);
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn star(State(state): State<AppState>, Path(id): Path<String>) -> Result<Json<serde_json::Value>, AppError> {
    write_one(&state, "INSERT OR IGNORE INTO starred_conversations (conversation_id) VALUES (?1)", id).await
}

async fn unstar(State(state): State<AppState>, Path(id): Path<String>) -> Result<Json<serde_json::Value>, AppError> {
    write_one(&state, "DELETE FROM starred_conversations WHERE conversation_id = ?1", id).await
}

async fn hide_project(State(state): State<AppState>, Path(project): Path<String>) -> Result<Json<serde_json::Value>, AppError> {
    write_one(&state, "INSERT OR IGNORE INTO hidden_projects (project) VALUES (?1)", project).await
}

async fn show_project(State(state): State<AppState>, Path(project): Path<String>) -> Result<Json<serde_json::Value>, AppError> {
    write_one(&state, "DELETE FROM hidden_projects WHERE project = ?1", project).await
}

async fn hidden_projects(State(state): State<AppState>) -> Result<Json<Vec<String>>, AppError> {
    let projects = state
        .db
        .call(|conn| {
            let mut stmt = conn.prepare("SELECT project FROM hidden_projects ORDER BY project")?;
            let rows = stmt.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
            Ok(rows)
        })
        .await?;
    Ok(Json(projects))
}

// ── Resume command ──────────────────────────────────────────────────

/// The shell command that continues a conversation in Claude Code. Conversation ids are hashes of
/// Claude's session id, so the session is found through its log, which `--resume` needs anyway.
async fn resume_command(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let files: Vec<String> = state
        .db
        .call(|conn| {
            let mut stmt = conn.prepare("SELECT file_path FROM ingested_files")?;
            let rows = stmt.query_map([], |r| r.get(0))?.collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await?;
    let command = tokio::task::spawn_blocking(move || find_resume_command(&files, &id))
        .await
        .ok()
        .flatten();
    match command {
        Some(command) => Ok(Json(serde_json::json!({ "command": command }))),
        None => Err(AppError::NotFound("Claude Code no longer has the log of this conversation".to_string())),
    }
}

fn find_resume_command(files: &[String], id: &str) -> Option<String> {
    let (path, session) = files.iter().find_map(|f| {
        let session = std::path::Path::new(f).file_stem()?.to_str()?;
        (crate::ingestion::id_generator::generate_id(&["claude-code", session]) == id).then_some((f, session))
    })?;
    // Claude Code looks for the session under the folder it started in
    let path = std::path::Path::new(path);
    if !path.exists() {
        return None;
    }
    let cwd = first_cwd(path);
    let mut resume = format!("claude --resume {}", shell_quote(session));
    // Another account's logs are in a folder of their own, <folder>/projects/<project>/<session>.jsonl
    let projects = path.parent().and_then(|p| p.parent()).filter(|p| p.ends_with("projects"));
    if let Some(folder) = projects.and_then(|p| p.parent()) {
        if dirs::home_dir().is_none_or(|home| home.join(".claude") != folder) {
            resume = format!("CLAUDE_CONFIG_DIR={} {resume}", shell_quote(&folder.to_string_lossy()));
        }
    }
    Some(match cwd {
        Some(dir) => format!("cd {} && {resume}", shell_quote(&dir)),
        None => resume,
    })
}

/// The folder a log begins in
pub fn first_cwd(log: &std::path::Path) -> Option<String> {
    use std::io::BufRead;
    std::io::BufReader::new(std::fs::File::open(log).ok()?).lines().map_while(Result::ok).find_map(|l| {
        let line: serde_json::Value = serde_json::from_str(&l).ok()?;
        Some(line.get("cwd")?.as_str()?.to_string())
    })
}

fn shell_quote(s: &str) -> String {
    if s.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_command_uses_the_session_and_its_first_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("abc-123.jsonl");
        std::fs::write(&log, "{\"type\":\"summary\"}\n{\"cwd\":\"/tmp/it's here\"}\n{\"cwd\":\"/other\"}\n").unwrap();
        let files = vec![log.to_string_lossy().into_owned()];
        let id = crate::ingestion::id_generator::generate_id(&["claude-code", "abc-123"]);
        assert_eq!(
            find_resume_command(&files, &id).unwrap(),
            r"cd '/tmp/it'\''s here' && claude --resume abc-123"
        );

        let project = tmp.path().join(".claude-work/projects/-p");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::rename(&log, project.join("abc-123.jsonl")).unwrap();
        let files = vec![project.join("abc-123.jsonl").to_string_lossy().into_owned()];
        assert!(find_resume_command(&files, &id).unwrap().ends_with("/.claude-work claude --resume abc-123"));
        assert!(find_resume_command(&files, "other").is_none());
        std::fs::remove_file(&files[0]).unwrap();
        assert!(find_resume_command(&files, &id).is_none());
    }

    #[test]
    fn extract_snippet_handles_multibyte_context_boundary() {
        // Regression: panic at `byte index N is not a char boundary` when the
        // context window landed inside a multi-byte codepoint like '═' (3 bytes).
        let content = "intro ╔═══════════════════════════════════════════════════════════╗\n\
                       ║  GSD Updated: v1.22.4 → v1.36.0 executable path here      ║\n\
                       ╚═══════════════════════════════════════════════════════════╝ outro";
        let snippet = extract_snippet(content, "executable", 100);
        assert!(snippet.is_some(), "should return a snippet");
        let snippet = snippet.unwrap();
        assert!(snippet.contains("<mark>executable</mark>"));
    }

    #[test]
    fn extract_snippet_case_insensitive() {
        let content = "Some EXECUTABLE path";
        let snippet = extract_snippet(content, "executable", 50).unwrap();
        assert!(snippet.contains("<mark>EXECUTABLE</mark>"));
    }

    #[test]
    fn extract_snippet_returns_none_when_no_match() {
        let content = "no match here";
        assert!(extract_snippet(content, "xyz", 10).is_none());
    }

    #[tokio::test]
    async fn a_sub_agent_listed_on_its_own_is_priced_once() {
        let dir = tempfile::tempdir().unwrap();
        let state: AppState = std::sync::Arc::new(crate::server::AppStateInner {
            db: crate::db::init_database(dir.path().join("test.db")).await.unwrap(),
            tx: tokio::sync::broadcast::channel(16).0,
            watcher: tokio::sync::Mutex::new(None),
            ingestion_status: crate::ingestion::new_shared_status(),
        });
        state
            .db
            .call(|conn| {
                for (id, parent, at) in [("main", None, "2026-01-05T12:00:00Z"), ("sub", Some("main"), "2026-01-05T12:01:00Z")] {
                    conn.execute(
                        "INSERT INTO conversations (id, agent, created_at, updated_at, parent_conversation_id) VALUES (?1, 'claude-code', '2026-01-05T12:00:00Z', '2026-01-05T12:00:00Z', ?2)",
                        params![id, parent],
                    )?;
                    conn.execute(
                        "INSERT INTO messages (id, conversation_id, role, created_at) VALUES (?1, ?1, 'assistant', '2026-01-05T12:00:00Z')",
                        [id],
                    )?;
                    conn.execute(
                        "INSERT INTO token_usage (id, conversation_id, model, output_tokens, created_at) VALUES (?1, ?1, 'claude-opus-5-6', 1000, ?2)",
                        [id, at],
                    )?;
                }
                Ok::<_, tokio_rusqlite::rusqlite::Error>(())
            })
            .await
            .unwrap();

        let query = Query::try_from_uri(&"/?from=2026-01-01&to=2026-01-31&kind=all".parse().unwrap()).unwrap();
        let Json(list) = conversation_list(State(state.clone()), query).await.ok().unwrap();
        let rows = list["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows[0]["cost"].as_f64().unwrap() > 0.0);
        assert_eq!(rows[0]["cost"], rows[1]["cost"]);

        state.db.call(|c| c.execute("UPDATE conversations SET account = 'p' WHERE id = 'main'", [])).await.unwrap();
        for (account, titles) in [("p", 1), ("w", 0)] {
            let uri = format!("/?from=2026-01-01&to=2026-01-31&account={account}").parse().unwrap();
            let Json(list) = conversation_list(State(state.clone()), Query::try_from_uri(&uri).unwrap()).await.ok().unwrap();
            assert_eq!((list["total"].as_i64(), list["rows"].as_array().unwrap().len()), (Some(titles), titles as usize));
        }
    }

    #[tokio::test]
    async fn plain_text_results_are_returned() {
        let dir = tempfile::tempdir().unwrap();
        let state: AppState = std::sync::Arc::new(crate::server::AppStateInner {
            db: crate::db::init_database(dir.path().join("test.db")).await.unwrap(),
            tx: tokio::sync::broadcast::channel(16).0,
            watcher: tokio::sync::Mutex::new(None),
            ingestion_status: crate::ingestion::new_shared_status(),
        });
        state
            .db
            .call(|conn| {
                conn.execute_batch(
                    "INSERT INTO conversations (id, agent, created_at, updated_at) VALUES ('c', 'claude-code', '2026-01-05T12:00:00Z', '2026-01-05T12:00:00Z');
                     INSERT INTO messages (id, conversation_id, role, created_at) VALUES ('m', 'c', 'assistant', '2026-01-05T12:00:00Z');
                     INSERT INTO tool_calls (id, message_id, conversation_id, name, output, created_at) VALUES
                       ('1', 'm', 'c', 'Bash', '12 tests passed', '2026-01-05T12:00:01Z'),
                       ('2', 'm', 'c', 'Bash', '{\"ok\":true}', '2026-01-05T12:00:02Z'),
                       ('3', 'm', 'c', 'Bash', NULL, '2026-01-05T12:00:03Z');",
                )?;
                Ok::<_, tokio_rusqlite::rusqlite::Error>(())
            })
            .await
            .unwrap();

        let Json(detail) = conversation_detail(State(state), Path("c".to_string())).await.ok().unwrap();
        let detail = serde_json::to_value(detail).unwrap();
        let outputs: Vec<_> = detail["toolCalls"].as_array().unwrap().iter().map(|t| t["output"].clone()).collect();
        assert_eq!(outputs, [serde_json::json!("12 tests passed"), serde_json::json!({"ok": true}), serde_json::json!(null)]);
    }
}
