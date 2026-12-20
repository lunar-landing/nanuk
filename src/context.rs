//! 上下文管理：滞回摘要压缩 + 滑窗兜底 + 工具结果裁剪（对齐 ContextManager.java）。
//!
//! 参数与算法逐条对齐：token 粗估=字符数×2；预算 60000；高水位 80% 触发、一次性摘要（保留 suffix ≥ 20%×预算 原文）；
//! 摘要独立追加全量回填（append-only，无二次压缩）；兜底滑窗 keep_recent_rounds×2 条；
//! 压缩是唯一的历史重写点（前缀缓存约定）。

use std::sync::Arc;
use std::sync::RwLock;

use serde_json::json;
use tokio::sync::mpsc;

use crate::agent::{AgentResponse, AgentStep, StreamFrame};
use crate::memory::{Memory, MemoryMessage};
use crate::model::{ChatCompletions, ChatMessage};

/// token 数千分位展示（42354 → "42,354"）：压缩进度文案专用
fn fmt_tokens(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{}", out)
    } else {
        out
    }
}

pub struct ContextManager {
    model: Arc<RwLock<ChatCompletions>>,
    memory: Arc<dyn Memory>,
    /// 压缩预算（P1-1：跟随模型上下文窗口；原子量支持 &self 下随模型切换热更新）
    pub max_context_tokens: std::sync::atomic::AtomicI64,
    pub keep_recent_rounds: usize,
    pub keep_recent_tool_results: usize,
    pub enable_tool_trimming: bool,
    pub enable_summary_compression: std::sync::atomic::AtomicBool,
    /// 历史压缩触发线（预算百分比；原子量支持热更新）
    pub compact_trigger_pct: std::sync::atomic::AtomicU32,
}

impl ContextManager {
    pub fn new(model: Arc<RwLock<ChatCompletions>>, memory: Arc<dyn Memory>) -> Self {
        ContextManager {
            model,
            memory,
            max_context_tokens: std::sync::atomic::AtomicI64::new(60_000),
            keep_recent_rounds: 20,
            keep_recent_tool_results: 3,
            enable_tool_trimming: false,
            enable_summary_compression: std::sync::atomic::AtomicBool::new(true),
            compact_trigger_pct: std::sync::atomic::AtomicU32::new(80),
        }
    }

    /// token 粗估：总字符数 × 2（中文 1 字 ≈ 2 token，无 tokenizer，对齐 estimateTokens）
    fn estimate_tokens(messages: &[MemoryMessage]) -> i64 {
        messages.iter().map(|m| m.content.chars().count() as i64 * 2).sum()
    }

    /// 上下文构建三步：压缩 → 拼装 → 可选裁剪
    /// progress 非空时压缩全程发出 COMPRESS 进度帧（批前/收尾；前端驱动输入框压缩状态，不入历史）
    pub async fn get_context_messages(
        &self,
        session_id: &str,
        progress: Option<&mpsc::UnboundedSender<StreamFrame>>,
    ) -> Vec<MemoryMessage> {
        self.compress_if_needed(session_id, progress).await;
        let mut out = self.build_context(session_id);
        if self.enable_tool_trimming {
            out = self.trim_tool_results(out);
        }
        out
    }

    /// 滞回入口（每轮消息初始化调用）：超触发线才压缩
    async fn compress_if_needed(&self, session_id: &str, progress: Option<&mpsc::UnboundedSender<StreamFrame>>) {
        self.compress_inner(session_id, progress, false).await;
    }

    /// 手动压缩入口（无视触发线，切点规则与自动一致；无压缩段/碎渣返回 None）
    pub async fn compact_now(&self, session_id: &str) -> Option<(i64, i64)> {
        self.compress_inner(session_id, None, true).await
    }

    /// 当前会话全部压缩摘要（时间正序；压缩详情弹层数据源）
    pub fn all_summaries(&self, session_id: &str) -> Vec<crate::memory::SummaryRecord> {
        self.memory.get_all_summaries(session_id)
    }

