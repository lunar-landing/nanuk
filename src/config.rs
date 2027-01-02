//! 配置层：config.json 读写 / ${ENV_VAR} 展开 / 旧版迁移 / 模型客户端构造 / workspaces.json 历史。
//! 对齐 CodeAgentConfig / CodeAgentModelConfig / CodeAgentMcpServerConfig / WorkspaceHistory。

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::model::ChatCompletions;
use crate::util::now_millis;

/// Nanuk 主目录：~/.nanuk（全局桶根）
pub fn nanuk_home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let new_home = dirs_home().join(".nanuk");
        let _ = std::fs::create_dir_all(&new_home);
        // 旧版（Nanook 时代）数据迁移只在进程首次解析主目录时执行一次。
        // 后续会话路径读取直接复用结果，避免每个请求重复扫描旧目录。
        let old_home = dirs_home().join(".nanook");
        if old_home.is_dir() {
            const MIGRATE: &[&str] = &[
                "AGENT.md", "config.json", "desktop.json", "memories.json", "schedules.json",
                "workspaces.json", "tui-history.txt", "sessions", "skills", "materials", "usage",
            ];
            let mut moved_any = false;
            for item in MIGRATE {
                let src = old_home.join(item);
                let dst = new_home.join(item);
                // 配置类旧覆盖新（老用户设置优先于首次启动写入的默认值）；目录类不覆盖已存在
                if src.is_file() {
                    let _ = std::fs::rename(&src, &dst);
                    moved_any = true;
                } else if src.is_dir() && !dst.exists()
                    && std::fs::rename(&src, &dst).is_ok() {
                        moved_any = true;
                }
            }
            if moved_any {
                eprintln!("[nanuk] 已从 {} 迁移数据 → {}", old_home.display(), new_home.display());
            }
        }
        new_home
    }).clone()
}

/// 旧版主目录（~/.qualia）：仅作迁移来源，只读不改
pub fn legacy_home() -> PathBuf {
    dirs_home().join(".qualia")
}

fn dirs_home() -> PathBuf {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

pub fn global_config_dir() -> PathBuf {
    nanuk_home()
}

pub fn global_config_file() -> PathBuf {
    global_config_dir().join("config.json")
}

pub fn global_skills_dir() -> PathBuf {
    global_config_dir().join("skills")
}

pub fn global_agent_md() -> PathBuf {
    global_config_dir().join("AGENT.md")
}

pub fn global_sessions_dir() -> PathBuf {
    global_config_dir().join("sessions")
}

pub fn default_workspaces_dir() -> PathBuf {
    global_config_dir().join("workspaces")
}

/// 模型配置（对齐 CodeAgentModelConfig）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModelConfig {
    pub name: String,
    #[serde(default)]
    pub provider: String,
    /// pay-as-you-go / token-plan / coding-plan / free / enterprise
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// 上下文窗口 tokens（可选;监控页按此窗口与价格估算成本）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<i64>,
    /// 每百万 tokens 单价（可选;填了「用量」页才显示花费估算）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_per_mtok: Option<f64>,
}

/// MCP 服务器配置（对齐 CodeAgentMcpServerConfig）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct McpServerConfig {
    pub name: String,
    #[serde(default)]
    pub transport: String, // streamable-http | http-sse | stdio
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

/// 桌面宠物配置（桌面壳 pet 窗读取；缺省 = 开启·中号·全透明度·气泡开·牛哞形象）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PetConfig {
    /// 宠物窗显隐总开关
    pub enabled: bool,
    /// 尺寸档：small | medium | large
    pub size: String,
    /// 窗口不透明度（0.4~1.0）
    pub opacity: f32,
    /// 顶部任务气泡
    pub bubble: bool,
    /// 宠物资源包 ID，默认 niumou
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
}

impl Default for PetConfig {
    fn default() -> Self {
        Self { enabled: true, size: "medium".into(), opacity: 1.0, bubble: true, character: None }
    }
}

/// Agent 循环默认上限。保持有限值，避免模型在异常状态下无限调用工具。
pub const DEFAULT_MAX_ITERATIONS: u32 = 1024;

