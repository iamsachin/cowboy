pub mod types;
pub mod id_generator;
pub mod title_utils;
pub mod compaction_utils;
pub mod file_discovery;
pub mod claude_code_parser;
pub mod normalizer;
pub mod plan_extractor;
pub mod subagent_linker;
pub mod subagent_summarizer;
pub mod snapshot;
pub mod migration;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::{extract::State, routing::{get, post}, Json, Router};
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tokio_rusqlite::rusqlite;

use crate::server::AppState;
use crate::settings::log_folders;
use crate::websocket::broadcast_event;

use self::claude_code_parser::parse_jsonl_file;
use self::file_discovery::discover_jsonl_files;
use self::id_generator::generate_id;
use self::migration::run_data_quality_migration;
use self::normalizer::normalize_conversation;
use self::plan_extractor::{extract_plans_from_tool_calls, infer_step_completion, CompletionContext, LaterMessage, ToolCallRef};
use self::snapshot::{snapshot_conversation, track_changes};
use self::subagent_linker::{link_subagents, ToolCallInfo};
use self::subagent_summarizer::summarize_subagent;
use self::types::{
    DiscoveredFile, IngestionLastRun, IngestionProgress, IngestionStats, IngestionStatus, MessageRecord, NormalizedData,
    ToolCallRecord,
};

// ── Shared ingestion status ─────────────────────────────────────────────

pub type SharedStatus = Arc<Mutex<IngestionStatus>>;

pub fn new_shared_status() -> SharedStatus {
    Arc::new(Mutex::new(IngestionStatus {
        running: false,
        progress: None,
        last_run: None,
        error: None,
    }))
}

// ── HTTP routes ─────────────────────────────────────────────────────────

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/ingest", post(post_ingest))
        .route("/api/ingest/status", get(get_ingest_status))
}

async fn post_ingest(
    State(state): State<AppState>,
) -> Json<Value> {
    let status = state.ingestion_status.clone();
    {
        let s = status.lock().await;
        if s.running {
            return Json(json!({"error": "Ingestion already in progress"}));
        }
    }

    {
        let mut s = status.lock().await;
        s.running = true;
        s.error = None;
    }

    let status_clone = status.clone();
    tokio::spawn(async move {
        if let Err(e) = run_ingestion(&state, status_clone.clone()).await {
            eprintln!("Ingestion error: {}", e);
            let mut s = status_clone.lock().await;
            s.error = Some(e.to_string());
            s.running = false;
        }
    });

    Json(json!({"message": "Ingestion started"}))
}

async fn get_ingest_status(State(state): State<AppState>) -> Json<IngestionStatus> {
    let s = state.ingestion_status.lock().await;
    Json(s.clone())
}

// ── Auto-ingest on startup ──────────────────────────────────────────────

/// Spawn auto-ingest after a brief delay to let the server bind.
pub fn spawn_auto_ingest(state: AppState) {
    let status = state.ingestion_status.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        if let Err(e) = run_ingestion(&state, status).await {
            eprintln!("Auto-ingest error: {}", e);
        }
    });
}

// ── Orchestrator ────────────────────────────────────────────────────────

pub async fn run_ingestion(
    state: &AppState,
    status: SharedStatus,
) -> Result<IngestionStats, Box<dyn std::error::Error + Send + Sync>> {
    // One at a time: an older read that finishes last would overwrite newer data
    static RUNNING: Mutex<()> = Mutex::const_new(());
    let _running = RUNNING.lock().await;
    let start_time = std::time::Instant::now();

    {
        let mut s = status.lock().await;
        s.running = true;
        s.error = None;
        s.progress = Some(IngestionProgress {
            files_processed: 0,
            total_files: 0,
        });
    }

    let mut stats = IngestionStats {
        files_scanned: 0,
        files_skipped: 0,
        conversations_found: 0,
        messages_parsed: 0,
        tool_calls_extracted: 0,
        tokens_recorded: 0,
        skipped_lines: 0,
        duration: 0.0,
    };

    // Run data quality migration (non-fatal)
    let migration_result = state
        .db
        .call(|conn| {
            Ok::<_, tokio_rusqlite::Error>(run_data_quality_migration(conn))
        })
        .await;

    match migration_result {
        Ok(result) => {
            if result.cursor_data_purged > 0
                || result.titles_fixed > 0
                || result.models_fixed > 0
                || result.links_and_plans_repaired > 0
                || result.stale_links_cleared > 0
                || result.subagent_fts_backfilled > 0
            {
                println!("Data quality migration: {:?}", result);
            }
        }
        Err(e) => eprintln!("Data quality migration failed (non-fatal): {}", e),
    }

    let mut total_events: usize = 0;

    // ── Claude Code ingestion ───────────────────────────────────────────
    let (folders, enabled) = state.db.call(|conn| Ok::<_, tokio_rusqlite::Error>(log_folders(conn))).await?;
    let mut files = vec![];
    let mut ids_by_folder = vec![];
    for folder in folders.into_iter().filter(|_| enabled) {
        let found = discover_jsonl_files(Some(&folder)).await;
        ids_by_folder.push((folder, found.iter().map(|f| generate_id(&["claude-code", &f.session_id])).collect()));
        files.extend(found);
    }
    stats.files_scanned = files.len();

    {
        let mut s = status.lock().await;
        if let Some(ref mut p) = s.progress {
            p.total_files = files.len();
        }
    }

    let mut changed = HashSet::new();
    for file in &files {
        let skipped = stats.files_skipped;
        let result = process_claude_code_file(state, file, &mut stats).await;
        if stats.files_skipped == skipped {
            changed.insert(generate_id(&["claude-code", &file.session_id]));
        }
        match result {
            Ok(events) => {
                // Emit events immediately per-file for lower latency
                for event in &events {
                    if let Some(event_type) = event.get("type").and_then(|t| t.as_str()) {
                        broadcast_event(state, event_type, Some(event.clone()));
                    }
                }
                total_events += events.len();
            }
            Err(e) => eprintln!("Error processing {}: {}", file.file_path, e),
        }

        let mut s = status.lock().await;
        if let Some(ref mut p) = s.progress {
            p.files_processed += 1;
        }
    }

    // ── Subagent linking ────────────────────────────────────────────────
    if let Err(e) = link_subagents_post_processing(state, &files, changed).await {
        eprintln!("Subagent linking error (non-fatal): {}", e);
    }

    match state.db.call(move |conn| crate::accounts::assign(conn, &ids_by_folder)).await {
        Ok(true) => broadcast_event(state, "system:full-refresh", None),
        Ok(false) => {}
        Err(e) => eprintln!("Finding the accounts failed (non-fatal): {}", e),
    }

    stats.duration = start_time.elapsed().as_secs_f64() * 1000.0;

    // Update status
    {
        let mut s = status.lock().await;
        s.running = false;
        s.progress = None;
        s.error = None;
        s.last_run = Some(IngestionLastRun {
            completed_at: chrono::Utc::now().to_rfc3339(),
            stats: stats.clone(),
        });
    }

    println!(
        "Ingestion complete: {} files, {} conversations, {} events, {:.0}ms",
        stats.files_scanned, stats.conversations_found, total_events, stats.duration
    );

    Ok(stats)
}

