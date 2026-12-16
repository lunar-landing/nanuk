//! 路径唯一权威：全局桶布局 / binding.json / 派生沙箱迁移（对齐 WorkspaceDataStore.java）。
//!
//! 布局：会话数据全部在 `~/.nanuk/sessions/{sid}/`（session.json/memory.json/
//! title.txt/binding.json/files/）；Agent 根 = binding.json 指向的项目路径（有绑定）或
//! `~/.nanuk/workspaces/{sid}` 派生沙箱（无绑定）。项目目录零会话数据写入。

use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

use crate::config;

pub fn sessions_dir() -> PathBuf {
    config::global_sessions_dir()
}

pub fn session_dir(session_id: &str) -> PathBuf {
    sessions_dir().join(session_id)
}

pub fn binding_file(session_id: &str) -> PathBuf {
    session_dir(session_id).join("binding.json")
}

pub fn title_file(session_id: &str) -> PathBuf {
    session_dir(session_id).join("title.txt")
}

/// 归档标记文件（内容 = 归档时刻毫秒时间戳；存在即已归档，数据本体不动）
pub fn archived_file(session_id: &str) -> PathBuf {
    session_dir(session_id).join("archived")
}

/// 会话创建时刻文件（内容 = 毫秒时间戳）。create 时落盘：无消息会话的 createdAt 权威来源，
/// 否则列表只能从首条消息取值（bind 建目录后无消息 → 恒 0、排序失真，审计实录）。
pub fn created_file(session_id: &str) -> PathBuf {
    session_dir(session_id).join("created")
}

pub fn write_created(session_id: &str, millis: i64) -> Result<()> {
    fs::create_dir_all(session_dir(session_id))?;
    crate::util::atomic_write(&created_file(session_id), &millis.to_string())
}

/// 读创建时刻（未落盘 = None；旧会话由 scan 慢路径回填）
pub fn read_created(session_id: &str) -> Option<i64> {
    fs::read_to_string(created_file(session_id)).ok()?.trim().parse().ok()
}

/// 归档时刻（未归档 = None）
pub fn session_archived_at(session_id: &str) -> Option<i64> {
    fs::read_to_string(archived_file(session_id)).ok()?.trim().parse().ok()
}

/// 置/清归档标记（归档只写标记文件，历史/绑定/附件/派生沙箱全保留）
pub fn set_session_archived(session_id: &str, archived: bool) -> Result<()> {
    if archived {
        fs::create_dir_all(session_dir(session_id))?;
        crate::util::atomic_write(&archived_file(session_id), &crate::util::now_millis().to_string())?;
    } else {
        let _ = fs::remove_file(archived_file(session_id));
    }
    Ok(())
}

pub fn attachments_dir(session_id: &str) -> PathBuf {
    session_dir(session_id).join("files")
}

/// 附件仓库旧名惰性迁移（attachments → files）
pub fn ensure_attachments_dir(session_id: &str) -> PathBuf {
    let dir = session_dir(session_id).join("attachments");
    if dir.exists() {
        let target = attachments_dir(session_id);
        let _ = fs::rename(&dir, &target);
    }
    let target = attachments_dir(session_id);
    let _ = fs::create_dir_all(&target);
    target
}

/// 剥掉 Windows canonicalize 的 \\?\ verbatim 前缀（对齐 Java normalize 语义）
pub fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p
    }
}

/// 读 binding.json → Some(项目路径)（不存在 = 未绑定 = 派生沙箱）
pub fn read_binding(session_id: &str) -> Option<PathBuf> {
    let text = fs::read_to_string(binding_file(session_id)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let ws = v["workspace"].as_str()?;
    if ws.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(ws))
}

/// 写 binding（normalize 绝对路径；None = 解绑删文件）
pub fn write_binding(session_id: &str, workspace: Option<&Path>) -> Result<()> {
    match workspace {
        Some(ws) => {
            let abs = strip_verbatim(std::fs::canonicalize(ws).unwrap_or_else(|_| ws.to_path_buf()));
            let v = serde_json::json!({ "workspace": abs.to_string_lossy() });
            crate::util::atomic_write(&binding_file(session_id), &crate::util::to_json_tab(&v))?;
        }
        None => {
            delete_binding(session_id);
        }
    }
    Ok(())
}