/// 主配置（对齐 CodeAgentConfig 字段面）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_path: Option<String>,
    #[serde(default)]
    pub default_model: String,
    #[serde(default)]
    pub models: Vec<ModelConfig>,
    #[serde(default)]
    pub mcp_servers: Vec<McpServerConfig>,
    #[serde(default)]
    pub disabled_skills: Vec<String>,
    #[serde(default)]
    pub disabled_tools: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_workspace_dir: Option<String>,
    /// ReAct 循环最大迭代数（缺省 = 1024；camelCase 序列化为 maxIterations）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_iterations: Option<u32>,
    /// 桌面宠物（缺省 = None，壳层按 PetConfig::default 处理）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pet: Option<PetConfig>,
    /// 工具结果行数帽（truncate v2 双帽之一；0 = 关闭该帽；AB 对照开关）
    #[serde(default = "default_tool_max_lines")]
    pub tool_result_max_lines: usize,
    /// 工具结果字节帽（truncate v2 双帽之一；0 = 关闭该帽；AB 对照开关）
    #[serde(default = "default_tool_max_bytes")]
    pub tool_result_max_bytes: usize,
    /// 上下文切点压缩开关（阶段 2 水位检查；false = 关，AB 对照开关）
    #[serde(default = "default_true")]
    pub compact_enabled: bool,
    /// 触发保留区 tokens：真实读数 > 窗口 − reserve 时压缩（pi 同构；调整它 = 调整触发点）
    #[serde(default = "default_compact_reserve")]
    pub compact_reserve_tokens: u32,
    /// 压缩预算显式覆盖（maxContextTokens）：设置后压缩触发线直接用它；
    /// None = 按模型窗口派生（窗口/2，16k~120k 钳制）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_context_tokens: Option<i64>,
    /// 历史原生消息对回喂开关（阶段 3；false = 旧旁白形态，AB 对照开关）
    #[serde(default = "default_true")]
    pub history_native_pairs: bool,
    /// 压缩时保留最近原文 tokens（pi keepRecentTokens；近期细节零丢失）
    #[serde(default = "default_compact_keep_recent")]
    pub compact_keep_recent_tokens: u32,
    /// 摘要压缩开关（路径①滞回摘要压缩；false = 关，超预算仅滑窗兜底硬截）
    #[serde(default = "default_true")]
    pub summary_compression_enabled: bool,
    /// 历史压缩触发线（预算百分比 50~95；默认 80）
    #[serde(default = "default_compact_trigger_pct")]
    pub compact_trigger_pct: u32,
    /// 历史压缩预算钳制上限 tokens（自动派生 window/2 的天花板 16k~2M；默认 500k）
    #[serde(default = "default_compact_budget_clamp")]
    pub compact_budget_clamp: u64,
}

fn default_tool_max_lines() -> usize {
    crate::truncate::DEFAULT_MAX_LINES
}

fn default_tool_max_bytes() -> usize {
    crate::truncate::DEFAULT_MAX_BYTES
}

fn default_compact_reserve() -> u32 {
    crate::compact::DEFAULT_COMPACT_RESERVE
}

fn default_compact_keep_recent() -> u32 {
    crate::compact::DEFAULT_COMPACT_KEEP_RECENT
}

fn default_compact_trigger_pct() -> u32 {
    80
}

fn default_compact_budget_clamp() -> u64 {
    500_000
}

impl Default for Config {
    /// 手工 Default：双帽缺省开 + 切点压缩缺省开（derive 出来是 0/false，fresh 装机会静默失去防护）
    fn default() -> Self {
        Self {
            workspace_path: None,
            default_model: String::new(),
            models: Vec::new(),
            mcp_servers: Vec::new(),
            disabled_skills: Vec::new(),
            disabled_tools: Vec::new(),
            derived_workspace_dir: None,
            max_iterations: None,
            pet: None,
            tool_result_max_lines: crate::truncate::DEFAULT_MAX_LINES,
            tool_result_max_bytes: crate::truncate::DEFAULT_MAX_BYTES,
            compact_enabled: true,
            compact_reserve_tokens: crate::compact::DEFAULT_COMPACT_RESERVE,
            max_context_tokens: None,
            compact_keep_recent_tokens: crate::compact::DEFAULT_COMPACT_KEEP_RECENT,
            history_native_pairs: true,
            summary_compression_enabled: true,
            compact_trigger_pct: 80,
            compact_budget_clamp: 500_000,
        }
    }
}

impl Config {
    /// 读配置（含旧版 ~/.qualia/qualia-code.json 迁移；文件缺失返回空配置不报错）
    pub fn load() -> Result<Self> {
        migrate_legacy_config();
        let path = global_config_file();
        if !path.exists() {
            return Ok(Config::default());
        }
        let text = std::fs::read_to_string(&path).with_context(|| format!("读取配置失败: {}", path.display()))?;
        let mut cfg: Config = serde_json::from_str(&text).unwrap_or_default();
        cfg.resolve_env_vars();
        cfg.decrypt_secrets();
        Ok(cfg)
    }