    /// 一次性压缩核心（v2）：force=false 须超触发线（预算×触发线% 可配）才压；
    /// 固定保留最近 4 条原文，其余整段单次 LLM 摘要成 ≤300 字要点（Gemini CLI/Claude Code 同形态）；
    /// 压缩段 < 500 tok 碎渣保底不压；失败即停（滑窗兜底）
    async fn compress_inner(
        &self,
        session_id: &str,
        progress: Option<&mpsc::UnboundedSender<StreamFrame>>,
        force: bool,
    ) -> Option<(i64, i64)> {
        if !self.enable_summary_compression.load(std::sync::atomic::Ordering::SeqCst) {
            return None;
        }
        let uncompressed = self.memory.uncompressed_messages(session_id);
        // 触发判断优先用上一轮真实 prompt_tokens（已含 system+工具+压缩后历史，是最准的下一轮预测；
        // 压缩发生在每轮消息初始化时，上一轮值天然是压缩后口径）；首轮无记录回落字符×2 估算（B1）
        let estimated = Self::estimate_tokens(&uncompressed);
        let start_tokens = self
            .memory
            .get_session_history(session_id)
            .iter()
            .rev()
            .find(|m| !m.is_user())
            .and_then(|m| m.prompt_tokens)
            .filter(|t| *t > 0)
            .unwrap_or(estimated);
        let budget = self.max_context_tokens.load(std::sync::atomic::Ordering::SeqCst);
        let pct = self.compact_trigger_pct.load(std::sync::atomic::Ordering::SeqCst).max(50).min(95) as f64 / 100.0;
        let high = (budget as f64 * pct) as i64;
        if !force && start_tokens <= high {
            return None;
        }
        // 切点（两条路径同规则）：固定保留最近 4 条原文，其余整段一次摘要。
        // 条数保留替代旧 token 累计保留线——后者可被单条大消息独占，压缩前沿永久卡死
        let split = uncompressed.len().saturating_sub(4);
        if split == 0 {
            return None; // ≤4 条：保留段覆盖全部，无操作
        }
        let chunk: Vec<MemoryMessage> = uncompressed[..split].to_vec();
        let before = Self::estimate_tokens(&chunk);
        // 碎渣保底：可压段 < 500 tok 不压、不调摘要（消灭对几 token 小消息的空转压缩）
        if before < 500 {
            return None;
        }
        // 压缩前通知先行：LLM 摘要耗时较长，输入框先亮出压缩态（带触发原因）
        self.notify(
            progress,
            AgentStep::compress(
                format!(
                    "上下文压缩开始：未压缩历史 {} tokens 超过高水位 {}，一次性摘要压缩",
                    fmt_tokens(start_tokens),
                    fmt_tokens(high)
                ),
                json!({"phase": "batch", "batch": 1, "tokens": start_tokens}),
            ),
        );
        let Some(summary) = self.generate_summary(&chunk).await else {
            // 压缩失败即停（滑窗兜底）；发收尾帧复位前端压缩态
            self.notify(
                progress,
                AgentStep::compress(
                    "上下文压缩失败：摘要生成失败，本轮跳过（滑窗兜底）".to_string(),
                    json!({"phase": "done", "batches": 0, "from": start_tokens, "to": start_tokens}),
                ),
            );
            return None;
        };
        let after = summary.chars().count() as i64 * 2;
        let ids: Vec<String> = chunk.iter().map(|m| m.id.clone()).collect();
        self.memory.save_summary(session_id, &summary, ids, before, after);
        let remain = Self::estimate_tokens(&self.memory.uncompressed_messages(session_id));
        self.notify(
            progress,
            AgentStep::compress(
                format!("上下文压缩完成：{} → {} tokens（一次性）", fmt_tokens(start_tokens), fmt_tokens(remain)),
                json!({"phase": "done", "batches": 1, "from": start_tokens, "to": remain}),
            ),
        );
        Some((start_tokens, remain))
    }

    /// 发 COMPRESS 进度帧（无接收端或通道关闭时静默）
    fn notify(&self, tx: Option<&mpsc::UnboundedSender<StreamFrame>>, step: AgentStep) {
        if let Some(tx) = tx {
            let _ = tx.send(StreamFrame::Frame(AgentResponse {
                response_type: "step".into(),
                steps: vec![step],
                ..Default::default()
            }));
        }
    }

    /// LLM 摘要生成（v2 独立摘要）：要点式 ≤300 字，关键信息优先级提取；
    /// 输入只有本次待压段——既有摘要永不进入提示词（摘要不可被二次压缩）
    async fn generate_summary(&self, chunk: &[MemoryMessage]) -> Option<String> {
        let mut convo = String::new();
        for m in chunk {
            let role = if m.is_user() { "用户" } else { "助手" };
            // 每条截 1600 字符（路径② serialize_for_summary 同口径）：压缩段可能很大，
            // 防摘要调用自身顶爆模型窗口
            let c: String = m.content.chars().take(1600).collect();
            convo.push_str(&format!("{}：{}\n", role, c));
        }
        let prompt = format!(
            "你是会话历史压缩器。将以下较早的对话与工具执行记录，压缩为一段不超过 300 字的连贯概述\n\
             （原文为其他语言时用原文语言），供另一个 LLM 在已丢失这些原文的前提下继续未完成的任务。\n\n\
             概述必须覆盖：\n\
             - 用户的核心意图与目标\n\
             - 助手已完成的关键产出（标题、文件、结论）\n\
             - 重要数值与关键决策（逐字保留）\n\
             - 已尝试并放弃的方案\n\
             - 未完成事项与下一步\n\n\
             写作要求：\n\
             - 一段连贯的记叙文字，自然流畅，不要分点、不要小标题\n\
             - 文件路径、命令、数值、报错原文必须逐字保留，禁止转述\n\
             - 删除寒暄与重复，总长不超过 300 字\n\
             - 直接输出概述正文，不要任何前缀、标题或解释\n\n\
             <conversation>\n{}\n</conversation>",
            convo
        );
        let client = self.model.read().unwrap().clone();
        let resp = client.chat(&[ChatMessage::user(prompt)], None).await.ok()?;
        let content = resp.content;
        // 双拒用：空摘要 / 跑飞超 1500 字（目标 300 字的 5 倍硬顶）→ 拒用走滑窗兜底
        if content.trim().is_empty() || content.chars().count() > 1500 {
            None
        } else {
            Some(content)
        }
    }

