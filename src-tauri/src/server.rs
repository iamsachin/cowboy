use axum::{extract::State, routing::{any, get}, Json, Router};
use axum::http::HeaderValue;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio_rusqlite::Connection;
use tower_http::cors::CorsLayer;

use crate::accounts;
use crate::analytics;
use crate::today;
use crate::context;
use crate::conversations;
use crate::file_changes;
use crate::ingestion;
use crate::limits;
use crate::memory;
use crate::rereads;
use crate::settings;
use crate::ingestion::SharedStatus;
use crate::watcher::{self, FileWatcherHandle};
use crate::websocket;

pub struct AppStateInner {
    pub db: Connection,
    pub tx: broadcast::Sender<String>,
    pub watcher: tokio::sync::Mutex<Option<FileWatcherHandle>>,
    pub ingestion_status: SharedStatus,
}

pub type AppState = Arc<AppStateInner>;

/// Fixed: the frontend and the CSP in tauri.conf.json use the same address.
pub const PORT: u16 = 8123;

/// The app's own window, and the dev server
pub const ORIGINS: [&str; 3] = ["tauri://localhost", "http://localhost:5173", "http://127.0.0.1:5173"];

/// Runs until the server stops. Fails straight away if the port is taken.
pub async fn start(db: Connection) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", PORT)).await?;

    let (tx, _rx) = broadcast::channel::<String>(256);

    let shared_state: AppState = Arc::new(AppStateInner {
        db,
        tx,
        watcher: tokio::sync::Mutex::new(None),
        ingestion_status: crate::ingestion::new_shared_status(),
    });

    // Allow requests from Tauri webview (tauri://localhost) and dev server
    let cors = CorsLayer::new()
        .allow_origin(ORIGINS.map(HeaderValue::from_static))
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any);

    let app = Router::new()
        .route("/api/health", get(health))
        .merge(conversations::routes())
        .merge(analytics::routes())
        .merge(rereads::routes())
        .merge(file_changes::routes())
        .merge(today::routes())
        .merge(limits::routes())
        .merge(settings::routes())
        .merge(crate::tray::routes())
        .merge(accounts::routes())
        .merge(memory::routes())
        .merge(context::routes())
        .merge(ingestion::routes())
        .route("/api/ws", any(websocket::ws_handler))
        .layer(cors)
        .with_state(shared_state.clone());

    println!("Cowboy Rust server listening on http://127.0.0.1:{PORT}");

    // Initialize file watcher with settings from DB
    {
        let (folders, enabled) = shared_state
            .db
            .call(|conn| Ok::<_, tokio_rusqlite::Error>(settings::log_folders(conn)))
            .await
            .unwrap_or_default();
        match watcher::start_watcher(shared_state.clone(), if enabled { folders } else { vec![] }) {
            Ok(handle) => {
                *shared_state.watcher.lock().await = Some(handle);
                println!("File watcher initialized");
            }
            Err(e) => eprintln!("Failed to start file watcher: {}", e),
        }
    }

    // Also run initial ingestion
    ingestion::spawn_auto_ingest(shared_state.clone());

    // Periodic timer to mark stale active conversations as completed (every 60s)
    ingestion::spawn_stale_conversation_timer(shared_state);

    axum::serve(listener, app).await
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    // Query database to confirm connectivity and schema existence
    let tables_ok = state
        .db
        .call(|conn| {
            let count: i64 = conn.query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
                [],
                |row| row.get(0),
            )?;
            Ok::<bool, tokio_rusqlite::rusqlite::Error>(count == 9)
        })
        .await
        .unwrap_or(false);

    Json(json!({
        "status": "ok",
        "server": "cowboy-rust",
        "version": env!("CARGO_PKG_VERSION"),
        "tables_ok": tables_ok
    }))
}
