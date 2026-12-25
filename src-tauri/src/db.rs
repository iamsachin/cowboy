use std::path::PathBuf;
use tokio_rusqlite::rusqlite;
use tokio_rusqlite::Connection;

pub async fn init_database(
    db_path: PathBuf,
) -> Result<Connection, Box<dyn std::error::Error>> {
    // Ensure parent directory exists (e.g. ~/Library/Application Support/cowboy/)
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let conn = Connection::open(&db_path).await?;

    // Set pragmas: WAL mode for concurrent reads, foreign keys for referential integrity
    conn.call(|conn| {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;",
        )?;
        Ok::<(), rusqlite::Error>(())
    })
    .await?;

    // Create all tables and indexes
    conn.call(|conn| {
        conn.execute_batch(include_str!("schema.sql"))?;
        Ok::<(), rusqlite::Error>(())
    })
    .await?;

    // Migration: add server_port column to settings if missing (added in v3.0 Phase 40)
    conn.call(|conn| {
        let has_column: bool = conn
            .prepare("SELECT server_port FROM settings LIMIT 0")
            .is_ok();
        if !has_column {
            conn.execute_batch(
                "ALTER TABLE settings ADD COLUMN server_port INTEGER NOT NULL DEFAULT 8123;",
            )?;
        }
        Ok::<(), rusqlite::Error>(())
    })
    .await?;

    // Migration: remove cursor columns from settings (v3.1 Phase 44)
    conn.call(|conn| {
        let has_column: bool = conn
            .prepare("SELECT cursor_path FROM settings LIMIT 0")
            .is_ok();
        if has_column {
            conn.execute_batch(
                "CREATE TABLE settings_new (
                    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
                    claude_code_path TEXT NOT NULL DEFAULT '',
                    claude_code_enabled INTEGER NOT NULL DEFAULT 1,
                    sync_enabled INTEGER NOT NULL DEFAULT 0,
                    sync_url TEXT NOT NULL DEFAULT '',
                    sync_frequency INTEGER NOT NULL DEFAULT 900,
                    sync_categories TEXT NOT NULL DEFAULT '[\"conversations\",\"messages\",\"toolCalls\",\"tokenUsage\",\"plans\"]',
                    last_sync_at TEXT,
                    last_sync_error TEXT,
                    last_sync_success INTEGER,
                    server_port INTEGER NOT NULL DEFAULT 8123
                );
                INSERT INTO settings_new (id, claude_code_path, claude_code_enabled, sync_enabled, sync_url, sync_frequency, sync_categories, last_sync_at, last_sync_error, last_sync_success, server_port)
                    SELECT id, claude_code_path, claude_code_enabled, sync_enabled, sync_url, sync_frequency, sync_categories, last_sync_at, last_sync_error, last_sync_success, server_port FROM settings;
                DROP TABLE settings;
                ALTER TABLE settings_new RENAME TO settings;",
            )?;
        }
        Ok::<(), rusqlite::Error>(())
    })
    .await?;

    // Migration: add subagent_link_attempted to tool_calls if missing (IMPR-7)
    conn.call(|conn| {
        let has_column: bool = conn
            .prepare("SELECT subagent_link_attempted FROM tool_calls LIMIT 0")
            .is_ok();
        if !has_column {
            conn.execute_batch(
                "ALTER TABLE tool_calls ADD COLUMN subagent_link_attempted INTEGER NOT NULL DEFAULT 0;",
            )?;
        }
        Ok::<(), rusqlite::Error>(())
    })
    .await?;

    // Migration: ensure subagent_fts exists on pre-existing DBs (IMPR-6).
    // schema.sql uses IF NOT EXISTS so new DBs get it from the initial execute_batch;
    // this block catches pre-existing DBs that predate the schema change. The pre-probe
    // makes this a no-op on DBs where the virtual table already exists. ALTER TABLE is
    // not valid on virtual tables, so CREATE VIRTUAL TABLE IF NOT EXISTS is the only
    // valid path and the IF NOT EXISTS clause itself is the idempotency guarantee.
    conn.call(|conn| {
        let exists: bool = conn
            .prepare("SELECT tool_call_id FROM subagent_fts LIMIT 0")
            .is_ok();
        if !exists {
            conn.execute_batch(
                "CREATE VIRTUAL TABLE IF NOT EXISTS subagent_fts USING fts5(
                     content,
                     tool_call_id UNINDEXED,
                     kind UNINDEXED,
                     tokenize = 'porter unicode61'
                 );",
            )?;
        }
        Ok::<(), rusqlite::Error>(())
    })
    .await?;

    conn.call(migrate_usage).await?;
    conn.call(migrate_compactions).await?;
    conn.call(migrate_accounts).await?;
    conn.call(migrate_typed).await?;
    conn.call(|conn| {
        if conn.prepare("SELECT menu_bar_limit FROM settings LIMIT 0").is_err() {
            conn.execute_batch("ALTER TABLE settings ADD COLUMN menu_bar_limit TEXT NOT NULL DEFAULT 'percent';")?;
        }
        Ok::<(), rusqlite::Error>(())
    })
    .await?;

    Ok(conn)
}

