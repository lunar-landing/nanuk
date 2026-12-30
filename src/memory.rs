//! 记忆层：Memory trait + JsonMemory（对齐 core/memory/impl/JsonMemory.java）。
//!
//! 磁盘契约（见 tests/golden/storage/layout.md）：
//! - `{memoryDir}/{sessionId}/session.json`：`{messages:[…], sessionId}`，tab 缩进，字段字母序
//! - `{memoryDir}/{sessionId}/memory.json`：压缩摘要
//! - assistant 消息双字段 `steps`(数组) + `stepsJson`(字符串)；role 大写枚举；timestamp 恒 0
//! - 三代旧布局幂等迁移

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::agent::{AgentStep, FsChange};
use crate::util::{atomic_write, now_millis, to_json_tab};

/// 附件引用元数据（正文不入记忆，对齐 AttachmentRef）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentRef {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String, // IMAGE | DOCUMENT
}

impl AttachmentRef {
    pub fn image(name: impl Into<String>) -> Self {
        AttachmentRef { name: name.into(), kind: "IMAGE".into() }
    }
    pub fn document(name: impl Into<String>) -> Self {
        AttachmentRef { name: name.into(), kind: "DOCUMENT".into() }
    }
}

/// 持久化消息实体（对齐 MemoryMessage）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MemoryMessage {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub session_id: String,
    pub role: String, // "USER" | "ASSISTANT"
    #[serde(default)]
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<AgentStep>,
    /// fastjson 双字段怪癖：Java 落盘同时写 steps 数组与 stepsJson 字符串
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps_json: Option<String>,
    /// 回合级工作区快照 diff（bash 等脚本产出的文件没有工具步骤，快照差集补齐）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fs_changes: Vec<FsChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_tokens: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_tokens: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_tokens: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<String>, // "up" | "down"
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<AttachmentRef>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub sequence: i64,
}

impl MemoryMessage {
    pub fn is_user(&self) -> bool {
        self.role == "USER"
    }
    pub fn parse_steps(&self) -> Vec<AgentStep> {
        if !self.steps.is_empty() {
            return self.steps.clone();
        }
        if let Some(json) = &self.steps_json {
            if let Ok(v) = serde_json::from_str::<Vec<AgentStep>>(json) {
                return v;
            }
        }
        Vec::new()
    }
}

/// 压缩摘要记录
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SummaryRecord {
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub message_ids: Vec<String>,
    #[serde(default)]
    pub original_tokens: i64,
    #[serde(default)]
    pub summary_tokens: i64,
    #[serde(default)]
    pub created_at: i64,
    /// [已废弃 v2] 累积链标记：v2 起摘要独立追加、全量回填，此标记不再参与逻辑；
    /// 保留字段仅为旧 memory.json 反序列化兼容
    #[serde(default)]
    pub cumulative: bool,
}

/// 记忆接口（对齐 core Memory 接口的产品消费面）
pub trait Memory: Send + Sync {
    fn add_user_message(&self, session_id: &str, content: &str, attachments: Vec<AttachmentRef>) -> String;
    fn add_assistant_message(
        &self,
        session_id: &str,
        content: &str,
        steps: Vec<AgentStep>,
        reasoning: Option<String>,
        usage: Option<crate::model::ChatUsage>,
        duration_ms: i64,
        fs_changes: Vec<FsChange>,
    ) -> String;
    fn get_session_history(&self, session_id: &str) -> Vec<MemoryMessage>;
    fn get_all_summaries(&self, session_id: &str) -> Vec<SummaryRecord>;
    fn get_summarized_message_ids(&self, session_id: &str) -> HashSet<String>;
    fn save_summary(&self, session_id: &str, summary: &str, message_ids: Vec<String>, before_tokens: i64, after_tokens: i64);
    fn clear_session(&self, session_id: &str);

    /// 摘要后的未压缩消息（ContextManager 用）：history - summarized
    fn uncompressed_messages(&self, session_id: &str) -> Vec<MemoryMessage> {
        let summarized = self.get_summarized_message_ids(session_id);
        self.get_session_history(session_id)
            .into_iter()
            .filter(|m| !summarized.contains(&m.id))
            .collect()
    }
}