// ── Periodic stale conversation cleanup ────────────────────────────────

/// Spawns a background task that marks active conversations as completed
/// if they haven't been updated in 5 minutes. Runs every 60 seconds,
/// decoupled from the ingestion trigger so stale indicators clear promptly.
pub fn spawn_stale_conversation_timer(state: AppState) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            interval.tick().await;
            let result = state
                .db
                .call(|conn| {
                    let five_min_ago = chrono::Utc::now()
                        .checked_sub_signed(chrono::Duration::minutes(5))
                        .unwrap()
                        .to_rfc3339();
                    let updated = conn.execute(
                        "UPDATE conversations SET status = 'completed' WHERE status = 'active' AND updated_at <= ?1",
                        rusqlite::params![five_min_ago],
                    )?;
                    Ok::<_, tokio_rusqlite::Error>(updated)
                })
                .await;
            if let Ok(count) = result {
                if count > 0 {
                    println!("Marked {} stale conversation(s) as completed", count);
                    // Broadcast a refresh so the UI updates active indicators
                    crate::websocket::broadcast_event(&state, "system:full-refresh", None);
                }
            }
        }
    });
}

// ── Process a single Claude Code JSONL file ─────────────────────────────

async fn process_claude_code_file(
    state: &AppState,
    file: &DiscoveredFile,
    stats: &mut IngestionStats,
) -> Result<Vec<Value>, Box<dyn std::error::Error + Send + Sync>> {
    // Check mtime/size against cache
    let file_meta = tokio::fs::metadata(&file.file_path).await?;
    let mtime_ms = file_meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let file_size = file_meta.len() as i64;

    let file_path_clone = file.file_path.clone();
    let unchanged = state
        .db
        .call(move |conn| {
            Ok::<_, tokio_rusqlite::Error>(
                conn.query_row(
                    "SELECT 1 FROM ingested_files WHERE file_path = ?1 AND mtime_ms = ?2 AND size = ?3",
                    rusqlite::params![file_path_clone, mtime_ms, file_size],
                    |_| Ok(()),
                )
                .is_ok(),
            )
        })
        .await?;
    if unchanged {
        stats.files_skipped += 1;
        return Ok(vec![]);
    }

    let parse_result = parse_jsonl_file(&file.file_path).await?;
    stats.skipped_lines += parse_result.skipped_lines;

    let normalized = normalize_conversation(
        &parse_result,
        &file.project,
        if file.is_subagent {
            Some(file.session_id.as_str())
        } else {
            None
        },
    );

    let normalized = match normalized {
        Some(n) => n,
        None => return Ok(vec![]),
    };

    // Insert into DB and track changes
    let norm_clone = normalized.clone();
    let events = state
        .db
        .call(move |conn| {
            let snap = snapshot_conversation(conn, &norm_clone.conversation.id);
            let conv_id = norm_clone.conversation.id.clone();

            let tx = conn.transaction()?;
            insert_conversation_data(&tx, &norm_clone)?;
            let conv = &norm_clone.conversation;
            insert_extracted_plans_sql(&tx, &conv.id, conv.title.as_deref(), &conv.created_at, &norm_clone.messages, &norm_clone.tool_calls)?;
            delete_superseded_messages(&tx, &norm_clone)?;
            tx.commit()?;

            let events = track_changes(conn, &conv_id, &norm_clone, &snap);
            Ok::<_, tokio_rusqlite::Error>(events)
        })
        .await?;

    // Record file as ingested so it is skipped until it changes
    let file_path_clone = file.file_path.clone();
    let now = chrono::Utc::now().to_rfc3339();
    state
        .db
        .call(move |conn| {
            conn.execute(
                "INSERT INTO ingested_files (file_path, mtime_ms, size, ingested_at) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT(file_path) DO UPDATE SET mtime_ms = ?2, size = ?3, ingested_at = ?4",
                rusqlite::params![file_path_clone, mtime_ms, file_size, now],
            )?;
            Ok::<_, tokio_rusqlite::Error>(())
        })
        .await?;

    stats.conversations_found += 1;
    stats.messages_parsed += normalized.messages.len();
    stats.tool_calls_extracted += normalized.tool_calls.len();
    stats.tokens_recorded += normalized.token_usage.len();

    Ok(events)
}

// ── Subagent linking post-processing ────────────────────────────────────