pub fn delete_binding(session_id: &str) {
    let _ = fs::remove_file(binding_file(session_id));
}

/// 派生沙箱目录（config.json 顶层 derivedWorkspaceDir 可重定位，每次现读）
pub fn derived_workspace_dir() -> PathBuf {
    if let Ok(cfg) = crate::config::Config::load() {
        if let Some(d) = &cfg.derived_workspace_dir {
            if !d.trim().is_empty() {
                return PathBuf::from(d);
            }
        }
    }
    config::default_workspaces_dir()
}

/// 派生沙箱路径：{derived}/{sid}（双候选迁移：默认根 ↔ 自定义根 + 旧版 sessions/{sid}/workspace）
pub fn resolve_derived_with_migration(session_id: &str) -> PathBuf {
    let default_root = config::default_workspaces_dir();
    let custom_root = derived_workspace_dir();
    let candidates = [
        custom_root.join(session_id),
        default_root.join(session_id),
        session_dir(session_id).join("workspace"), // 旧版结构
    ];
    for c in &candidates {
        if c.is_dir() {
            let target = derived_workspace_dir().join(session_id);
            if c != &target {
                let _ = fs::create_dir_all(target.parent().unwrap());
                let _ = fs::rename(c, &target);
            }
            return derived_workspace_dir().join(session_id);
        }
    }
    // 不存在 → 在当前派生根建
    let target = derived_workspace_dir().join(session_id);
    let _ = fs::create_dir_all(&target);
    target
}

/// 删除派生工作区（三候选兜底清理）
pub fn delete_derived_workspace(session_id: &str) {
    let default_root = config::default_workspaces_dir();
    let custom_root = derived_workspace_dir();
    for c in [custom_root.join(session_id), default_root.join(session_id), session_dir(session_id).join("workspace")] {
        if c.is_dir() {
            let _ = fs::remove_dir_all(&c);
        }
    }
}

/// 项目内旧会话惰性搬移：{ws}/.qualia/sessions/{sid} → 全局桶（幂等，失败不中断）
pub fn migrate_project_sessions(workspace: &Path) {
    let project_sessions = workspace.join(".qualia").join("sessions");
    if !project_sessions.is_dir() {
        return;
    }
    let _ = fs::create_dir_all(sessions_dir());
    if let Ok(rd) = fs::read_dir(&project_sessions) {
        for entry in rd.flatten() {
            let sid = entry.file_name().to_string_lossy().to_string();
            let src = entry.path();
            let dst = sessions_dir().join(&sid);
            if !src.is_dir() {
                continue;
            }
            if dst.exists() {
                continue; // 已迁移过（逐项搬移不覆盖）
            }
            if fs::rename(&src, &dst).is_err() {
                continue; // 权限/占用 → 留在原地，下次重试
            }
            // 补写 binding（若该项目此前有会话数据，则其归属即该项目）
            if read_binding(&sid).is_none() {
                let _ = write_binding(&sid, Some(workspace));
            }
        }
    }
    cleanup_project_qualia(workspace);
}

/// 搬空后清理项目内空 sessions/skills/memory/.qualia 目录（非空保留）
fn cleanup_project_qualia(workspace: &Path) {
    let q = workspace.join(".qualia");
    for sub in ["sessions", "skills", "memory"] {
        let dir = q.join(sub);
        if dir.is_dir() && fs::read_dir(&dir).map(|mut d| d.next().is_none()).unwrap_or(false) {
            let _ = fs::remove_dir(&dir);
        }
    }
    if q.is_dir() && fs::read_dir(&q).map(|mut d| d.next().is_none()).unwrap_or(false) {
        let _ = fs::remove_dir(&q);
    }
}

/// 删除会话的全部磁盘痕迹（binding 已由调用方先行处理时仍幂等）
pub fn delete_session_artifacts(session_id: &str) {
    delete_binding(session_id);
    delete_derived_workspace(session_id);
    let _ = fs::remove_dir_all(session_dir(session_id));
}

/// 删除会话目录但保留派生沙箱（deleteSession 顺序：binding→派生→memory→附件→title→空目录）
pub fn remove_session_dir_if_empty(session_id: &str) {
    let dir = session_dir(session_id);
    if dir.is_dir() && fs::read_dir(&dir).map(|mut d| d.next().is_none()).unwrap_or(false) {
        let _ = fs::remove_dir(&dir);
    }
}
