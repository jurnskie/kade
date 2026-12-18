//! Persistence for connections and settings.
//!
//! Everything shareable lives in one `kade.json`. By default that file sits in
//! the local config dir; the user can point Kade at a folder that a sync client
//! (Synology Drive, Syncthing, Dropbox, iCloud…) keeps in step across machines.
//! Which folder that is, is the only per-machine state (`config.json`).
//!
//! A JSON file replaced atomically survives sync clients far better than a
//! database. Concurrent edits on two machines are reconciled per connection by
//! `updated_at`, with tombstones so deletions propagate too.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::profiles::ServerProfile;

pub const DATA_FILE: &str = "kade.json";
const CONFIG_FILE: &str = "config.json";
const LEGACY_FILE: &str = "servers.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Show dotfiles in file panes by default.
    #[serde(default)]
    pub show_hidden: bool,
    /// How long backups of deleted/overwritten files are kept.
    #[serde(default = "default_retention")]
    pub backup_retention_days: u32,
    #[serde(default)]
    pub updated_at: i64,
}

fn default_retention() -> u32 {
    7
}

impl Default for Settings {
    fn default() -> Self {
        Settings { show_hidden: false, backup_retention_days: default_retention(), updated_at: 0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Data {
    pub version: u32,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    #[serde(default)]
    pub servers: Vec<ServerProfile>,
    /// Deleted server/workspace id → deletion time (unix ms), so deletes win over stale copies.
    #[serde(default)]
    pub deleted: HashMap<String, i64>,
    #[serde(default)]
    pub settings: Settings,
}

/// A top-level area such as "Home" or "Work", above the groups.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    /// Palette key: pine, blue, amber, plum, coral or slate.
    #[serde(default = "default_color")]
    pub color: String,
    /// 1Password account used by this workspace's connections unless they name their own.
    #[serde(default)]
    pub op_account: Option<String>,
    /// 1Password vault (id) whose SSH keys this workspace's connections may use.
    #[serde(default)]
    pub op_vault: Option<String>,
    /// Default SSH key (`SHA256:…`) for connections that pin no key of their own.
    #[serde(default)]
    pub op_key_fingerprint: Option<String>,
    /// `op://vault/item` of that key, fetched when the agent doesn't offer it.
    #[serde(default)]
    pub op_key_item: Option<String>,
    /// Title of that key, so the UI can name it without listing the vault.
    #[serde(default)]
    pub op_key_title: Option<String>,
    #[serde(default)]
    pub updated_at: i64,
}

fn default_color() -> String {
    "pine".into()
}

/// Connections without a workspace belong here. A fixed id, so two machines
/// creating it independently don't end up with two "Home" workspaces.
pub const DEFAULT_WORKSPACE: &str = "default";

impl Workspace {
    pub fn fallback() -> Self {
        Workspace {
            id: DEFAULT_WORKSPACE.into(),
            name: tr!("Home", "Thuis"),
            color: default_color(),
            op_account: None,
            op_vault: None,
            op_key_fingerprint: None,
            op_key_item: None,
            op_key_title: None,
            updated_at: 0,
        }
    }
}

impl Data {
    /// Workspaces to show: the stored ones, or the implicit default.
    pub fn workspaces_or_default(&self) -> Vec<Workspace> {
        let mut out = self.workspaces.clone();
        let default_used = self.servers.iter().any(|s| s.workspace.is_empty() || s.workspace == DEFAULT_WORKSPACE);
        if out.is_empty() || (default_used && !out.iter().any(|w| w.id == DEFAULT_WORKSPACE)) {
            out.insert(0, Workspace::fallback());
        }
        out
    }

    pub fn workspace_of(&self, profile: &ServerProfile) -> Option<Workspace> {
        let id = if profile.workspace.is_empty() { DEFAULT_WORKSPACE } else { profile.workspace.as_str() };
        self.workspaces_or_default().into_iter().find(|w| w.id == id)
    }
}

impl Default for Data {
    fn default() -> Self {
        Data { version: 1, workspaces: Vec::new(), servers: Vec::new(), deleted: HashMap::new(), settings: Settings::default() }
    }
}

/// Per-machine config: only where the shared data lives.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalConfig {
    #[serde(default)]
    pub sync_dir: Option<PathBuf>,
    /// Command to open files with (`code`, `ghostty -e nvim`, …); empty picks a
    /// sensible default. Per machine: editors differ between computers.
    #[serde(default)]
    pub editor: String,
    /// Built-in MCP server for AI assistants (off by default).
    #[serde(default)]
    pub mcp_enabled: bool,
    #[serde(default = "default_mcp_port")]
    pub mcp_port: u16,
    /// Bearer token MCP clients must send; generated on first enable.
    #[serde(default)]
    pub mcp_token: String,
    /// "en", "nl", or empty to follow the system language.
    #[serde(default)]
    pub language: String,
    /// The folders each connection was last used in, by server id. Per machine:
    /// local paths differ between computers, so this stays out of `kade.json`.
    #[serde(default)]
    pub last_folders: HashMap<String, LastFolders>,
}

/// Where a connection's panes were last: the local and the server folder.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LastFolders {
    #[serde(default)]
    pub local: Option<String>,
    #[serde(default)]
    pub remote: Option<String>,
}

