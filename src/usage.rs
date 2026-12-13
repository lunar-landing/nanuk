//! 用量采集与查询（监控页数据源）。
//! 每回合收尾落一条 usage 到 ~/.nanuk/usage/usage-YYYYMM.jsonl（本地文件，不上传）。
//! 只读接口供设置「用量」页聚合展示；明细含会话 id 不含消息内容（隐私边界）。

use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageEntry {
    pub ts: i64,
    pub session: String,
    pub model: String,
    pub turns: u32,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cached_tokens: i64,
    pub duration_ms: i64,
    /// 截断帽化次数(工具结果超双帽)
    pub trunc: u32,
    /// 水位压缩次数(切点压缩)
    pub compact: u32,
    /// 超窗兜底次数(理想 = 0)
    pub overflow: u32,
}

fn usage_dir() -> PathBuf {
    crate::config::nanuk_home().join("usage")
}

fn month_file() -> PathBuf {
    let month = chrono::Local::now().format("%Y%m").to_string();
    usage_dir().join(format!("usage-{}.jsonl", month))
}

/// 回补用：按条目自身时间戳归月（11 月的历史记录落 usage-202611.jsonl，而非当前月文件）
fn month_file_for_ts(ts: i64) -> PathBuf {
    let month = chrono::TimeZone::timestamp_millis_opt(&chrono::Local, ts)
        .single()
        .map(|t| t.format("%Y%m").to_string())
        .unwrap_or_else(|| chrono::Local::now().format("%Y%m").to_string());
    usage_dir().join(format!("usage-{}.jsonl", month))
}

/// 回合收尾记录一条(agent.rs 两个 finish 点调用;Fatal 例外不落,如实)
pub fn record_turn(
    session: &str,
    model: &str,
    turns: u32,
    prompt: i64,
    completion: i64,
    cached: i64,
    duration_ms: i64,
    trunc: u32,
    compact: u32,
    overflow: u32,
) {
    record_turn_at(crate::util::now_millis(), session, model, turns, prompt, completion, cached, duration_ms, trunc, compact, overflow);
}

/// 显式时间戳落账（存量会话回补用；按 ts 归月文件）
pub fn record_turn_at(
    ts: i64,
    session: &str,
    model: &str,
    turns: u32,
    prompt: i64,
    completion: i64,
    cached: i64,
    duration_ms: i64,
    trunc: u32,
    compact: u32,
    overflow: u32,
) {
    let dir = usage_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let entry = serde_json::json!({
        "ts": ts,
        "session": session,
        "model": model,
        "turns": turns,
        "promptTokens": prompt,
        "completionTokens": completion,
        "cachedTokens": cached,
        "ms": duration_ms,
        "trunc": trunc,
        "compact": compact,
        "overflow": overflow,
    });
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(month_file_for_ts(ts)) {
        use std::io::Write as _;
        let _ = writeln!(f, "{}", serde_json::to_string(&entry).unwrap_or_default());
    }
}

/// 现账本最早时间戳（回补切线：只补此线之前的存量消息，上线后的回合已由实时记账覆盖）
pub fn earliest_ts() -> Option<i64> {
    read_entries()
        .iter()
        .filter_map(|v| v.get("ts").and_then(|t| t.as_i64()))
        .min()
}

/// 回补单工人选举：create_new 原子抢占 stamp，双进程同启只有一方回补
pub fn claim_backfill() -> bool {
    let _ = std::fs::create_dir_all(usage_dir());
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(usage_dir().join("backfill.done"))
        .is_ok()
}

/// 读取全部历史条目(按月文件序拼接;行解析失败静默跳过)
pub fn read_entries() -> Vec<serde_json::Value> {
    let dir = usage_dir();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    n.starts_with("usage-") && n.ends_with(".jsonl")
                })
                .collect()
        })
        .unwrap_or_default();
    paths.sort();
    let mut out = Vec::new();
    for p in paths {
        if let Ok(content) = std::fs::read_to_string(&p) {
            for line in content.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                    out.push(v);
                }
            }
        }
    }
    out
}