/// JSON 文件实现（每会话一目录：session.json + memory.json；进程内缓存）
/// 消息持久化 = WAL 追加（session.wal.jsonl）+ 阈值 compaction（P1-3：每轮全量重写已废，
/// 序号单调去重保证「compact 落盘后 WAL 未清」的崩溃窗口零重复）
pub struct JsonMemory {
    memory_dir: PathBuf,
    cache: Mutex<HashMap<String, SessionCache>>,
}

/// WAL 累计多少条消息后合并回 session.json（约 12 轮对话）
const WAL_COMPACT_EVERY: usize = 24;

#[derive(Default, Clone)]
struct SessionCache {
    messages: Vec<MemoryMessage>,
    summaries: Vec<SummaryRecord>,
    /// 未合并的 WAL 行数（compaction 阈值计数）
    wal_lines: usize,
}

impl JsonMemory {
    pub fn new(memory_dir: impl Into<PathBuf>) -> Self {
        
        JsonMemory { memory_dir: memory_dir.into(), cache: Mutex::new(HashMap::new()) }
    }

    fn session_dir(&self, session_id: &str) -> PathBuf {
        self.memory_dir.join(session_id)
    }

    fn session_file(&self, session_id: &str) -> PathBuf {
        self.session_dir(session_id).join("session.json")
    }

    fn summary_file(&self, session_id: &str) -> PathBuf {
        self.session_dir(session_id).join("memory.json")
    }

    fn session_wal_file(&self, session_id: &str) -> PathBuf {
        self.session_dir(session_id).join("session.wal.jsonl")
    }

    /// 加载会话（带缓存）；含三代旧布局迁移（对齐 JsonMemory 迁移逻辑，在新位置天然 no-op）
    fn load(&self, session_id: &str) -> SessionCache {
        let mut cache = self.cache.lock().unwrap();
        self.entry(&mut cache, session_id).clone()
    }

