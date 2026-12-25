use regex::Regex;
use tokio_rusqlite::rusqlite::{self, Connection};

use super::title_utils::should_skip_for_title;
use super::types::{MessageRecord, ToolCallRecord};

/// Result of running all data quality migrations.
#[derive(Debug, Clone, Default)]
pub struct MigrationResult {
    pub cursor_data_purged: usize,
    pub titles_fixed: usize,
    pub models_fixed: usize,
    pub links_and_plans_repaired: usize,
    pub stale_links_cleared: usize,
    pub subagent_fts_backfilled: usize,
}

fn strip_xml_tags(text: &str) -> String {
    let re = Regex::new(r"<[^>]*>").unwrap();
    re.replace_all(text, "").trim().to_string()
}

fn truncate(text: &str, max_len: usize) -> String {
    text.chars().take(max_len).collect()
}

/// Run all data quality migrations. Idempotent: safe to call on every startup.
pub fn run_data_quality_migration(conn: &Connection) -> MigrationResult {
    // Purge cursor data first so subsequent migrations don't waste time on it
    let cursor_data_purged = purge_cursor_data(conn);

    let titles_fixed = fix_conversation_titles(conn);
    let models_fixed = fix_conversation_models(conn);
    let stale_links_cleared = clear_stale_subagent_links(conn);
    let subagent_fts_backfilled = backfill_subagent_fts(conn);
    let links_and_plans_repaired = repair_links_and_plans(conn).unwrap_or_else(|e| {
        eprintln!("Repairing sub-agent links and plans failed, will try again: {e}");
        0
    });

    MigrationResult {
        cursor_data_purged,
        titles_fixed,
        models_fixed,
        links_and_plans_repaired,
        stale_links_cleared,
        subagent_fts_backfilled,
    }
}

/// Fix conversations with bad or missing titles.
fn fix_conversation_titles(conn: &Connection) -> usize {
    let mut stmt = conn
        .prepare("SELECT id, title FROM conversations")
        .unwrap();

    let convs: Vec<(String, Option<String>)> = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut fixed = 0;

    for (conv_id, title) in &convs {
        if !needs_title_fix(title.as_deref()) {
            continue;
        }

        // Query user messages ordered by created_at
        let mut msg_stmt = conn
            .prepare(
                "SELECT content FROM messages WHERE conversation_id = ?1 AND role = 'user' ORDER BY created_at",
            )
            .unwrap();
        let user_messages: Vec<Option<String>> = msg_stmt
            .query_map(rusqlite::params![conv_id], |row| {
                row.get::<_, Option<String>>(0)
            })
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();

        let mut new_title: Option<String> = None;

        // First pass: first non-skippable user message
        for content in &user_messages {
            if let Some(ref text) = content {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    if should_skip_for_title(text) {
                        continue;
                    }
                    new_title = Some(truncate(text, 100));
                    break;
                }
            }
        }

        // Second pass: XML fallback
        if new_title.is_none() {
            for content in &user_messages {
                if let Some(ref text) = content {
                    if text.trim().starts_with('<') {
                        let stripped = strip_xml_tags(text);
                        if stripped.len() > 10 {
                            new_title = Some(truncate(&stripped, 100));
                            break;
                        }
                    }
                }
            }
        }

        // Third pass: assistant text fallback
        if new_title.is_none() {
            let mut asst_stmt = conn
                .prepare(
                    "SELECT content FROM messages WHERE conversation_id = ?1 AND role = 'assistant' ORDER BY created_at",
                )
                .unwrap();
            let asst_messages: Vec<Option<String>> = asst_stmt
                .query_map(rusqlite::params![conv_id], |row| {
                    row.get::<_, Option<String>>(0)
                })
                .unwrap()
                .filter_map(|r| r.ok())
                .collect();

            for content in &asst_messages {
                if let Some(ref text) = content {
                    if !text.trim().is_empty() {
                        new_title = Some(truncate(text, 100));
                        break;
                    }
                }
            }
        }

        if let Some(ref title) = new_title {
            conn.execute(
                "UPDATE conversations SET title = ?1 WHERE id = ?2",
                rusqlite::params![title, conv_id],
            )
            .unwrap();
            fixed += 1;
        }
    }

    fixed
}

fn needs_title_fix(title: Option<&str>) -> bool {
    match title {
        None => true,
        Some(t) => {
            let trimmed = t.trim();
            if trimmed.is_empty() {
                return true;
            }
            should_skip_for_title(trimmed)
        }
    }
}