    /// 敏感字段解密（加载入口）：dpapi: 前缀值解回明文；明文向后兼容原样
    fn decrypt_secrets(&mut self) {
        for m in &mut self.models {
            if !m.api_key.is_empty() {
                m.api_key = crate::secrets::decrypt_if_enc(&m.api_key);
            }
        }
        for s in &mut self.mcp_servers {
            for v in s.headers.values_mut() {
                if !v.is_empty() {
                    *v = crate::secrets::decrypt_if_enc(v);
                }
            }
        }
    }

    /// 敏感字段加密（存盘入口）：明文值加密为 dpapi: 前缀；空值/已加密/${ENV} 原样
    fn encrypt_secrets(&mut self) {
        for m in &mut self.models {
            m.api_key = crate::secrets::encrypt_if_plain(&m.api_key);
        }
        for s in &mut self.mcp_servers {
            for v in s.headers.values_mut() {
                *v = crate::secrets::encrypt_if_plain(v);
            }
        }
    }

    /// ${ENV_VAR} 替换：模型 apiKey、MCP url 与 headers（未命中占位保留原样）
    pub fn resolve_env_vars(&mut self) {
        let re = regex::Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)\}").unwrap();
        let resolve = |s: &str| -> String {
            re.replace_all(s, |c: &regex::Captures| {
                std::env::var(&c[1]).unwrap_or_else(|_| c[0].to_string())
            })
            .to_string()
        };
        for m in &mut self.models {
            m.api_key = resolve(&m.api_key);
        }
        for s in &mut self.mcp_servers {
            s.url = resolve(&s.url);
            for v in s.headers.values_mut() {
                *v = resolve(v);
            }
        }
    }

    pub fn current_model(&self) -> Option<&ModelConfig> {
        self.models
            .iter()
            .find(|m| m.name == self.default_model)
            .or_else(|| self.models.first())
    }

    pub fn save(&self) -> Result<()> {
        // 存盘前加密敏感字段（api_key / mcp headers）：只动序列化副本，内存保持明文
        let mut out = self.clone();
        out.encrypt_secrets();
        let text = crate::util::to_json_tab(&serde_json::to_value(out)?);
        crate::util::atomic_write(&global_config_file(), &text)
    }

    /// 构造默认模型客户端（apiKey 空时返回 None）
    pub fn create_default_model(&self) -> Result<Option<ChatCompletions>> {
        match self.current_model() {
            Some(m) if !m.api_key.is_empty() => Ok(Some(create_model_for(m))),
            _ => Ok(None),
        }
    }
}

/// 按模型配置构造客户端（对齐 ChatService.createChatModelByConfig：provider 分派 + baseUrl 补 /chat/completions）
pub fn create_model_for(m: &ModelConfig) -> ChatCompletions {
    ChatCompletions::new(
        m.api_key.clone(),
        if m.model.is_empty() { String::new() } else { m.model.clone() },
        &m.provider,
        &m.r#type,
        m.base_url.as_deref().unwrap_or(""),
    )
}