    /// 拼装：全部摘要按时间序回填 + 全量未压缩；超预算时滑窗截尾。
    /// v2 摘要链：独立 append-only、全量回填（旧累积链/max_summaries 截尾已废弃）
    fn build_context(&self, session_id: &str) -> Vec<MemoryMessage> {
        let summaries = self.memory.get_all_summaries(session_id);
        let mut uncompressed = self.memory.uncompressed_messages(session_id);

        if Self::estimate_tokens(&uncompressed) > self.max_context_tokens.load(std::sync::atomic::Ordering::SeqCst) {
            // 兜底滑窗：牺牲缓存保上下文不爆
            let keep = self.keep_recent_rounds * 2;
            let start = uncompressed.len().saturating_sub(keep);
            uncompressed = uncompressed.split_off(start);
        }

        let mut out: Vec<MemoryMessage> = summaries
            .into_iter()
            .map(|s| MemoryMessage {
                role: "ASSISTANT".into(),
                content: format!("[历史摘要] {}", s.summary),
                ..Default::default()
            })
            .collect();
        out.extend(uncompressed);
        out
    }

    /// 工具结果裁剪（默认关：与只追加原则冲突）——从尾保留最近 N 个 OBSERVATION，更早的替换占位
    fn trim_tool_results(&self, messages: Vec<MemoryMessage>) -> Vec<MemoryMessage> {
        let mut out = messages;
        let mut seen = 0usize;
        for msg in out.iter_mut().rev() {
            let mut steps = msg.parse_steps();
            let mut changed = false;
            for step in steps.iter_mut().rev() {
                if step.step_type == crate::agent::StepType::Observation {
                    seen += 1;
                    if seen > self.keep_recent_tool_results {
                        step.content = Some("[工具结果已清理，如需查看请重新调用]".into());
                        changed = true;
                    }
                }
            }
            if changed {
                msg.steps = steps;
            }
        }
        out
    }
}

#[cfg(test)]
mod compression_v2_tests {
    use super::*;

    /// 切点：固定保留最近 4 条（n−4 为压缩段长度，n≤4 无压缩段）
    #[test]
    fn keep4_split_boundary() {
        assert_eq!(11usize.saturating_sub(4), 7);
        assert_eq!(6usize.saturating_sub(4), 2);
        assert_eq!(4usize.saturating_sub(4), 0, "≤4 条：保留段覆盖全部，无压缩段");
        assert_eq!(2usize.saturating_sub(4), 0);
    }

    /// 碎渣保底：3 条 80 字消息 est=480 < 500 → 不压
    #[test]
    fn crumb_floor_rejects_tiny_chunk() {
        let chunk: Vec<MemoryMessage> = (0..3)
            .map(|_| MemoryMessage { role: "USER".into(), content: "x".repeat(80), ..Default::default() })
            .collect();
        assert!(ContextManager::estimate_tokens(&chunk) < 500);
        let big: Vec<MemoryMessage> = (0..3)
            .map(|_| MemoryMessage { role: "USER".into(), content: "x".repeat(200), ..Default::default() })
            .collect();
        assert!(ContextManager::estimate_tokens(&big) >= 500);
    }

    /// 旧版 memory.json（含/不含 cumulative 键）反序列化兼容：新链不再读取该标记
    #[test]
    fn legacy_memory_json_with_cumulative_key_parses() {
        let raw = r#"{"sessionId":"s","summary":"旧摘要","messageIds":["a"],"originalTokens":10,"summaryTokens":2,"createdAt":1,"cumulative":true}"#;
        let r: crate::memory::SummaryRecord = serde_json::from_str(raw).unwrap();
        assert_eq!(r.summary, "旧摘要");
    }
}
