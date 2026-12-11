//! 回合级工作区快照 diff：bash/python 等脚本产出的文件没有 write/edit 工具步骤，
//! 前端变更清单从工具步骤派生会漏掉它们。回合前后各做一次工作区文件快照（相对路径 → mtime），
//! 差集即本回合真实产出，随助手消息持久化并下发。

use crate::agent::FsChange;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

/// 忽略目录名：构建产物 / 依赖 / 版本库 / 沙箱元数据——大工作区不至拖慢快照
fn is_ignored_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | "node_modules" | "target" | "target-msvc" | "dist" | ".qualia" | ".venv" | "__pycache__" | ".idea" | ".vscode"
    )
}

/// 目录快照：相对路径（正斜杠）→ mtime 毫秒
fn snapshot(root: &std::path::Path) -> BTreeMap<String, u128> {
    let mut map = BTreeMap::new();
    walk(root, root, &mut map);
    map
}

fn walk(root: &std::path::Path, dir: &std::path::Path, map: &mut BTreeMap<String, u128>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        let name = entry.file_name().to_string_lossy().to_string();
        if ft.is_dir() {
            if is_ignored_dir(&name) {
                continue;
            }
            walk(root, &entry.path(), map);
        } else {
            let Ok(meta) = entry.metadata() else { continue };
            let ms = meta
                .modified()
                .ok()
                .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let rel = entry
                .path()
                .strip_prefix(root)
                .unwrap_or(entry.path().as_path())
                .to_string_lossy()
                .replace('\\', "/");
            map.insert(rel, ms);
        }
    }
}

/// 回合级 diff：before → after。write = after 新出现；edit = 两侧都有但 mtime 变化；delete = before 独有
pub fn diff_changes(before: &BTreeMap<String, u128>, after: &BTreeMap<String, u128>) -> Vec<FsChange> {
    let mut out = Vec::new();
    for (p, m) in after {
        let op = match before.get(p) {
            None => "write",
            Some(m0) if m0 != m => "edit",
            _ => continue,
        };
        out.push(FsChange { path: p.clone(), op: op.to_string() });
    }
    for p in before.keys() {
        if !after.contains_key(p) {
            out.push(FsChange { path: p.clone(), op: "delete".to_string() });
        }
    }
    out
}

/// 会话工作区根（绑定优先，回落当前工作区）——与 api.rs resolve_ws_root 同口径
pub fn workspace_root(session_id: &str) -> Option<PathBuf> {
    if let Some(p) = crate::service::data_store::read_binding(session_id) {
        return Some(p);
    }
    crate::service::current_workspace()
}

/// 会话工作区快照（无工作区 = 空表）
pub fn snapshot_workspace(session_id: &str) -> BTreeMap<String, u128> {
    match workspace_root(session_id) {
        Some(root) => snapshot(&root),
        None => BTreeMap::new(),
    }
}
