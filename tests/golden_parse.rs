//! M0 golden 契约冒烟测试。
//!
//! 这些 fixture 是 Java 版 0.2.0 的实盘行为快照（已脱敏）：
//! - storage/ = ~/.qualia/code 磁盘布局与序列化怪癖（layout.md 详述）
//! - api/     = 活体 serve 的 GET 端点响应形状（DTO 字段名是前端强假设）
//! Rust 版各期落地时，本文件扩展为逐字段断言；当前先锚定「可解析 + 顶层形状」。

use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn golden(rel: &str) -> Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(rel);
    let raw = fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("读取 fixture 失败 {p:?}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("fixture 非 JSON {p:?}: {e}"))
}

fn obj<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("缺少字段 {key}"))
}

// ── storage/ ──────────────────────────────────────────────

#[test]
fn storage_config_顶层形状() {
    let v = golden("storage/config.json");
    assert!(obj(&v, "models").is_array(), "models 应为数组");
    assert!(obj(&v, "models").as_array().unwrap().first().is_some());
    assert!(v.get("defaultModel").is_some());
    assert!(obj(&v, "mcpServers").is_array());
    // 空缺省字段直接缺省（layout.md 怪癖表）
    assert!(v.get("disabledSkills").is_none() || v["disabledSkills"].is_array());
}

#[test]
fn storage_session_min_消息结构() {
    let v = golden("storage/session_min.json");
    let msgs = obj(&v, "messages").as_array().expect("messages 数组");
    assert_eq!(msgs.len(), 2);
    let user = &msgs[0];
    assert_eq!(obj(user, "role"), &Value::String("USER".into())); // 大写枚举
    for k in ["content", "createdAt", "id", "sequence", "sessionId"] {
        assert!(user.get(k).is_some(), "USER 消息缺 {k}");
    }
    let asst = &msgs[1];
    assert_eq!(obj(asst, "role"), &Value::String("ASSISTANT".into()));
    for k in [
        "steps", "stepsJson", // 双字段怪癖
        "promptTokens", "completionTokens", "totalTokens", "durationMs", "reasoningContent",
    ] {
        assert!(asst.get(k).is_some(), "ASSISTANT 消息缺 {k}");
    }
}

#[test]
fn storage_session_steps_三种步骤() {
    let v = golden("storage/session_steps.json");
    let asst = obj(&v, "messages")
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "ASSISTANT")
        .expect("ASSISTANT 消息");
    let steps = obj(asst, "steps").as_array().expect("steps 数组");
    let types: Vec<&str> = steps
        .iter()
        .map(|s| s["stepType"].as_str().unwrap())
        .collect();
    assert!(types.contains(&"THOUGHT"));
    assert!(types.contains(&"ACTION"));
    assert!(types.contains(&"OBSERVATION"));
    // ACTION 必带 toolName/toolArgs；OBSERVATION 不落 toolName（怪癖表）
    let action = steps.iter().find(|s| s["stepType"] == "ACTION").unwrap();
    assert!(action.get("toolName").is_some());
    assert!(action.get("toolArgs").is_some());
    let obs = steps.iter().find(|s| s["stepType"] == "OBSERVATION").unwrap();
    assert!(obs.get("toolName").is_none(), "OBSERVATION 不应落 toolName");
    // timestamp 恒为 0（怪癖表）
    assert_eq!(steps[0]["timestamp"], Value::from(0));
}

#[test]
fn storage_binding_与_workspaces() {
    let b = golden("storage/binding.json");
    assert!(obj(&b, "workspace").is_string());
    let w = golden("storage/workspaces.json");
    let recent = obj(&w, "recent").as_array().expect("recent 数组");
    let first = &recent[0];
    assert!(first.get("path").is_some());
    assert!(first.get("lastOpened").is_some()); // ISO-8601 UTC
}

#[test]
fn storage_memories_与_schedules() {
    let m = golden("storage/memories.json");
    let list = obj(&m, "memories").as_array().expect("memories 数组");
    for k in ["id", "type", "scope", "content", "links", "enabled", "createdAt", "modifiedAt"] {
        assert!(list[0].get(k).is_some(), "memory 条目缺 {k}");
    }
    let s = golden("storage/schedules.derived.json");
    let sample = obj(&s, "sample").as_array().unwrap();
    for k in ["id", "prompt", "cron", "cronText", "enabled", "runs"] {
        assert!(sample[0].get(k).is_some(), "ScheduleDef 缺 {k}");
    }
    let run0 = obj(&sample[0], "runs").as_array().unwrap()[0].clone();
    for k in ["runAt", "status", "durationMs", "summary", "sessionId", "userMsgId", "assistantMsgId"] {
        assert!(run0.get(k).is_some(), "ScheduleRun 缺 {k}");
    }
}

// ── api/ ──────────────────────────────────────────────────

#[test]
fn api_全部十八个_get_响应可解析() {
    const FILES: [&str; 18] = [
        "agent_md.json", "chat_context.json", "chat_messages.json", "chat_session_one.json",
        "chat_sessions.json", "chat_stats_tokens.json", "chat_tools.json", "config.json",
        "config_mcp.json", "config_model.json", "config_skills.json", "config_tools.json",
        "config_workspace.json", "materials.json", "memories.json", "schedules.json",
        "workspace.json", "workspace_browse.json",
    ];
    for f in FILES {
        golden(&format!("api/{f}")); // 解析成功即通过
    }
}

#[test]
fn api_关键_dto_字段名() {
    // SessionInfo（前端强假设的字段名）
    let si = golden("api/chat_session_one.json");
    for k in ["id", "title", "createdAt", "workspace", "locked", "messages"] {
        assert!(si.get(k).is_some(), "SessionInfo 缺 {k}");
    }
    // GET /api/config 聚合形状
    let cfg = golden("api/config.json");
    for k in ["defaultModel", "models", "mcpServers", "disabledSkills", "disabledTools", "workspace"] {
        assert!(cfg.get(k).is_some(), "GET /api/config 缺 {k}");
    }
    // ContextInfo：usedTokens 口径 = 字符×2
    let ctx = golden("api/chat_context.json");
    for k in ["usedTokens", "turnCount", "sessionTotalTokens"] {
        assert!(ctx.get(k).is_some(), "ContextInfo 缺 {k}");
    }
    // /api/config/model 探活端点（ServeManager.alive 语义）
    let model = golden("api/config_model.json");
    assert!(model.get("configured").is_some());
    assert!(model.get("name").is_some());
}