    // 任何首次访问（包括直接追加）都必须先恢复检查点和 WAL。
    fn entry<'a>(&self, cache: &'a mut HashMap<String, SessionCache>, session_id: &str) -> &'a mut SessionCache {
        cache.entry(session_id.to_owned()).or_insert_with(|| self.read_disk(session_id))
    }

    fn read_disk(&self, session_id: &str) -> SessionCache {
        let mut out = SessionCache::default();
        // 旧代 1：{dir}/memory/{sid}.json
        let legacy1 = self.memory_dir.parent().map(|p| p.join("memory").join(format!("{}.json", session_id)));
        if let (Some(l1), false) = (legacy1, self.session_file(session_id).exists()) {
            if l1.exists() {
                let _ = fs::create_dir_all(self.session_dir(session_id));
                let _ = fs::rename(&l1, self.session_file(session_id));
            }
        }
        // 旧代 2：扁平 {dir}/{sid}.json → 目录布局
        let flat = self.memory_dir.join(format!("{}.json", session_id));
        if flat.exists() && !self.session_file(session_id).exists() {
            let _ = fs::create_dir_all(self.session_dir(session_id));
            let _ = fs::rename(&flat, self.session_file(session_id));
        }
        // 旧代 3：summaries.json → memory.json 更名
        let old_sum = self.session_dir(session_id).join("summaries.json");
        if old_sum.exists() && !self.summary_file(session_id).exists() {
            let _ = fs::rename(&old_sum, self.summary_file(session_id));
        }
        // 读 session.json（compact 基准）
        if let Ok(text) = fs::read_to_string(self.session_file(session_id)) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(msgs) = v["messages"].as_array() {
                    out.messages = serde_json::from_value::<Vec<MemoryMessage>>(serde_json::Value::Array(msgs.clone()))
                        .unwrap_or_default();
                }
            }
        }
        // WAL 重放：只收 sequence > compact 基准最大序号（崩溃窗口里 compact 已含 WAL 内容时零重复）
        let base_max_seq = out.messages.iter().map(|m| m.sequence).max().unwrap_or(0);
        if let Ok(text) = fs::read_to_string(self.session_wal_file(session_id)) {
            let mut wal_lines = 0usize;
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                wal_lines += 1;
                if let Ok(m) = serde_json::from_str::<MemoryMessage>(line) {
                    if m.sequence > base_max_seq {
                        out.messages.push(m);
                    }
                }
            }
            out.wal_lines = wal_lines;
        }
        // 读 memory.json（摘要）
        if let Ok(text) = fs::read_to_string(self.summary_file(session_id)) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                // 兼容 {summaries:[…]} 或裸数组
                let arr = v.get("summaries").and_then(|s| s.as_array()).cloned().or_else(|| v.as_array().cloned());
                if let Some(arr) = arr {
                    out.summaries = arr
                        .into_iter()
                        .filter_map(|s| serde_json::from_value::<SummaryRecord>(s).ok())
                        .collect();
                }
            }
        }
        out
    }

    /// compact：缓存消息全量落 session.json + 清 WAL（原子写；序号去重兜崩溃窗口）
    fn compact_session(&self, session_id: &str, messages: &[MemoryMessage]) -> Result<()> {
        let dir = self.session_dir(session_id);
        fs::create_dir_all(&dir).with_context(|| format!("创建会话目录失败: {}", dir.display()))?;
        let v = serde_json::json!({ "messages": messages, "sessionId": session_id });
        atomic_write(&self.session_file(session_id), &to_json_tab(&v))?;
        let _ = fs::remove_file(self.session_wal_file(session_id));
        Ok(())
    }

    /// 编辑重发前置截断：删除第 user_index（0 基）条用户消息及其后的全部消息（该用户消息一并删，
    /// 前端回填输入框后重新发送即干净追加，无重复）。compact 落盘 + 进程内缓存整条覆盖。
    /// 返回删除的消息条数；找不到第 user_index 条用户消息时报错。
    pub fn truncate_before_user(&self, session_id: &str, user_index: usize) -> Result<usize> {
        let snapshot = self.load(session_id);
        let mut seen: usize = 0;
        let mut cut: Option<usize> = None;
        for (i, m) in snapshot.messages.iter().enumerate() {
            if m.is_user() {
                if seen == user_index {
                    cut = Some(i);
                    break;
                }
                seen += 1;
            }
        }
        let Some(cut) = cut else { return Err(anyhow::anyhow!("用户消息序号越界（共 {} 条）", seen)) };
        let kept: Vec<MemoryMessage> = snapshot.messages[..cut].to_vec();
        let removed = snapshot.messages.len() - kept.len();
        self.compact_session(session_id, &kept)?;
        let mut guard = self.cache.lock().unwrap();
        guard.insert(
            session_id.to_string(),
            SessionCache { messages: kept, summaries: snapshot.summaries, wal_lines: 0 },
        );
        Ok(removed)
    }

    /// WAL 追加一条消息（O(1) 追加写，替代每轮全量重写）+ 达阈值即 compaction。
    /// 追加失败（磁盘异常）回退为全量 compact 落盘：宁可写放大不可丢消息。
    fn append_wal(&self, session_id: &str, msg: &MemoryMessage) {
        use std::io::Write;
        let dir = self.session_dir(session_id);
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let ok = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.session_wal_file(session_id))
            .and_then(|mut f| writeln!(f, "{}", serde_json::to_string(msg).unwrap_or_default()))
            .is_ok();
        if !ok {
            self.fallback_compact(session_id);
            return;
        }
        let should_compact = match self.cache.lock().unwrap().get_mut(session_id) {
            Some(entry) => {
                entry.wal_lines += 1;
                entry.wal_lines >= WAL_COMPACT_EVERY
            }
            None => false,
        };
        if should_compact {
            self.fallback_compact(session_id);
        }
    }

    /// 全量 compact 落盘（compaction 例行 + WAL 写失败回退共用），成功即清零计数
    fn fallback_compact(&self, session_id: &str) {
        let msgs = {
            let cache = self.cache.lock().unwrap();
            cache.get(session_id).map(|e| e.messages.clone())
        };
        if let Some(msgs) = msgs {
            if self.compact_session(session_id, &msgs).is_ok() {
                if let Some(entry) = self.cache.lock().unwrap().get_mut(session_id) {
                    entry.wal_lines = 0;
                }
            }
        }
    }

    fn persist_summaries(&self, session_id: &str, summaries: &[SummaryRecord]) -> Result<()> {
        let dir = self.session_dir(session_id);
        fs::create_dir_all(&dir)?;
        let v = serde_json::json!({ "summaries": summaries });
        atomic_write(&self.summary_file(session_id), &serde_json::to_string_pretty(&v)?)?;
        Ok(())
    }

    /// 全局桶扫描：列出全部会话 id（ChatService.getSessions 用）
    /// 可见判据 = 有消息工件（wal/compact）或建会留痕（created，创建即写）。
    /// 只认消息工件会让「新建未发言」的空会话对后端隐形——UI 已乐观展示，
    /// 三处口径打架：列表刷新即丢、归档页看不见已归档空会话、批量归档数不到。
    pub fn list_session_dirs(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Ok(rd) = fs::read_dir(&self.memory_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir()
                    && (p.join("created").exists()
                        || p.join("session.json").exists()
                        || p.join("session.wal.jsonl").exists())
                {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        out.push(name.to_string());
                    }
                }
            }
        }
        out
    }

    /// 首条用户消息自动标题落盘：保住「有消息必有 title.txt」不变量——scan_sessions 快路径
    /// 免全量消息解析的前提（自定义标题已存在时不覆盖；空标题恢复走 rename_free 的重派生）。
    /// 路径必须走 self.session_dir（实例构造时的目录），不能走 data_store 全局路径——
    /// 否则测试实例会把 title.txt 写进真实用户目录（实测踩坑）
    fn ensure_auto_title(&self, session_id: &str, content: &str) {
        let dir = self.session_dir(session_id);
        let tf = dir.join("title.txt");
        if tf.exists() {
            return;
        }
        let _ = fs::create_dir_all(&dir);
        let _ = atomic_write(&tf, &crate::util::truncate_plain(content, 20));
    }

    /// 摘要后的未压缩消息（ContextManager 用）：history - summarized
    pub fn uncompressed_messages(&self, session_id: &str) -> Vec<MemoryMessage> {
        let summarized = self.get_summarized_message_ids(session_id);
        self.get_session_history(session_id)
            .into_iter()
            .filter(|m| !summarized.contains(&m.id))
            .collect()
    }
}