fn default_mcp_port() -> u16 {
    7311
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncStatus {
    pub sync_dir: Option<String>,
    pub data_file: String,
    /// Conflict copies from the sync client merged during the last load.
    pub merged_conflicts: Vec<String>,
}

/// Serialises read-modify-write cycles and remembers what we last wrote, so the
/// file watcher can tell our own writes from another machine's.
struct Inner {
    last_written: Option<String>,
    merged_conflicts: Vec<String>,
    cache: Option<Cached>,
}

/// The data as last read or written, reused while the file is unchanged:
/// most commands load the store, and parsing it each time adds up on a
/// synced or network folder.
struct Cached {
    path: PathBuf,
    stamp: Stamp,
    data: Data,
}

type Stamp = (Option<SystemTime>, u64);

fn stamp(path: &Path) -> Option<Stamp> {
    std::fs::metadata(path).ok().map(|m| (m.modified().ok(), m.len()))
}

static STATE: Mutex<Inner> = Mutex::new(Inner { last_written: None, merged_conflicts: Vec::new(), cache: None });

/// The per-machine config, cached by path; only this process writes it.
static LOCAL: Mutex<Option<(PathBuf, LocalConfig)>> = Mutex::new(None);

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// `KADE_CONFIG_HOME` overrides the config folder. Tests rely on it: `dirs`
/// ignores `XDG_CONFIG_HOME` on macOS.
fn config_dir() -> AppResult<PathBuf> {
    let dir = std::env::var_os("KADE_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(dirs::config_dir)
        .ok_or_else(|| AppError::other(tr!("No config directory found", "Geen config-map gevonden")))?
        .join("kade");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

impl Default for LocalConfig {
    fn default() -> Self {
        LocalConfig {
            sync_dir: None,
            editor: String::new(),
            mcp_enabled: false,
            mcp_port: default_mcp_port(),
            mcp_token: String::new(),
            language: String::new(),
            last_folders: HashMap::new(),
        }
    }
}

pub fn local_config() -> AppResult<LocalConfig> {
    read_local(&mut LOCAL.lock().unwrap())
}

fn read_local(cache: &mut Option<(PathBuf, LocalConfig)>) -> AppResult<LocalConfig> {
    let path = config_dir()?.join(CONFIG_FILE);
    if let Some((_, cfg)) = cache.as_ref().filter(|(p, _)| *p == path) {
        return Ok(cfg.clone());
    }
    let cfg = if path.exists() { serde_json::from_str(&std::fs::read_to_string(&path)?)? } else { LocalConfig::default() };
    *cache = Some((path, cfg.clone()));
    Ok(cfg)
}

/// Load, apply `f`, save the per-machine config — atomically with respect to
/// other callers.
pub fn update_local<T>(f: impl FnOnce(&mut LocalConfig) -> T) -> AppResult<T> {
    let mut cache = LOCAL.lock().unwrap();
    let mut cfg = read_local(&mut cache)?;
    let out = f(&mut cfg);
    let path = config_dir()?.join(CONFIG_FILE);
    write_atomic(&path, &serde_json::to_string_pretty(&cfg)?)?;
    *cache = Some((path, cfg));
    Ok(out)
}

pub fn set_editor(editor: &str) -> AppResult<()> {
    update_local(|cfg| cfg.editor = editor.trim().to_string())
}

pub fn last_folders(id: &str) -> AppResult<LastFolders> {
    Ok(local_config()?.last_folders.get(id).cloned().unwrap_or_default())
}

/// Remember the folders a connection was last used in. Only the sides given
/// are overwritten; nothing is written when nothing changed.
pub fn remember_folders(id: &str, local: Option<String>, remote: Option<String>) -> AppResult<()> {
    let mut cache = LOCAL.lock().unwrap();
    let cfg = read_local(&mut cache)?;
    let mut entry = cfg.last_folders.get(id).cloned().unwrap_or_default();
    if let Some(local) = local {
        entry.local = Some(local);
    }
    if let Some(remote) = remote {
        entry.remote = Some(remote);
    }
    if cfg.last_folders.get(id).unwrap_or(&LastFolders::default()) == &entry {
        return Ok(());
    }
    drop(cache);
    update_local(|cfg| {
        cfg.last_folders.insert(id.to_string(), entry);
    })
}

/// Drop what was remembered for a deleted connection.
pub fn forget_folders(id: &str) -> AppResult<()> {
    if !local_config()?.last_folders.contains_key(id) {
        return Ok(());
    }
    update_local(|cfg| {
        cfg.last_folders.remove(id);
    })
}

pub fn data_dir() -> AppResult<PathBuf> {
    match local_config()?.sync_dir {
        Some(dir) => Ok(dir),
        None => config_dir(),
    }
}

fn write_atomic(path: &Path, contents: &str) -> AppResult<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, contents)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn read_data(path: &Path) -> AppResult<Data> {
    let raw = std::fs::read_to_string(path)?;
    serde_json::from_str(&raw).map_err(|e| AppError::other(tr!("{} is invalid: {e}", "{} is ongeldig: {e}", path.display(), e = e)))
}

/// Conflict copies the common sync clients leave next to a file, e.g.
/// `kade (conflicted copy …).json`, `kade.sync-conflict-….json`, `kade_HOST_Conflict.json`.
fn conflict_copies(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_lowercase();
            name.starts_with("kade") && name.ends_with(".json") && name != DATA_FILE && name.contains("conflict")
        })
        .collect()
}