async fn link_subagents_post_processing(
    state: &AppState,
    files: &[DiscoveredFile],
    changed: HashSet<String>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let subagent_files: Vec<&DiscoveredFile> = files.iter().filter(|f| f.is_subagent).collect();
    if subagent_files.is_empty() {
        return Ok(());
    }

    // Phase A: Filesystem-based parent linking
    let subagent_data: Vec<(String, Option<String>)> = subagent_files
        .iter()
        .filter_map(|sf| {
            sf.parent_session_id.as_ref().map(|parent_sid| {
                (sf.session_id.clone(), Some(parent_sid.clone()))
            })
        })
        .collect();

    if !subagent_data.is_empty() {
        let data = subagent_data.clone();
        state
            .db
            .call(move |conn| {
                let tx = conn.transaction()?;
                for (sub_sid, parent_sid_opt) in &data {
                    if let Some(parent_sid) = parent_sid_opt {
                        let sub_conv_id = generate_id(&["claude-code", sub_sid]);
                        let parent_conv_id = generate_id(&["claude-code", parent_sid]);

                        // Verify both exist
                        let parent_exists: bool = tx
                            .query_row(
                                "SELECT 1 FROM conversations WHERE id = ?1",
                                rusqlite::params![parent_conv_id],
                                |_| Ok(true),
                            )
                            .unwrap_or(false);
                        let sub_exists: bool = tx
                            .query_row(
                                "SELECT 1 FROM conversations WHERE id = ?1",
                                rusqlite::params![sub_conv_id],
                                |_| Ok(true),
                            )
                            .unwrap_or(false);

                        if parent_exists && sub_exists {
                            tx.execute(
                                "UPDATE conversations SET parent_conversation_id = ?1 WHERE id = ?2",
                                rusqlite::params![parent_conv_id, sub_conv_id],
                            )?;
                        }
                    }
                }
                tx.commit()?;
                Ok::<_, tokio_rusqlite::Error>(())
            })
            .await?;
    }

    // Phase B: Tool-call matching for summaries
    let mut files_by_project: HashMap<String, Vec<DiscoveredFile>> = HashMap::new();
    for f in files {
        files_by_project
            .entry(f.project_dir.clone())
            .or_default()
            .push(f.clone());
    }

    let changed = Arc::new(changed);
    for parent_files in files_by_project.values() {
        let project_files = parent_files;
        let proj_subagent_files: Vec<DiscoveredFile> = project_files
            .iter()
            .filter(|f| f.is_subagent)
            .cloned()
            .collect();

        if proj_subagent_files.is_empty() {
            continue;
        }

        // Get tool calls and conversation IDs from DB
        let parent_files_clone = parent_files.clone();
        let sub_files_clone = proj_subagent_files.clone();
        let changed = changed.clone();

        let links = state
            .db
            .call(move |conn| {
                let get_conv_id = |session_id: &str| -> Option<String> {
                    let conv_id = generate_id(&["claude-code", session_id]);
                    conn.query_row(
                        "SELECT id FROM conversations WHERE id = ?1",
                        rusqlite::params![conv_id],
                        |row| row.get::<_, String>(0),
                    )
                    .ok()
                };

                let get_tool_calls_fn = |conv_id: &str| -> Vec<ToolCallInfo> {
                    let mut stmt = conn
                        .prepare(
                            "SELECT id, name, input, output, created_at FROM tool_calls WHERE conversation_id = ?1 AND name IN ('Task', 'Agent')",
                        )
                        .unwrap();
                    stmt.query_map(rusqlite::params![conv_id], |row| {
                        let input_str: Option<String> = row.get(2)?;
                        let input: Value = input_str
                            .and_then(|s| serde_json::from_str(&s).ok())
                            .unwrap_or(Value::Null);
                        let output_str: Option<String> = row.get(3)?;
                        Ok(ToolCallInfo {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            input,
                            output: output_str,
                            created_at: row.get(4)?,
                        })
                    })
                    .unwrap()
                    .filter_map(|r| r.ok())
                    .collect()
                };

                let get_first_msg = |conv_id: &str| -> Option<String> {
                    conn.query_row(
                        "SELECT content FROM messages WHERE conversation_id = ?1 AND role = 'user' ORDER BY created_at LIMIT 1",
                        rusqlite::params![conv_id],
                        |row| row.get(0),
                    )
                    .ok()
                    .flatten()
                };

                let mut links = link_subagents(
                    &parent_files_clone,
                    &sub_files_clone,
                    &get_tool_calls_fn,
                    &get_conv_id,
                    Some(&get_first_msg),
                );
                // What is stored already and cannot have changed needs no second read of its log
                let mut stored = conn.prepare(
                    "SELECT 1 FROM tool_calls WHERE id = ?1 AND subagent_conversation_id = ?2
                         AND json_extract(subagent_summary, '$.matchConfidence') = ?3",
                )?;
                let mut fresh = Vec::new();
                for link in links.drain(..) {
                    if changed.contains(&link.subagent_conversation_id)
                        || !stored.exists([&link.tool_call_id, &link.subagent_conversation_id, link.match_confidence.as_str()])?
                    {
                        fresh.push(link);
                    }
                }
                let links = fresh;

                Ok::<_, tokio_rusqlite::Error>(links)
            })
            .await?;

        // IMPR-7: Mark all Task/Agent tool_calls in every parent conversation of this
        // project as link-attempted. This runs unconditionally after link_subagents(),
        // regardless of whether any matches were found -- an empty `links` vector means
        // "linker ran and found nothing", which is exactly the state the frontend needs
        // to distinguish from "linker has not run yet" (flag = 0).
        let parent_session_ids: Vec<String> = parent_files
            .iter()
            .map(|f| f.session_id.clone())
            .collect();
        state
            .db
            .call(move |conn| {
                let tx = conn.transaction()?;
                for sid in &parent_session_ids {
                    let parent_conv_id = generate_id(&["claude-code", sid]);
                    tx.execute(
                        "UPDATE tool_calls SET subagent_link_attempted = 1 \
                         WHERE conversation_id = ?1 AND name IN ('Task', 'Agent')",
                        rusqlite::params![parent_conv_id],
                    )?;
                }
                tx.commit()?;
                Ok::<_, tokio_rusqlite::Error>(())
            })
            .await?;

        if !links.is_empty() {
            // Update tool_calls with subagent references
            let links_for_update = links.clone();
            state
                .db
                .call(move |conn| {
                    let tx = conn.transaction()?;
                    for link in &links_for_update {
                        // An earlier guess may have given this sub-agent to another call
                        tx.execute(
                            "DELETE FROM subagent_fts WHERE tool_call_id IN (SELECT id FROM tool_calls
                                 WHERE subagent_conversation_id = ?1 AND id != ?2 AND json_extract(subagent_summary, '$.matchConfidence') != 'high')",
                            rusqlite::params![link.subagent_conversation_id, link.tool_call_id],
                        )?;
                        tx.execute(
                            "UPDATE tool_calls SET subagent_conversation_id = NULL, subagent_summary = NULL
                                 WHERE subagent_conversation_id = ?1 AND id != ?2 AND json_extract(subagent_summary, '$.matchConfidence') != 'high'",
                            rusqlite::params![link.subagent_conversation_id, link.tool_call_id],
                        )?;
                        tx.execute(
                            "UPDATE tool_calls SET subagent_conversation_id = ?1 WHERE id = ?2",
                            rusqlite::params![link.subagent_conversation_id, link.tool_call_id],
                        )?;
                    }
                    tx.commit()?;
                    Ok::<_, tokio_rusqlite::Error>(())
                })
                .await?;

            // Compute summaries
            for link in &links {
                let sub_file = proj_subagent_files.iter().find(|f| {
                    let conv_id = generate_id(&["claude-code", &f.session_id]);
                    conv_id == link.subagent_conversation_id
                });

                if let Some(sf) = sub_file {
                    match parse_jsonl_file(&sf.file_path).await {
                        Ok(pr) => {
                            let summary = summarize_subagent(&pr);
                            let summary_json = json!({
                                "toolBreakdown": summary.tool_breakdown,
                                "filesTouched": summary.files_touched,
                                "totalToolCalls": summary.total_tool_calls,
                                "status": summary.status.as_str(),
                                "durationMs": summary.duration_ms,
                                "inputTokens": summary.input_tokens,
                                "outputTokens": summary.output_tokens,
                                "lastError": summary.last_error,
                                "matchConfidence": link.match_confidence.as_str(),
                            });

                            // Load the tool_call's original input JSON so we can index
                            // description / prompt-first-line into subagent_fts alongside
                            // the lastError / files / tool_breakdown fields from the
                            // summary struct. Missing input is fine -- the helper skips
                            // empty parts.
                            let tc_id_for_input = link.tool_call_id.clone();
                            let tool_input_str: Option<String> = state
                                .db
                                .call(move |conn| {
                                    Ok::<_, tokio_rusqlite::Error>(
                                        conn.query_row(
                                            "SELECT input FROM tool_calls WHERE id = ?1",
                                            rusqlite::params![tc_id_for_input],
                                            |row| row.get::<_, Option<String>>(0),
                                        )
                                        .ok()
                                        .flatten(),
                                    )
                                })
                                .await
                                .ok()
                                .flatten();
                            let tool_input_value: serde_json::Value = tool_input_str
                                .as_deref()
                                .and_then(|s| serde_json::from_str(s).ok())
                                .unwrap_or(serde_json::Value::Null);
                            let fts_text = build_subagent_fts_text(&tool_input_value, &summary);

                            let tc_id = link.tool_call_id.clone();
                            let tc_id_fts = link.tool_call_id.clone();
                            let summary_str = summary_json.to_string();
                            let parent_conv_id = link.parent_conversation_id.clone();
                            let tool_call_id_for_event = link.tool_call_id.clone();
                            let update_result = state
                                .db
                                .call(move |conn| {
                                    // Transactional: summary column and FTS row commit
                                    // together, or neither -- prevents drift on crash.
                                    let tx = conn.transaction()?;
                                    tx.execute(
                                        "UPDATE tool_calls SET subagent_summary = ?1 WHERE id = ?2",
                                        rusqlite::params![summary_str, tc_id],
                                    )?;
                                    // Replace existing FTS row (FTS5 has no native UPSERT
                                    // on a non-rowid key; delete+insert keyed by
                                    // tool_call_id is the documented idiom).
                                    tx.execute(
                                        "DELETE FROM subagent_fts WHERE tool_call_id = ?1",
                                        rusqlite::params![tc_id_fts],
                                    )?;
                                    if !fts_text.is_empty() {
                                        tx.execute(
                                            "INSERT INTO subagent_fts (content, tool_call_id, kind) VALUES (?1, ?2, 'subagent')",
                                            rusqlite::params![fts_text, tc_id_fts],
                                        )?;
                                    }
                                    tx.commit()?;
                                    Ok::<_, tokio_rusqlite::Error>(())
                                })
                                .await;
                            match update_result {
                                Ok(_) => {
                                    broadcast_event(
                                        state,
                                        "tool_call:changed",
                                        Some(json!({
                                            "conversationId": parent_conv_id,
                                            "toolCallId": tool_call_id_for_event,
                                        })),
                                    );
                                }
                                Err(e) => {
                                    eprintln!(
                                        "Error updating subagent_summary for {}: {}",
                                        tool_call_id_for_event, e
                                    );
                                }
                            }
                        }
                        Err(e) => {
                            eprintln!(
                                "Error computing subagent summary for {}: {}",
                                sf.file_path, e
                            );
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

// ── is_conversation_ongoing ─────────────────────────────────────────────

fn is_conversation_ongoing(normalized: &NormalizedData) -> bool {
    let msgs = &normalized.messages;
    if msgs.is_empty() {
        return false;
    }

    let mut sorted = msgs.clone();
    sorted.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    let last_msg = &sorted[0];

    if last_msg.role == "assistant" {
        let has_tool_calls = normalized
            .tool_calls
            .iter()
            .any(|tc| tc.message_id == last_msg.id);
        return has_tool_calls;
    }

    // Last message is from user -- check if tool results are still flowing
    let last_assistant = sorted.iter().find(|m| m.role == "assistant");
    let last_assistant = match last_assistant {
        Some(a) => a,
        None => return false,
    };

    let tool_calls_after = normalized
        .tool_calls
        .iter()
        .filter(|tc| tc.created_at >= last_assistant.created_at)
        .count();

    tool_calls_after > 0
        && normalized
            .tool_calls
            .iter()
            .any(|tc| tc.message_id == last_assistant.id)
}

// ── DB insert helpers ───────────────────────────────────────────────────

fn insert_conversation_data(
    tx: &rusqlite::Transaction,
    normalized: &NormalizedData,
) -> Result<(), rusqlite::Error> {
    let conv = &normalized.conversation;
    let status_str = if is_conversation_ongoing(normalized) {
        "active"
    } else {
        "completed"
    };

    // A project that gets its right name stays hidden
    tx.execute(
        "INSERT OR IGNORE INTO hidden_projects SELECT ?2 FROM conversations
         WHERE id = ?1 AND project != ?2 AND project IN (SELECT project FROM hidden_projects)",
        rusqlite::params![conv.id, conv.project],
    )?;
    tx.execute(
        "INSERT INTO conversations (id, agent, project, title, created_at, updated_at, model, status, account) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?10) \
         ON CONFLICT(id) DO UPDATE SET project = ?3, updated_at = ?6, status = ?8, account = COALESCE(?10, account), \
         title = CASE WHEN ?9 OR conversations.title IS NULL THEN ?4 ELSE conversations.title END",
        rusqlite::params![
            conv.id,
            conv.agent,
            conv.project,
            conv.title,
            conv.created_at,
            conv.updated_at,
            conv.model,
            status_str,
            conv.title_from_log,
            conv.account,
        ],
    )?;

    for msg in &normalized.messages {
        tx.execute(
            "INSERT INTO messages (id, conversation_id, role, content, thinking, created_at, model, typed) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
             ON CONFLICT(id) DO UPDATE SET content = excluded.content, thinking = excluded.thinking, typed = excluded.typed \
             WHERE content IS NOT excluded.content OR thinking IS NOT excluded.thinking OR typed != excluded.typed",
            rusqlite::params![
                msg.id,
                msg.conversation_id,
                msg.role,
                msg.content,
                msg.thinking,
                msg.created_at,
                msg.model,
                msg.typed,
            ],
        )?;
    }

    for tc in &normalized.tool_calls {
        let input_str = serde_json::to_string(&tc.input).unwrap_or_default();
        tx.execute(
            "INSERT INTO tool_calls (id, message_id, conversation_id, name, input, output, status, duration, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
             ON CONFLICT(id) DO UPDATE SET \
               message_id = excluded.message_id, \
               output = COALESCE(excluded.output, tool_calls.output), \
               status = COALESCE(excluded.status, tool_calls.status), \
               duration = COALESCE(excluded.duration, tool_calls.duration) \
             WHERE message_id IS NOT excluded.message_id \
               OR (excluded.output IS NOT NULL AND output IS NOT excluded.output) \
               OR (excluded.status IS NOT NULL AND status IS NOT excluded.status)",
            rusqlite::params![
                tc.id,
                tc.message_id,
                tc.conversation_id,
                tc.name,
                input_str,
                tc.output,
                tc.status,
                tc.duration.map(|d| d as i64),
                tc.created_at,
            ],
        )?;
    }

    for tu in &normalized.token_usage {
        tx.execute(
            // Resumed sessions copy earlier messages into a new file. The unique index on the usage
            // itself (see db.rs) keeps those with the conversation that logged them first.
            "INSERT INTO token_usage (id, conversation_id, message_id, model, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens, created_at, cache_creation_1h_tokens) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
             ON CONFLICT DO UPDATE SET \
               cache_creation_1h_tokens = excluded.cache_creation_1h_tokens, \
               message_id = CASE WHEN conversation_id = excluded.conversation_id THEN excluded.message_id ELSE message_id END \
             WHERE cache_creation_1h_tokens IS NOT excluded.cache_creation_1h_tokens \
               OR (conversation_id = excluded.conversation_id AND message_id IS NOT excluded.message_id)",
            rusqlite::params![
                tu.id,
                tu.conversation_id,
                tu.message_id,
                tu.model,
                tu.input_tokens,
                tu.output_tokens,
                tu.cache_read_tokens,
                tu.cache_creation_tokens,
                tu.created_at,
                tu.cache_creation_1h_tokens,
            ],
        )?;
        // A message read while it was being written had only its first numbers
        tx.execute(
            "UPDATE OR IGNORE token_usage SET input_tokens = ?2, output_tokens = ?3, cache_read_tokens = ?4, cache_creation_tokens = ?5 \
             WHERE id = ?1 AND (input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens) IS NOT (?2, ?3, ?4, ?5)",
            rusqlite::params![tu.id, tu.input_tokens, tu.output_tokens, tu.cache_read_tokens, tu.cache_creation_tokens],
        )?;
    }

    for ce in &normalized.compaction_events {
        tx.execute(
            "INSERT INTO compaction_events (id, conversation_id, timestamp, summary, tokens_before, tokens_after, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT(id) DO UPDATE SET timestamp = excluded.timestamp, tokens_before = excluded.tokens_before, tokens_after = excluded.tokens_after",
            rusqlite::params![
                ce.id,
                ce.conversation_id,
                ce.timestamp,
                ce.summary,
                ce.tokens_before,
                ce.tokens_after,
                ce.created_at,
            ],
        )?;
    }

    Ok(())
}

/// Remove rows older versions stored for later parts of a message. Everything that
/// referenced them was repointed to the merged message in the same transaction.
fn delete_superseded_messages(
    tx: &rusqlite::Transaction,
    normalized: &NormalizedData,
) -> Result<(), rusqlite::Error> {
    let mut stmt = tx.prepare("DELETE FROM messages WHERE id = ?1")?;
    for id in &normalized.superseded_message_ids {
        stmt.execute([id])?;
    }
    Ok(())
}

// ── Subagent FTS text projection ────────────────────────────────────────

/// Build the FTS text projection for a sub-agent tool_call.
///
/// Concatenates (in order, space-separated, lower-cased):
///   1. tool_call_input.description if present, else first non-empty line of tool_call_input.prompt
///   2. summary.last_error if Some
///   3. every filename in summary.files_touched
///   4. every tool name in summary.tool_breakdown keys
///
/// Empty/missing values are skipped. All content is lower-cased so the Porter tokenizer
/// operates on consistent input (FTS5 with porter+unicode61 is already case-folding, but
/// lower-casing here keeps the stored content normalized for any future consumers).
fn build_subagent_fts_text(
    tool_call_input: &serde_json::Value,
    summary: &crate::ingestion::subagent_summarizer::SubagentSummary,
) -> String {
    let mut parts: Vec<String> = Vec::new();

    if let Some(desc) = tool_call_input.get("description").and_then(|v| v.as_str()) {
        let d = desc.trim();
        if !d.is_empty() {
            parts.push(d.to_lowercase());
        }
    } else if let Some(prompt) = tool_call_input.get("prompt").and_then(|v| v.as_str()) {
        if let Some(first_line) = prompt.lines().find(|l| !l.trim().is_empty()) {
            parts.push(first_line.trim().to_lowercase());
        }
    }

    if let Some(err) = &summary.last_error {
        let e = err.trim();
        if !e.is_empty() {
            parts.push(e.to_lowercase());
        }
    }

    for f in &summary.files_touched {
        let f = f.trim();
        if !f.is_empty() {
            parts.push(f.to_lowercase());
        }
    }

    for tool_name in summary.tool_breakdown.keys() {
        let t = tool_name.trim();
        if !t.is_empty() {
            parts.push(t.to_lowercase());
        }
    }

    parts.join(" ")
}

/// Extract plans from assistant messages and insert into plans/plan_steps tables.
fn insert_extracted_plans_sql(
    tx: &rusqlite::Connection,
    conversation_id: &str,
    title: Option<&str>,
    created_at: &str,
    messages: &[MessageRecord],
    tool_calls: &[ToolCallRecord],
) -> Result<(), rusqlite::Error> {
    // Delete existing plans for this conversation
    let existing_plan_ids: Vec<String> = {
        let mut stmt = tx.prepare(
            "SELECT id FROM plans WHERE conversation_id = ?1",
        )?;
        let rows: Vec<String> = stmt.query_map(rusqlite::params![conversation_id], |row| {
            row.get::<_, String>(0)
        })?
        .filter_map(|r| r.ok())
        .collect();
        rows
    };

    for plan_id in &existing_plan_ids {
        tx.execute(
            "DELETE FROM plan_steps WHERE plan_id = ?1",
            rusqlite::params![plan_id],
        )?;
    }
    if !existing_plan_ids.is_empty() {
        tx.execute(
            "DELETE FROM plans WHERE conversation_id = ?1",
            rusqlite::params![conversation_id],
        )?;
    }

    // Extract plans from ExitPlanMode tool calls only
    let extracted = extract_plans_from_tool_calls(tool_calls, title);

    for plan in &extracted {
        // Find the source message's created_at for completion context
        let source_msg = messages.iter().find(|m| m.id == plan.source_message_id);
        let source_created_at = source_msg.map(|m| m.created_at.as_str()).unwrap_or("");

        // Build completion context from messages after the plan source
        let later_messages: Vec<LaterMessage> = messages
            .iter()
            .filter(|m| m.created_at.as_str() > source_created_at)
            .map(|m| LaterMessage {
                role: m.role.clone(),
                content: m.content.clone(),
            })
            .collect();
        let tool_call_refs: Vec<ToolCallRef> = tool_calls
            .iter()
            .map(|tc| ToolCallRef {
                name: tc.name.clone(),
                input: tc.input.clone(),
                status: tc.status.clone(),
            })
            .collect();
        let context = CompletionContext {
            later_messages,
            tool_calls: tool_call_refs,
        };

        let steps_with_status: Vec<_> = plan
            .steps
            .iter()
            .map(|s| {
                let status = infer_step_completion(s, &context);
                (s, status)
            })
            .collect();

        let completed_count = steps_with_status
            .iter()
            .filter(|(_, s)| *s == "complete")
            .count();
        let plan_status = if completed_count == plan.steps.len() {
            "complete"
        } else if completed_count == 0 {
            if steps_with_status.iter().any(|(_, s)| *s == "incomplete") {
                "not-started"
            } else {
                "unknown"
            }
        } else {
            "partial"
        };

        let plan_id = generate_id(&[
            conversation_id,
            "plan",
            &plan.source_message_id,
            &plan.title,
        ]);

        let plan_created_at = source_msg.map(|m| m.created_at.as_str()).unwrap_or(created_at);

        tx.execute(
            "INSERT OR IGNORE INTO plans (id, conversation_id, source_message_id, title, total_steps, completed_steps, status, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                plan_id,
                conversation_id,
                plan.source_message_id,
                plan.title,
                plan.steps.len() as i64,
                completed_count as i64,
                plan_status,
                plan_created_at,
            ],
        )?;

        for (step, status) in &steps_with_status {
            let step_id = generate_id(&[&plan_id, &step.step_number.to_string()]);
            tx.execute(
                "INSERT OR IGNORE INTO plan_steps (id, plan_id, step_number, content, status, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    step_id,
                    plan_id,
                    step.step_number as i64,
                    step.content,
                    status,
                    plan_created_at,
                ],
            )?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingestion::subagent_summarizer::{SubagentStatus, SubagentSummary};
    use std::collections::HashMap;

    #[test]
    fn build_subagent_fts_text_concatenates_all_fields() {
        let input = serde_json::json!({
            "description": "Fix login bug",
            "prompt": "Please fix the login bug.\nDetails..."
        });
        let mut tool_breakdown = HashMap::new();
        tool_breakdown.insert("Bash".to_string(), 3u32);
        tool_breakdown.insert("Edit".to_string(), 1u32);
        let summary = SubagentSummary {
            tool_breakdown,
            files_touched: vec!["src/auth/login.rs".to_string()],
            total_tool_calls: 4,
            status: SubagentStatus::Error,
            duration_ms: 5000,
            input_tokens: 100,
            output_tokens: 50,
            last_error: Some("Permission denied".to_string()),
        };
        let text = build_subagent_fts_text(&input, &summary);
        assert!(text.contains("fix login bug"), "text: {}", text);
        assert!(text.contains("permission denied"), "text: {}", text);
        assert!(text.contains("src/auth/login.rs"), "text: {}", text);
        assert!(text.contains("bash"), "text: {}", text);
        assert!(text.contains("edit"), "text: {}", text);
        // Description present -> prompt first line should NOT be added on top
        assert!(
            !text.contains("please fix the login bug"),
            "when description is present we skip prompt fallback: {}",
            text
        );
    }

    #[test]
    fn build_subagent_fts_text_uses_prompt_when_description_missing() {
        let input = serde_json::json!({
            "prompt": "Analyse the dashboard layout.\n\nMore context here."
        });
        let summary = SubagentSummary {
            tool_breakdown: HashMap::new(),
            files_touched: vec![],
            total_tool_calls: 0,
            status: SubagentStatus::Success,
            duration_ms: 0,
            input_tokens: 0,
            output_tokens: 0,
            last_error: None,
        };
        let text = build_subagent_fts_text(&input, &summary);
        assert!(
            text.contains("analyse the dashboard layout"),
            "text: {}",
            text
        );
        // Only the first non-empty line, not the trailing paragraphs
        assert!(!text.contains("more context here"), "text: {}", text);
    }

    #[test]
    fn build_subagent_fts_text_empty_for_empty_summary_and_input() {
        let input = serde_json::Value::Null;
        let summary = SubagentSummary {
            tool_breakdown: HashMap::new(),
            files_touched: vec![],
            total_tool_calls: 0,
            status: SubagentStatus::Success,
            duration_ms: 0,
            input_tokens: 0,
            output_tokens: 0,
            last_error: None,
        };
        let text = build_subagent_fts_text(&input, &summary);
        assert!(text.is_empty(), "expected empty, got: {:?}", text);
    }

    async fn test_state(db_path: std::path::PathBuf) -> AppState {
        Arc::new(crate::server::AppStateInner {
            db: crate::db::init_database(db_path).await.unwrap(),
            tx: tokio::sync::broadcast::channel(16).0,
            watcher: Mutex::new(None),
            ingestion_status: new_shared_status(),
        })
    }

    fn empty_stats() -> IngestionStats {
        IngestionStats {
            files_scanned: 0,
            files_skipped: 0,
            conversations_found: 0,
            messages_parsed: 0,
            tool_calls_extracted: 0,
            tokens_recorded: 0,
            skipped_lines: 0,
            duration: 0.0,
        }
    }

    async fn ingest(state: &AppState, dir: &std::path::Path, session: &str, lines: &[String]) {
        let path = dir.join(format!("{session}.jsonl"));
        std::fs::write(&path, lines.join("\n")).unwrap();
        let file = DiscoveredFile {
            file_path: path.to_string_lossy().into_owned(),
            project_dir: "-Users-me-proj".into(),
            project: "proj".into(),
            is_subagent: false,
            session_id: session.into(),
            parent_session_id: None,
        };
        process_claude_code_file(state, &file, &mut empty_stats()).await.unwrap();
    }

    async fn count(state: &AppState, sql: &'static str) -> i64 {
        state
            .db
            .call(move |c| c.query_row(sql, [], |r| r.get(0)))
            .await
            .unwrap()
    }

    fn assistant(session: &str, uuid: &str, block: &str) -> String {
        format!(
            r#"{{"type":"assistant","uuid":"{uuid}","sessionId":"{session}","timestamp":"2026-11-01T10:00:01Z","message":{{"id":"m1","model":"claude-opus-5-5","content":[{block}],"stop_reason":"tool_use","usage":{{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":100,"cache_creation":{{"ephemeral_1h_input_tokens":80}}}}}}}}"#
        )
    }

    fn session_lines(session: &str) -> Vec<String> {
        vec![
            format!(r#"{{"type":"user","uuid":"u1","sessionId":"{session}","timestamp":"2026-11-01T10:00:00Z","message":{{"content":"please read it"}}}}"#),
            assistant(session, "a1", r#"{"type":"text","text":"Reading."}"#),
            assistant(session, "a2", r#"{"type":"tool_use","id":"t1","name":"Read","input":{}}"#),
            format!(r#"{{"type":"user","uuid":"u2","sessionId":"{session}","timestamp":"2026-11-01T10:00:02Z","message":{{"content":[{{"type":"tool_result","tool_use_id":"t1","content":"file text"}}]}}}}"#),
            format!(r#"{{"type":"ai-title","aiTitle":"Read the file","sessionId":"{session}"}}"#),
        ]
    }

    #[tokio::test]
    async fn growing_log_keeps_message_whole() {
        let tmp = tempfile::tempdir().unwrap();
        let state = test_state(tmp.path().join("t.db")).await;
        let lines = session_lines("s1");

        // Re-read after every appended line, with the next line half-written each time
        for n in 1..=lines.len() {
            let mut seen = lines[..n].to_vec();
            if let Some(next) = lines.get(n) {
                seen.push(next[..next.len() / 2].to_string());
            }
            ingest(&state, tmp.path(), "s1", &seen).await;
        }

        assert_eq!(count(&state, "SELECT count(*) FROM messages WHERE role = 'assistant'").await, 1);
        assert_eq!(count(&state, "SELECT count(*) FROM messages WHERE content = 'Reading.'").await, 1);
        assert_eq!(count(&state, "SELECT count(*) FROM tool_calls WHERE output = 'file text' AND status = 'success'").await, 1);
        assert_eq!(count(&state, "SELECT count(*) FROM conversations WHERE title = 'Read the file'").await, 1);
        assert_eq!(count(&state, "SELECT cache_creation_1h_tokens FROM token_usage").await, 80);
    }

    #[tokio::test]
    async fn reads_the_folder_from_settings_unless_disabled() {
        let tmp = tempfile::tempdir().unwrap();
        let logs = tmp.path().join("logs/-Users-me-proj");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("s1.jsonl"), session_lines("s1").join("\n")).unwrap();
        let state = test_state(tmp.path().join("t.db")).await;
        let root = tmp.path().join("logs").to_string_lossy().into_owned();
        state
            .db
            .call(move |c| c.execute("INSERT INTO settings (id, claude_code_path, claude_code_enabled) VALUES (1, ?1, 0)", [root]))
            .await
            .unwrap();

        run_ingestion(&state, state.ingestion_status.clone()).await.unwrap();
        assert_eq!(count(&state, "SELECT count(*) FROM conversations").await, 0);

        state.db.call(|c| c.execute("UPDATE settings SET claude_code_enabled = 1", [])).await.unwrap();
        run_ingestion(&state, state.ingestion_status.clone()).await.unwrap();
        assert_eq!(count(&state, "SELECT count(*) FROM conversations").await, 1);

        // A second folder, whose log names another account
        let work = tmp.path().join(".claude-work/projects");
        std::fs::create_dir_all(work.join("-p")).unwrap();
        let owner = r#"{"type":"session-owner","accountUuid":"w","organizationUuid":"o","sessionId":"s2"}"#;
        std::fs::write(work.join("-p/s2.jsonl"), format!("{owner}\n{}", session_lines("s2").join("\n"))).unwrap();
        let more = serde_json::to_string(&[work]).unwrap();
        state.db.call(move |c| c.execute("UPDATE settings SET more_log_folders = ?1", [more])).await.unwrap();
        run_ingestion(&state, state.ingestion_status.clone()).await.unwrap();
        assert_eq!(count(&state, "SELECT count(*) FROM conversations WHERE account = 'w/o'").await, 1);
        assert_eq!(count(&state, "SELECT count(*) FROM accounts WHERE id = 'w/o' AND name = 'Work'").await, 1);
        assert_eq!(count(&state, "SELECT count(DISTINCT account) FROM conversations").await, 2);
    }

    #[tokio::test]
    async fn forked_session_does_not_double_count_usage() {
        let tmp = tempfile::tempdir().unwrap();
        let state = test_state(tmp.path().join("t.db")).await;
        ingest(&state, tmp.path(), "s1", &session_lines("s1")).await;
        ingest(&state, tmp.path(), "s2", &session_lines("s2")).await;

        assert_eq!(count(&state, "SELECT count(*) FROM conversations").await, 2);
        assert_eq!(count(&state, "SELECT count(*) FROM messages WHERE content = 'Reading.'").await, 2);
        assert_eq!(count(&state, "SELECT sum(output_tokens) FROM token_usage").await, 5);
    }

    #[tokio::test]
    async fn renamed_project_stays_hidden_and_partial_usage_is_completed() {
        let tmp = tempfile::tempdir().unwrap();
        let state = test_state(tmp.path().join("t.db")).await;
        let lines = session_lines("s1");
        let partial = lines[1].replace(r#""stop_reason":"tool_use""#, r#""stop_reason":null"#).replace(r#""output_tokens":5"#, r#""output_tokens":1"#);
        ingest(&state, tmp.path(), "s1", &[lines[0].clone(), partial]).await;
        assert_eq!(count(&state, "SELECT output_tokens FROM token_usage").await, 1);
        state.db.call(|c| c.execute_batch("UPDATE conversations SET project = 'old'; INSERT INTO hidden_projects VALUES ('old')")).await.unwrap();

        ingest(&state, tmp.path(), "s1", &lines).await;
        assert_eq!(count(&state, "SELECT sum(output_tokens) FROM token_usage").await, 5);
        assert_eq!(count(&state, "SELECT count(*) FROM conversations JOIN hidden_projects USING (project) WHERE project = 'proj'").await, 1);
    }

    #[tokio::test]
    async fn subagent_logs_are_summarized_only_when_changed() {
        let tmp = tempfile::tempdir().unwrap();
        let logs = tmp.path().join("logs/-Users-me-proj");
        let agents = logs.join("s1/subagents");
        std::fs::create_dir_all(&agents).unwrap();
        let mut lines = session_lines("s1");
        lines[2] = lines[2].replace(r#""name":"Read""#, r#""name":"Agent""#);
        lines[3] = lines[3].replace("file text", "agentId: x1");
        std::fs::write(logs.join("s1.jsonl"), lines.join("\n")).unwrap();
        std::fs::write(agents.join("agent-x1.jsonl"), session_lines("s1").join("\n")).unwrap();
        let state = test_state(tmp.path().join("t.db")).await;
        let root = tmp.path().join("logs").to_string_lossy().into_owned();
        state.db.call(move |c| c.execute("INSERT INTO settings (id, claude_code_path) VALUES (1, ?1)", [root])).await.unwrap();

        let mut events = state.tx.subscribe();
        for (run, summarized) in [(1, true), (2, false), (3, true)] {
            if run == 3 {
                let mut more = session_lines("s1");
                more.push(more[0].replace("u1", "u9"));
                std::fs::write(agents.join("agent-x1.jsonl"), more.join("\n")).unwrap();
            }
            run_ingestion(&state, state.ingestion_status.clone()).await.unwrap();
            let mut seen = false;
            while let Ok(e) = events.try_recv() {
                seen |= e.contains("tool_call:changed");
            }
            assert_eq!(seen, summarized, "run {run}");
        }
        assert_eq!(count(&state, "SELECT count(*) FROM tool_calls WHERE subagent_summary IS NOT NULL").await, 1);
    }

    #[tokio::test]
    async fn rows_split_by_older_versions_are_merged() {
        let tmp = tempfile::tempdir().unwrap();
        let state = test_state(tmp.path().join("t.db")).await;
        // What v3.6.0 stored when it read a1 and a2 in separate passes
        state
            .db
            .call(|c| {
                let conv = generate_id(&["claude-code", "s1"]);
                let part = generate_id(&[&conv, "a2"]);
                c.execute("INSERT INTO conversations (id, agent, title, created_at, updated_at) VALUES (?1, 'claude-code', 'please read it', 'x', 'x')", [&conv])?;
                c.execute("INSERT INTO messages (id, conversation_id, role, created_at) VALUES (?1, ?2, 'assistant', 'x')", [&part, &conv])?;
                c.execute("INSERT INTO tool_calls (id, message_id, conversation_id, name, created_at) VALUES (?1, ?2, ?3, 'Read', 'x')", [&generate_id(&[&conv, "t1"]), &part, &conv])?;
                c.execute("INSERT INTO plans (id, conversation_id, source_message_id, title, total_steps, created_at) VALUES ('p', ?1, ?2, 'Plan', 1, 'x')", [&conv, &part])?;
                c.execute("INSERT INTO token_usage (id, conversation_id, message_id, model, output_tokens, created_at) VALUES (?1, ?2, ?3, 'claude-opus-5-5', 5, 'x')", [&generate_id(&[&conv, "m1"]), &conv, &part])
            })
            .await
            .unwrap();

        ingest(&state, tmp.path(), "s1", &session_lines("s1")).await;

        assert_eq!(count(&state, "SELECT count(*) FROM messages WHERE role = 'assistant'").await, 1);
        assert_eq!(count(&state, "SELECT count(*) FROM tool_calls tc JOIN messages m ON m.id = tc.message_id WHERE m.content = 'Reading.'").await, 1);
        assert_eq!(count(&state, "SELECT count(*) FROM token_usage tu JOIN messages m ON m.id = tu.message_id WHERE m.content = 'Reading.'").await, 1);
    }
}