impl Memory for JsonMemory {
    fn add_user_message(&self, session_id: &str, content: &str, attachments: Vec<AttachmentRef>) -> String {
        let mut cache = self.cache.lock().unwrap();
        let entry = self.entry(&mut cache, session_id);
        let seq = entry.messages.iter().map(|m| m.sequence).max().unwrap_or(0) + 1;
        let msg = MemoryMessage {
            id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            role: "USER".into(),
            content: content.to_string(),
            attachments,
            created_at: now_millis(),
            sequence: seq,
            ..Default::default()
        };
        entry.messages.push(msg.clone());
        drop(cache);
        self.append_wal(session_id, &msg);
        self.ensure_auto_title(session_id, content);
        msg.id
    }

    fn add_assistant_message(
        &self,
        session_id: &str,
        content: &str,
        steps: Vec<AgentStep>,
        reasoning: Option<String>,
        usage: Option<crate::model::ChatUsage>,
        duration_ms: i64,
        fs_changes: Vec<FsChange>,
    ) -> String {
        let mut cache = self.cache.lock().unwrap();
        let entry = self.entry(&mut cache, session_id);
        let seq = entry.messages.iter().map(|m| m.sequence).max().unwrap_or(0) + 1;
        let (pt, ct, tt) = usage
            .map(|u| (Some(u.prompt_tokens), Some(u.completion_tokens), Some(u.total_tokens)))
            .unwrap_or((None, None, None));
        let msg = MemoryMessage {
            id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            role: "ASSISTANT".into(),
            content: content.to_string(),
            steps_json: Some(serde_json::to_string(&steps).unwrap_or_else(|_| "[]".into())),
            fs_changes,
            reasoning_content: reasoning,
            prompt_tokens: pt,
            completion_tokens: ct,
            total_tokens: tt,
            duration_ms: Some(duration_ms),
            created_at: now_millis(),
            sequence: seq,
            steps,
            ..Default::default()
        };
        entry.messages.push(msg.clone());
        drop(cache);
        self.append_wal(session_id, &msg);
        msg.id
    }

    fn get_session_history(&self, session_id: &str) -> Vec<MemoryMessage> {
        self.load(session_id).messages
    }

    fn get_all_summaries(&self, session_id: &str) -> Vec<SummaryRecord> {
        self.load(session_id).summaries
    }

    fn get_summarized_message_ids(&self, session_id: &str) -> HashSet<String> {
        self.get_all_summaries(session_id)
            .into_iter()
            .flat_map(|s| s.message_ids.into_iter())
            .collect()
    }

    fn save_summary(&self, session_id: &str, summary: &str, message_ids: Vec<String>, before_tokens: i64, after_tokens: i64) {
        let mut cache = self.cache.lock().unwrap();
        let entry = self.entry(&mut cache, session_id);
        entry.summaries.push(SummaryRecord {
            session_id: session_id.to_string(),
            summary: summary.to_string(),
            message_ids,
            original_tokens: before_tokens,
            summary_tokens: after_tokens,
            created_at: now_millis(),
            cumulative: false,
        });
        let s = entry.summaries.clone();
        drop(cache);
        let _ = self.persist_summaries(session_id, &s);
    }