/// Merge two copies: per server the newest `updated_at` wins; a tombstone wins
/// when it is newer than the server's last edit.
trait Versioned {
    fn key(&self) -> &str;
    fn version(&self) -> i64;
}

impl Versioned for ServerProfile {
    fn key(&self) -> &str {
        &self.id
    }
    fn version(&self) -> i64 {
        self.updated_at
    }
}

impl Versioned for Workspace {
    fn key(&self) -> &str {
        &self.id
    }
    fn version(&self) -> i64 {
        self.updated_at
    }
}

/// Per item the newest version wins; a newer tombstone removes it. Order of
/// first appearance is kept.
fn merge_items<T: Versioned>(a: Vec<T>, b: Vec<T>, deleted: &HashMap<String, i64>) -> Vec<T> {
    let mut items: HashMap<String, T> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for item in a.into_iter().chain(b) {
        let key = item.key().to_string();
        match items.get(&key) {
            Some(existing) if existing.version() >= item.version() => {}
            Some(_) => {
                items.insert(key, item);
            }
            None => {
                order.push(key.clone());
                items.insert(key, item);
            }
        }
    }
    order.into_iter().filter_map(|k| items.remove(&k)).filter(|i| deleted.get(i.key()).is_none_or(|&t| t < i.version())).collect()
}

/// Merge two copies: per server/workspace the newest `updated_at` wins; a
/// tombstone wins when it is newer than the item's last edit.
pub fn merge(a: Data, b: Data) -> Data {
    let mut deleted = a.deleted;
    for (id, t) in b.deleted {
        let e = deleted.entry(id).or_insert(t);
        *e = (*e).max(t);
    }
    let servers = merge_items(a.servers, b.servers, &deleted);
    let workspaces = merge_items(a.workspaces, b.workspaces, &deleted);
    let settings = if b.settings.updated_at > a.settings.updated_at { b.settings } else { a.settings };
    Data { version: 1, workspaces, servers, deleted, settings }
}