/// v3.6.1: record 1-hour cache writes, stop counting copied messages twice, and re-read every
/// log still on disk, because messages spanning several lines had lost all but their last part.
/// Conversations whose logs are gone keep their rows as they are.
fn migrate_usage(conn: &mut rusqlite::Connection) -> Result<(), rusqlite::Error> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version >= 1 {
        return Ok(());
    }
    let has_column = conn
        .prepare("SELECT cache_creation_1h_tokens FROM token_usage LIMIT 0")
        .is_ok();
    let tx = conn.transaction()?;
    if !has_column {
        tx.execute_batch(
            "ALTER TABLE token_usage ADD COLUMN cache_creation_1h_tokens INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    tx.execute_batch(
        "DELETE FROM token_usage WHERE rowid NOT IN (
             SELECT MIN(rowid) FROM token_usage
             GROUP BY created_at, model, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens
         );
         CREATE UNIQUE INDEX idx_token_usage_unique ON token_usage
             (created_at, model, input_tokens, output_tokens, cache_read_tokens, cache_creation_tokens);
         DELETE FROM ingested_files;
         PRAGMA user_version = 1;",
    )?;
    tx.commit()
}

/// Compactions were stored with the time and sizes of when their summary was written, not of when it
/// was put to use. Reads the logs again; where the log is gone, impossible sizes are removed.
fn migrate_compactions(conn: &mut rusqlite::Connection) -> Result<(), rusqlite::Error> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version >= 2 {
        return Ok(());
    }
    let tx = conn.transaction()?;
    tx.execute_batch(
        "UPDATE compaction_events SET tokens_before = NULL, tokens_after = NULL WHERE tokens_after >= tokens_before;
         DELETE FROM ingested_files WHERE EXISTS (SELECT 1 FROM compaction_events);
         PRAGMA user_version = 2;",
    )?;
    tx.commit()
}

/// Reads the logs again, for the account in them.
fn migrate_accounts(conn: &mut rusqlite::Connection) -> Result<(), rusqlite::Error> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version >= 3 {
        return Ok(());
    }
    let tx = conn.transaction()?;
    for (table, column, definition) in [
        ("conversations", "account", "TEXT"),
        ("settings", "more_log_folders", "TEXT NOT NULL DEFAULT '[]'"),
    ] {
        if tx.prepare(&format!("SELECT {column} FROM {table} LIMIT 0")).is_err() {
            tx.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {definition};"))?;
        }
    }
    tx.execute_batch("DELETE FROM ingested_files; PRAGMA user_version = 3;")?;
    tx.commit()
}

