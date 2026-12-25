use std::collections::HashMap;
use std::io::{BufRead, BufReader};

use serde::Deserialize;

use super::types::{
    AssistantMessageData, CompactionEventData, ContentBlock, ParseResult, TokenUsageRaw,
    ToolResultData, ToolUseBlock, UserMessageData,
};

// ── Internal chunk accumulator ──────────────────────────────────────────

struct ChunkAccumulator {
    first_uuid: String,
    later_uuids: Vec<String>,
    message_id: String,
    earliest_timestamp: String,
    model: String,
    content_blocks: Vec<ContentBlock>,
    final_usage: Option<TokenUsageRaw>,
    stop_reason: String,
}

// ── Main parser ─────────────────────────────────────────────────────────

/// The top-level fields we use. Everything else (e.g. `toolUseResult`, which can hold
/// megabytes of file contents) is skipped without being built in memory.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LogLine {
    r#type: Option<String>,
    uuid: Option<String>,
    session_id: Option<String>,
    timestamp: Option<String>,
    #[serde(default)]
    is_compact_summary: Option<bool>,
    compact_metadata: Option<CompactMetadata>,
    message: Option<serde_json::Value>,
    ai_title: Option<String>,
    custom_title: Option<String>,
    account_uuid: Option<String>,
    organization_uuid: Option<String>,
    is_meta: Option<bool>,
    origin: Option<Origin>,
    attachment: Option<Attachment>,
}

/// Who a user line comes from. Older versions of Claude Code leave it out.
#[derive(Deserialize)]
struct Origin {
    kind: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attachment {
    r#type: Option<String>,
    command_mode: Option<String>,
    prompt: Option<serde_json::Value>,
    origin: Option<Origin>,
    is_meta: Option<bool>,
}

/// How texts begin that Claude Code stores as user messages though nobody typed them. Only needed
/// for lines without an origin.
pub const NOT_TYPED: [&str; 8] = [
    "<task-notification",
    "<system-reminder",
    "<artifact-content",
    "<local-command",
    "[Image: ",
    "[Request interrupted",
    "Base directory for this skill:",
    "This session is being continued",
];

fn is_typed(text: &str, origin: Option<&Origin>) -> bool {
    match origin.and_then(|o| o.kind.as_deref()) {
        // A plugin's slash command names the plugin as its origin
        Some(kind) => kind == "human" || text.starts_with("<command-"),
        None => !NOT_TYPED.iter().any(|start| text.starts_with(start)),
    }
}

/// On the `compact_boundary` line, which comes before the summary.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CompactMetadata {
    pre_tokens: Option<i64>,
    post_tokens: Option<i64>,
}

/// Parse a whole Claude Code JSONL file on a blocking thread.
///
/// Always reads from the start: one message spans several lines and tool results arrive
/// later than their calls, so resuming mid-file splits or loses them.
pub async fn parse_jsonl_file(
    file_path: &str,
) -> Result<ParseResult, Box<dyn std::error::Error + Send + Sync>> {
    let file = std::fs::File::open(file_path)?;
    Ok(tokio::task::spawn_blocking(move || parse_jsonl(BufReader::new(file))).await??)
}