fn migrate_legacy_config() {
    // Nanuk 一次性迁移：旧 ~/.qualia/code → ~/.nanuk（逐项合并：仅当目标项缺失时 copy；
    // copy 而非 move——旧目录原样保留作备份；逐项+缺失守卫天然幂等，不怕并发进程先建新目录）
    let old_dir = legacy_home().join("code");
    let new_dir = nanuk_home();
    if old_dir.is_dir() {
        let _ = std::fs::create_dir_all(&new_dir);
        if let Ok(rd) = std::fs::read_dir(&old_dir) {
            for entry in rd.flatten() {
                let to = new_dir.join(entry.file_name());
                if to.exists() {
                    continue; // 新目录已有同项（如 tui-history.txt），以新为准
                }
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if is_dir {
                    let _ = copy_dir_recursive(&entry.path(), &to);
                } else {
                    let _ = std::fs::copy(entry.path(), &to);
                }
            }
        }
        return; // 逐项迁移已覆盖整体与散文件两种旧布局
    }
    // 更早布局迁移链（~/.qualia 散文件时代，无 code 子目录）
    let legacy = legacy_home().join("qualia-code.json");
    let target = global_config_file();
    if legacy.exists() && !target.exists() {
        let _ = std::fs::create_dir_all(global_config_dir());
        let _ = std::fs::copy(&legacy, &target);
        // 原文件保留（对齐 migrateLegacyConfigIfNeeded）
    }
    let legacy_ws = legacy_home().join("workspaces.json");
    let target_ws = global_config_dir().join("workspaces.json");
    if legacy_ws.exists() && !target_ws.exists() {
        let _ = std::fs::create_dir_all(global_config_dir());
        let _ = std::fs::copy(&legacy_ws, &target_ws);
    }
    let legacy_skills = legacy_home().join("skills");
    let target_skills = global_skills_dir();
    if legacy_skills.is_dir() && !target_skills.exists() {
        let _ = std::fs::create_dir_all(global_config_dir());
        let _ = copy_dir_recursive(&legacy_skills, &target_skills);
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

// ───────────────────────── 工作区历史（对齐 WorkspaceHistory） ─────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceRef {
    pub path: String,
    #[serde(rename = "lastOpened")]
    pub last_opened: String, // ISO-8601
    /// 归档标记：true = 从最近列表/侧栏分组隐藏，数据本体不动（设置 → 归档可恢复）
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    #[serde(default, rename = "archivedAt", skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<String>, // ISO-8601
    /// 置顶标记：true = 会话列表编码模式下该项目组浮顶（组间按 pinnedAt 降序）
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(default, rename = "pinnedAt", skip_serializing_if = "Option::is_none")]
    pub pinned_at: Option<String>, // ISO-8601
}

const MAX_RECENT: usize = 10;

pub fn workspaces_file() -> PathBuf {
    global_config_dir().join("workspaces.json")
}

/// 记录最近打开（头部插入、路径去重 Windows 不分大小写、活跃项上限 10）。
/// 重新打开已归档项目 = 隐式恢复（去重后新条目 archived=false）；归档项不占活跃上限、不被截断。
pub fn record_workspace(path: &Path) {
    let mut list = list_recent_raw();
    let norm = normalize_ws(path);
    list.retain(|r| !r.path.eq_ignore_ascii_case(&norm));
    list.insert(
        0,
        WorkspaceRef {
            path: norm,
            last_opened: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Nanos, true),
            archived: false,
            archived_at: None,
            pinned: false,
            pinned_at: None,
        },
    );
    let mut active: Vec<WorkspaceRef> = list.iter().filter(|r| !r.archived).cloned().collect();
    active.truncate(MAX_RECENT);
    let archived: Vec<WorkspaceRef> = list.iter().filter(|r| r.archived).cloned().collect();
    active.extend(archived);
    save_recent(&active);
}

fn normalize_ws(p: &Path) -> String {
    let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let mut s = abs.to_string_lossy().to_string();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest.to_string();
    }
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s
    }
}

fn list_recent_raw() -> Vec<WorkspaceRef> {
    let Ok(text) = std::fs::read_to_string(workspaces_file()) else { return Vec::new() };
    serde_json::from_str::<RecentList>(&text).map(|r| r.recent).unwrap_or_default()
}

#[derive(Serialize, Deserialize)]
struct RecentList {
    #[serde(default)]
    recent: Vec<WorkspaceRef>,
}

fn save_recent(list: &[WorkspaceRef]) {
    let v = serde_json::json!({ "recent": list });
    let _ = crate::util::atomic_write(&workspaces_file(), &crate::util::to_json_tab(&v));
}

/// 最近列表（附带 name/exists/lastOpened；对齐 WorkspaceHistory.list）；已归档项目不出现
pub fn list_recent() -> Vec<(String, String, bool, String)> {
    list_recent_raw()
        .into_iter()
        .filter(|r| !r.archived)
        .map(|r| {
            let name = Path::new(&r.path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| r.path.clone());
            let exists = Path::new(&r.path).is_dir();
            (r.path, name, exists, r.last_opened)
        })
        .collect()
}

/// 最近仍存在的工作区（serve/TUI/桌面静默复用）；已归档项目不参与静默复用
pub fn latest_valid() -> Option<PathBuf> {
    list_recent_raw()
        .into_iter()
        .filter(|r| !r.archived)
        .map(|r| PathBuf::from(&r.path))
        .find(|p| p.is_dir())
}

/// 工作区路径匹配键：不分大小写 + Windows 下 / 与 \ 等价（归档/置顶共用口径）
fn workspace_key(p: &str) -> String {
    let mut s = p.to_lowercase();
    if cfg!(windows) {
        s = s.replace('/', "\\");
    }
    s
}

