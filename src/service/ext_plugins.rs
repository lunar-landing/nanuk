//! 外部插件（plugin-spec-v1）：`~/.nanuk/plugins/<id>/` 目录 + plugin.json（v1 类型：mcp 工具插件）。
//! 安装：zip 解压 / git clone → manifest 校验 → 目录落位；启停：plugins.json 持久化（与内置模块同一份停用集）；
//! 会话装配：chat.rs 读 enabled_mcp_entries() 并入 MCP 通道，工具按归属进注册表门禁（新会话生效）。
//! 卸载：整目录删除 + 停用集清除。内置模块 id 与外部插件 id 互斥（安装时校验）。

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

/// plugin.json（v1.1：type = "mcp"（工具型）| "view"（界面型）| "hybrid"（工具+界面）；
/// 实际校验按 faces 走：mcp 与 ui 至少具备其一，type 仅作展示语义）
#[derive(Deserialize, Clone, Serialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(rename = "type", default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub mcp: Option<McpEntry>,
    #[serde(default)]
    pub ui: Option<UiEntry>,
}

fn default_kind() -> String {
    "view".to_string()
}

/// 界面声明（v1.1）：entry 相对插件目录的网页入口；装载后占导航项 + 整栏视图（iframe 承载）
#[derive(Deserialize, Clone, Serialize)]
pub struct UiEntry {
    /// 入口页面相对路径（插件目录内，禁止 .. 与绝对路径）
    pub entry: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub order: u32,
}

/// MCP 服务声明（工具型插件的能力入口）
#[derive(Deserialize, Clone, Serialize)]
pub struct McpEntry {
    #[serde(default)]
    pub transport: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub headers: std::collections::HashMap<String, String>,
}

pub struct ExternalPlugin {
    pub manifest: PluginManifest,
    pub dir: PathBuf,
    pub enabled: bool,
}

pub fn plugins_root() -> PathBuf {
    crate::config::nanuk_home().join("plugins")
}

// ───────────────────────── 启停集（与内置模块共用 plugins.json） ─────────────────────────

static DISABLED: OnceLock<RwLock<HashSet<String>>> = OnceLock::new();

fn disabled() -> &'static RwLock<HashSet<String>> {
    DISABLED.get_or_init(|| RwLock::new(crate::server::modules::load_disabled_shared()))
}

/// 外部插件当前是否启用
pub fn is_enabled(id: &str) -> bool {
    !disabled().read().map(|s| s.contains(id)).unwrap_or(false)
}

/// 启停外部插件并持久化（未知 id = 目录不存在 → false）
pub fn set_enabled(id: &str, on: bool) -> bool {
    if !plugins_root().join(id).join("plugin.json").is_file() {
        return false;
    }
    {
        let mut set = disabled().write().expect("plugins lock");
        if on {
            set.remove(id);
        } else {
            set.insert(id.to_string());
        }
        crate::server::modules::save_disabled_shared(&set);
    }
    true
}

// ───────────────────────── 清单读取与校验 ─────────────────────────

fn parse_manifest(dir: &Path) -> Result<PluginManifest> {
    let path = dir.join("plugin.json");
    let text = std::fs::read_to_string(&path).map_err(|_| anyhow!("缺少 plugin.json（{}）", path.display()))?;
    let m: PluginManifest = serde_json::from_str(&text).map_err(|e| anyhow!("plugin.json 解析失败: {}", e))?;
    validate_manifest(&m)?;
    Ok(m)
}

fn validate_manifest(m: &PluginManifest) -> Result<()> {
    if !m.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') || m.id.is_empty() {
        return Err(anyhow!("插件 id 只允许小写字母/数字/连字符（如 weather-query）"));
    }
    if crate::server::modules::is_builtin(&m.id) {
        return Err(anyhow!("插件 id「{}」与内置模块冲突", m.id));
    }
    if m.name.trim().is_empty() {
        return Err(anyhow!("插件 name 不能为空"));
    }
    // faces 校验：mcp（工具）与 ui（界面）至少具备其一
    if m.mcp.is_none() && m.ui.is_none() {
        return Err(anyhow!("插件需要提供 mcp（工具型）或 ui（界面型）声明至少一项"));
    }
    if let Some(mcp) = &m.mcp {
        match mcp.transport.as_str() {
            "streamable-http" | "http-sse" => {
                if mcp.url.trim().is_empty() {
                    return Err(anyhow!("网络型传输需要 mcp.url"));
                }
            }
            "stdio" => {
                if mcp.command.trim().is_empty() {
                    return Err(anyhow!("stdio 传输需要 mcp.command"));
                }
            }
            other => return Err(anyhow!("不支持的 mcp.transport：{}", other)),
        }
    }
    if let Some(ui) = &m.ui {
        let entry = ui.entry.replace('\\', "/");
        if entry.is_empty() || entry.starts_with('/') || entry.split('/').any(|seg| seg == "..") {
            return Err(anyhow!("ui.entry 必须是插件目录内的相对路径（禁止绝对路径与 ..）"));
        }
    }
    Ok(())
}