fn parse_jsonl(mut reader: impl BufRead) -> std::io::Result<ParseResult> {
    let mut result = ParseResult {
        session_id: None,
        user_messages: Vec::new(),
        assistant_messages: Vec::new(),
        compaction_events: Vec::new(),
        skipped_lines: 0,
        timestamps: Vec::new(),
        ai_title: None,
        custom_title: None,
        account: None,
    };
    // Map of message.id -> accumulated chunks for assistant reconstruction
    let mut chunk_map: HashMap<String, ChunkAccumulator> = HashMap::new();
    let mut buf = Vec::new();
    let mut boundary: Option<(String, CompactMetadata)> = None;

    loop {
        buf.clear();
        // Bytes, not String: a half-written last line may end inside a UTF-8 character
        if reader.read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        let Ok(line) = serde_json::from_slice::<LogLine>(&buf) else {
            result.skipped_lines += 1;
            continue;
        };
        let uuid = line.uuid.unwrap_or_default();
        let timestamp = line.timestamp.unwrap_or_default();
        let message = line.message.as_ref();

        match line.r#type.as_deref() {
            Some("user") => {
                if line.is_compact_summary.unwrap_or(false) {
                    // The summary is often written minutes before it is put to use, so its own time is too early
                    let (at, meta) = boundary.take().unzip();
                    result.compaction_events.push(CompactionEventData {
                        uuid: uuid.clone(),
                        timestamp: at.unwrap_or_else(|| timestamp.clone()),
                        tokens: meta.and_then(|m| m.pre_tokens.zip(m.post_tokens)),
                        summary: message
                            .and_then(|m| m.get("content"))
                            .and_then(|c| c.as_str())
                            .map(|s| s.to_string()),
                    });
                }
                let injected = line.is_meta == Some(true) || line.is_compact_summary == Some(true);
                process_user_line(&mut result, &uuid, &timestamp, message, line.origin.as_ref(), injected);
            }
            // What the user types while the agent works is logged only as an attachment
            Some("attachment") => {
                let queued = line.attachment.filter(|a| {
                    a.r#type.as_deref() == Some("queued_command")
                        && a.command_mode.as_deref() == Some("prompt")
                        && a.is_meta != Some(true)
                        && line.is_meta != Some(true)
                });
                let origin = queued.as_ref().and_then(|a| a.origin.as_ref()).or(line.origin.as_ref());
                let human = origin.and_then(|o| o.kind.as_deref()).is_none_or(|kind| kind == "human");
                let Some(prompt) = queued.as_ref().filter(|_| human).and_then(|a| a.prompt.clone()) else {
                    result.skipped_lines += 1;
                    continue;
                };
                let message = serde_json::json!({ "content": prompt });
                process_user_line(&mut result, &uuid, &timestamp, Some(&message), origin, false);
            }
            Some("assistant") => {
                process_assistant_chunk(&mut chunk_map, &uuid, &timestamp, message)
            }
            // Titles are re-logged as they change; the last one wins
            Some("ai-title") => {
                result.ai_title = line.ai_title.or(result.ai_title);
                continue;
            }
            Some("custom-title") => {
                result.custom_title = line.custom_title.or(result.custom_title);
                continue;
            }
            // One sign-in can have several organizations, each with its own limits.
            // shortcut: a conversation continued under another account moves there with all its costs;
            // store the account per usage row if people do that.
            Some("session-owner") => {
                let owner = line.account_uuid.map(|a| line.organization_uuid.map_or(a.clone(), |o| format!("{a}/{o}")));
                result.account = owner.or(result.account);
                continue;
            }
            _ => {
                if let Some(meta) = line.compact_metadata {
                    boundary = Some((timestamp, meta));
                }
                result.skipped_lines += 1;
                continue;
            }
        }

        result.session_id = result.session_id.or(line.session_id);
        result.timestamps.push(timestamp);
    }

    reconstruct_assistant_messages(&mut result, chunk_map);
    Ok(result)
}

/// Parse JSONL content from a string (for testing).
#[cfg(test)]
pub fn parse_jsonl_content(content: &str) -> std::io::Result<ParseResult> {
    parse_jsonl(content.as_bytes())
}

// ── User line processing ────────────────────────────────────────────────

fn process_user_line(
    result: &mut ParseResult,
    uuid: &str,
    timestamp: &str,
    message: Option<&serde_json::Value>,
    origin: Option<&Origin>,
    injected: bool,
) {
    let mut user_data = UserMessageData {
        uuid: uuid.to_string(),
        timestamp: timestamp.to_string(),
        content: None,
        typed: false,
        tool_results: Vec::new(),
    };

    if let Some(msg) = message {
        if let Some(content) = msg.get("content") {
            if let Some(text) = content.as_str() {
                user_data.content = Some(text.to_string());
            } else if let Some(blocks) = content.as_array() {
                let mut text_parts: Vec<String> = Vec::new();

                for block in blocks {
                    let block_type = block.get("type").and_then(|t| t.as_str()).unwrap_or("");

                    if block_type == "text" {
                        if let Some(text) = block.get("text").and_then(|t| t.as_str()) {
                            text_parts.push(text.to_string());
                        }
                    } else if block_type == "tool_result" {
                        let tool_use_id = block
                            .get("tool_use_id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();

                        let content_str = extract_tool_result_content(block.get("content"));
                        let is_error = block
                            .get("is_error")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);

                        user_data.tool_results.push(ToolResultData {
                            tool_use_id,
                            content: content_str,
                            is_error,
                        });
                    }
                }

                if !text_parts.is_empty() {
                    user_data.content = Some(text_parts.join(""));
                }
            }
        }
    }

    user_data.typed = !injected
        && user_data.content.as_deref().is_some_and(|text| !text.trim().is_empty() && is_typed(text, origin));
    result.user_messages.push(user_data);
}