/// 归档/恢复的纯决策（不落盘，列表由调用方注入）：返回是否有变更需要保存。
/// 恢复时若条目路径的目录已不存在（墓碑，或归档后目录被删）→ 移除条目而非激活：
/// 激活会让最近列表常驻一个 exists=false 的打不开的死条目；
/// 「重新打开 = 隐式清除」的既定语义下重开本就会重建条目，移除不丢任何东西。
fn apply_workspace_archive(list: &mut Vec<WorkspaceRef>, raw: &str, archived: bool, now: &str) -> bool {
    let target = workspace_key(raw);
    match list.iter().position(|r| workspace_key(&r.path) == target) {
        Some(idx) if archived => {
            list[idx].archived = true;
            list[idx].archived_at = Some(now.to_string());
        }
        Some(idx) => {
            if Path::new(&list[idx].path).is_dir() {
                list[idx].archived = false;
                list[idx].archived_at = None;
            } else {
                list.remove(idx);
            }
        }
        None if archived => {
            // 未知路径落墓碑：侧栏分组来自会话绑定字符串，目录早已改名/删除或记录被
            // MAX_RECENT 截断的旧项目组不在最近列表——拒绝会让僵尸组永远无法收纳。
            // 墓碑条目让归档页显示「目录不存在」标签，恢复链路照常（重新打开=隐式清除）。
            // 墓碑存储路径：Windows 用折叠键（不分大小写），其余平台原样（路径大小写敏感）。
            list.push(WorkspaceRef {
                path: if cfg!(windows) { target } else { raw.to_string() },
                last_opened: now.to_string(),
                archived: true,
                archived_at: Some(now.to_string()),
                pinned: false,
                pinned_at: None,
            });
        }
        None => return false, // 恢复未知路径 = 无操作
    }
    true
}

/// 置/清项目归档标记（只改 workspaces.json 条目；项目目录与绑定会话数据不动）。
/// 匹配按分隔符折叠（Windows 下 / 与 \ 等价）+ 不分大小写：项目目录已删除后再恢复也能命中原条目。
/// 只允许归档最近列表里已有的路径（绑定/打开过必留痕），未知路径拒绝，避免拼错路径造出幽灵条目。
pub fn set_workspace_archived(path: &str, archived: bool) -> Result<()> {
    let trimmed = path.trim();
    anyhow::ensure!(!trimmed.is_empty(), "缺少项目路径");
    let mut list = list_recent_raw();
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Nanos, true);
    if apply_workspace_archive(&mut list, trimmed, archived, &now) {
        save_recent(&list);
    }
    Ok(())
}

/// 已归档项目清单（设置 → 归档页消费）
pub fn archived_workspaces() -> Vec<WorkspaceRef> {
    list_recent_raw().into_iter().filter(|r| r.archived).collect()
}

/// 置/清项目置顶标记（只改 workspaces.json 条目；匹配规则同归档：分隔符折叠+不分大小写）。
/// 未知路径拒绝（同归档：避免拼错路径造出幽灵条目）；清未知路径 = 无操作。
pub fn set_workspace_pinned(path: &str, pinned: bool) -> Result<()> {
    let trimmed = path.trim();
    anyhow::ensure!(!trimmed.is_empty(), "缺少项目路径");
    let mut list = list_recent_raw();
    let key = |p: &str| -> String {
        let mut s = p.to_lowercase();
        if cfg!(windows) {
            s = s.replace('/', "\\");
        }
        s
    };
    let target = key(trimmed);
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Nanos, true);
    if let Some(r) = list.iter_mut().find(|r| key(&r.path) == target) {
        r.pinned = pinned;
        r.pinned_at = if pinned { Some(now) } else { None };
    } else if pinned {
        anyhow::bail!("项目不存在或未在最近列表中，无法置顶");
    } else {
        return Ok(()); // 清未知路径 = 无操作
    }
    save_recent(&list);
    Ok(())
}

/// 已置顶项目清单（会话列表浮顶消费；pinnedAt 供组间降序）
pub fn pinned_workspaces() -> Vec<WorkspaceRef> {
    list_recent_raw().into_iter().filter(|r| r.pinned).collect()
}

/// 已归档项目路径集合（会话列表过滤用：绑定到归档项目的会话随项目隐藏）
pub fn archived_workspace_paths() -> Vec<String> {
    archived_workspaces().into_iter().map(|r| r.path).collect()
}

// ───────────────────────── 全局 AGENT.md ─────────────────────────