/// Fix conversations with NULL or "default" models.
fn fix_conversation_models(conn: &Connection) -> usize {
    let mut fixed = 0;

    // Fix NULL model conversations using token_usage frequency
    let mut null_stmt = conn
        .prepare("SELECT id FROM conversations WHERE model IS NULL")
        .unwrap();
    let null_convs: Vec<String> = null_stmt
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    for conv_id in &null_convs {
        // Try token_usage frequency first
        let model: Option<String> = conn
            .query_row(
                "SELECT model FROM token_usage WHERE conversation_id = ?1 GROUP BY model ORDER BY count(*) DESC LIMIT 1",
                rusqlite::params![conv_id],
                |row| row.get(0),
            )
            .ok();

        let model = model.or_else(|| {
            conn.query_row(
                "SELECT model FROM messages WHERE conversation_id = ?1 AND role = 'assistant' AND model IS NOT NULL GROUP BY model ORDER BY count(*) DESC LIMIT 1",
                rusqlite::params![conv_id],
                |row| row.get(0),
            )
            .ok()
        });

        if let Some(ref m) = model {
            conn.execute(
                "UPDATE conversations SET model = ?1 WHERE id = ?2",
                rusqlite::params![m, conv_id],
            )
            .unwrap();
            fixed += 1;
        }
    }

    fixed
}

/// One-time migration: purge all Cursor conversations and related records.
fn purge_cursor_data(conn: &Connection) -> usize {
    let mut total = 0usize;

    total += conn
        .execute(
            "DELETE FROM plan_steps WHERE plan_id IN (SELECT id FROM plans WHERE conversation_id IN (SELECT id FROM conversations WHERE agent = 'cursor'))",
            [],
        )
        .unwrap_or(0);

    total += conn
        .execute(
            "DELETE FROM plans WHERE conversation_id IN (SELECT id FROM conversations WHERE agent = 'cursor')",
            [],
        )
        .unwrap_or(0);

    total += conn
        .execute(
            "DELETE FROM compaction_events WHERE conversation_id IN (SELECT id FROM conversations WHERE agent = 'cursor')",
            [],
        )
        .unwrap_or(0);

    total += conn
        .execute(
            "DELETE FROM token_usage WHERE conversation_id IN (SELECT id FROM conversations WHERE agent = 'cursor')",
            [],
        )
        .unwrap_or(0);

    total += conn
        .execute(
            "DELETE FROM tool_calls WHERE conversation_id IN (SELECT id FROM conversations WHERE agent = 'cursor')",
            [],
        )
        .unwrap_or(0);

    total += conn
        .execute(
            "DELETE FROM messages WHERE conversation_id IN (SELECT id FROM conversations WHERE agent = 'cursor')",
            [],
        )
        .unwrap_or(0);

    total += conn
        .execute(
            "DELETE FROM conversations WHERE agent = 'cursor'",
            [],
        )
        .unwrap_or(0);

    total += conn
        .execute(
            "DELETE FROM ingested_files WHERE file_path LIKE '%.vscdb'",
            [],
        )
        .unwrap_or(0);

    total
}

/// One-time migration: clear stale subagent links from old heuristic matcher.
fn clear_stale_subagent_links(conn: &Connection) -> usize {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS migrations_applied (
            name TEXT PRIMARY KEY,
            applied_at TEXT NOT NULL
        )",
    )
    .unwrap();

    let already: bool = conn
        .query_row(
            "SELECT 1 FROM migrations_applied WHERE name = 'clear_stale_subagent_links_v1'",
            [],
            |_| Ok(true),
        )
        .unwrap_or(false);

    if already {
        return 0;
    }

    let parent_cleared = conn
        .execute(
            "UPDATE conversations SET parent_conversation_id = NULL WHERE parent_conversation_id IS NOT NULL",
            [],
        )
        .unwrap_or(0);

    conn.execute_batch(
        "UPDATE tool_calls SET subagent_conversation_id = NULL, subagent_summary = NULL WHERE subagent_conversation_id IS NOT NULL",
    )
    .unwrap();

    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO migrations_applied (name, applied_at) VALUES ('clear_stale_subagent_links_v1', ?1)",
        rusqlite::params![now],
    )
    .unwrap();

    parent_cleared
}

