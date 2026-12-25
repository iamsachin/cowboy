//! What Claude Code reads when a conversation starts in a project: CLAUDE.md files, rules and skills,
//! and which hooks and MCP servers are active there. Follows its documentation as of December 2026:
//! https://code.claude.com/docs/en/memory, /skills, /hooks, /mcp and /plugins-reference.

use axum::extract::{Query, State};
use axum::{routing::get, Json, Router};
use regex::Regex;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use crate::error::AppError;
use crate::server::AppState;

const MANAGED: &str = "/Library/Application Support/ClaudeCode/CLAUDE.md";
const MAX_IMPORT_DEPTH: u8 = 4;
/// Claude Code cuts a skill's description here
const MAX_DESCRIPTION: usize = 1536;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/context", get(context))
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
struct Project {
    /// The path of its memory folder, the same as in /api/memory
    path: String,
    project: String,
    name: String,
    /// Where Claude Code was started. Unknown when no log is left.
    folder: Option<String>,
    #[serde(skip)]
    config: PathBuf,
    #[serde(skip)]
    last_used: Option<std::time::SystemTime>,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Scope {
    All,
    Project,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Instructions,
    Rule,
    Import,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Doc {
    path: String,
    kind: Kind,
    scope: Scope,
    content: String,
    tokens: usize,
    /// False for a rule that is only read with the files it is for
    at_start: bool,
    editable: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Skill {
    name: String,
    source: String,
    path: String,
    description: String,
    content: String,
    /// Of what Claude sees at the start: nothing if only the user can start it
    tokens: usize,
    manual: bool,
    uses: i64,
    last_used: Option<String>,
}

/// Names only. The commands and settings behind them can hold passwords and keys.
#[derive(Serialize, Debug, PartialEq)]
struct Hook {
    event: String,
    source: String,
    count: usize,
}

#[derive(Serialize, Debug, PartialEq)]
struct McpServer {
    name: String,
    source: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Context {
    projects: Vec<Project>,
    /// The path of the project that the rest is about
    project: Option<String>,
    /// macOS asks the user before an app may read the Desktop, Documents and some others. They said no.
    blocked: bool,
    docs: Vec<Doc>,
    /// Of the part of MEMORY.md that is read at the start
    memory_tokens: usize,
    skills: Vec<Skill>,
    hooks: Vec<Hook>,
    servers: Vec<McpServer>,
}

#[derive(Deserialize)]
struct ContextQuery {
    project: Option<String>,
}

type Uses = HashMap<String, (i64, String)>;

/// GET /api/context?project=<memory folder> — without a project, the one used last.
async fn context(State(state): State<AppState>, Query(query): Query<ContextQuery>) -> Result<Json<Context>, AppError> {
    let (folders, uses) = state
        .db
        .call(|conn| Ok::<_, tokio_rusqlite::rusqlite::Error>((crate::settings::log_folders(conn).0, skill_uses(conn)?)))
        .await?;
    tokio::task::spawn_blocking(move || build(&folders, query.project.as_deref(), &uses, dirs::home_dir().as_deref()))
        .await
        .map(Json)
        .map_err(|e| AppError::Internal(e.to_string()))
}

fn build(folders: &[String], wanted: Option<&str>, uses: &Uses, home: Option<&Path>) -> Context {
    let projects = projects(folders);
    let current = projects.iter().find(|p| Some(p.path.as_str()) == wanted).or(projects.first()).cloned();
    let Some(p) = &current else {
        return Context { projects, project: None, blocked: false, docs: vec![], memory_tokens: 0, skills: vec![], hooks: vec![], servers: vec![] };
    };
    let folder = p.folder.as_deref().map(Path::new);
    let plugins = plugins(&p.config, folder);
    let index = std::fs::read_to_string(Path::new(&p.path).join("MEMORY.md")).unwrap_or_default();
    Context {
        project: Some(p.path.clone()),
        blocked: folder.is_some_and(|f| std::fs::read_dir(f).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)),
        docs: docs(&p.config, folder, home),
        memory_tokens: tokens(&start_of_index(&index)),
        skills: skills(&p.config, folder, &plugins, uses),
        hooks: hooks(&p.config, folder, &plugins),
        servers: servers(&p.config, folder, &plugins, home),
        projects,
    }
}

/// Whether the app may change this file: a CLAUDE.md or rule of any project, or for all of them.
pub fn is_editable(folders: &[String], path: &str) -> bool {
    let home = dirs::home_dir();
    let lists = |config: &Path, folder: Option<&Path>| docs(config, folder, home.as_deref()).iter().any(|d| d.editable && d.path == path);
    let dir = Path::new(path).parent().map(|d| if d.ends_with(".claude") { d.parent().unwrap_or(d) } else { d });
    folders.iter().filter_map(|f| Path::new(f).parent()).any(|config| lists(config, None))
        || projects(folders).iter().any(|p| {
            // Only the projects it can belong to: macOS may ask the user before another folder is read
            let folder = p.folder.as_deref().map(Path::new);
            folder.is_some_and(|f| Path::new(path).starts_with(f) || dir.is_some_and(|d| f.starts_with(d))) && lists(&p.config, folder)
        })
}

// ---- Projects

fn projects(folders: &[String]) -> Vec<Project> {
    let mut out: Vec<Project> = folders
        .iter()
        .flat_map(|root| {
            let root = Path::new(root);
            let config = root.parent().unwrap_or(root).to_path_buf();
            entries(root).into_iter().filter_map(move |dir| {
                let mut logs: Vec<_> = entries(&dir)
                    .into_iter()
                    .filter(|f| f.extension().is_some_and(|x| x == "jsonl"))
                    .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f)))
                    .collect();
                logs.sort_by(|a, b| b.cmp(a));
                let memory = dir.join("memory");
                if logs.is_empty() && !memory.is_dir() {
                    return None;
                }
                let project = dir.file_name()?.to_string_lossy().into_owned();
                Some(Project {
                    path: text(&memory),
                    name: crate::ingestion::file_discovery::derive_project_name(&project),
                    folder: folder_of(&project, logs.iter().map(|(_, f)| f.as_path())),
                    project,
                    config: config.clone(),
                    last_used: logs.first().map(|(at, _)| *at),
                })
            })
        })
        .collect();
    out.sort_by(|a, b| b.last_used.cmp(&a.last_used).then_with(|| a.project.cmp(&b.project)));
    out
}