pub fn read_global_agent_md() -> Option<String> {
    std::fs::read_to_string(global_agent_md()).ok().filter(|s| !s.trim().is_empty())
}

// ───────────────────────── 项目级 AGENT.md（分层：CC 同款拼接叠加） ─────────────────────────

/// 项目级 AGENT.md 路径：<工作区>/.nanuk/AGENT.md
pub fn project_agent_md(root: &std::path::Path) -> std::path::PathBuf {
    root.join(".nanuk").join("AGENT.md")
}

/// 旧项目回退路径：<工作区>/.qualia/AGENT.md（改名前遗留项目）
pub fn project_agent_md_legacy(root: &std::path::Path) -> std::path::PathBuf {
    root.join(".qualia").join("AGENT.md")
}

/// 项目级 AGENT.md 读取：.nanuk 优先，旧项目回退 .qualia；空白文件按不存在处理
pub fn read_project_agent_md(root: &std::path::Path) -> Option<String> {
    for p in [project_agent_md(root), project_agent_md_legacy(root)] {
        if let Ok(s) = std::fs::read_to_string(&p) {
            if !s.trim().is_empty() {
                return Some(s);
            }
        }
    }
    None
}

/// AGENT.md 分层合成（拼接叠加，对齐 Claude Code 记忆层级语义）：
/// 全局打底在前、项目级追加在后（后文更贴近任务，冲突时自然取胜）；
/// 任一层空白（或不存在）按缺席处理，双缺席 = 空串（走内置默认提示词）。
pub fn compose_agent_md(global: Option<&str>, project: Option<&str>) -> String {
    let g = global.filter(|s| !s.trim().is_empty());
    let p = project.filter(|s| !s.trim().is_empty());
    match (g, p) {
        (Some(g), Some(p)) => format!("{}\n\n{}", g, p),
        (Some(g), None) => g.to_string(),
        (None, Some(p)) => p.to_string(),
        (None, None) => String::new(),
    }
}

/// init 向导产物（对齐 InitCommand.buildConfig）
pub fn build_init_config(provider: &str, api_key: &str, model: &str, base_url: &str, display_name: &str) -> Config {
    let mut models = Vec::new();
    if !display_name.is_empty() {
        models.push(ModelConfig {
            name: display_name.to_string(),
            provider: provider.to_string(),
            r#type: "pay-as-you-go".into(),
            api_key: api_key.to_string(),
            model: model.to_string(),
            base_url: if base_url.is_empty() { None } else { Some(base_url.to_string()) },
            context_window: None,
            price_per_mtok: None,
        });
    }
    Config {
        default_model: display_name.to_string(),
        models,
        mcp_servers: Vec::new(),
        disabled_skills: Vec::new(),
        disabled_tools: Vec::new(),
        derived_workspace_dir: None,
        workspace_path: None,
        max_iterations: None,
        pet: None,
        tool_result_max_lines: crate::truncate::DEFAULT_MAX_LINES,
        tool_result_max_bytes: crate::truncate::DEFAULT_MAX_BYTES,
        compact_enabled: true,
        compact_reserve_tokens: crate::compact::DEFAULT_COMPACT_RESERVE,
        max_context_tokens: None,
        compact_keep_recent_tokens: crate::compact::DEFAULT_COMPACT_KEEP_RECENT,
        history_native_pairs: true,
        summary_compression_enabled: true,
        compact_trigger_pct: 80,
        compact_budget_clamp: 500_000,
    }
}

/// 掩码回显（对齐 GET /api/config 的 apiKey 掩码：首4 + **** + 尾4）
pub fn mask_key(key: &str) -> String {
    if key.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "*".repeat(chars.len());
    }
    format!("{}****{}", chars[..4].iter().collect::<String>(), chars[chars.len() - 4..].iter().collect::<String>())
}

/// MCP headers 打码回显（GET /api/config 与 /api/config/mcp 共用）：值走 mask_key，
/// 解密后的明文令牌不原样出户（审计发现项：磁盘 DPAPI 但接口明文）
pub fn mask_mcp_headers(headers: &HashMap<String, String>) -> serde_json::Map<String, serde_json::Value> {
    headers
        .iter()
        .map(|(k, v)| (k.clone(), serde_json::Value::String(mask_key(v))))
        .collect()
}

