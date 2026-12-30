//! 回合级文件撤回快照。
//!
//! 这里只记录 write/edit/delete 工具实际触碰的文件。Shell、脚本和其它外部进程
//! 不经过这里，因此不会被标记为可撤回。

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::config;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct TurnManifest {
    session_id: String,
    turn_id: String,
    workspace: String,
    #[serde(default)]
    message_id: Option<String>,
    #[serde(default)]
    records: Vec<UndoRecord>,
    #[serde(default)]
    restored: bool,
    #[serde(default)]
    conflicts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UndoRecord {
    sequence: u64,
    path: String,
    before_exists: bool,
    before_hash: Option<String>,
    before_blob: Option<String>,
    after_exists: bool,
    after_hash: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UndoCapture {
    sequence: u64,
    path: String,
    before_exists: bool,
    before_hash: Option<String>,
    before_blob: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoStatus {
    pub available: bool,
    pub restored: bool,
    pub restored_count: usize,
    pub conflicts: Vec<String>,
}

pub struct UndoStore {
    dir: PathBuf,
    root: PathBuf,
    session_id: String,
    manifest: Mutex<TurnManifest>,
}

/// 当前正在执行的回合快照。文件工具只通过工作区根查找它，因此 shell/bash
/// 不会自动进入撤回记录。每个工作区同时只保留一个活动回合。
static ACTIVE_STORES: OnceLock<Mutex<HashMap<PathBuf, Arc<UndoStore>>>> = OnceLock::new();

fn active_stores() -> &'static Mutex<HashMap<PathBuf, Arc<UndoStore>>> {
    ACTIVE_STORES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn activate(session_id: &str, turn_id: &str, root: &Path) -> Result<Arc<UndoStore>> {
    let store = Arc::new(UndoStore::new(session_id, turn_id, root)?);
    active_stores().lock().unwrap().insert(root.to_path_buf(), store.clone());
    Ok(store)
}

pub fn active_for(root: &Path) -> Option<Arc<UndoStore>> {
    active_stores().lock().unwrap().get(root).cloned()
}

pub fn deactivate(root: &Path) {
    active_stores().lock().unwrap().remove(root);
}

pub fn finalize_active(session_id: &str, message_id: &str) -> Result<()> {
    let store = active_stores()
        .lock()
        .unwrap()
        .values()
        .find(|store| store.session_id == session_id)
        .cloned();
    if let Some(store) = store {
        store.finalize(message_id)?;
    }
    Ok(())
}

pub fn deactivate_session(session_id: &str) {
    active_stores().lock().unwrap().retain(|_, store| store.session_id != session_id);
}

impl UndoStore {
    pub fn new(session_id: &str, turn_id: &str, root: &Path) -> Result<Self> {
        let dir = config::global_sessions_dir().join(session_id).join("undo").join(turn_id);
        fs::create_dir_all(&dir).with_context(|| format!("创建撤回目录失败: {}", dir.display()))?;
        let manifest_path = dir.join("manifest.json");
        let manifest = if manifest_path.is_file() {
            serde_json::from_slice(&fs::read(&manifest_path)?)?
        } else {
            TurnManifest {
                session_id: session_id.to_string(),
                turn_id: turn_id.to_string(),
                workspace: root.to_string_lossy().to_string(),
                ..Default::default()
            }
        };
        Ok(Self { dir, root: root.to_path_buf(), session_id: session_id.to_string(), manifest: Mutex::new(manifest) })
    }

    pub fn turn_id(&self) -> String {
        self.manifest.lock().unwrap().turn_id.clone()
    }

    fn manifest_path(&self) -> PathBuf {
        self.dir.join("manifest.json")
    }

    fn save_manifest(&self, manifest: &TurnManifest) -> Result<()> {
        atomic_write_bytes(&self.manifest_path(), &serde_json::to_vec_pretty(manifest)?)
    }

    fn relative_path(&self, path: &Path) -> Result<String> {
        let rel = path
            .strip_prefix(&self.root)
            .map_err(|_| anyhow!("文件不在工作区内: {}", path.display()))?;
        Ok(rel.to_string_lossy().replace('\\', "/"))
    }

    /// 在文件锁内调用。快照失败时由调用方终止本次写入，避免产生无法撤回的记录。
    pub fn begin(&self, path: &Path) -> Result<UndoCapture> {
        let relative = self.relative_path(path)?;
        let before = if path.exists() {
            if !path.is_file() {
                return Err(anyhow!("撤回快照只支持普通文件: {}", relative));
            }
            Some(fs::read(path).with_context(|| format!("读取撤回快照失败: {}", path.display()))?)
        } else {
            None
        };
        let (before_exists, before_hash, before_blob) = match before {
            Some(bytes) => {
                let hash = hash_bytes(&bytes);
                let sequence = self.manifest.lock().unwrap().records.len() as u64 + 1;
                let name = format!("before-{sequence:04}.bin");
                atomic_write_bytes(&self.dir.join(&name), &bytes)?;
                (true, Some(hash), Some(name))
            }
            None => (false, None, None),
        };
        let sequence = self.manifest.lock().unwrap().records.len() as u64 + 1;
        Ok(UndoCapture { sequence, path: relative, before_exists, before_hash, before_blob })
    }

    /// 写入成功后调用，记录恢复前的最终哈希。
    pub fn commit(&self, capture: UndoCapture, path: &Path) -> Result<()> {
        let after = if path.exists() {
            if !path.is_file() {
                return Err(anyhow!("撤回记录只支持普通文件: {}", path.display()));
            }
            Some(fs::read(path).with_context(|| format!("读取撤回哈希失败: {}", path.display()))?)
        } else {
            None
        };
        let (after_exists, after_hash) = match after {
            Some(bytes) => (true, Some(hash_bytes(&bytes))),
            None => (false, None),
        };
        let mut manifest = self.manifest.lock().unwrap();
        manifest.records.push(UndoRecord {
            sequence: capture.sequence,
            path: capture.path,
            before_exists: capture.before_exists,
            before_hash: capture.before_hash,
            before_blob: capture.before_blob,
            after_exists,
            after_hash,
        });
        self.save_manifest(&manifest)
    }

    pub fn finalize(&self, message_id: &str) -> Result<()> {
        let mut manifest = self.manifest.lock().unwrap();
        manifest.message_id = Some(message_id.to_string());
        self.save_manifest(&manifest)
    }

    pub fn has_records(&self) -> bool {
        !self.manifest.lock().unwrap().records.is_empty()
    }
}

pub fn status_for(session_id: &str, message_id: &str) -> Result<UndoStatus> {
    let Some((_, manifest)) = find_manifest(session_id, message_id)? else {
        return Ok(UndoStatus { available: false, restored: false, restored_count: 0, conflicts: Vec::new() });
    };
    Ok(UndoStatus {
        available: !manifest.records.is_empty() && !manifest.restored,
        restored: manifest.restored,
        restored_count: 0,
        conflicts: manifest.conflicts,
    })
}

pub fn restore_turn(session_id: &str, message_id: &str) -> Result<UndoStatus> {
    let Some((manifest_path, mut manifest)) = find_manifest(session_id, message_id)? else {
        return Ok(UndoStatus { available: false, restored: false, restored_count: 0, conflicts: Vec::new() });
    };
    if manifest.restored {
        return Ok(UndoStatus { available: false, restored: true, restored_count: 0, conflicts: manifest.conflicts });
    }
    let root = PathBuf::from(&manifest.workspace);
    let turn_dir = manifest_path.parent().ok_or_else(|| anyhow!("撤回目录不存在"))?;
    let mut conflicts = Vec::new();
    let mut restored_count = 0usize;
    let pending: Option<HashSet<String>> = (!manifest.conflicts.is_empty()).then(|| manifest.conflicts.iter().cloned().collect());
    // 同一文件在一轮里可能被多次 write/edit。校验最后一次 after，恢复第一次 before，
    // 这样撤回的是整轮结果，而不是只退回最后一次工具调用。
    let mut grouped: BTreeMap<String, (UndoRecord, UndoRecord)> = BTreeMap::new();
    for record in &manifest.records {
        grouped
            .entry(record.path.clone())
            .and_modify(|(_, last)| *last = record.clone())
            .or_insert_with(|| (record.clone(), record.clone()));
    }
    for (relative, (first, last)) in grouped {
        if let Some(pending) = &pending {
            if !pending.contains(&relative) {
                continue;
            }
        }
        let path = safe_join(&root, &relative)?;
        if !matches_state(&path, last.after_exists, last.after_hash.as_deref())? {
            conflicts.push(relative);
            continue;
        }
        if first.before_exists {
            let Some(blob) = &first.before_blob else {
                conflicts.push(relative);
                continue;
            };
            let bytes = fs::read(turn_dir.join(blob))?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            atomic_write_bytes(&path, &bytes)?;
        } else if path.exists() {
            fs::remove_file(&path)?;
        }
        restored_count += 1;
    }
    manifest.conflicts = conflicts.clone();
    manifest.restored = conflicts.is_empty();
    atomic_write_bytes(&manifest_path, &serde_json::to_vec_pretty(&manifest)?)?;
    Ok(UndoStatus { available: !manifest.restored, restored: manifest.restored, restored_count, conflicts })
}

fn find_manifest(session_id: &str, message_id: &str) -> Result<Option<(PathBuf, TurnManifest)>> {
    let root = config::global_sessions_dir().join(session_id).join("undo");
    if !root.is_dir() {
        return Ok(None);
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path().join("manifest.json");
        if !path.is_file() {
            continue;
        }
        let manifest: TurnManifest = serde_json::from_slice(&fs::read(&path)?)?;
        if manifest.message_id.as_deref() == Some(message_id) {
            return Ok(Some((path, manifest)));
        }
    }
    Ok(None)
}

fn safe_join(root: &Path, relative: &str) -> Result<PathBuf> {
    let normalized = crate::tools::file::resolve_in(root, relative).map_err(|e| anyhow!(e))?;
    if !normalized.starts_with(root) {
        return Err(anyhow!("撤回路径超出工作区范围: {relative}"));
    }
    Ok(normalized)
}

fn matches_state(path: &Path, exists: bool, expected_hash: Option<&str>) -> Result<bool> {
    if !exists {
        return Ok(!path.exists());
    }
    if !path.is_file() {
        return Ok(false);
    }
    let bytes = fs::read(path)?;
    Ok(expected_hash.map(|expected| expected == hash_bytes(&bytes)).unwrap_or(false))
}

fn hash_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4()));
    fs::write(&tmp, bytes)?;
    match fs::rename(&tmp, path) {
        Ok(_) => Ok(()),
        Err(e) => {
            // Windows 不允许 rename 覆盖已有文件。删除目标后再重命名，
            // 仍保证临时文件先完整写入，失败时清理临时文件。
            if path.exists() {
                fs::remove_file(path)?;
                return fs::rename(&tmp, path).map_err(Into::into);
            }
            let _ = fs::remove_file(&tmp);
            Err(e.into())
        }
    }
}
