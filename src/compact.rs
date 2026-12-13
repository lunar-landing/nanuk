//! 上下文切点压缩(阶段 2,pi 同构):真实读数 ≥ 窗口 − 保留区时,把本轮较早的消息摘要成
//! 一份结构化摘要,保留最近 keep_recent tokens 原文不动。切点永不落在 tool 消息上
//! (调用↔结果配对不破,API 协议不炸)。摘要撞 length/error 拒绝采用(防坏摘要进上下文)。

use crate::model::{ChatMessage, Role};

pub const DEFAULT_COMPACT_RESERVE: u32 = 16_384;
pub const DEFAULT_COMPACT_KEEP_RECENT: u32 = 20_000;

/// 单条消息 token 估算:content chars/4 + tool_calls 结构开销(pi 同款 chars/4 口径)
pub fn est_msg(m: &ChatMessage) -> i64 {
    (m.content.chars().count() as i64 / 4) + (m.tool_calls.len() as i64 * 32)
}

/// 切点选择:从尾往头按 est 累计,攒够 keep_recent 即定切;若切点落在 tool 消息上则
/// 后移到最近的非 tool 消息(其前的 assistant(tool_calls) 随尾段保留,配对不破)。
/// 返回切点下标(≥1);1 = 保留区已覆盖全部可压内容(无操作)。
pub fn find_cut_index(messages: &[ChatMessage], keep_recent: i64) -> usize {
    let n = messages.len();
    if n < 4 {
        return 1;
    }
    let mut acc = 0i64;
    let mut cut = 1usize;
    for i in (1..n).rev() {
        let e = est_msg(&messages[i]);
        if e == 0 {
            continue;
        }
        acc += e;
        if acc >= keep_recent {
            let mut j = i;
            while j < n && messages[j].role == Role::Tool {
                j += 1;
            }
            cut = j.max(1);
            break;
        }
    }
    cut
}

/// API 报错是否疑似上下文超限(overflow 反应式兜底的判定;宽松=无害,最多多压一次)
pub fn looks_like_context_overflow(msg: &str) -> bool {
    let m = msg.to_lowercase();
    ["context", "too long", "maximum", "length", "token", "长度", "超"]
        .iter()
        .any(|k| m.contains(k))
}

/// 摘要提示词(pi 结构化模板同构:目标/进展/决策/下一步/关键上下文)
pub const SUMMARIZE_PROMPT: &str = r#"你是一个会话压缩器。下面是一段较早的对话与工具执行记录,请把它压缩成一份结构化要点摘要,供另一个 LLM 继续未完成的任务使用。

严格按以下格式输出:

## 目标
[用户要完成什么]

## 已完成
- [x] [已完成的关键改动/结论]

## 进行中
- [ ] [当前工作]

## 关键决策
- **[决策]**: [简要理由]

## 下一步
1. [按序列出接下来该做什么]

## 关键上下文
- [必须保留的数值、文件路径、报错原文;没有则写「(无)」]

要求:文件路径、函数名、数值、报错原文必须逐字保留;每节精炼。"#;

/// 序列化被压缩段(每条截 1600 字符,防摘要调用自身超窗)
pub fn serialize_for_summary(messages: &[ChatMessage]) -> String {
    let mut convo = String::new();
    for m in messages {
        // 原生历史里的助手消息 content 常为空,载荷在 tool_calls 上——单独呈现
        if !m.tool_calls.is_empty() {
            let names: Vec<String> =
                m.tool_calls.iter().map(|t| t.name.clone().unwrap_or_default()).collect();
            convo.push_str(&format!("[助手] 调用工具: {}\n", names.join(", ")));
            continue;
        }
        let role = match m.role {
            Role::User => "用户",
            Role::Assistant => "助手",
            Role::Tool => "工具结果",
            _ => "系统",
        };
        let c: String = m.content.chars().take(1600).collect();
        convo.push_str(&format!("[{}] {}\n", role, c));
    }
    convo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ChatMessage;

    fn user(t: &str) -> ChatMessage {
        ChatMessage::user(t.to_string())
    }
    fn asst(t: &str) -> ChatMessage {
        ChatMessage::assistant(t.to_string())
    }
    fn tool(id: &str, t: &str) -> ChatMessage {
        ChatMessage::tool(id.to_string(), t.to_string())
    }

    #[test]
    fn cut_never_lands_on_tool_message() {
        // 尾段从 tool(i=4)开始攒够 keep → 切点必须后移到非 tool(i=5)
        let msgs = vec![
            ChatMessage::system("sys"),
            user(&"u".repeat(10)),
            asst(&"a".repeat(10)),
            tool("c1", &"t1".repeat(6000)),
            tool("c2", &"t2".repeat(6000)),
            asst(&"tail".repeat(2000)),
        ];
        let cut = find_cut_index(&msgs, 3000);
        assert!(msgs[cut].role != Role::Tool, "切点落在 tool 上会拆散配对");
        assert_eq!(cut, 5);
    }

    #[test]
    fn cut_all_within_keep_returns_one() {
        let msgs = vec![
            ChatMessage::system("sys"),
            user(&"u".repeat(10)),
            asst(&"a".repeat(10)),
            tool("c1", &"t".repeat(10)),
        ];
        assert_eq!(find_cut_index(&msgs, 50_000), 1);
    }

    #[test]
    fn cut_small_system_only_noop() {
        let msgs = vec![ChatMessage::system("sys"), user("hi"), asst("yo"), tool("c1", "t")];
        assert_eq!(find_cut_index(&msgs, 1), 1, "n<4 保护");
    }

    #[test]
    fn cut_keeps_recent_tail_estimate() {
        // 尾部 ~2500 tok,keep=1000 → 切点应在尾部某条非 tool 消息上
        let msgs = vec![
            ChatMessage::system("sys"),
            user(&"u".repeat(4000)),
            asst(&"a".repeat(4000)),
            tool("c1", &"t".repeat(4000)),
            asst(&"recent".repeat(3000)),
        ];
        let cut = find_cut_index(&msgs, 1000);
        assert!(cut > 1);
        assert!(msgs[cut].role != Role::Tool);
        let tail: i64 = msgs[cut..].iter().map(est_msg).sum();
        assert!(tail >= 1000, "尾段估算应 ≥ keep_recent");
    }

    #[test]
    fn overflow_heuristic_hits_known_phrases() {
        assert!(looks_like_context_overflow("This model's maximum context length is 128000 tokens"));
        assert!(looks_like_context_overflow("请求失败:上下文长度超限"));
        assert!(looks_like_context_overflow("prompt is too long"));
        assert!(!looks_like_context_overflow("connection reset by peer"));
        assert!(!looks_like_context_overflow("invalid api key"));
    }
}