/// PUT 回写合并：含 **** 的打码回显保留旧值（对齐 mergeModelApiKeys 语义，
/// 防「GET 打码 → UI 原样回传 → 明文令牌被掩码串覆盖」）
pub fn merge_masked_mcp_headers(incoming: HashMap<String, String>, old: &HashMap<String, String>) -> HashMap<String, String> {
    let mut merged = incoming;
    for (k, v) in merged.iter_mut() {
        if let Some(ov) = old.get(k) {
            if *v == mask_key(ov) {
                *v = ov.clone();
            }
        }
    }
    merged
}

/// 时间戳（毫秒）导出
pub fn ts() -> i64 {
    now_millis()
}

#[cfg(test)]
mod config_tests {
    use super::*;

    /// FEAT-01 回归锁：maxContextTokens 键 camelCase 往返 + 旧配置文件缺键兼容
    #[test]
    fn max_context_tokens_roundtrip() {
        // 缺省 None 且序列化时整键消失（skip_serializing_if，配置文件零噪音）
        let c = Config::default();
        assert!(c.max_context_tokens.is_none());
        let v = serde_json::to_value(&c).unwrap();
        assert!(v.get("maxContextTokens").is_none());

        // 设置后 camelCase 往返保真
        let c = Config { max_context_tokens: Some(80_000), ..Default::default() };
        let v = serde_json::to_value(&c).unwrap();
        assert_eq!(v["maxContextTokens"], 80_000);
        let back: Config = serde_json::from_value(v).unwrap();
        assert_eq!(back.max_context_tokens, Some(80_000));

        // 旧配置文件（无此键）反序列化不受影响
        let legacy: Config = serde_json::from_str("{}").unwrap();
        assert!(legacy.max_context_tokens.is_none());
    }

    /// AGENT.md 分层合成回归锁：拼接叠加语义 + 空白按缺席 + 双缺席空串
    #[test]
    fn compose_agent_md_layering() {
        // 双层齐全：全局在前、项目级在后（\n\n 拼接）
        let out = compose_agent_md(Some("全局纪律"), Some("项目补充"));
        assert_eq!(out, "全局纪律\n\n项目补充");

        // 单层：各自独立成立
        assert_eq!(compose_agent_md(Some("只有全局"), None), "只有全局");
        assert_eq!(compose_agent_md(None, Some("只有项目")), "只有项目");

        // 空白文件按缺席处理（含纯空白字符）
        assert_eq!(compose_agent_md(Some("全局"), Some("   \n  ")), "全局");
        assert_eq!(compose_agent_md(Some(" \t "), Some("项目")), "项目");

        // 双缺席 = 空串（加载侧回退内置默认提示词）
        assert_eq!(compose_agent_md(None, None), "");
        assert_eq!(compose_agent_md(Some(""), Some("")), "");
    }