/// A log can begin in another folder than the one Claude Code filed it under, so the names are compared.
fn folder_of<'a>(project: &str, logs: impl Iterator<Item = &'a Path>) -> Option<String> {
    let filed_as = |cwd: &str| cwd.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>();
    let mut first = None;
    for cwd in logs.take(5).filter_map(crate::conversations::first_cwd) {
        if filed_as(&cwd) == project {
            return Some(cwd);
        }
        first.get_or_insert(cwd);
    }
    first
}

// ---- CLAUDE.md files and rules

fn docs(config: &Path, folder: Option<&Path>, home: Option<&Path>) -> Vec<Doc> {
    let mut found = Docs { list: vec![], seen: HashSet::new(), home: home.map(Path::to_path_buf) };
    found.add(Path::new(MANAGED), Kind::Instructions, Scope::All, 0);
    found.add(&config.join("CLAUDE.md"), Kind::Instructions, Scope::All, 0);
    found.add_rules(&config.join("rules"), Scope::All);
    let Some(folder) = folder else { return found.list };

    // From the top down, so what is closest to the project comes last
    let mut dirs: Vec<&Path> = folder.ancestors().filter(|d| d.parent().is_some()).collect();
    dirs.reverse();
    let before = found.list.len();
    for dir in &dirs {
        for name in ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"] {
            found.add(&dir.join(name), Kind::Instructions, Scope::Project, 0);
        }
    }
    if found.list.len() == before {
        for dir in &dirs {
            for name in ["AGENTS.md", ".claude/AGENTS.md"] {
                found.add(&dir.join(name), Kind::Instructions, Scope::Project, 0);
            }
        }
    }
    found.add_rules(&folder.join(".claude/rules"), Scope::Project);
    found.list
}

