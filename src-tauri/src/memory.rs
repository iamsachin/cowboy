use axum::http::{header, HeaderMap, StatusCode};
use axum::{extract::State, routing::get, Json, Router};
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::error::AppError;
use crate::server::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/memory", get(list_memory).put(save_memory))
}

#[derive(Serialize, Debug)]
pub struct MemoryFile {
    name: String,
    content: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMemory {
    project: String,
    /// The short project name conversations use
    name: String,
    path: String,
    files: Vec<MemoryFile>,
}

/// GET /api/memory — every project's memory/*.md under the configured log folders.
async fn list_memory(State(state): State<AppState>) -> Result<Json<Vec<ProjectMemory>>, AppError> {
    let (folders, _) = state.db.call(|conn| Ok(crate::settings::log_folders(conn))).await?;
    let projects = tokio::task::spawn_blocking(move || folders.iter().flat_map(|f| scan(Path::new(f))).collect::<Vec<_>>())
        .await
        .unwrap_or_default();
    Ok(Json(projects))
}

#[derive(Deserialize)]
struct SaveRequest {
    /// As the lists of memory files and of CLAUDE.md files give it
    path: String,
    content: String,
    /// What the user started from. The file is left alone if it holds something else by now.
    expected: String,
}

/// PUT /api/memory — replaces the text of one memory file, CLAUDE.md or rule.
async fn save_memory(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SaveRequest>,
) -> Result<StatusCode, AppError> {
    // Claude follows what is written here, so a web page that reaches this port must not be able to write it.
    // CORS alone doesn't stop a page whose own address was pointed at this Mac.
    if !headers.get(header::ORIGIN).is_some_and(|o| crate::server::ORIGINS.iter().any(|allowed| o == allowed)) {
        return Err(AppError::Forbidden("Only the Cowboy app can change memory files".into()));
    }
    let (folders, _) = state.db.call(|conn| Ok(crate::settings::log_folders(conn))).await?;
    tokio::task::spawn_blocking(move || save(&folders, &req))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    Ok(StatusCode::NO_CONTENT)
}

/// Writes only a memory file, CLAUDE.md or rule that Cowboy found itself, so the request can't name any other.
fn save(folders: &[String], req: &SaveRequest) -> Result<(), AppError> {
    let path = Path::new(&req.path);
    let is_memory = || folders.iter().flat_map(|f| scan(Path::new(f))).any(|p| p.files.iter().any(|f| Path::new(&p.path).join(&f.name).as_os_str() == path.as_os_str()));
    if !is_memory() && !crate::context::is_editable(folders, &req.path) {
        return Err(AppError::NotFound("No such file".into()));
    }
    let current = std::fs::read_to_string(path).map_err(|_| AppError::NotFound("No such file".into()))?;
    if current != req.expected {
        return Err(AppError::Conflict("The file has changed".into()));
    }
    write_whole(path, &req.content)
        .map_err(|e| AppError::Internal(format!("Could not write the file: {e}")))
}

/// Writes next to the file and then swaps, so a full disk or a crash never leaves half a file.
fn write_whole(path: &Path, content: &str) -> std::io::Result<()> {
    let path = path.canonicalize()?; // a link stays a link
    let mut temp = path.clone().into_os_string();
    temp.push(".cowboy-tmp");
    let done = std::fs::write(&temp, content)
        .and_then(|()| std::fs::set_permissions(&temp, std::fs::metadata(&path)?.permissions()))
        .and_then(|()| std::fs::rename(&temp, &path));
    if done.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    done
}

/// Only reads `<root>/<project>/memory/*.md`; names come from read_dir, never from the request.
fn scan(root: &Path) -> Vec<ProjectMemory> {
    let Ok(entries) = std::fs::read_dir(root) else { return vec![] };
    let mut out: Vec<ProjectMemory> = entries
        .flatten()
        .filter_map(|e| {
            let dir = e.path().join("memory");
            let mut files: Vec<MemoryFile> = std::fs::read_dir(&dir)
                .ok()?
                .flatten()
                .filter(|f| f.path().extension().is_some_and(|x| x == "md") && f.path().is_file())
                .filter_map(|f| {
                    Some(MemoryFile {
                        name: f.file_name().to_string_lossy().into_owned(),
                        content: std::fs::read_to_string(f.path()).ok()?,
                    })
                })
                .collect();
            if files.is_empty() {
                return None;
            }
            // MEMORY.md (the index) first, then alphabetical
            files.sort_by(|a, b| (a.name != "MEMORY.md", &a.name).cmp(&(b.name != "MEMORY.md", &b.name)));
            let project = e.file_name().to_string_lossy().into_owned();
            Some(ProjectMemory {
                name: crate::ingestion::file_discovery::derive_project_name(&project),
                project,
                path: dir.to_string_lossy().into_owned(),
                files,
            })
        })
        .collect();
    out.sort_by(|a, b| a.project.cmp(&b.project));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_memory_dirs_index_first() {
        let tmp = tempfile::tempdir().unwrap();
        let mem = tmp.path().join("-Users-me-proj/memory");
        std::fs::create_dir_all(&mem).unwrap();
        std::fs::write(mem.join("a_note.md"), "note").unwrap();
        std::fs::write(mem.join("MEMORY.md"), "- [A](a_note.md)").unwrap();
        std::fs::write(mem.join("skip.txt"), "x").unwrap();
        std::fs::create_dir_all(tmp.path().join("no-memory-project")).unwrap();

        let out = scan(tmp.path());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].project, "-Users-me-proj");
        let names: Vec<_> = out[0].files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["MEMORY.md", "a_note.md"]);
    }

    #[test]
    fn saves_only_listed_unchanged_files() {
        let tmp = tempfile::tempdir().unwrap();
        let mem = tmp.path().join("-Users-me-proj/memory");
        std::fs::create_dir_all(&mem).unwrap();
        std::fs::write(mem.join("note.md"), "old").unwrap();
        std::fs::write(mem.join("secret.txt"), "old").unwrap();
        std::fs::write(tmp.path().join("-Users-me-proj/outside.md"), "old").unwrap();
        std::os::unix::fs::symlink(mem.join("note.md"), mem.join("link.md")).unwrap();
        let folders = [tmp.path().to_string_lossy().into_owned()];
        let put = |dir: &Path, file: &str, expected: &str| {
            save(&folders, &SaveRequest {
                path: dir.join(file).to_string_lossy().into_owned(),
                content: "new".into(),
                expected: expected.into(),
            })
        };

        assert!(matches!(put(&mem, "note.md", "something else"), Err(AppError::Conflict(_))));
        for file in ["secret.txt", "../outside.md", "missing.md"] {
            assert!(matches!(put(&mem, file, "old"), Err(AppError::NotFound(_))), "{file}");
        }
        assert!(matches!(put(mem.parent().unwrap(), "outside.md", "old"), Err(AppError::NotFound(_))));
        assert_eq!(std::fs::read_to_string(mem.join("note.md")).unwrap(), "old");

        assert!(put(&mem, "link.md", "old").is_ok());
        assert_eq!(std::fs::read_to_string(mem.join("note.md")).unwrap(), "new");
        assert!(mem.join("link.md").is_symlink());

        // The project's CLAUDE.md, but no other file beside it
        let shop = tmp.path().join("shop");
        std::fs::create_dir_all(&shop).unwrap();
        for file in ["CLAUDE.md", "README.md"] {
            std::fs::write(shop.join(file), "old").unwrap();
        }
        std::fs::write(mem.parent().unwrap().join("s.jsonl"), format!("{{\"cwd\":\"{}\"}}", shop.display())).unwrap();
        assert!(matches!(put(&shop, "README.md", "old"), Err(AppError::NotFound(_))));
        assert!(put(&shop, "CLAUDE.md", "old").is_ok());
        assert_eq!(std::fs::read_to_string(shop.join("CLAUDE.md")).unwrap(), "new");
        assert_eq!(std::fs::read_dir(&mem).unwrap().count(), 3, "no temporary file is left");
    }

    #[test]
    fn missing_root_is_empty() {
        assert!(scan(Path::new("/definitely/not/here")).is_empty());
    }
}
