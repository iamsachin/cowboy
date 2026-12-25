//! Which conversations changed a file. Known from the calls of Claude's edit tools; what a shell
//! command changed is not in the logs.

use axum::{extract::Path, extract::Query, extract::State, routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use tokio_rusqlite::rusqlite::{Connection, Error};

use crate::accounts::of_account;
use crate::error::AppError;
use crate::server::AppState;

#[derive(Clone)]
pub enum FileMatch {
    /// This exact file
    Path(String),
    /// A part of the name, or of the whole path if it has a slash. Folders alone would match far too much.
    Search(String),
}

const PATH: &str = "CASE WHEN json_valid(tc.input) THEN COALESCE(json_extract(tc.input, '$.file_path'), json_extract(tc.input, '$.notebook_path')) END";

/// Refused and failed calls changed nothing.
const CHANGES: &str = "tool_calls tc JOIN conversations changer ON changer.id = tc.conversation_id
    WHERE tc.name IN ('Edit', 'MultiEdit', 'Write', 'NotebookEdit') AND COALESCE(tc.status, '') NOT IN ('error', 'rejected')";

impl FileMatch {
    fn text(&self) -> &str {
        match self {
            Self::Path(t) | Self::Search(t) => t,
        }
    }

    /// One parameter, the text, which is used only once
    fn condition(&self) -> String {
        match self {
            Self::Path(_) => format!("{PATH} = ?"),
            Self::Search(_) => format!(
                "EXISTS (SELECT 1 FROM (SELECT {PATH} AS path, lower(?) AS wanted)
                    WHERE instr(lower(CASE WHEN instr(wanted, '/') THEN path ELSE replace(path, rtrim(path, replace(path, '/', '')), '') END), wanted))"
            ),
        }
    }
}

/// SQL for the ids of the conversations that changed a file, themselves or through a sub-agent.
pub fn conversations(file: &FileMatch) -> String {
    format!(
        "SELECT CASE WHEN own THEN id ELSE parent END FROM (SELECT tc.conversation_id AS id, changer.parent_conversation_id AS parent
         FROM {CHANGES} AND {}), (SELECT 1 AS own UNION SELECT 0)",
        file.condition()
    )
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ChangedFile {
    pub path: String,
    pub edits: u32,
    pub added: usize,
    pub removed: usize,
}

/// The files that fit, for each of these conversations, the most changed first.
pub fn changed_in(conn: &Connection, file: &FileMatch, ids: &[String]) -> Result<HashMap<String, Vec<ChangedFile>>, Error> {
    let ids: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut found: HashMap<String, Vec<ChangedFile>> = HashMap::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT tc.conversation_id, changer.parent_conversation_id, {PATH}, tc.input FROM {CHANGES} AND {}",
        file.condition()
    ))?;
    let mut rows = stmt.query([file.text()])?;
    while let Some(row) = rows.next()? {
        let (id, parent): (String, Option<String>) = (row.get(0)?, row.get(1)?);
        let shown: Vec<String> = [Some(id), parent].into_iter().flatten().filter(|id| ids.contains(id.as_str())).collect();
        if shown.is_empty() {
            continue;
        }
        let path: String = row.get(2)?;
        let (added, removed) = line_changes(&serde_json::from_str(&row.get::<_, String>(3)?).unwrap_or_default());
        for id in shown {
            let files = found.entry(id).or_default();
            let at = files.iter().position(|f| f.path == path).unwrap_or_else(|| {
                files.push(ChangedFile { path: path.clone(), edits: 0, added: 0, removed: 0 });
                files.len() - 1
            });
            files[at].edits += 1;
            files[at].added += added;
            files[at].removed += removed;
        }
    }
    for files in found.values_mut() {
        files.sort_by(|a, b| b.edits.cmp(&a.edits).then_with(|| a.path.cmp(&b.path)));
    }
    Ok(found)
}

/// Lines added and removed by one call, counted like `editStats` in the frontend.
fn line_changes(input: &serde_json::Value) -> (usize, usize) {
    if let Some(content) = input["content"].as_str() {
        return count("", content.strip_suffix('\n').unwrap_or(content));
    }
    let one = [input.clone()];
    let edits = input["edits"].as_array().map_or(&one[..], Vec::as_slice);
    edits
        .iter()
        .map(|e| count(e["old_string"].as_str().unwrap_or(""), e["new_string"].as_str().unwrap_or("")))
        .fold((0, 0), |sum, n| (sum.0 + n.0, sum.1 + n.1))
}

fn count(before: &str, after: &str) -> (usize, usize) {
    let lines = |text: &'_ str| if text.is_empty() { vec![] } else { text.split('\n').map(str::to_owned).collect::<Vec<_>>() };
    let (a, b) = (lines(before), lines(after));
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[start..].iter().rev().zip(b[start..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..a.len() - end], &b[start..b.len() - end]);
    // Longest common subsequence. shortcut: lines after the first 500 count as changed, like in the frontend
    let mut row = vec![0usize; b.len().min(500) + 1];
    for x in a.iter().take(500) {
        let mut diagonal = 0;
        for (j, y) in b.iter().take(500).enumerate() {
            let above = row[j + 1];
            row[j + 1] = if x == y { diagonal + 1 } else { above.max(row[j]) };
            diagonal = above;
        }
    }
    let same = row[row.len() - 1];
    (b.len() - same, a.len() - same)
}

#[derive(Deserialize)]
struct AccountParam {
    account: Option<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/analytics/conversations/{id}/shared-files", get(shared_files))
}