struct Docs {
    list: Vec<Doc>,
    /// Your own CLAUDE.md is also in a folder above every project
    seen: HashSet<PathBuf>,
    home: Option<PathBuf>,
}

impl Docs {
    fn add(&mut self, path: &Path, kind: Kind, scope: Scope, depth: u8) {
        let Ok(real) = path.canonicalize() else { return };
        if !real.is_file() || self.seen.contains(&real) {
            return;
        }
        let Ok(content) = std::fs::read_to_string(&real) else { return };
        self.seen.insert(real);
        let imports = if depth < MAX_IMPORT_DEPTH { imports(&content) } else { vec![] };
        self.list.push(Doc {
            path: text(path),
            kind,
            scope,
            tokens: tokens(&content),
            at_start: kind != Kind::Rule || !frontmatter(&content).0.contains_key("paths"),
            editable: kind != Kind::Import && path != Path::new(MANAGED),
            content,
        });
        for import in imports {
            let target = match (import.strip_prefix("~/"), &self.home) {
                (Some(rest), Some(home)) => home.join(rest),
                _ => path.parent().unwrap_or(path).join(&import),
            };
            self.add(&tidy(&target), Kind::Import, scope, depth + 1);
        }
    }

    fn add_rules(&mut self, dir: &Path, scope: Scope) {
        for file in markdown_files(dir) {
            self.add(&file, Kind::Rule, scope, 0);
        }
    }
}

