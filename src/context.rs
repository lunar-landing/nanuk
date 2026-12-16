//! 上下文管理：滞回摘要压缩 + 滑窗兜底 + 工具结果裁剪（对齐 ContextManager.java）。
//!
//! 参数与算法逐条对齐：token 粗估=字符数×2；预算 60000；高水位 70% 触发、低水位 40% 停；
//! 批次 = compress_batch_size×2 条；摘要上限 max_summaries=3；兜底滑窗 keep_recent_rounds×2 条；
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
    pub compress_batch_size: usize,
    pub max_summaries: usize,
    pub enable_summary_compression: bool,
    /// 累积摘要开关：true = 新摘要并入旧摘要成累积链（build_context 只取链头）；
    /// false = 独立批摘要（build_context 取最近 max_summaries 条）。AB 对照开关
    pub summary_cumulative: std::sync::atomic::AtomicBool,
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
            compress_batch_size: 2,
            max_summaries: 3,
            enable_summary_compression: true,
            summary_cumulative: std::sync::atomic::AtomicBool::new(true),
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

    /// 滞回压缩：未压缩 token > 70%×max 才触发；LLM 摘要一批压到 < 40%×max 停；失败即停
    async fn compress_if_needed(&self, session_id: &str, progress: Option<&mpsc::UnboundedSender<StreamFrame>>) {
        if !self.enable_summary_compression {
            return;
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
        let high = (budget as f64 * 0.7) as i64;
        if start_tokens <= high {
            return;
        }
        let low = (budget as f64 * 0.4) as i64;
        let mut uncompressed = uncompressed;
        let mut tokens = start_tokens;
        let mut batch_no = 0usize;
        // 异常收尾文案（Some = 摘要失败中止；None = 正常压到低水位或无批可压）
        let mut aborted: Option<String> = None;
        loop {
            let batch: Vec<MemoryMessage> = uncompressed.iter().take(self.compress_batch_size * 2).cloned().collect();
            if batch.is_empty() {
                break;
            }
            // 批前通知先行：LLM 摘要耗时较长，输入框先亮出「第 n 批」（首条带触发原因）
            batch_no += 1;
            let announce = if batch_no == 1 {
                format!(
                    "上下文压缩开始：未压缩历史 {} tokens 超过高水位 {}，开始分批摘要",
                    fmt_tokens(start_tokens),
                    fmt_tokens(high)
                )
            } else {
                format!(
                    "上下文压缩中：第 {} 批摘要生成（剩余 {} tokens）",
                    batch_no,
                    fmt_tokens(tokens)
                )
            };
            self.notify(progress, AgentStep::compress(announce, json!({"phase": "batch", "batch": batch_no, "tokens": tokens})));

            let before = Self::estimate_tokens(&batch);
            // 累积链（summaryCumulative 开，缺省开）：新摘要并入最新一条旧摘要（pi CompactionEntry
            // 同构）——build_context 只需链头一条即覆盖全程历史，修复 max_summaries 截尾静默丢失
            // 早期上下文的缺陷；开关关 = 旧独立批摘要（off 路径与升级前行为逐字节一致）
            let cumulative = self.summary_cumulative.load(std::sync::atomic::Ordering::SeqCst);
            let previous = if cumulative { self.memory.get_all_summaries(session_id).pop() } else { None };
            let Some(summary) = self.generate_summary(&batch, previous.as_ref()).await else {
                // 压缩失败即停（滑窗兜底）；发收尾帧复位前端压缩态
                aborted = Some(if batch_no == 1 {
                    "上下文压缩失败：摘要生成失败，本轮跳过（滑窗兜底）".into()
                } else {
                    format!(
                        "上下文压缩暂停：已完成 {} 批，{} → {} tokens；摘要失败即停（滑窗兜底）",
                        batch_no - 1,
                        fmt_tokens(start_tokens),
                        fmt_tokens(tokens)
                    )
                });
                break;
            };
            let after = summary.chars().count() as i64 * 2;
            let ids: Vec<String> = batch.iter().map(|m| m.id.clone()).collect();
            self.memory.save_summary(session_id, &summary, ids, before, after, cumulative);
            uncompressed = self.memory.uncompressed_messages(session_id);
            tokens = Self::estimate_tokens(&uncompressed);
            if tokens <= low {
                break;
            }
        }
        if batch_no > 0 {
            let done = aborted.unwrap_or_else(|| {
                format!(
                    "上下文压缩完成：{} → {} tokens（共 {} 批）",
                    fmt_tokens(start_tokens),
                    fmt_tokens(tokens),
                    batch_no
                )
            });
            self.notify(progress, AgentStep::compress(done, json!({"phase": "done", "batches": batch_no, "from": start_tokens, "to": tokens})));
        }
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

    /// LLM 摘要生成（保留用户意图/关键结论/重要工具结果）。previous 非空 = 累积链模式：
    /// 新批内容并入已有摘要生成更新版（摘要恒 ≤500 token，链长不涨上下文体积）
    async fn generate_summary(&self, batch: &[MemoryMessage], previous: Option<&crate::memory::SummaryRecord>) -> Option<String> {
        let mut convo = String::new();
        for m in batch {
            let role = if m.is_user() { "用户" } else { "助手" };
            convo.push_str(&format!("{}：{}\n", role, m.content));
        }
        let prompt = match previous {
            Some(prev) => format!(
                "你正在维护一份长对话的累积进度摘要。请把「已有摘要」与「新一批对话」合并为一份更新的累积摘要：\
                 保留用户意图与目标、关键结论与决策、重要的工具结果数据、未完成事项；\
                 已有摘要中的关键信息不得丢失（可压缩措辞）；总长 500 token 以内；直接输出摘要正文，不要任何前缀。\n\n\
                 <已有摘要>\n{}\n</已有摘要>\n\n<新一批对话>\n{}\n</新一批对话>",
                prev.summary, convo
            ),
            None => format!(
                "请将以下对话历史压缩为一段摘要，要求：保留用户的意图与目标、关键结论与决策、\n\
                 重要的工具结果数据；语言与原对话一致；500 token 以内；直接输出摘要正文，不要任何前缀。\n\n对话历史：\n{}",
                convo
            ),
        };
        let client = self.model.read().unwrap().clone();
        let resp = client.chat(&[ChatMessage::user(prompt)], None).await.ok()?;
        let content = resp.content;
        if content.trim().is_empty() {
            None
        } else {
            Some(content)
        }
    }

    /// 摘要选取规则：存在累积链标记时只取链头一条（它已并入此前全部摘要）；
    /// 纯旧数据（独立批摘要）维持「最近 max_summaries 条」原行为
    fn select_summaries(summaries: &[crate::memory::SummaryRecord], max: usize) -> Vec<crate::memory::SummaryRecord> {
        match summaries.iter().rfind(|s| s.cumulative) {
            Some(head) => vec![head.clone()],
            None => {
                let start = summaries.len().saturating_sub(max);
                summaries[start..].to_vec()
            }
        }
    }

    /// 拼装：摘要前缀 + 全量未压缩；超预算时滑窗截尾。
    /// 摘要选取走 select_summaries（累积链只取链头，旧数据取最近 max_summaries 条）
    fn build_context(&self, session_id: &str) -> Vec<MemoryMessage> {
        let all = self.memory.get_all_summaries(session_id);
        let summaries = Self::select_summaries(&all, self.max_summaries);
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
mod cumulative_summary_tests {
    use super::*;
    use crate::memory::SummaryRecord;

    fn rec(summary: &str, cumulative: bool) -> SummaryRecord {
        SummaryRecord { summary: summary.into(), cumulative, ..Default::default() }
    }

    /// 纯旧数据（无累积标记）：维持「最近 max 条」原行为
    #[test]
    fn legacy_summaries_keep_last_max() {
        let s: Vec<SummaryRecord> = (1..=5).map(|i| rec(&format!("batch-{i}"), false)).collect();
        let picked = ContextManager::select_summaries(&s, 3);
        assert_eq!(picked.len(), 3);
        assert_eq!(picked[0].summary, "batch-3");
        assert_eq!(picked[2].summary, "batch-5");
    }

    /// 存在累积链：只取链头一条（已并入此前全部摘要，早期上下文不再静默丢失）
    #[test]
    fn cumulative_chain_takes_head_only() {
        let mut s: Vec<SummaryRecord> = (1..=4).map(|i| rec(&format!("batch-{i}"), false)).collect();
        s.push(rec("累积摘要-含全部早期内容", true));
        let picked = ContextManager::select_summaries(&s, 3);
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].summary, "累积摘要-含全部早期内容");
    }

    /// 链断裂（头之后又出现独立批——理论不该发生，防御性取最近一条累积）
    #[test]
    fn picks_latest_cumulative_when_mixed() {
        let s = vec![rec("累积-1", true), rec("独立批", false), rec("累积-2", true)];
        let picked = ContextManager::select_summaries(&s, 3);
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].summary, "累积-2");
    }

    /// 旧版本 memory.json（无 cumulative 键）反序列化兼容：缺键 = false
    #[test]
    fn legacy_memory_json_without_key_still_parses() {
        let raw = r#"{"sessionId":"s","summary":"旧摘要","messageIds":["a"],"originalTokens":10,"summaryTokens":2,"createdAt":1}"#;
        let r: SummaryRecord = serde_json::from_str(raw).unwrap();
        assert!(!r.cumulative, "缺键必须回退 false（旧数据走原选取行为）");
        assert_eq!(r.summary, "旧摘要");
    }
}