/// 按 id 读取单个外部插件清单（无则 None）
pub fn manifest_of(id: &str) -> Option<PluginManifest> {
    parse_manifest(&plugins_root().join(id)).ok()
}

/// 全部外部插件（目录扫描 + 启停状态合并）
pub fn list() -> Vec<ExternalPlugin> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(plugins_root()) else {
        return out;
    };
    for e in entries.flatten() {
        let dir = e.path();
        if !dir.is_dir() || e.file_name().to_string_lossy().starts_with(".staging-") {
            continue;
        }
        if let Ok(manifest) = parse_manifest(&dir) {
            out.push(ExternalPlugin { manifest, dir: dir.clone(), enabled: is_enabled(&dir.file_name().unwrap_or_default().to_string_lossy()) });
        }
    }
    out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    out
}

/// 会话装配用：启用的 mcp 型插件条目（id / 声明 / 目录）——凡带 mcp 声明的启用插件（含工具+界面混合型）
pub fn enabled_mcp_entries() -> Vec<(String, McpEntry, PathBuf)> {
    list()
        .into_iter()
        .filter(|p| p.enabled && p.manifest.mcp.is_some())
        .filter_map(|p| p.manifest.mcp.clone().map(|m| (p.manifest.id, m, p.dir)))
        .collect()
}

// ───────────────────────── 安装（zip / git） ─────────────────────────

/// 从 zip 字节安装：解压 → 定位 plugin.json（根或单层包装目录）→ 校验 → 落位 plugins/<id>
pub fn install_zip(bytes: &[u8]) -> Result<PluginManifest> {
    extract_zip(bytes, None)
}

pub fn install_market_zip(bytes: &[u8], id: &str, version: &str) -> Result<PluginManifest> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().map_err(|_| anyhow!("插件安装繁忙"))?;
    extract_zip(bytes, Some((id, version)))
}