    /// 项目级 AGENT.md 读取回归锁：.nanuk 优先、旧项目 .qualia 回退、空白文件跳过
    #[test]
    fn read_project_agent_md_precedence() {
        let tmp = std::env::temp_dir().join(format!("nanuk-agentmd-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let root = tmp.join("ws");
        std::fs::create_dir_all(root.join(".nanuk")).unwrap();

        // 两层都无 → None
        assert!(read_project_agent_md(&root).is_none());

        // 旧项目回退：只有 .qualia/AGENT.md → 读到它
        std::fs::create_dir_all(root.join(".qualia")).unwrap();
        std::fs::write(project_agent_md_legacy(&root), "老项目规则").unwrap();
        assert_eq!(read_project_agent_md(&root).as_deref(), Some("老项目规则"));

        // .nanuk 出现后优先于 .qualia
        std::fs::write(project_agent_md(&root), "新项目规则").unwrap();
        assert_eq!(read_project_agent_md(&root).as_deref(), Some("新项目规则"));

        // .nanuk 空白 → 回退 .qualia
        std::fs::write(project_agent_md(&root), "  \n").unwrap();
        assert_eq!(read_project_agent_md(&root).as_deref(), Some("老项目规则"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// MCP header 打码/合并回归锁：明文不出户 + 打码回传保真 + 真改值生效
    #[test]
    fn mcp_header_mask_and_merge_roundtrip() {
        let mut old = HashMap::new();
        old.insert("Authorization".to_string(), "Bearer super-secret-token-42".to_string());

        // GET 打码：掩码形式，不含完整令牌
        let masked = mask_mcp_headers(&old);
        let masked_val = masked["Authorization"].as_str().unwrap();
        assert_eq!(masked_val, "Bear****n-42");
        assert!(!masked_val.contains("super-secret"));

        // UI 原样回传打码值 → 合并保真（不被掩码串覆盖）
        let incoming: HashMap<String, String> =
            masked.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string())).collect();
        let merged = merge_masked_mcp_headers(incoming.clone(), &old);
        assert_eq!(merged["Authorization"], "Bearer super-secret-token-42");

        // 用户真改了值 → 采用新值；新增头不受影响
        let mut incoming2 = HashMap::new();
        incoming2.insert("Authorization".to_string(), "Bearer new-token".to_string());
        incoming2.insert("X-Api-Key".to_string(), "plain-new-key".to_string());
        let merged2 = merge_masked_mcp_headers(incoming2, &old);
        assert_eq!(merged2["Authorization"], "Bearer new-token");
        assert_eq!(merged2["X-Api-Key"], "plain-new-key");

        // 旧值缺失的头（新服务器名）打码值原样保留（不凭空造值）
        let empty = HashMap::new();
        let merged3 = merge_masked_mcp_headers(incoming.clone(), &empty);
        assert_eq!(merged3["Authorization"], "Bear****n-42");
    }
}

#[cfg(test)]
mod workspace_archive_tests {
    use super::*;

    fn ws_entry(path: &str, archived: bool) -> WorkspaceRef {
        WorkspaceRef {
            path: path.to_string(),
            last_opened: "2026-12-17T00:00:00Z".into(),
            archived,
            archived_at: if archived { Some("2026-12-17T00:00:00Z".into()) } else { None },
            pinned: false,
            pinned_at: None,
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nanuk-ws-arch-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// 墓碑恢复 = 移除条目（而非激活成 exists=false 的幽灵死条目常驻最近列表）
    #[test]
    fn restore_tombstone_removes_entry_instead_of_activating() {
        let mut list = vec![ws_entry("c:\\never_existed_dir_e2e", true)];
        assert!(apply_workspace_archive(&mut list, "C:\\Never_Existed_DIR_E2E", false, "now"));
        assert!(list.is_empty(), "目录不存在的墓碑恢复必须移除条目，实际={:?}", list);
    }

    /// 目录仍在的正常项目：恢复 = 激活回最近列表（标记清空，条目保留）
    #[test]
    fn restore_existing_dir_reactivates_entry() {
        let dir = temp_dir("restore");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.to_string_lossy().to_string();
        let mut list = vec![ws_entry(&p, true)];
        assert!(apply_workspace_archive(&mut list, &p, false, "now"));
        assert_eq!(list.len(), 1, "目录在的条目恢复后必须保留");
        assert!(!list[0].archived);
        assert_eq!(list[0].archived_at, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 未知路径归档 = 落墓碑（Windows 下折叠+小写）；恢复未知路径 = 无操作不落盘
    #[test]
    fn archive_unknown_pushes_tombstone_and_restore_unknown_is_noop() {
        let mut list: Vec<WorkspaceRef> = Vec::new();
        assert!(apply_workspace_archive(&mut list, "c:\\__ghost_dir_x__", true, "t1"));
        assert_eq!(list.len(), 1);
        assert!(list[0].archived);
        if cfg!(windows) {
            assert_eq!(list[0].path, "c:\\__ghost_dir_x__", "墓碑路径应为折叠小写键");
        } else {
            assert_eq!(list[0].path, "c:\\__ghost_dir_x__", "非 Windows 墓碑路径原样保留");
        }
        // 墓碑自身的恢复走「目录不存在 → 移除」分支
        assert!(apply_workspace_archive(&mut list, "c:\\__ghost_dir_x__", false, "t2"));
        assert!(list.is_empty());
        // 完全未知的路径恢复 = 无操作
        let mut fresh: Vec<WorkspaceRef> = Vec::new();
        assert!(!apply_workspace_archive(&mut fresh, "c:\\__ghost_dir_y__", false, "t3"));
        assert!(fresh.is_empty());
    }

    /// 已知条目归档 = 置标记；跨分隔符/大小写命中同一键（/ 与 \ 等价、不分大小写）
    #[test]
    fn archive_known_entry_flags_with_key_folding() {
        let dir = temp_dir("flag");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.to_string_lossy().to_string();
        let mut list = vec![ws_entry(&p, false)];
        // 用正斜杠 + 大写形态的同一目标命中（Windows 折叠；非 Windows 原样小写化后仍等值）
        let variant = if cfg!(windows) { p.replace('\\', "/").to_uppercase() } else { p.clone() };
        assert!(apply_workspace_archive(&mut list, &variant, true, "t1"));
        assert!(list[0].archived);
        assert_eq!(list[0].archived_at, Some("t1".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