/// Marks what the user typed, and reads the logs again for the messages that were left out. Where the
/// log is gone, the start of the text has to tell.
fn migrate_typed(conn: &mut rusqlite::Connection) -> Result<(), rusqlite::Error> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version >= 4 {
        return Ok(());
    }
    let tx = conn.transaction()?;
    if tx.prepare("SELECT typed FROM messages LIMIT 0").is_err() {
        tx.execute_batch("ALTER TABLE messages ADD COLUMN typed INTEGER NOT NULL DEFAULT 0;")?;
    }
    tx.execute("UPDATE messages SET typed = 1 WHERE role = 'user' AND trim(content) != ''", [])?;
    for start in crate::ingestion::claude_code_parser::NOT_TYPED {
        tx.execute("UPDATE messages SET typed = 0 WHERE typed AND substr(content, 1, length(?1)) = ?1", [start])?;
    }
    tx.execute_batch("DELETE FROM ingested_files; PRAGMA user_version = 4;")?;
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_schema_creates_all_tables() {
        let conn = Connection::open_in_memory().await.unwrap();

        // Apply schema
        conn.call(|conn| {
            conn.execute_batch(include_str!("schema.sql"))?;
            Ok::<(), rusqlite::Error>(())
        })
        .await
        .unwrap();

        // Enable foreign keys
        conn.call(|conn| {
            conn.execute_batch("PRAGMA foreign_keys = ON;")?;
            Ok::<(), rusqlite::Error>(())
        })
        .await
        .unwrap();

        // Count application tables (exclude sqlite_* internal tables and FTS5 shadow tables)
        let table_count: i64 = conn
            .call(|conn| {
                let count = conn.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '%\\_fts%' ESCAPE '\\' AND name NOT LIKE '%\\_fts\\_%' ESCAPE '\\'",
                    [],
                    |row| row.get(0),
                )?;
                Ok::<i64, rusqlite::Error>(count)
            })
            .await
            .unwrap();

        assert_eq!(table_count, 12, "Expected 12 application tables");

        // Verify specific table names exist
        let expected_tables = vec![
            "conversations",
            "messages",
            "tool_calls",
            "token_usage",
            "plans",
            "plan_steps",
            "compaction_events",
            "ingested_files",
            "settings",
            "starred_conversations",
            "hidden_projects",
            "accounts",
        ];

        for table_name in expected_tables {
            let exists: bool = conn
                .call(move |conn| {
                    let count: i64 = conn.query_row(
                        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
                        [table_name],
                        |row| row.get(0),
                    )?;
                    Ok::<bool, rusqlite::Error>(count > 0)
                })
                .await
                .unwrap();
            assert!(exists, "Table '{}' should exist", table_name);
        }

        // Verify indexes exist (7 performance indexes)
        let index_count: i64 = conn
            .call(|conn| {
                let count = conn.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type='index' AND name LIKE 'idx_%'",
                    [],
                    |row| row.get(0),
                )?;
                Ok::<i64, rusqlite::Error>(count)
            })
            .await
            .unwrap();

        assert_eq!(index_count, 7, "Expected 7 performance indexes");
    }

    #[tokio::test]
    async fn subagent_fts_table_created() {
        let conn = Connection::open_in_memory().await.unwrap();
        conn.call(|conn| {
            conn.execute_batch(include_str!("schema.sql"))?;
            Ok::<(), rusqlite::Error>(())
        })
        .await
        .unwrap();

        let ok: bool = conn
            .call(|conn| {
                Ok::<bool, rusqlite::Error>(
                    conn.prepare("SELECT tool_call_id FROM subagent_fts LIMIT 0")
                        .is_ok(),
                )
            })
            .await
            .unwrap();
        assert!(
            ok,
            "subagent_fts virtual table should be created by schema.sql"
        );
    }

    #[tokio::test]
    async fn subagent_fts_migration_idempotent() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path: PathBuf = tmp.path().into();

        // First init
        let c1 = init_database(path.clone()).await.unwrap();
        drop(c1);
        // Second init on same file -- must not error
        let c2 = init_database(path.clone()).await.unwrap();
        let ok: bool = c2
            .call(|conn| {
                Ok::<bool, rusqlite::Error>(
                    conn.prepare("SELECT tool_call_id FROM subagent_fts LIMIT 0")
                        .is_ok(),
                )
            })
            .await
            .unwrap();
        assert!(ok, "subagent_fts must still exist after re-init");
    }

    #[tokio::test]
    async fn usage_migration_dedupes_once_and_keeps_history() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path: PathBuf = tmp.path().into();
        // A v3.6.0 database: no 1h column, user_version 0, one usage row copied into a fork
        {
            let c = rusqlite::Connection::open(&path).unwrap();
            c.execute_batch(include_str!("schema.sql")).unwrap();
            c.execute_batch(
                "ALTER TABLE token_usage DROP COLUMN cache_creation_1h_tokens;
                 ALTER TABLE conversations DROP COLUMN account;
                 ALTER TABLE messages DROP COLUMN typed;
                 ALTER TABLE settings DROP COLUMN more_log_folders;
                 ALTER TABLE settings DROP COLUMN menu_bar_limit;
                 INSERT INTO settings (id) VALUES (1);
                 INSERT INTO conversations (id, agent, created_at, updated_at) VALUES ('a','claude-code','x','x'),('b','claude-code','x','x');
                 INSERT INTO token_usage (id, conversation_id, model, output_tokens, created_at)
                     VALUES ('1','a','m',5,'t1'),('2','b','m',5,'t1'),('3','b','m',7,'t2');
                 INSERT INTO messages (id, conversation_id, role, content, created_at)
                     VALUES ('1','a','user','Hi','x'),('2','a','user','<task-notification>','x'),('3','a','user',NULL,'x'),('4','a','assistant','Hi','x');
                 INSERT INTO ingested_files VALUES ('f',1,1,'x');",
            )
            .unwrap();
        }
        for _ in 0..2 {
            let conn = init_database(path.clone()).await.unwrap();
            let got: (i64, i64, i64) = conn
                .call(|c| {
                    let style: String = c.query_row("SELECT menu_bar_limit FROM settings", [], |r| r.get(0))?;
                    assert_eq!(style, "percent");
                    let typed: String = c.query_row("SELECT group_concat(id) FROM messages WHERE typed", [], |r| r.get(0))?;
                    assert_eq!(typed, "1");
                    c.query_row(
                        "SELECT (SELECT count(*) FROM token_usage), (SELECT sum(output_tokens + cache_creation_1h_tokens) FROM token_usage), (SELECT count(*) FROM conversations)",
                        [],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                })
                .await
                .unwrap();
            assert_eq!(got, (2, 12, 2));
        }
    }
}