fn extract_zip(bytes: &[u8], expected: Option<(&str, &str)>) -> Result<PluginManifest> {
    let staging = staging_dir();
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    let result = (|| {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
        let mut remaining = 128_u64 * 1024 * 1024;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            if expected.is_some() {
                remaining = remaining.checked_sub(file.size()).ok_or_else(|| anyhow!("插件解压超过 128 MiB"))?;
            }
            let Some(rel) = file.enclosed_name().map(|p| p.to_path_buf()) else {
                continue; // 防穿越：跳过非法路径条目
            };
            let target = staging.join(&rel);
            if file.is_dir() {
                std::fs::create_dir_all(&target)?;
            } else {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut out = std::fs::File::create(&target)?;
                std::io::copy(&mut file, &mut out)?;
            }
        }
        install_from_staging(&staging, expected)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// 从 git 仓库安装：浅克隆 → 定位 plugin.json → 校验 → 落位
pub fn install_git(url: &str) -> Result<PluginManifest> {
    let url = url.trim().to_string();
    if url.is_empty()
        || (!url.starts_with("http://")
            && !url.starts_with("https://")
            && !url.starts_with("git@")
            && !url.starts_with("file://"))
    {
        return Err(anyhow!("请提供 http(s)、git@ 或 file:// 形式的仓库地址"));
    }
    let staging = staging_dir();
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    let result = (|| {
        let out = std::process::Command::new("git")
            .args(["clone", "--depth", "1", &url, staging.to_string_lossy().as_ref()])
            .output()
            .map_err(|e| anyhow!("git 不可用：{}", e))?;
        if !out.status.success() {
            return Err(anyhow!("git clone 失败: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        install_from_staging(&staging, None)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

/// 暂存目录 → 校验 → 落位（plugin.json 在暂存根或单层子目录均可）
fn version_parts(version: &str) -> Result<[u32; 3]> {
    version.split('.').map(str::parse).collect::<Result<Vec<u32>, _>>()?
        .try_into().map_err(|_| anyhow!("无法比较插件版本"))
}

fn install_from_staging(staging: &Path, expected: Option<(&str, &str)>) -> Result<PluginManifest> {
    let (manifest, src_dir) = locate_manifest(staging)?;
    let target = staging.parent().ok_or_else(|| anyhow!("缺少插件目录"))?.join(&manifest.id);
    if let Some((id, version)) = expected {
        anyhow::ensure!(manifest.id == id && manifest.version == version, "插件 ID 或版本与市场不符");
        if let Some(ui) = &manifest.ui {
            anyhow::ensure!(src_dir.join(&ui.entry).is_file(), "插件缺少入口文件");
        }
    }
    let backup = staging.with_extension("backup");
    let updating = target.exists() && expected.is_some();
    if updating {
        let old = parse_manifest(&target)?;
        anyhow::ensure!(old.id == manifest.id && version_parts(&manifest.version)? > version_parts(&old.version)?, "已安装相同或更高版本");
        std::fs::rename(&target, &backup)?;
    } else if target.exists() {
        return Err(anyhow!("插件「{}」已安装（如需重装请先卸载）", manifest.id));
    }
    if let Err(e) = std::fs::rename(src_dir, &target) {
        if updating && std::fs::rename(&backup, &target).is_err() {
            return Err(anyhow!("恢复旧版失败，备份保存在 {}", backup.display()));
        }
        return Err(e.into());
    }
    if updating {
        let _ = std::fs::remove_dir_all(backup);
    }
    // 清掉可能残留的空包装层与 .git（git 安装携带，属于开发产物非运行资产）
    let _ = std::fs::remove_dir_all(target.join(".git"));
    Ok(manifest)
}

fn locate_manifest(staging: &Path) -> Result<(PluginManifest, PathBuf)> {
    if staging.join("plugin.json").is_file() {
        let m = parse_manifest(staging)?;
        // 单目录直落：整目录拷到 plugins/<id>
        return Ok((m, staging.to_path_buf()));
    }
    // 单层包装目录（GitHub zipball 式）：找唯一含 plugin.json 的子目录
    let mut hits = Vec::new();
    for e in std::fs::read_dir(staging)?.flatten() {
        if e.path().join("plugin.json").is_file() {
            hits.push(e.path());
        }
    }
    if hits.len() == 1 {
        let dir = hits.remove(0);
        let m = parse_manifest(&dir)?;
        return Ok((m, dir));
    }
    Err(anyhow!("zip 包根目录（或唯一子目录）需包含 plugin.json"))
}

fn staging_dir() -> PathBuf {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    plugins_root().join(format!(".staging-{}", n))
}

/// 卸载：删目录 + 清停用集（内置模块不可走此路径，id 冲突已在安装时校验）
pub fn uninstall(id: &str) -> Result<()> {
    let dir = plugins_root().join(id);
    if !dir.join("plugin.json").is_file() {
        return Err(anyhow!("外部插件「{}」不存在", id));
    }
    std::fs::remove_dir_all(&dir)?;
    {
        let mut set = disabled().write().expect("plugins lock");
        set.remove(id);
        crate::server::modules::save_disabled_shared(&set);
    }
    Ok(())
}

#[cfg(test)]
mod market_tests {
    use super::*;

    #[test]
    fn market_upgrade_checks_identity_and_version_before_replacing() {
        let root = std::env::temp_dir().join(format!("nanuk-market-{}-{}", std::process::id(), crate::util::now_millis()));
        let stage = root.join(".staging-test");
        let target = root.join("sample");
        let prepare = |version: &str| {
            std::fs::create_dir_all(&stage).unwrap();
            let manifest = serde_json::json!({"id":"sample","name":"Sample","version":version,"ui":{"entry":"index.html"}});
            std::fs::write(stage.join("plugin.json"), manifest.to_string()).unwrap();
            std::fs::write(stage.join("index.html"), version).unwrap();
        };
        prepare("0.9.0");
        install_from_staging(&stage, Some(("sample", "0.9.0"))).unwrap();
        prepare("0.10.0");
        assert!(install_from_staging(&stage, None).is_err());
        assert!(install_from_staging(&stage, Some(("other", "0.10.0"))).is_err());
        assert!(install_from_staging(&stage, Some(("sample", "1.0.0"))).is_err());
        assert_eq!(parse_manifest(&target).unwrap().version, "0.9.0");
        install_from_staging(&stage, Some(("sample", "0.10.0"))).unwrap();
        for v in ["0.10.0", "0.9.0"] {
            prepare(v);
            assert!(install_from_staging(&stage, Some(("sample", v))).is_err());
        }
        assert_eq!(std::fs::read_to_string(target.join("index.html")).unwrap(), "0.10.0");
        std::fs::remove_dir_all(root).unwrap();
    }
}