fn save_locked(inner: &mut Inner, dir: &Path, data: &Data) -> AppResult<()> {
    std::fs::create_dir_all(dir)?;
    let json = serde_json::to_string_pretty(data)?;
    let path = dir.join(DATA_FILE);
    write_atomic(&path, &json)?;
    inner.last_written = Some(json);
    inner.cache = stamp(&path).map(|stamp| Cached { path, stamp, data: data.clone() });
    Ok(())
}

fn load_locked(inner: &mut Inner, dir: &Path) -> AppResult<Data> {
    let path = dir.join(DATA_FILE);
    let cached = inner.cache.as_ref().filter(|c| c.path == path && Some(c.stamp) == stamp(&path)).map(|c| c.data.clone());
    let mut data = if let Some(data) = cached {
        data
    } else if path.exists() {
        let data = read_data(&path)?;
        inner.cache = stamp(&path).map(|stamp| Cached { path: path.clone(), stamp, data: data.clone() });
        data
    } else {
        // First run after upgrading: pick up the old local servers.json.
        let legacy = config_dir()?.join(LEGACY_FILE);
        if legacy.exists() {
            let servers: Vec<ServerProfile> = serde_json::from_str(&std::fs::read_to_string(&legacy)?)?;
            let data = Data { servers, ..Data::default() };
            save_locked(inner, dir, &data)?;
            std::fs::rename(&legacy, legacy.with_extension("json.migrated"))?;
            data
        } else {
            Data::default()
        }
    };

    // Fold in conflict copies, then set them aside (renamed, never deleted).
    let mut merged = Vec::new();
    for copy in conflict_copies(dir) {
        if let Ok(other) = read_data(&copy) {
            data = merge(data, other);
            let aside = copy.with_extension(format!("merged-{}", now_ms()));
            std::fs::rename(&copy, aside)?;
            merged.push(copy.file_name().unwrap_or_default().to_string_lossy().into_owned());
        }
    }
    if !merged.is_empty() {
        save_locked(inner, dir, &data)?;
        inner.merged_conflicts = merged;
    }
    Ok(data)
}

pub fn load() -> AppResult<Data> {
    let mut inner = STATE.lock().unwrap();
    load_locked(&mut inner, &data_dir()?)
}

/// Load, apply `f`, save — atomically with respect to other callers.
pub fn update<T>(f: impl FnOnce(&mut Data) -> AppResult<T>) -> AppResult<T> {
    let mut inner = STATE.lock().unwrap();
    let dir = data_dir()?;
    let mut data = load_locked(&mut inner, &dir)?;
    let before = serde_json::to_string(&data)?;
    let out = f(&mut data)?;
    // Unchanged: don't write, so sync clients don't see a change.
    if serde_json::to_string(&data)? != before {
        save_locked(&mut inner, &dir, &data)?;
    }
    Ok(out)
}

/// Forget the cached data; the watcher calls this when another machine (or a
/// sync client) changed the file.
pub fn invalidate() {
    STATE.lock().unwrap().cache = None;
}

/// True when `contents` is not what this process last wrote.
pub fn is_foreign_change(contents: &str) -> bool {
    STATE.lock().unwrap().last_written.as_deref() != Some(contents)
}

pub fn status() -> AppResult<SyncStatus> {
    let cfg = local_config()?;
    let dir = data_dir()?;
    Ok(SyncStatus {
        sync_dir: cfg.sync_dir.map(|p| p.to_string_lossy().into_owned()),
        data_file: dir.join(DATA_FILE).to_string_lossy().into_owned(),
        merged_conflicts: STATE.lock().unwrap().merged_conflicts.clone(),
    })
}