/// For each file this conversation changed: how many others did too. The same ones that the list shows for the file.
async fn shared_files(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(params): Query<AccountParam>,
) -> Result<Json<HashMap<String, i64>>, AppError> {
    let counts = state
        .db
        .call(move |conn| {
            let sql = format!(
                concat!(
                    "WITH changes AS (SELECT DISTINCT {path} AS path, COALESCE(changer.parent_conversation_id, changer.id) AS id FROM {changes})
                     SELECT path, COUNT(*) FROM changes JOIN conversations c ON c.id = changes.id
                     WHERE path IN (SELECT {path} FROM {changes} AND tc.conversation_id = ?1)
                        AND c.id NOT IN (SELECT ?1 UNION SELECT parent_conversation_id FROM conversations WHERE id = ?1 AND parent_conversation_id IS NOT NULL)
                        AND (c.project IS NULL OR c.project NOT IN (SELECT project FROM hidden_projects))
                        AND EXISTS (SELECT 1 FROM messages m WHERE m.conversation_id = c.id AND m.role = 'assistant')
                        AND ",
                    of_account!("c", "?2"),
                    " GROUP BY path"
                ),
                path = PATH,
                changes = CHANGES
            );
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map((&id, &params.account), |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<Result<_, Error>>()
        })
        .await?;
    Ok(Json(counts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_changed_lines_like_the_frontend() {
        let edit = |old: &str, new: &str| line_changes(&serde_json::json!({ "old_string": old, "new_string": new }));
        assert_eq!(edit("a\nb\nc", "a\nx\ny\nc"), (2, 1));
        assert_eq!(edit("a\nb\nc\nd", "b\nx\nd"), (1, 2));
        assert_eq!(edit("", "a\nb"), (2, 0));
        assert_eq!(edit("a", ""), (0, 1));
        assert_eq!(edit("a\na", "a"), (0, 1));
        assert_eq!(line_changes(&serde_json::json!({ "content": "a\nb\n" })), (2, 0));
        assert_eq!(line_changes(&serde_json::json!({ "edits": [{ "old_string": "a", "new_string": "b" }, { "old_string": "", "new_string": "c" }] })), (2, 1));
    }

    #[tokio::test]
    async fn finds_files_by_name_or_path_also_through_sub_agents() {
        let dir = tempfile::tempdir().unwrap();
        let db = crate::db::init_database(dir.path().join("test.db")).await.unwrap();
        db.call(|conn| {
            for (id, parent) in [("a", None), ("b", None), ("sub", Some("b"))] {
                conn.execute("INSERT INTO conversations (id, agent, created_at, updated_at, parent_conversation_id) VALUES (?1, 'claude-code', '2026-01-05T12:00:00Z', '', ?2)", (id, parent))?;
                conn.execute("INSERT INTO messages (id, conversation_id, role, created_at) VALUES (?1, ?1, 'assistant', '')", [id])?;
            }
            for (n, (conversation, name, status, input)) in [
                ("a", "Edit", "success", r#"{"file_path":"/code/shop/src/cart_total.ts","old_string":"a","new_string":"b\nc"}"#),
                ("a", "Edit", "success", r#"{"file_path":"/code/shop/src/cart_total.ts","old_string":"","new_string":"d"}"#),
                ("a", "Edit", "error", r#"{"file_path":"/code/shop/src/failed.ts","old_string":"a","new_string":"b"}"#),
                ("a", "Read", "success", r#"{"file_path":"/code/shop/src/only-read.ts"}"#),
                ("a", "Edit", "success", "not json"),
                ("sub", "Write", "success", r#"{"file_path":"/code/shop/src/cart_total.ts","content":"a\n"}"#),
            ].into_iter().enumerate() {
                conn.execute(
                    "INSERT INTO tool_calls (id, message_id, conversation_id, name, status, input, created_at) VALUES (?1, ?2, ?2, ?3, ?4, ?5, '')",
                    (n.to_string(), conversation, name, status, input),
                )?;
            }

            let ids = |file: FileMatch| -> Vec<String> {
                let sql = format!("SELECT id FROM conversations WHERE id IN ({}) ORDER BY id", conversations(&file));
                let mut stmt = conn.prepare(&sql).unwrap();
                let found = stmt.query_map([file.text()], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap();
                found
            };
            let search = |text: &str| ids(FileMatch::Search(text.into()));
            assert_eq!(search("CART_"), ["a", "b", "sub"]);
            assert_eq!(search("src/cart"), ["a", "b", "sub"]);
            // Folders only with a slash, no wildcards, nothing that failed or was only read
            for nothing in ["shop", "cart-total", "%", "failed", "only-read"] {
                assert!(search(nothing).is_empty(), "{nothing}");
            }
            assert_eq!(ids(FileMatch::Path("/code/shop/src/cart_total.ts".into())), ["a", "b", "sub"]);
            assert!(ids(FileMatch::Path("cart_total.ts".into())).is_empty());

            let found = changed_in(conn, &FileMatch::Search("cart".into()), &["a".into(), "b".into()])?;
            let file = |edits, added, removed| vec![ChangedFile { path: "/code/shop/src/cart_total.ts".into(), edits, added, removed }];
            assert_eq!(found, HashMap::from([("a".to_string(), file(2, 3, 1)), ("b".to_string(), file(1, 1, 0))]));
            Ok::<_, Error>(())
        })
        .await
        .unwrap();

        let state: AppState = std::sync::Arc::new(crate::server::AppStateInner {
            db,
            tx: tokio::sync::broadcast::channel(16).0,
            watcher: tokio::sync::Mutex::new(None),
            ingestion_status: crate::ingestion::new_shared_status(),
        });
        for (id, others) in [("a", 1), ("b", 0), ("sub", 1)] {
            let Json(counts) = shared_files(State(state.clone()), Path(id.into()), Query(AccountParam { account: None })).await.ok().unwrap();
            assert_eq!(counts.get("/code/shop/src/cart_total.ts").copied().unwrap_or(0), others, "{id}");
        }
    }
}