/// `@path` outside of code. Most others, such as names, are sorted out because no such file exists.
fn imports(content: &str) -> Vec<String> {
    static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`[^`\n]*`").unwrap());
    static IMPORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|\s)@((?:\\ |[^\s\\])+)").unwrap());
    let mut fenced = false;
    let mut out = vec![];
    for line in content.lines() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
        } else if !fenced {
            let line = CODE.replace_all(line, " ");
            out.extend(IMPORT.captures_iter(&line).map(|c| c[1].replace("\\ ", " ").trim_end_matches(['.', ',', ';', ':', ')']).to_string()));
        }
    }
    out
}

// ---- Skills

fn skills(config: &Path, folder: Option<&Path>, plugins: &[Plugin], uses: &Uses) -> Vec<Skill> {
    let mut files: Vec<(String, String, PathBuf)> = vec![];
    let mut add = |dir: &Path, prefix: &str, source: &str| {
        for skill in entries(&dir.join("skills")) {
            files.push((format!("{prefix}{}", file_name(&skill)), source.into(), skill.join("SKILL.md")));
        }
        // The older form of a skill. A folder becomes part of its name.
        let commands = dir.join("commands");
        for file in markdown_files(&commands) {
            let name = file.strip_prefix(&commands).unwrap_or(&file).with_extension("");
            files.push((format!("{prefix}{}", text(&name).replace('/', ":")), source.into(), file));
        }
    };
    add(config, "", "Yours");
    if let Some(folder) = folder {
        // Up to the root of the repository
        let depth = folder.ancestors().position(|d| d.join(".git").exists()).unwrap_or(0);
        for dir in folder.ancestors().take(depth + 1) {
            // A project in the home folder would list your own again
            if dir.join(".claude") != config {
                add(&dir.join(".claude"), "", "This project");
            }
        }
    }
    for p in plugins {
        add(&p.dir, &format!("{}:", p.name), &p.source);
    }
    for account in entries(&config.join("skills/synced")).iter().filter(|d| !file_name(d).starts_with('.')) {
        for skill in entries(account) {
            files.push((format!("anthropic-skills:{}", file_name(&skill)), FROM_CLAUDE_AI.into(), skill.join("SKILL.md")));
        }
    }

    // Yours win over a project's with the same name
    let mut seen = HashSet::new();
    files
        .into_iter()
        .filter_map(|(name, source, path)| {
            let content = std::fs::read_to_string(&path).ok()?;
            if !seen.insert(name.clone()) {
                return None;
            }
            let (meta, body) = frontmatter(&content);
            let first_line = || body.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or_default().to_string();
            let description = meta.get("description").filter(|d| !d.is_empty()).cloned().unwrap_or_else(first_line);
            let manual = meta.get("disable-model-invocation").is_some_and(|v| v == "true");
            let listed: String = format!("{description} {}", meta.get("when_to_use").map_or("", |s| s)).trim().chars().take(MAX_DESCRIPTION).collect();
            let (count, last) = uses.get(&name).cloned().map_or((0, None), |(n, at)| (n, Some(at)));
            Some(Skill {
                tokens: if manual { 0 } else { tokens(&format!("{name}: {listed}")) },
                path: text(&path),
                uses: count,
                last_used: last,
                name,
                source,
                description,
                content,
                manual,
            })
        })
        .collect()
}

/// How often each skill was started, by Claude or as a command by the user.
fn skill_uses(conn: &tokio_rusqlite::rusqlite::Connection) -> tokio_rusqlite::rusqlite::Result<Uses> {
    let mut uses = Uses::new();
    let mut add = |name: String, at: String| {
        let entry = uses.entry(name).or_insert((0, String::new()));
        entry.0 += 1;
        entry.1 = entry.1.clone().max(at);
    };
    let mut by_claude = conn.prepare("SELECT json_extract(input, '$.skill'), created_at FROM tool_calls WHERE name = 'Skill' AND json_valid(input)")?;
    for row in by_claude.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?, r.get(1)?)))? {
        if let (Some(name), at) = row? {
            add(name, at);
        }
    }
    let mut by_user = conn.prepare("SELECT content, created_at FROM messages WHERE role = 'user' AND content LIKE '<command-%'")?;
    for row in by_user.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))? {
        let (content, at) = row?;
        let name = content.split_once("<command-name>/").and_then(|(_, rest)| rest.split_once("</command-name>"));
        if let Some((name, _)) = name {
            add(name.trim().to_string(), at);
        }
    }
    Ok(uses)
}

// ---- Plugins, hooks and MCP servers

const FROM_CLAUDE_AI: &str = "claude.ai";

struct Plugin {
    name: String,
    source: String,
    dir: PathBuf,
    /// Its plugin.json, or null
    manifest: Value,
}

fn plugins(config: &Path, folder: Option<&Path>) -> Vec<Plugin> {
    let mut enabled = HashMap::new();
    for (file, _) in settings_files(config, folder) {
        if let Some(map) = json(&file)["enabledPlugins"].as_object() {
            enabled.extend(map.iter().map(|(k, v)| (k.clone(), v == &Value::Bool(true))));
        }
    }
    let installed = json(&config.join("plugins/installed_plugins.json"));
    let mut out = vec![];
    for (id, installs) in installed["plugins"].as_object().into_iter().flatten() {
        if enabled.get(id) != Some(&true) {
            continue;
        }
        let here = installs.as_array().into_iter().flatten().find(|i| match i["projectPath"].as_str() {
            Some(path) => Some(Path::new(path)) == folder,
            None => true,
        });
        if let Some(dir) = here.and_then(|i| i["installPath"].as_str()) {
            let name = id.split('@').next().unwrap_or(id).to_string();
            out.push(Plugin { source: format!("Plugin {name}"), name, dir: dir.into(), manifest: Value::Null });
        }
    }
    for account in entries(&config.join("plugins/synced")).iter().filter(|d| !file_name(d).starts_with('.')) {
        for dir in entries(account).into_iter().filter(|d| d.is_dir()) {
            // "name~g2" is a later version of "name"
            let name = file_name(&dir).split('~').next().unwrap_or_default().to_string();
            out.push(Plugin { name, source: FROM_CLAUDE_AI.into(), dir, manifest: Value::Null });
        }
    }
    for p in &mut out {
        p.manifest = json(&p.dir.join(".claude-plugin/plugin.json"));
    }
    out
}

impl Plugin {
    /// The default file, and what plugin.json adds: paths, or the settings themselves.
    fn settings(&self, key: &str, default: &str) -> Vec<Value> {
        let mut out = vec![json(&self.dir.join(default))];
        let extra = match &self.manifest[key] {
            Value::Array(list) => list.clone(),
            other => vec![other.clone()],
        };
        for value in extra {
            match value {
                // Has to stay inside the plugin
                Value::String(p) if !Path::new(&p).components().any(|c| matches!(c, Component::ParentDir | Component::RootDir)) => {
                    let file = self.dir.join(&p);
                    if tidy(&file) != self.dir.join(default) {
                        out.push(json(&file));
                    }
                }
                Value::Object(_) => out.push(value),
                _ => {}
            }
        }
        // Written with or without the key around it
        out.into_iter().map(|v| if v[key].is_object() { v[key].clone() } else { v }).collect()
    }
}

fn settings_files(config: &Path, folder: Option<&Path>) -> Vec<(PathBuf, &'static str)> {
    let mut files = vec![(config.join("settings.json"), "Yours")];
    if let Some(dir) = folder.map(|f| f.join(".claude")).filter(|d| d != config) {
        files.push((dir.join("settings.json"), "This project"));
        files.push((dir.join("settings.local.json"), "This project"));
    }
    files
}

fn hooks(config: &Path, folder: Option<&Path>, plugins: &[Plugin]) -> Vec<Hook> {
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut add = |events: &Value, source: &str| {
        for (event, groups) in events.as_object().into_iter().flatten() {
            let n: usize = groups.as_array().into_iter().flatten().filter_map(|g| g["hooks"].as_array()).map(Vec::len).sum();
            if n > 0 {
                *counts.entry((event.clone(), source.to_string())).or_default() += n;
            }
        }
    };
    for (file, source) in settings_files(config, folder) {
        add(&json(&file)["hooks"], source);
    }
    for p in plugins {
        for events in p.settings("hooks", "hooks/hooks.json") {
            add(&events, &p.source);
        }
    }
    counts.into_iter().map(|((event, source), count)| Hook { event, source, count }).collect()
}

/// Only the names are kept: this file also holds the account, and servers can have keys in their settings.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ServerNames {
    mcp_servers: BTreeMap<String, IgnoredAny>,
    projects: HashMap<String, LocalServerNames>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct LocalServerNames {
    mcp_servers: BTreeMap<String, IgnoredAny>,
}

fn servers(config: &Path, folder: Option<&Path>, plugins: &[Plugin], home: Option<&Path>) -> Vec<McpServer> {
    let read = |path: &Path| std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<ServerNames>(&b).ok()).unwrap_or_default();
    // Beside ~/.claude, but inside a folder that was chosen with CLAUDE_CONFIG_DIR
    let main = match home {
        Some(home) if home.join(".claude") == config => home.join(".claude.json"),
        _ => config.join(".claude.json"),
    };
    let mut yours = read(&main);
    let mut found: Vec<(String, &str)> = vec![];
    if let Some(folder) = folder {
        let local = yours.projects.remove(&text(folder)).unwrap_or_default();
        found.extend(local.mcp_servers.into_keys().chain(read(&folder.join(".mcp.json")).mcp_servers.into_keys()).map(|n| (n, "This project")));
    }
    found.extend(yours.mcp_servers.into_keys().map(|n| (n, "Yours")));
    for p in plugins {
        for map in p.settings("mcpServers", ".mcp.json") {
            found.extend(map.as_object().into_iter().flatten().map(|(n, _)| (n.clone(), p.source.as_str())));
        }
    }
    let mut seen = HashSet::new();
    found.retain(|(name, _)| seen.insert(name.clone()));
    found.into_iter().map(|(name, source)| McpServer { name, source: source.to_string() }).collect()
}

// ---- Helpers

/// An estimate: about four characters each
fn tokens(s: &str) -> usize {
    s.chars().count().div_ceil(4)
}

/// Claude Code reads 200 lines or 25 KB of MEMORY.md, whichever is less.
fn start_of_index(content: &str) -> String {
    let lines = content.lines().take(200).collect::<Vec<_>>().join("\n");
    String::from_utf8_lossy(&lines.as_bytes()[..lines.len().min(25_000)]).into_owned()
}

/// The top-level fields between the two `---`, and what follows them. A value over several lines becomes one.
fn frontmatter(content: &str) -> (HashMap<String, String>, &str) {
    let block = content.strip_prefix("---").and_then(|rest| rest.split_once("\n---"));
    let Some((block, body)) = block else { return (HashMap::new(), content) };
    let mut meta: HashMap<String, String> = HashMap::new();
    let mut key: Option<String> = None;
    for line in block.lines() {
        if line.starts_with([' ', '\t', '-']) {
            if let Some(value) = key.as_ref().and_then(|k| meta.get_mut(k)) {
                value.push(' ');
                value.push_str(line.trim());
            }
        } else if let Some((k, v)) = line.split_once(':') {
            let v = v.trim();
            let v = if matches!(v, ">" | "|" | ">-" | "|-" | ">+" | "|+") { "" } else { v };
            meta.insert(k.trim().to_string(), v.to_string());
            key = Some(k.trim().to_string());
        }
    }
    for value in meta.values_mut() {
        let v = value.trim();
        let quoted = v.len() > 1 && (v.starts_with('"') && v.ends_with('"') || v.starts_with('\'') && v.ends_with('\''));
        *value = if quoted { v[1..v.len() - 1].replace("\\\"", "\"").replace("''", "'") } else { v.to_string() };
    }
    (meta, body.split_once('\n').map_or("", |(_, b)| b))
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    out.sort();
    out
}

/// Every .md file in a folder and the folders in it. Links to folders are not followed, so this always ends.
fn markdown_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for path in entries(dir) {
        if path.is_dir() && !path.is_symlink() {
            out.extend(markdown_files(&path));
        } else if path.extension().is_some_and(|x| x == "md") {
            out.push(path);
        }
    }
    out
}

/// Without `.` and `..`
fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            _ => out.push(part),
        }
    }
    out
}

fn json(path: &Path) -> Value {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: PathBuf, content: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    /// An invented home folder with one project, ~/code/shop
    fn home() -> (tempfile::TempDir, PathBuf, Vec<String>) {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().canonicalize().unwrap();
        let shop = home.join("code/shop");
        let filed = text(&shop).replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        let logs = home.join(".claude/projects");
        put(logs.join(&filed).join("s1.jsonl"), &format!("{{\"cwd\":\"{}\"}}\n", text(&shop)));
        std::fs::create_dir_all(shop.join(".git")).unwrap();
        let roots = vec![text(&logs)];
        (tmp, home, roots)
    }

    fn names<'a>(home: &Path, docs: impl Iterator<Item = &'a Doc>) -> Vec<String> {
        docs.map(|d| d.path.replace(&text(home), "~")).collect()
    }

    #[test]
    fn docs_in_the_order_they_are_read() {
        let (_tmp, home, roots) = home();
        put(home.join(".claude/CLAUDE.md"), "See @extra.md and @missing.md, not `@code.md`.\n```\n@code.md\n```\nme@example.com");
        put(home.join(".claude/extra.md"), "@CLAUDE.md loops back");
        put(home.join(".claude/code.md"), "no");
        put(home.join("code/CLAUDE.md"), "above");
        put(home.join("code/shop/.claude/CLAUDE.md"), "shop");
        put(home.join("code/shop/CLAUDE.local.md"), "local");
        put(home.join("code/shop/AGENTS.md"), "not read beside a CLAUDE.md");
        put(home.join("code/shop/.claude/rules/web/css.md"), "---\npaths:\n  - \"**/*.css\"\n---\nrule");
        let c = build(&roots, None, &Uses::new(), Some(&home));
        let docs: Vec<_> = c.docs.iter().filter(|d| d.path != MANAGED).collect();
        assert_eq!(names(&home, docs.iter().copied()), [
            "~/.claude/CLAUDE.md",
            "~/.claude/extra.md",
            "~/code/CLAUDE.md",
            "~/code/shop/.claude/CLAUDE.md",
            "~/code/shop/CLAUDE.local.md",
            "~/code/shop/.claude/rules/web/css.md",
        ]);
        assert_eq!(docs[1].kind, Kind::Import);
        assert!(!docs[1].editable && docs[0].editable);
        assert!(!docs[5].at_start && docs[4].at_start);
        assert_eq!((docs[0].scope, docs[2].scope), (Scope::All, Scope::Project));
    }

    #[test]
    fn agents_md_only_without_claude_md() {
        let (_tmp, home, roots) = home();
        put(home.join(".claude/CLAUDE.md"), "mine");
        put(home.join("code/shop/AGENTS.md"), "agents");
        let c = build(&roots, None, &Uses::new(), Some(&home));
        assert!(names(&home, c.docs.iter()).contains(&"~/code/shop/AGENTS.md".to_string()));
    }

    #[test]
    fn skills_from_every_place() {
        let (_tmp, home, roots) = home();
        let claude = home.join(".claude");
        put(claude.join("skills/release/SKILL.md"), "---\nname: release\ndescription: >\n  Build and\n  publish\ndisable-model-invocation: true\n---\nSteps");
        put(claude.join("commands/team/plan.md"), "# Plan\n\nMake a plan");
        put(home.join("code/shop/.claude/skills/release/SKILL.md"), "---\ndescription: hidden by yours\n---\n");
        put(home.join("code/shop/.claude/skills/seed/SKILL.md"), "---\ndescription: \"Create \\\"orders\\\"\"\n---\n");
        put(claude.join("skills/synced/abc/slides/SKILL.md"), "---\ndescription: Slides\n---\n");
        for name in ["tidy", "off"] {
            put(claude.join(format!("cache/{name}/skills/code/SKILL.md")), "---\ndescription: Tidy\n---\n");
        }
        put(claude.join("settings.json"), r#"{"enabledPlugins":{"tidy@x":true,"off@x":false}}"#);
        put(claude.join("plugins/installed_plugins.json"), &format!(
            r#"{{"plugins":{{"tidy@x":[{{"scope":"user","installPath":"{0}/cache/tidy"}}],"off@x":[{{"scope":"user","installPath":"{0}/cache/off"}}]}}}}"#, text(&claude)
        ));
        let uses = Uses::from([("seed".to_string(), (3, "2026-12-01".to_string()))]);
        let c = build(&roots, None, &uses, Some(&home));
        let got: Vec<_> = c.skills.iter().map(|s| (s.name.as_str(), s.source.as_str(), s.description.as_str(), s.uses)).collect();
        assert_eq!(got, [
            ("release", "Yours", "Build and publish", 0),
            ("team:plan", "Yours", "Make a plan", 0),
            ("seed", "This project", "Create \"orders\"", 3),
            ("tidy:code", "Plugin tidy", "Tidy", 0),
            ("anthropic-skills:slides", "claude.ai", "Slides", 0),
        ]);
        assert!(c.skills[0].manual && c.skills[0].tokens == 0 && c.skills[2].tokens > 0);
    }

    #[test]
    fn hooks_and_servers_by_name_without_their_settings() {
        let (_tmp, home, roots) = home();
        let claude = home.join(".claude");
        let shop = home.join("code/shop");
        put(claude.join("settings.json"), r#"{"enabledPlugins":{"tidy@x":true},"hooks":{"Stop":[{"hooks":[{"type":"command","command":"say SECRET"}]}]}}"#);
        put(claude.join("plugins/installed_plugins.json"), &format!(r#"{{"plugins":{{"tidy@x":[{{"installPath":"{}/cache"}}]}}}}"#, text(&claude)));
        put(claude.join("cache/.claude-plugin/plugin.json"), r#"{"hooks":["./hooks/a.json","../../outside.json"],"mcpServers":{"tidy-server":{}}}"#);
        put(claude.join("cache/hooks/a.json"), r#"{"hooks":{"SessionStart":[{"hooks":[{},{}]}]}}"#);
        put(home.join(".claude.json"), &format!(
            r#"{{"oauthAccount":{{"x":"SECRET"}},"mcpServers":{{"mail":{{"env":{{"KEY":"SECRET"}}}}}},"projects":{{"{}":{{"mcpServers":{{"db":{{}}}}}},"/other":{{"mcpServers":{{"no":{{}}}}}}}}}}"#, text(&shop)
        ));
        put(shop.join(".mcp.json"), r#"{"mcpServers":{"tracker":{"url":"SECRET"}}}"#);
        let c = build(&roots, None, &Uses::new(), Some(&home));
        let hooks: Vec<_> = c.hooks.iter().map(|h| (h.event.as_str(), h.source.as_str(), h.count)).collect();
        assert_eq!(hooks, [("SessionStart", "Plugin tidy", 2), ("Stop", "Yours", 1)]);
        let servers: Vec<_> = c.servers.iter().map(|s| (s.name.as_str(), s.source.as_str())).collect();
        assert_eq!(servers, [("db", "This project"), ("tracker", "This project"), ("mail", "Yours"), ("tidy-server", "Plugin tidy")]);
        assert!(!serde_json::to_string(&c).unwrap().contains("SECRET"));
    }

    #[test]
    fn editable_files_and_a_folder_that_cannot_be_read() {
        use std::os::unix::fs::PermissionsExt;
        let (_tmp, home, roots) = home();
        let shop = home.join("code/shop");
        for file in [".claude/CLAUDE.md", ".claude/settings.json", "code/CLAUDE.md", "code/shop/.claude/CLAUDE.md", "code/shop/.claude/rules/a/b.md", "code/shop/README.md"] {
            put(home.join(file), "x");
        }
        let can = |file: &str| is_editable(&roots, &text(&home.join(file)));
        assert!(can(".claude/CLAUDE.md") && can("code/CLAUDE.md") && can("code/shop/.claude/CLAUDE.md") && can("code/shop/.claude/rules/a/b.md"));
        assert!(!can(".claude/settings.json") && !can("code/shop/README.md") && !can("code/shop/../CLAUDE.md"));

        assert!(!build(&roots, None, &Uses::new(), Some(&home)).blocked);
        std::fs::set_permissions(&shop, std::fs::Permissions::from_mode(0o000)).unwrap();
        let blocked = build(&roots, None, &Uses::new(), Some(&home)).blocked;
        std::fs::set_permissions(&shop, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(blocked);
    }

    #[test]
    fn index_is_cut_like_claude_code_does() {
        assert_eq!(start_of_index(&"a\n".repeat(300)).lines().count(), 200);
        assert_eq!(start_of_index(&"a".repeat(30_000)).len(), 25_000);
    }
}
