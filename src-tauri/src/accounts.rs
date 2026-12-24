//! The Claude accounts found in the logs, and "all", the view that combines them.

use axum::{
    extract::{Path, State},
    routing::{get, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tokio_rusqlite::rusqlite::{self, params, Connection};

use crate::error::AppError;
use crate::server::AppState;

const COMBINED: &str = "all";

/// SQL condition: the conversation belongs to the account in `$param`. NULL means all accounts
/// that aren't hidden.
macro_rules! of_account {
    ($table:literal, $param:literal) => {
        concat!(
            "(CASE WHEN ", $param, " IS NULL THEN ", $table, ".account IS NULL OR ", $table,
            ".account NOT IN (SELECT id FROM accounts WHERE hidden) ELSE ", $table, ".account = ", $param, " END)"
        )
    };
}
pub(crate) use of_account;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/accounts", get(list))
        .route("/api/accounts/{id}", put(update))
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct View {
    id: String,
    name: String,
    folder: Option<String>,
    opens_first: bool,
    hidden: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Change {
    name: Option<String>,
    opens_first: Option<bool>,
    hidden: Option<bool>,
}

fn read(conn: &Connection) -> rusqlite::Result<Vec<View>> {
    let mut stmt = conn.prepare("SELECT id, name, folder, opens_first, hidden FROM accounts ORDER BY id != 'all', rowid")?;
    let rows = stmt.query_map([], |r| {
        Ok(View { id: r.get(0)?, name: r.get(1)?, folder: r.get(2)?, opens_first: r.get(3)?, hidden: r.get(4)? })
    })?;
    rows.collect()
}

/// False when the change would leave nothing to look at; then nothing is saved.
fn apply(conn: &mut Connection, id: &str, change: &Change) -> rusqlite::Result<bool> {
    let tx = conn.transaction()?;
    if let Some(name) = &change.name {
        tx.execute("UPDATE accounts SET name = ?2 WHERE id = ?1", [id, name])?;
    }
    if let Some(hidden) = change.hidden {
        tx.execute("UPDATE accounts SET hidden = ?2 WHERE id = ?1", params![id, hidden])?;
    }
    if change.opens_first == Some(true) {
        tx.execute("UPDATE accounts SET opens_first = (id = ?1)", [id])?;
    }

    let mut views = read(&tx)?;
    views.retain(|v| !v.hidden);
    // Combining needs at least two
    if views.iter().filter(|v| v.id != COMBINED).count() < 2 {
        views.retain(|v| v.id != COMBINED);
    }
    let Some(first) = views.first() else { return Ok(false) };
    if !views.iter().any(|v| v.opens_first) {
        tx.execute("UPDATE accounts SET opens_first = (id = ?1)", [&first.id])?;
    }
    tx.commit()?;
    Ok(true)
}

async fn list(State(state): State<AppState>) -> Result<Json<Vec<View>>, AppError> {
    Ok(Json(state.db.call(|conn| read(conn)).await?))
}

async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mut change): Json<Change>,
) -> Result<Json<Vec<View>>, AppError> {
    if let Some(name) = &mut change.name {
        *name = name.trim().chars().take(40).collect();
        if name.is_empty() || id == COMBINED {
            return Err(AppError::BadRequest("This name can't be used".into()));
        }
    }
    let views = state
        .db
        .call(move |conn| Ok::<_, rusqlite::Error>(if apply(conn, &id, &change)? { Some(read(conn)?) } else { None }))
        .await?;
    let Some(views) = views else {
        return Err(AppError::BadRequest("One view has to stay".into()));
    };
    crate::websocket::broadcast_event(&state, "system:full-refresh", None);
    Ok(Json(views))
}

/// "Work" for ~/.claude-work/projects, otherwise a number until the user names it.
fn first_name(conn: &Connection, folder: &str) -> rusqlite::Result<String> {
    let named = std::path::Path::new(folder)
        .parent()
        .and_then(|p| p.file_name()?.to_str()?.strip_prefix(".claude-"))
        .and_then(|n| Some(n.chars().next()?.to_uppercase().chain(n.chars().skip(1)).collect::<String>()));
    if let Some(name) = named {
        if !conn.prepare("SELECT 1 FROM accounts WHERE name = ?1")?.exists([&name])? {
            return Ok(name);
        }
    }
    conn.query_row("SELECT 'Account ' || COUNT(*) FROM accounts", [], |r| r.get(0)) // "all" is one of them
}

/// Gives every conversation an account after the logs of `folders` (with the ids of their
/// conversations) were read. Most logs name it themselves; sub-agents and older logs don't.
/// Returns whether there is a new account.
pub fn assign(conn: &mut Connection, folders: &[(String, Vec<String>)]) -> rusqlite::Result<bool> {
    let tx = conn.transaction()?;
    let mut found_new = false;
    for (folder, ids) in folders {
        let mut named: Vec<String> = Vec::new();
        let mut unnamed: Vec<&String> = Vec::new();
        {
            let mut account = tx.prepare("SELECT account FROM conversations WHERE id = ?1")?;
            for id in ids {
                match account.query_map([id], |r| r.get::<_, Option<String>>(0))?.next().transpose()? {
                    Some(Some(a)) if a == *folder => {}
                    Some(Some(a)) if !named.contains(&a) => named.push(a),
                    Some(None) => unnamed.push(id),
                    _ => {}
                }
            }
        }
        if let [only] = &named[..] {
            // Until a log named the account, the folder stood in for it
            tx.execute("UPDATE conversations SET account = ?1 WHERE account = ?2", [only, folder])?;
            tx.execute("UPDATE OR IGNORE accounts SET id = ?1 WHERE id = ?2", [only, folder])?;
            tx.execute("DELETE FROM accounts WHERE id = ?1", [folder])?;
        }
        // With several accounts in one folder, only the log itself could tell
        if named.len() < 2 {
            for id in &unnamed {
                tx.execute("UPDATE conversations SET account = ?1 WHERE id = ?2", [named.first().unwrap_or(folder), *id])?;
            }
            if named.is_empty() && !unnamed.is_empty() {
                named.push(folder.clone());
            }
        }
        for id in named {
            if !tx.prepare("SELECT 1 FROM accounts WHERE id = ?1")?.exists([&id])? {
                let name = first_name(&tx, folder)?;
                tx.execute("INSERT INTO accounts (id, name, folder) VALUES (?1, ?2, ?3)", [&id, &name, folder])?;
                found_new = true;
            }
        }
    }
    tx.execute_batch(
        // Conversations whose logs are gone belong to the only account there has been
        "UPDATE conversations SET account = (SELECT MAX(account) FROM conversations)
         WHERE account IS NULL AND (SELECT COUNT(DISTINCT account) FROM conversations) = 1;
         UPDATE conversations AS c SET account = p.account FROM conversations AS p
         WHERE p.id = c.parent_conversation_id AND p.account IS NOT NULL AND c.account IS NOT p.account;",
    )?;
    tx.commit()?;
    Ok(found_new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(conversations: &[(&str, Option<&str>, Option<&str>)]) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(include_str!("schema.sql")).unwrap();
        for (id, account, parent) in conversations {
            conn.execute(
                "INSERT INTO conversations (id, agent, created_at, updated_at, account, parent_conversation_id) VALUES (?1, 'claude-code', 'x', 'x', ?2, ?3)",
                params![id, account, parent],
            )
            .unwrap();
        }
        conn
    }
    fn account_of(conn: &Connection, id: &str) -> Option<String> {
        conn.query_row("SELECT account FROM conversations WHERE id = ?1", [id], |r| r.get(0)).unwrap()
    }
    fn folder(path: &str, ids: &[&str]) -> (String, Vec<String>) {
        (path.into(), ids.iter().map(|i| i.to_string()).collect())
    }
    fn names(conn: &Connection) -> Vec<String> {
        read(conn).unwrap().into_iter().map(|v| v.name).collect()
    }
    const HOME: &str = "/u/.claude/projects";
    const WORK: &str = "/u/.claude-work/projects";

    #[test]
    fn the_only_account_gets_old_chats_and_a_later_one_does_not() {
        let mut conn = db(&[("a", Some("p"), None), ("old", None, None), ("gone", None, None), ("sub", None, Some("a"))]);
        assert!(assign(&mut conn, &[folder(HOME, &["a", "old", "sub"])]).unwrap());
        for id in ["old", "gone", "sub"] {
            assert_eq!(account_of(&conn, id).as_deref(), Some("p"));
        }
        conn.execute("INSERT INTO conversations (id, agent, created_at, updated_at, account) VALUES ('b', 'claude-code', 'x', 'x', 'w'), ('unknown', 'claude-code', 'x', 'x', NULL)", []).unwrap();
        assert!(assign(&mut conn, &[folder(HOME, &["a", "old", "sub", "b", "unknown"])]).unwrap());
        assert!(!assign(&mut conn, &[folder(HOME, &["a", "old", "sub", "b", "unknown"])]).unwrap());
        assert_eq!((account_of(&conn, "gone").as_deref(), account_of(&conn, "unknown")), (Some("p"), None));
        assert_eq!(names(&conn), ["Combined", "Account 1", "Account 2"]);
    }

    #[test]
    fn a_folder_stands_in_until_a_log_names_the_account() {
        let mut conn = db(&[("a", Some("p"), None), ("b", None, None)]);
        assign(&mut conn, &[folder(HOME, &["a"]), folder(WORK, &["b"])]).unwrap();
        assert_eq!(account_of(&conn, "b").as_deref(), Some(WORK));
        conn.execute("UPDATE accounts SET name = 'Office' WHERE name = 'Work'", []).unwrap();
        conn.execute("INSERT INTO conversations (id, agent, created_at, updated_at, account) VALUES ('c', 'claude-code', 'x', 'x', 'w')", []).unwrap();
        assert!(!assign(&mut conn, &[folder(HOME, &["a"]), folder(WORK, &["b", "c"])]).unwrap());
        assert_eq!(account_of(&conn, "b").as_deref(), Some("w"));
        assert_eq!(names(&conn), ["Combined", "Account 1", "Office"]);
    }

    #[test]
    fn one_view_stays_and_one_opens_first() {
        let mut conn = db(&[("a", Some("p"), None), ("b", Some("w"), None)]);
        assign(&mut conn, &[folder(HOME, &["a", "b"])]).unwrap();
        let first = |c: &Connection| read(c).unwrap().into_iter().find(|v| v.opens_first).unwrap().id;
        let hide = Change { hidden: Some(true), ..Default::default() };
        assert_eq!(first(&conn), COMBINED);
        assert!(apply(&mut conn, "p", &hide).unwrap());
        assert_eq!(first(&conn), "w"); // nothing left to combine
        assert!(!apply(&mut conn, "w", &hide).unwrap());
        assert!(!read(&conn).unwrap().iter().any(|v| v.id == "w" && v.hidden));
        assert!(apply(&mut conn, "p", &Change { hidden: Some(false), opens_first: Some(true), ..Default::default() }).unwrap());
        assert_eq!(first(&conn), "p");
    }
}