fn extract_tool_result_content(content: Option<&serde_json::Value>) -> String {
    match content {
        Some(v) if v.is_string() => v.as_str().unwrap_or("").to_string(),
        Some(v) if v.is_array() => {
            let blocks = v.as_array().unwrap();
            blocks
                .iter()
                .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("text"))
                .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("")
        }
        _ => String::new(),
    }
}

// ── Assistant chunk processing ──────────────────────────────────────────

fn process_assistant_chunk(
    chunk_map: &mut HashMap<String, ChunkAccumulator>,
    uuid: &str,
    timestamp: &str,
    message: Option<&serde_json::Value>,
) {
    let msg = match message {
        Some(m) => m,
        None => return,
    };

    let message_id = match msg.get("id").and_then(|v| v.as_str()) {
        Some(id) => id.to_string(),
        None => return,
    };

    let model = msg
        .get("model")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();

    let mut content_blocks = Vec::new();

    if let Some(blocks) = msg.get("content").and_then(|c| c.as_array()) {
        for block in blocks {
            let block_type = block.get("type").and_then(|t| t.as_str()).unwrap_or("");

            match block_type {
                "text" => {
                    let text = block
                        .get("text")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string();
                    content_blocks.push(ContentBlock::Text { text });
                }
                "thinking" => {
                    let thinking = block
                        .get("thinking")
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string();
                    content_blocks.push(ContentBlock::Thinking { thinking });
                }
                "tool_use" => {
                    let id = block
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let name = block
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let input = block
                        .get("input")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null);

                    content_blocks.push(ContentBlock::ToolUse { id, name, input });
                }
                "tool_result" => {
                    let tool_use_id = block
                        .get("tool_use_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let content = block
                        .get("content")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null);
                    let is_error = block.get("is_error").and_then(|v| v.as_bool());

                    content_blocks.push(ContentBlock::ToolResult {
                        tool_use_id,
                        content,
                        is_error,
                    });
                }
                _ => {
                    // Unknown block type, still include as text if possible
                }
            }
        }
    }

    let accumulator = chunk_map.entry(message_id.clone()).or_insert_with(|| {
        ChunkAccumulator {
            first_uuid: uuid.to_string(),
            later_uuids: Vec::new(),
            message_id: message_id.clone(),
            earliest_timestamp: timestamp.to_string(),
            model: model.clone(),
            content_blocks: Vec::new(),
            final_usage: None,
            stop_reason: String::new(),
        }
    });

    if uuid != accumulator.first_uuid {
        accumulator.later_uuids.push(uuid.to_string());
    }

    let streaming = accumulator.stop_reason.is_empty();
    for block in content_blocks {
        merge_block(&mut accumulator.content_blocks, block, streaming);
    }

    // Track earliest timestamp
    if timestamp < accumulator.earliest_timestamp.as_str() {
        accumulator.earliest_timestamp = timestamp.to_string();
    }

    // The final chunk (non-null stop_reason) has the real usage. An interrupted message never gets
    // one, so keep the last usage seen until then.
    let stop_reason = msg.get("stop_reason");
    let has_stop = stop_reason.is_some() && !stop_reason.unwrap().is_null();

    if has_stop || streaming {
        let usage = msg
            .get("usage")
            .and_then(|u| serde_json::from_value::<TokenUsageRaw>(u.clone()).ok());
        accumulator.final_usage = usage.or(accumulator.final_usage.take());
    }
    if has_stop {
        accumulator.stop_reason = stop_reason
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
    }
}