/// Move the shared data to `target` (or back to the local config dir with
/// `None`). Existing data at the target is merged with ours, not overwritten.
pub fn set_sync_dir(target: Option<PathBuf>) -> AppResult<SyncStatus> {
    {
        let mut inner = STATE.lock().unwrap();
        let current_dir = data_dir()?;
        let current = load_locked(&mut inner, &current_dir)?;

        let target_dir = match &target {
            Some(dir) => {
                if !dir.is_dir() {
                    return Err(AppError::other(tr!("{} is not a folder", "{} is geen map", dir.display())));
                }
                dir.clone()
            }
            None => config_dir()?,
        };
        let existing = if target_dir.join(DATA_FILE).exists() { read_data(&target_dir.join(DATA_FILE))? } else { Data::default() };
        save_locked(&mut inner, &target_dir, &merge(existing, current))?;
        update_local(|cfg| cfg.sync_dir = target)?;
        inner.merged_conflicts.clear();
    }
    status()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{Auth, Protocol};

    #[test]
    fn last_folders_roundtrip_partial_and_forget() {
        let tmp = std::env::temp_dir().join(format!("kade-last-{}", uuid::Uuid::new_v4()));
        let _env = crate::backup::TEST_ENV.blocking_lock();
        std::env::set_var("KADE_CONFIG_HOME", &tmp);
        let file = tmp.join("kade").join(CONFIG_FILE);

        assert_eq!(last_folders("a").unwrap(), LastFolders::default());
        remember_folders("a", Some("/l".into()), None).unwrap();
        remember_folders("a", None, Some("/r".into())).unwrap();
        let got = last_folders("a").unwrap();
        assert_eq!((got.local.as_deref(), got.remote.as_deref()), (Some("/l"), Some("/r")));
        assert_eq!(last_folders("b").unwrap(), LastFolders::default());

        // Unchanged: the file is not rewritten.
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        remember_folders("a", Some("/l".into()), Some("/r".into())).unwrap();
        remember_folders("a", None, None).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), before);

        // Survives a reload from disk.
        *LOCAL.lock().unwrap() = None;
        assert_eq!(last_folders("a").unwrap().local.as_deref(), Some("/l"));

        forget_folders("a").unwrap();
        assert_eq!(last_folders("a").unwrap(), LastFolders::default());
        std::fs::remove_dir_all(&tmp).ok();
    }

    fn server(id: &str, name: &str, updated_at: i64) -> ServerProfile {
        ServerProfile {
            id: id.into(),
            name: name.into(),
            protocol: Protocol::Sftp,
            host: "h".into(),
            port: 22,
            user: "u".into(),
            group: String::new(),
            auth: Auth::Password,
            remote_path: None,
            local_path: None,
            workspace: String::new(),
            tunnels: Vec::new(),
            updated_at,
        }
    }

    fn data(servers: Vec<ServerProfile>, deleted: &[(&str, i64)]) -> Data {
        Data { servers, deleted: deleted.iter().map(|(k, v)| (k.to_string(), *v)).collect(), ..Data::default() }
    }

    #[test]
    fn newest_edit_wins() {
        let a = data(vec![server("1", "oud", 10)], &[]);
        let b = data(vec![server("1", "new", 20)], &[]);
        let m = merge(a, b);
        assert_eq!(m.servers.len(), 1);
        assert_eq!(m.servers[0].name, "new");
    }

    #[test]
    fn union_of_servers() {
        let m = merge(data(vec![server("1", "a", 1)], &[]), data(vec![server("2", "b", 1)], &[]));
        assert_eq!(m.servers.len(), 2);
    }

    #[test]
    fn newer_delete_beats_older_edit() {
        let a = data(vec![server("1", "a", 10)], &[]);
        let b = data(vec![], &[("1", 20)]);
        assert!(merge(a, b).servers.is_empty());
    }

    #[test]
    fn workspaces_merge_like_servers() {
        let ws = |name: &str, t: i64| Workspace {
            id: "w".into(),
            name: name.into(),
            color: "pine".into(),
            op_account: None,
            op_vault: None,
            op_key_fingerprint: None,
            op_key_item: None,
            op_key_title: None,
            updated_at: t,
        };
        let a = Data { workspaces: vec![ws("Werk", 10)], ..Data::default() };
        let b = Data { workspaces: vec![ws("Kantoor", 20)], ..Data::default() };
        assert_eq!(merge(a, b).workspaces[0].name, "Kantoor");
    }

    #[test]
    fn default_workspace_is_implicit() {
        let d = data(vec![server("1", "a", 1)], &[]);
        let ws = d.workspaces_or_default();
        assert_eq!((ws.len(), ws[0].id.as_str()), (1, DEFAULT_WORKSPACE));
        assert_eq!(d.workspace_of(&d.servers[0]).unwrap().name, Workspace::fallback().name);
    }

    #[test]
    fn newer_edit_beats_older_delete() {
        let a = data(vec![server("1", "a", 30)], &[]);
        let b = data(vec![], &[("1", 20)]);
        assert_eq!(merge(a, b).servers.len(), 1);
    }
}