    fn clear_session(&self, session_id: &str) {
        self.cache.lock().unwrap().remove(session_id);
        let _ = fs::remove_dir_all(self.session_dir(session_id));
    }
}

#[cfg(test)]
mod title_invariant_tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        // 同进程并行测试仅靠 pid+毫秒会撞名互删目录（first/existing 两测试曾互踩成 NotFound 假挂）——测试名消歧
        let d = std::env::temp_dir().join(format!("nanuk-title-test-{}-{}-{}", tag, std::process::id(), now_millis()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn cold_append_replays_checkpoint_and_wal() {
        let dir = temp_dir("cold");
        for n in [2, 23, 24, 25] {
            let sid = n.to_string();
            let mem = JsonMemory::new(&dir);
            for _ in 0..n {
                mem.add_user_message(&sid, "old", vec![]);
            }
            let id = JsonMemory::new(&dir).add_user_message(&sid, "new", vec![]);
            let history = JsonMemory::new(&dir).get_session_history(&sid);
            assert_eq!(history.len(), n + 1);
            assert_eq!(history.last().unwrap().id, id);
            assert!(history.iter().enumerate().all(|(i, m)| m.sequence == i as i64 + 1));
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// 不变量「有消息必有 title.txt」：首条用户消息自动落盘，后续消息不覆盖
    #[test]
    fn first_user_message_writes_auto_title_and_sticks() {
        let dir = temp_dir("first");
        let mem = JsonMemory::new(dir.clone());
        mem.add_user_message("s1", "这是一条超过二十个字符的测试消息用来验证自动标题的截断行为", vec![]);
        let tf = dir.join("s1").join("title.txt");
        let t = std::fs::read_to_string(&tf).unwrap();
        assert_eq!(t.chars().count(), 20, "标题应为前 20 字符截断");
        mem.add_user_message("s1", "第二条消息不应覆盖自动标题", vec![]);
        assert_eq!(std::fs::read_to_string(&tf).unwrap(), t, "后续消息不得覆盖首条派生的标题");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 已有自定义标题（title.txt 预置）时不覆盖——保护用户命名与 create 自定义标题
    #[test]
    fn existing_title_is_never_overwritten() {
        let dir = temp_dir("existing");
        let mem = JsonMemory::new(dir.clone());
        std::fs::create_dir_all(dir.join("s2")).unwrap();
        std::fs::write(dir.join("s2").join("title.txt"), "自定义标题").unwrap();
        mem.add_user_message("s2", "首条消息", vec![]);
        assert_eq!(
            std::fs::read_to_string(dir.join("s2").join("title.txt")).unwrap(),
            "自定义标题",
            "自定义标题必须原样保留"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod scan_visibility_tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nanuk-scan-test-{}-{}-{}", tag, std::process::id(), now_millis()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// 空会话可见性回归锁：只有 created 留痕（新建未发言的真实形态）的目录必须进扫描清单。
    /// 只认消息工件会让空会话对后端隐形——列表刷新即丢、归档页看不见已归档空会话、批量归档数不到。
    #[test]
    fn scan_lists_sessions_with_created_marker_or_wal() {
        let dir = temp_dir("visible");
        let mem = JsonMemory::new(dir.clone());
        // 无任何工件的空目录不算会话
        std::fs::create_dir_all(dir.join("empty_junk")).unwrap();
        // 只有 created（create_session 即写，新建未发言）
        std::fs::create_dir_all(dir.join("s-fresh")).unwrap();
        std::fs::write(dir.join("s-fresh").join("created"), "1797464277745").unwrap();
        // 只有 WAL（有消息未 compact）
        std::fs::create_dir_all(dir.join("s-wal")).unwrap();
        std::fs::write(dir.join("s-wal").join("session.wal.jsonl"), "").unwrap();
        let ids = mem.list_session_dirs();
        assert!(ids.contains(&"s-fresh".to_string()), "created 留痕的空会话必须可见，实际={:?}", ids);
        assert!(ids.contains(&"s-wal".to_string()));
        assert!(!ids.contains(&"empty_junk".to_string()), "无任何工件的空目录不算会话");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