/// Add a block to a message. Logs write one finished block per line. While a message is still
/// `streaming` (no stop_reason yet), a line may instead repeat earlier text with more added,
/// which replaces it.
fn merge_block(blocks: &mut Vec<ContentBlock>, new: ContentBlock, streaming: bool) {
    let extends = |old: &str, new: &str| streaming && !old.is_empty() && new.starts_with(old);
    let existing = blocks.iter_mut().find(|old| match (&**old, &new) {
        (ContentBlock::Text { text: a }, ContentBlock::Text { text: b }) => extends(a, b),
        (ContentBlock::Thinking { thinking: a }, ContentBlock::Thinking { thinking: b }) => {
            extends(a, b)
        }
        (ContentBlock::ToolUse { id: a, .. }, ContentBlock::ToolUse { id: b, .. }) => a == b,
        (
            ContentBlock::ToolResult { tool_use_id: a, .. },
            ContentBlock::ToolResult { tool_use_id: b, .. },
        ) => a == b,
        _ => false,
    });
    match existing {
        Some(old) => *old = new,
        None => blocks.push(new),
    }
}

// ── Reconstruction ──────────────────────────────────────────────────────

fn reconstruct_assistant_messages(
    result: &mut ParseResult,
    chunk_map: HashMap<String, ChunkAccumulator>,
) {
    // Collect and sort by earliest timestamp for deterministic ordering
    let mut accumulators: Vec<ChunkAccumulator> = chunk_map.into_values().collect();
    accumulators.sort_by(|a, b| a.earliest_timestamp.cmp(&b.earliest_timestamp));

    for acc in accumulators {
        let tool_use_blocks = acc
            .content_blocks
            .iter()
            .filter_map(|b| match b {
                ContentBlock::ToolUse { id, name, input } => Some(ToolUseBlock {
                    id: id.clone(),
                    name: name.clone(),
                    input: input.clone(),
                }),
                _ => None,
            })
            .collect();
        result.assistant_messages.push(AssistantMessageData {
            first_uuid: acc.first_uuid,
            later_uuids: acc.later_uuids,
            message_id: acc.message_id,
            timestamp: acc.earliest_timestamp,
            model: acc.model,
            content_blocks: acc.content_blocks,
            tool_use_blocks,
            usage: acc.final_usage,
            stop_reason: acc.stop_reason,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_jsonl() -> String {
        let lines = vec![
            // User message with simple text
            r#"{"type":"user","uuid":"u1","sessionId":"sess-001","timestamp":"2024-01-01T10:00:00Z","message":{"role":"user","content":"Hello, help me write code"}}"#,
            // Assistant chunk 1 (partial)
            r#"{"type":"assistant","uuid":"a1","sessionId":"sess-001","timestamp":"2024-01-01T10:00:01Z","message":{"role":"assistant","id":"msg-001","model":"claude-3-opus","content":[{"type":"text","text":"Sure, I"}],"stop_reason":null}}"#,
            // Assistant chunk 2 (final, cumulative replacement)
            r#"{"type":"assistant","uuid":"a2","sessionId":"sess-001","timestamp":"2024-01-01T10:00:02Z","message":{"role":"assistant","id":"msg-001","model":"claude-3-opus","content":[{"type":"thinking","thinking":"Let me think about this"},{"type":"text","text":"Sure, I can help you write code."},{"type":"tool_use","id":"tu-001","name":"Write","input":{"path":"test.rs","content":"fn main() {}"}}],"stop_reason":"end_turn","usage":{"input_tokens":100,"output_tokens":50,"cache_read_input_tokens":20}}}"#,
            // User message with tool result
            r#"{"type":"user","uuid":"u2","sessionId":"sess-001","timestamp":"2024-01-01T10:00:03Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tu-001","content":"File written successfully","is_error":false},{"type":"text","text":"Thanks!"}]}}"#,
            // Progress line (should be skipped)
            r#"{"type":"progress","uuid":"p1","sessionId":"sess-001","timestamp":"2024-01-01T10:00:04Z"}"#,
            // Second assistant message
            r#"{"type":"assistant","uuid":"a3","sessionId":"sess-001","timestamp":"2024-01-01T10:00:05Z","message":{"role":"assistant","id":"msg-002","model":"claude-3-opus","content":[{"type":"text","text":"You're welcome!"}],"stop_reason":"end_turn","usage":{"input_tokens":150,"output_tokens":30}}}"#,
        ];
        lines.join("\n")
    }

    #[test]
    fn parse_basic_jsonl() {
        let content = make_test_jsonl();
        let result = parse_jsonl_content(&content).unwrap();

        // Should capture session ID
        assert_eq!(result.session_id, Some("sess-001".to_string()));

        // 2 user messages
        assert_eq!(result.user_messages.len(), 2);

        // First user message has simple text content
        assert_eq!(
            result.user_messages[0].content,
            Some("Hello, help me write code".to_string())
        );

        // Second user message has text from mixed content
        assert_eq!(
            result.user_messages[1].content,
            Some("Thanks!".to_string())
        );

        // Second user message has tool result
        assert_eq!(result.user_messages[1].tool_results.len(), 1);
        assert_eq!(result.user_messages[1].tool_results[0].tool_use_id, "tu-001");
        assert_eq!(
            result.user_messages[1].tool_results[0].content,
            "File written successfully"
        );
        assert!(!result.user_messages[1].tool_results[0].is_error);

        // 2 assistant messages (2 chunks for msg-001 should be accumulated into 1)
        assert_eq!(result.assistant_messages.len(), 2);

        // First assistant message should have cumulative content (from final chunk)
        let first_asst = &result.assistant_messages[0];
        assert_eq!(first_asst.message_id, "msg-001");
        assert_eq!(first_asst.first_uuid, "a1");
        assert_eq!(first_asst.model, "claude-3-opus");
        // Content blocks from final chunk: thinking + text + tool_use = 3 blocks
        assert_eq!(first_asst.content_blocks.len(), 3);
        assert_eq!(first_asst.tool_use_blocks.len(), 1);
        assert_eq!(first_asst.stop_reason, "end_turn");
        assert!(first_asst.usage.is_some());

        let usage = first_asst.usage.as_ref().unwrap();
        assert_eq!(usage.input_tokens, 100);
        assert_eq!(usage.output_tokens, 50);
        assert_eq!(usage.cache_read_input_tokens, Some(20));

        // Second assistant message
        let second_asst = &result.assistant_messages[1];
        assert_eq!(second_asst.message_id, "msg-002");

        // 1 skipped line (progress)
        assert_eq!(result.skipped_lines, 1);

        // 6 lines total, so 6 timestamps (but progress is skipped so 5 timestamps)
        assert_eq!(result.timestamps.len(), 5);
    }

    #[test]
    fn multi_chunk_cumulative_replacement() {
        let lines = vec![
            r#"{"type":"assistant","uuid":"a1","sessionId":"s1","timestamp":"2024-01-01T10:00:00Z","message":{"role":"assistant","id":"m1","model":"claude-3","content":[{"type":"text","text":"Hel"}],"stop_reason":null}}"#,
            r#"{"type":"assistant","uuid":"a2","sessionId":"s1","timestamp":"2024-01-01T10:00:01Z","message":{"role":"assistant","id":"m1","model":"claude-3","content":[{"type":"text","text":"Hello wor"}],"stop_reason":null}}"#,
            r#"{"type":"assistant","uuid":"a3","sessionId":"s1","timestamp":"2024-01-01T10:00:02Z","message":{"role":"assistant","id":"m1","model":"claude-3","content":[{"type":"text","text":"Hello world!"}],"stop_reason":"end_turn","usage":{"input_tokens":10,"output_tokens":5}}}"#,
        ];
        let content = lines.join("\n");
        let result = parse_jsonl_content(&content).unwrap();

        assert_eq!(result.assistant_messages.len(), 1);
        let msg = &result.assistant_messages[0];
        // Should have the final cumulative content, not concatenation
        match &msg.content_blocks[0] {
            ContentBlock::Text { text } => assert_eq!(text, "Hello world!"),
            _ => panic!("Expected text block"),
        }
        assert_eq!(msg.first_uuid, "a1");
        assert_eq!(msg.timestamp, "2024-01-01T10:00:00Z"); // earliest
        assert!(msg.usage.is_some()); // from final chunk only
    }

    #[test]
    fn one_block_per_line_keeps_every_block() {
        let line = |uuid: &str, block: &str| {
            format!(
                r#"{{"type":"assistant","uuid":"{uuid}","sessionId":"s1","timestamp":"2026-01-01T10:00:00Z","message":{{"id":"m1","model":"claude-opus-5-5","content":[{block}],"stop_reason":"tool_use","usage":{{"input_tokens":10,"output_tokens":5}}}}}}"#
            )
        };
        let content = [
            line("a1", r#"{"type":"thinking","thinking":"hmm"}"#),
            line("a2", r#"{"type":"text","text":"Reading"}"#),
            line("a5", r#"{"type":"text","text":"Reading both."}"#),
            line("a3", r#"{"type":"tool_use","id":"t1","name":"Read","input":{}}"#),
            line("a4", r#"{"type":"tool_use","id":"t2","name":"Bash","input":{}}"#),
        ]
        .join("\n");
        let result = parse_jsonl_content(&content).unwrap();

        assert_eq!(result.assistant_messages.len(), 1);
        let msg = &result.assistant_messages[0];
        assert_eq!(msg.content_blocks.len(), 5);
        assert_eq!(msg.tool_use_blocks.len(), 2);
        assert_eq!(msg.first_uuid, "a1");
        assert_eq!(msg.later_uuids, ["a2", "a5", "a3", "a4"]);
    }

    #[test]
    fn messages_typed_while_the_agent_works_are_kept() {
        let queued = |uuid: &str, rest: &str| {
            format!(r#"{{"type":"attachment","uuid":"{uuid}","sessionId":"s1","timestamp":"2026-01-01T10:00:00Z","attachment":{{"type":"queued_command",{rest}}}}}"#)
        };
        let content = [
            queued("q1", r#""commandMode":"prompt","origin":{"kind":"human"},"prompt":"also fix the footer""#),
            queued("q2", r#""commandMode":"prompt","origin":{"kind":"human"},"prompt":[{"type":"text","text":"like this"},{"type":"image","source":{}}]"#),
            queued("q3", r#""commandMode":"prompt","origin":{"kind":"peer"},"isMeta":true,"prompt":"from another agent""#),
            queued("q4", r#""commandMode":"task-notification","origin":{"kind":"task-notification"},"prompt":"<task-notification>""#),
            r#"{"type":"attachment","uuid":"x","attachment":{"type":"todo_reminder","content":[]}}"#.to_string(),
        ]
        .join("\n");
        let result = parse_jsonl_content(&content).unwrap();
        let got: Vec<_> = result.user_messages.iter().map(|u| (u.uuid.as_str(), u.content.as_deref().unwrap(), u.typed)).collect();
        assert_eq!(got, [("q1", "also fix the footer", true), ("q2", "like this", true)]);
        assert_eq!(result.skipped_lines, 3);
    }

    #[test]
    fn only_what_the_user_wrote_is_typed() {
        for (extra, text, typed) in [
            ("", "Hello", true),
            (r#""origin":{"kind":"human"},"#, "[Request interrupted is what it says", true),
            (r#""origin":{"kind":"plugin","name":"p"},"#, "<command-message>p:go", true),
            ("", "<command-name>/clear", true),
            ("", "[Request interrupted by user]", false),
            (r#""origin":{"kind":"task-notification"},"#, "Done", false),
            (r#""isMeta":true,"#, "Hello", false),
            (r#""isCompactSummary":true,"#, "Summary", false),
            ("", " ", false),
        ] {
            let line = format!(r#"{{"type":"user","uuid":"u","timestamp":"t",{extra}"message":{{"content":"{text}"}}}}"#);
            assert_eq!(parse_jsonl_content(&line).unwrap().user_messages[0].typed, typed, "{line}");
        }
    }

    #[test]
    fn interrupted_message_keeps_its_usage() {
        let line = r#"{"type":"assistant","uuid":"a1","timestamp":"t","message":{"id":"m1","model":"claude-opus-5-6","content":[],"stop_reason":null,"usage":{"input_tokens":3,"output_tokens":7}}}"#;
        let result = parse_jsonl_content(line).unwrap();
        assert_eq!(result.assistant_messages[0].usage.as_ref().unwrap().output_tokens, 7);
    }

    #[test]
    fn half_written_last_line_is_skipped() {
        let mut bytes = br#"{"type":"user","uuid":"u1","timestamp":"t","message":{"content":"hi"}}
{"type":"user","uuid":"u2","message":{"content":"caf"#
            .to_vec();
        bytes.push(0xC3); // first byte of a two-byte character
        let result = parse_jsonl(&bytes[..]).unwrap();
        assert_eq!(result.user_messages.len(), 1);
        assert_eq!(result.skipped_lines, 1);
    }

    #[test]
    fn last_title_wins() {
        let content = r#"{"type":"ai-title","aiTitle":"First","sessionId":"s1"}
{"type":"custom-title","customTitle":"Mine","sessionId":"s1"}
{"type":"ai-title","aiTitle":"Second","sessionId":"s1"}"#;
        let result = parse_jsonl_content(content).unwrap();
        assert_eq!(result.ai_title.as_deref(), Some("Second"));
        assert_eq!(result.custom_title.as_deref(), Some("Mine"));
    }

    #[test]
    fn compaction_event_detected() {
        let lines = vec![
            r#"{"type":"user","uuid":"c1","sessionId":"s1","timestamp":"2024-01-01T10:00:00Z","isCompactSummary":true,"message":{"role":"user","content":"This session is being continued from a previous conversation.\n\nActual summary content here."}}"#,
        ];
        let content = lines.join("\n");
        let result = parse_jsonl_content(&content).unwrap();

        assert_eq!(result.compaction_events.len(), 1);
        assert_eq!(result.compaction_events[0].uuid, "c1");
        assert!(result.compaction_events[0].summary.is_some());
        // Should also be added as a user message
        assert_eq!(result.user_messages.len(), 1);
    }

    #[test]
    fn tool_result_content_concatenation() {
        let lines = vec![
            r#"{"type":"user","uuid":"u1","sessionId":"s1","timestamp":"2024-01-01T10:00:00Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tu1","content":"First part","is_error":false},{"type":"tool_result","tool_use_id":"tu1","content":"Second part","is_error":false}]}}"#,
        ];
        let content = lines.join("\n");
        let result = parse_jsonl_content(&content).unwrap();

        // Both tool results with same toolUseId captured
        assert_eq!(result.user_messages[0].tool_results.len(), 2);
        assert_eq!(result.user_messages[0].tool_results[0].content, "First part");
        assert_eq!(result.user_messages[0].tool_results[1].content, "Second part");
    }

    #[test]
    fn empty_and_invalid_lines_skipped() {
        let content = "\n\nnot json\n{\"no_type\":true}\n";
        let result = parse_jsonl_content(content).unwrap();
        assert_eq!(result.skipped_lines, 4); // 2 empty + 1 invalid json + 1 no type
        assert_eq!(result.user_messages.len(), 0);
        assert_eq!(result.assistant_messages.len(), 0);
    }

    #[test]
    fn usage_only_from_final_chunk() {
        let lines = vec![
            r#"{"type":"assistant","uuid":"a1","sessionId":"s1","timestamp":"2024-01-01T10:00:00Z","message":{"role":"assistant","id":"m1","model":"claude-3","content":[{"type":"text","text":"partial"}],"stop_reason":null,"usage":{"input_tokens":999,"output_tokens":999}}}"#,
            r#"{"type":"assistant","uuid":"a2","sessionId":"s1","timestamp":"2024-01-01T10:00:01Z","message":{"role":"assistant","id":"m1","model":"claude-3","content":[{"type":"text","text":"complete"}],"stop_reason":"end_turn","usage":{"input_tokens":10,"output_tokens":5}}}"#,
        ];
        let content = lines.join("\n");
        let result = parse_jsonl_content(&content).unwrap();

        let msg = &result.assistant_messages[0];
        let usage = msg.usage.as_ref().unwrap();
        // Should have usage from the FINAL chunk (stop_reason != null)
        assert_eq!(usage.input_tokens, 10);
        assert_eq!(usage.output_tokens, 5);
    }
}