/// One-time: remove links to sub-agents of another session, which were guesses, and store the plan
/// steps that were left out because their number repeats. The logs may be gone, so this uses what is
/// in the database.
fn repair_links_and_plans(conn: &Connection) -> rusqlite::Result<usize> {
    const NAME: &str = "repair_links_and_plans_v1";
    if conn.prepare("SELECT 1 FROM migrations_applied WHERE name = ?1")?.exists([NAME])? {
        return Ok(0);
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(
        "CREATE TEMP TABLE wrong_links AS
             SELECT t.id FROM tool_calls t JOIN conversations c ON c.id = t.subagent_conversation_id
             WHERE c.parent_conversation_id != t.conversation_id
                 AND json_extract(t.subagent_summary, '$.matchConfidence') IN ('low', 'medium');
         DELETE FROM subagent_fts WHERE tool_call_id IN (SELECT id FROM wrong_links);",
    )?;
    let mut repaired = tx.execute(
        "UPDATE tool_calls SET subagent_conversation_id = NULL, subagent_summary = NULL WHERE id IN (SELECT id FROM wrong_links)",
        [],
    )?;
    tx.execute_batch("DROP TABLE wrong_links;")?;

    let broken: Vec<(String, Option<String>, String)> = tx
        .prepare(
            "SELECT id, title, created_at FROM conversations WHERE id IN (
                 SELECT conversation_id FROM plans WHERE total_steps > (SELECT count(*) FROM plan_steps WHERE plan_id = plans.id))",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (id, title, created_at) in &broken {
        let messages: Vec<MessageRecord> = tx
            .prepare("SELECT id, role, content, created_at, typed FROM messages WHERE conversation_id = ?1 ORDER BY created_at")?
            .query_map([id], |r| {
                Ok(MessageRecord {
                    id: r.get(0)?,
                    conversation_id: id.clone(),
                    role: r.get(1)?,
                    content: r.get(2)?,
                    thinking: None,
                    created_at: r.get(3)?,
                    model: None,
                    typed: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let tool_calls: Vec<ToolCallRecord> = tx
            .prepare("SELECT id, message_id, name, input, output, status, created_at FROM tool_calls WHERE conversation_id = ?1 ORDER BY created_at")?
            .query_map([id], |r| {
                let input: Option<String> = r.get(3)?;
                Ok(ToolCallRecord {
                    id: r.get(0)?,
                    message_id: r.get(1)?,
                    conversation_id: id.clone(),
                    name: r.get(2)?,
                    input: input.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
                    output: r.get(4)?,
                    status: r.get(5)?,
                    duration: None,
                    created_at: r.get(6)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        super::insert_extracted_plans_sql(&tx, id, title.as_deref(), created_at, &messages, &tool_calls)?;
        repaired += 1;
    }
    tx.execute("INSERT INTO migrations_applied (name, applied_at) VALUES (?1, ?2)", [NAME, &chrono::Utc::now().to_rfc3339()])?;
    tx.commit()?;
    Ok(repaired)
}

// ── Subagent FTS backfill ───────────────────────────────────────────────
//
// Mirrors the text projection performed by `build_subagent_fts_text` in
// ingestion/mod.rs, but operates on the stored JSON representations (input +
// summary) rather than live structs -- the backfill reads what's already in
// the DB. Keep the two in sync: the field list and order must match so search
// behavior is identical for ingestion-time writes and post-hoc backfill.

fn build_subagent_fts_text_from_json(
    tool_input_json: Option<&str>,
    summary_json: &str,
) -> String {
    use serde_json::Value;
    let mut parts: Vec<String> = Vec::new();

    let input: Value = tool_input_json
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or(Value::Null);
    if let Some(desc) = input.get("description").and_then(|v| v.as_str()) {
        let d = desc.trim();
        if !d.is_empty() {
            parts.push(d.to_lowercase());
        }
    } else if let Some(prompt) = input.get("prompt").and_then(|v| v.as_str()) {
        if let Some(first) = prompt.lines().find(|l| !l.trim().is_empty()) {
            parts.push(first.trim().to_lowercase());
        }
    }

    let summary: Value = serde_json::from_str(summary_json).unwrap_or(Value::Null);
    if let Some(err) = summary.get("lastError").and_then(|v| v.as_str()) {
        let e = err.trim();
        if !e.is_empty() {
            parts.push(e.to_lowercase());
        }
    }
    if let Some(files) = summary.get("filesTouched").and_then(|v| v.as_array()) {
        for f in files {
            if let Some(s) = f.as_str() {
                let s = s.trim();
                if !s.is_empty() {
                    parts.push(s.to_lowercase());
                }
            }
        }
    }
    if let Some(tb) = summary.get("toolBreakdown").and_then(|v| v.as_object()) {
        for k in tb.keys() {
            let k = k.trim();
            if !k.is_empty() {
                parts.push(k.to_lowercase());
            }
        }
    }

    parts.join(" ")
}

/// Populate subagent_fts from existing tool_calls.subagent_summary rows.
/// Guarded by the `subagent_fts_backfill_v1` marker in migrations_applied so
/// this runs exactly once per DB. Returns the number of FTS rows inserted
/// (0 if already applied or there's nothing to backfill).
fn backfill_subagent_fts(conn: &Connection) -> usize {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS migrations_applied (
            name TEXT PRIMARY KEY,
            applied_at TEXT NOT NULL
        )",
    )
    .unwrap();

    let already: bool = conn
        .query_row(
            "SELECT 1 FROM migrations_applied WHERE name = 'subagent_fts_backfill_v1'",
            [],
            |_| Ok(true),
        )
        .unwrap_or(false);
    if already {
        return 0;
    }

    // If the FTS table is missing (pre-IMPR-6 schema that somehow escaped the
    // db.rs migration), there's nothing to insert into; skip and mark applied
    // anyway so we don't keep probing forever. init_database runs the table
    // migration before run_data_quality_migration is invoked, so this is a
    // belt-and-suspenders check.
    let fts_exists: bool = conn
        .prepare("SELECT tool_call_id FROM subagent_fts LIMIT 0")
        .is_ok();
    if !fts_exists {
        let now = chrono::Utc::now().to_rfc3339();
        let _ = conn.execute(
            "INSERT INTO migrations_applied (name, applied_at) VALUES ('subagent_fts_backfill_v1', ?1)",
            rusqlite::params![now],
        );
        return 0;
    }

    let rows: Vec<(String, Option<String>, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, input, subagent_summary FROM tool_calls WHERE subagent_summary IS NOT NULL",
            )
            .unwrap();
        stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect()
    };

    let mut inserted = 0usize;
    for (tc_id, input, summary) in &rows {
        let text = build_subagent_fts_text_from_json(input.as_deref(), summary);
        if text.is_empty() {
            continue;
        }
        // Delete-then-insert keeps the backfill idempotent if interrupted mid-run
        // (re-running produces the same row, not a duplicate).
        let _ = conn.execute(
            "DELETE FROM subagent_fts WHERE tool_call_id = ?1",
            rusqlite::params![tc_id],
        );
        conn.execute(
            "INSERT INTO subagent_fts (content, tool_call_id, kind) VALUES (?1, ?2, 'subagent')",
            rusqlite::params![text, tc_id],
        )
        .unwrap();
        inserted += 1;
    }

    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO migrations_applied (name, applied_at) VALUES ('subagent_fts_backfill_v1', ?1)",
        rusqlite::params![now],
    )
    .unwrap();

    inserted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("../schema.sql")).unwrap();
        conn
    }

    #[test]
    fn needs_title_fix_cases() {
        assert!(needs_title_fix(None));
        assert!(needs_title_fix(Some("")));
        assert!(needs_title_fix(Some("   ")));
        assert!(needs_title_fix(Some("/command")));
        assert!(!needs_title_fix(Some("Good title")));
    }

    #[test]
    fn fix_null_model_from_token_usage() {
        let conn = create_test_db();
        conn.execute(
            "INSERT INTO conversations (id, agent, created_at, updated_at, status) VALUES ('c1', 'claude-code', '2024-01-01', '2024-01-01', 'completed')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO messages (id, conversation_id, role, created_at) VALUES ('m1', 'c1', 'assistant', '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO token_usage (id, conversation_id, message_id, model, input_tokens, output_tokens, created_at) VALUES ('t1', 'c1', 'm1', 'claude-3-opus', 100, 50, '2024-01-01')",
            [],
        ).unwrap();

        let fixed = fix_conversation_models(&conn);
        assert_eq!(fixed, 1);

        let model: String = conn
            .query_row("SELECT model FROM conversations WHERE id = 'c1'", [], |row| row.get(0))
            .unwrap();
        assert_eq!(model, "claude-3-opus");
    }

    #[test]
    fn purge_cursor_data_deletes_all_cursor_records() {
        let conn = create_test_db();

        // Insert a Claude Code conversation with full child records
        conn.execute(
            "INSERT INTO conversations (id, agent, created_at, updated_at, status, model) VALUES ('cc1', 'claude-code', '2024-01-01', '2024-01-01', 'completed', 'claude-3-opus')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO messages (id, conversation_id, role, created_at, content) VALUES ('cc_m1', 'cc1', 'user', '2024-01-01', 'hello')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO messages (id, conversation_id, role, created_at, content) VALUES ('cc_m2', 'cc1', 'assistant', '2024-01-01', 'hi there')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO tool_calls (id, message_id, conversation_id, name, created_at) VALUES ('cc_tc1', 'cc_m2', 'cc1', 'read_file', '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO token_usage (id, conversation_id, message_id, model, input_tokens, output_tokens, created_at) VALUES ('cc_tu1', 'cc1', 'cc_m2', 'claude-3-opus', 100, 50, '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO plans (id, conversation_id, source_message_id, title, total_steps, created_at) VALUES ('cc_p1', 'cc1', 'cc_m2', 'Plan A', 2, '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO plan_steps (id, plan_id, step_number, content, created_at) VALUES ('cc_ps1', 'cc_p1', 1, 'Step 1', '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO compaction_events (id, conversation_id, timestamp, created_at) VALUES ('cc_ce1', 'cc1', '2024-01-01', '2024-01-01')",
            [],
        ).unwrap();

        // Insert a Cursor conversation with full child records
        conn.execute(
            "INSERT INTO conversations (id, agent, created_at, updated_at, status, model) VALUES ('cur1', 'cursor', '2024-01-01', '2024-01-01', 'completed', 'gpt-4')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO messages (id, conversation_id, role, created_at, content) VALUES ('cur_m1', 'cur1', 'user', '2024-01-01', 'hey')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO messages (id, conversation_id, role, created_at, content) VALUES ('cur_m2', 'cur1', 'assistant', '2024-01-01', 'yo')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO tool_calls (id, message_id, conversation_id, name, created_at) VALUES ('cur_tc1', 'cur_m2', 'cur1', 'edit_file', '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO token_usage (id, conversation_id, message_id, model, input_tokens, output_tokens, created_at) VALUES ('cur_tu1', 'cur1', 'cur_m2', 'gpt-4', 200, 100, '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO plans (id, conversation_id, source_message_id, title, total_steps, created_at) VALUES ('cur_p1', 'cur1', 'cur_m2', 'Plan B', 3, '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO plan_steps (id, plan_id, step_number, content, created_at) VALUES ('cur_ps1', 'cur_p1', 1, 'Step X', '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO compaction_events (id, conversation_id, timestamp, created_at) VALUES ('cur_ce1', 'cur1', '2024-01-01', '2024-01-01')",
            [],
        ).unwrap();

        // Insert ingested files: one .vscdb (cursor) and one .jsonl (claude)
        conn.execute(
            "INSERT INTO ingested_files (file_path, mtime_ms, size, ingested_at) VALUES ('/path/to/state.vscdb', 1000, 5000, '2024-01-01')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO ingested_files (file_path, mtime_ms, size, ingested_at) VALUES ('/path/to/conv.jsonl', 2000, 3000, '2024-01-01')",
            [],
        ).unwrap();

        // Run the purge
        let purged = purge_cursor_data(&conn);
        assert!(purged > 0, "Should have purged some rows");

        // Assert: zero cursor conversations
        let cursor_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM conversations WHERE agent = 'cursor'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cursor_count, 0, "All cursor conversations should be deleted");

        // Assert: cursor child records gone
        let cursor_msgs: i64 = conn.query_row(
            "SELECT COUNT(*) FROM messages WHERE conversation_id = 'cur1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cursor_msgs, 0);

        let cursor_tcs: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tool_calls WHERE conversation_id = 'cur1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cursor_tcs, 0);

        let cursor_tu: i64 = conn.query_row(
            "SELECT COUNT(*) FROM token_usage WHERE conversation_id = 'cur1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cursor_tu, 0);

        let cursor_plans: i64 = conn.query_row(
            "SELECT COUNT(*) FROM plans WHERE conversation_id = 'cur1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cursor_plans, 0);

        let cursor_steps: i64 = conn.query_row(
            "SELECT COUNT(*) FROM plan_steps WHERE plan_id = 'cur_p1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cursor_steps, 0);

        let cursor_ce: i64 = conn.query_row(
            "SELECT COUNT(*) FROM compaction_events WHERE conversation_id = 'cur1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cursor_ce, 0);

        // Assert: .vscdb ingested file gone
        let vscdb_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM ingested_files WHERE file_path LIKE '%.vscdb'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(vscdb_count, 0);

        // Assert: Claude Code conversation and ALL its child records still intact
        let cc_conv: i64 = conn.query_row(
            "SELECT COUNT(*) FROM conversations WHERE id = 'cc1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cc_conv, 1, "Claude Code conversation should be untouched");

        let cc_msgs: i64 = conn.query_row(
            "SELECT COUNT(*) FROM messages WHERE conversation_id = 'cc1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cc_msgs, 2);

        let cc_tcs: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tool_calls WHERE conversation_id = 'cc1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cc_tcs, 1);

        let cc_tu: i64 = conn.query_row(
            "SELECT COUNT(*) FROM token_usage WHERE conversation_id = 'cc1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cc_tu, 1);

        let cc_plans: i64 = conn.query_row(
            "SELECT COUNT(*) FROM plans WHERE conversation_id = 'cc1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cc_plans, 1);

        let cc_steps: i64 = conn.query_row(
            "SELECT COUNT(*) FROM plan_steps WHERE plan_id = 'cc_p1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cc_steps, 1);

        let cc_ce: i64 = conn.query_row(
            "SELECT COUNT(*) FROM compaction_events WHERE conversation_id = 'cc1'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(cc_ce, 1);

        // Assert: .jsonl ingested file still intact
        let jsonl_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM ingested_files WHERE file_path LIKE '%.jsonl'", [], |row| row.get(0)
        ).unwrap();
        assert_eq!(jsonl_count, 1);

        // Second call returns 0 (no cursor data left)
        let purged2 = purge_cursor_data(&conn);
        assert_eq!(purged2, 0, "No cursor data left to purge");
    }

    #[test]
    fn stale_links_cleared_once() {
        let conn = create_test_db();
        let cleared1 = clear_stale_subagent_links(&conn);
        let cleared2 = clear_stale_subagent_links(&conn);
        // Second run should return 0 (already applied)
        assert_eq!(cleared2, 0);
        // First run returns 0 too since no conversations have parent_conversation_id set
        assert_eq!(cleared1, 0);
    }

    #[test]
    fn repairs_links_and_plans_once() {
        let conn = create_test_db();
        clear_stale_subagent_links(&conn); // makes migrations_applied
        conn.execute_batch(
            r##"INSERT INTO conversations (id, agent, created_at, updated_at, parent_conversation_id) VALUES
                 ('a','claude-code','1','1',NULL), ('b','claude-code','1','1',NULL), ('sub','claude-code','1','1','b');
             INSERT INTO messages (id, conversation_id, role, created_at) VALUES ('ma','a','assistant','1'), ('mb','b','assistant','1');
             INSERT INTO tool_calls (id, message_id, conversation_id, name, created_at, subagent_conversation_id, subagent_summary) VALUES
                 ('wrong','ma','a','Agent','1','sub','{"matchConfidence":"low"}'), ('right','mb','b','Agent','1','sub','{"matchConfidence":"low"}');
             INSERT INTO subagent_fts (content, tool_call_id, kind) VALUES ('x','wrong','subagent'), ('x','right','subagent');
             INSERT INTO tool_calls (id, message_id, conversation_id, name, input, created_at) VALUES
                 ('plan','ma','a','ExitPlanMode','{"plan":"# P\n1. one\n2. two\n\n1. three"}','1');
             INSERT INTO plans (id, conversation_id, source_message_id, title, total_steps, created_at) VALUES ('p','a','ma','P',3,'1');
             INSERT INTO plan_steps (id, plan_id, step_number, content, created_at) VALUES ('s1','p',1,'one','1'), ('s2','p',2,'two','1');"##,
        )
        .unwrap();
        assert_eq!(repair_links_and_plans(&conn).unwrap(), 2);
        assert_eq!(repair_links_and_plans(&conn).unwrap(), 0);
        let one = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
        assert_eq!(one("SELECT group_concat(id) FROM tool_calls WHERE subagent_conversation_id IS NOT NULL"), "right");
        assert_eq!(one("SELECT group_concat(tool_call_id) FROM subagent_fts"), "right");
        assert_eq!(one("SELECT group_concat(content) FROM (SELECT content FROM plan_steps ORDER BY step_number)"), "one,two,three");
    }
}
