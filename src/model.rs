//! 模型协议层：消息模型 + 7 家 Provider 表驱动 + ChatCompletions 唯一协议实现。
//!
//! 对齐 Java `core/model/chat/*`：所有适配器共享 OpenAI Chat Completions 线格式，
//! 差异仅 默认model/baseUrl、thinking 参数形状、cached_tokens 字段名（ProviderConf 收敛）。

use anyhow::{anyhow, Context, Result};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tokio::sync::mpsc;

// ───────────────────────── 消息模型（对齐 ChatMessage/ContentPart/ToolCallPayload/ChatUsage） ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentPart {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<ImageUrl>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImageUrl {
    pub url: String,
}

impl ContentPart {
    pub fn text(t: impl Into<String>) -> Self {
        ContentPart { kind: "text".into(), text: Some(t.into()), image_url: None }
    }
    pub fn image_url(url: impl Into<String>) -> Self {
        ContentPart { kind: "image_url".into(), text: None, image_url: Some(ImageUrl { url: url.into() }) }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolCallPayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// 仅流式聚合用；请求序列化时忽略（对齐 Java @JSONField(serialize=false) 语义）
    #[serde(skip_serializing)]
    pub index: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub arguments: String,
}

impl ToolCallPayload {
    pub fn append_arguments(&mut self, fragment: &str) {
        self.arguments.push_str(fragment);
    }
}

/// LLM 消息模型。序列化走 build_request_message()（手工构建，对齐 ChatCompletions.buildRequestBody）
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
    pub reasoning_content: Option<String>,
    pub tool_call_id: Option<String>,
    pub content_parts: Vec<ContentPart>,
    pub tool_calls: Vec<ToolCallPayload>,
}

impl ChatMessage {
    pub fn system(t: impl Into<String>) -> Self {
        Self { role: Role::System, content: t.into(), ..Default::default() }
    }
    pub fn user(t: impl Into<String>) -> Self {
        Self { role: Role::User, content: t.into(), ..Default::default() }
    }
    pub fn assistant(t: impl Into<String>) -> Self {
        Self { role: Role::Assistant, content: t.into(), ..Default::default() }
    }
    pub fn tool(id: impl Into<String>, t: impl Into<String>) -> Self {
        Self { role: Role::Tool, content: t.into(), tool_call_id: Some(id.into()), ..Default::default() }
    }
    pub fn assistant_with_tool_calls(calls: Vec<ToolCallPayload>) -> Self {
        Self { role: Role::Assistant, tool_calls: calls, ..Default::default() }
    }
    pub fn user_with_parts(content: impl Into<String>, parts: Vec<ContentPart>) -> Self {
        Self { role: Role::User, content: content.into(), content_parts: parts, ..Default::default() }
    }
    pub fn has_content_parts(&self) -> bool {
        !self.content_parts.is_empty()
    }

    /// 请求体消息形态（对齐 ChatCompletions.buildRequestBody 单条消息）：
    /// 有 contentParts 时 content 输出为数组；tool 角色附 tool_call_id；assistant 附 tool_calls
    pub fn build_request_message(&self) -> Value {
        let mut m = Map::new();
        m.insert("role".into(), json!(self.role_str()));
        if self.has_content_parts() {
            m.insert("content".into(), json!(self.content_parts));
        } else {
            m.insert("content".into(), json!(self.content));
        }
        if self.role == Role::Tool {
            if let Some(id) = &self.tool_call_id {
                m.insert("tool_call_id".into(), json!(id));
            }
        }
        if self.role == Role::Assistant && !self.tool_calls.is_empty() {
            let calls: Vec<Value> = self
                .tool_calls
                .iter()
                .map(|c| {
                    json!({
                        "id": c.id.clone().unwrap_or_default(),
                        "type": "function",
                        "function": { "name": c.name.clone().unwrap_or_default(), "arguments": c.arguments }
                    })
                })
                .collect();
            m.insert("tool_calls".into(), json!(calls));
        }
        Value::Object(m)
    }

    fn role_str(&self) -> &'static str {
        match self.role {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
        }
    }
}

impl Default for ChatMessage {
    fn default() -> Self {
        ChatMessage {
            role: Role::User,
            content: String::new(),
            reasoning_content: None,
            tool_call_id: None,
            content_parts: Vec::new(),
            tool_calls: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatUsage {
    #[serde(default)]
    pub prompt_tokens: i64,
    #[serde(default)]
    pub completion_tokens: i64,
    #[serde(default)]
    pub total_tokens: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct ChatResponse {
    pub content: String,
    pub reasoning_content: Option<String>,
    pub tool_calls: Vec<ToolCallPayload>,
    pub usage: Option<ChatUsage>,
}

/// 发给模型的工具签名（对齐 ToolSpec：与 tools 层解耦）
#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters_schema: String,
}

// ───────────────────────── Provider 配置（7 家收敛，对齐 impl 包 7 个子类） ─────────────────────────

/// thinking 参数形状：DashScope/DeepSeek 用 enable_thinking bool；小米/智谱用 thinking.type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinkingStyle {
    EnableThinkingBool,
    ThinkingType,
}

/// 思考三态：Auto=不发参数（走模型默认，强制思考模型安全）；On/Off=显式开/关
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinkingMode {
    Auto,
    On,
    Off,
}

impl ThinkingMode {
    /// "auto"/"on"/"off" → 三态；未知值归 Auto（安全侧）
    pub fn parse(s: &str) -> Self {
        match s {
            "on" => Self::On,
            "off" => Self::Off,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachedTokensField {
    PromptTokensDetails,
    PromptCacheHitTokens,
}

#[derive(Debug, Clone)]
pub struct ProviderConf {
    pub id: &'static str,
    pub default_model: &'static str,
    pub base_url: &'static str,
    pub thinking: ThinkingStyle,
    pub cached_field: CachedTokensField,
}

pub const PROVIDERS: &[ProviderConf] = &[
    ProviderConf {
        id: "openai",
        default_model: "gpt-4o",
        base_url: "https://api.openai.com/v1/chat/completions",
        thinking: ThinkingStyle::EnableThinkingBool,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "dashscope",
        default_model: "qwen3.7-plus",
        base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions",
        thinking: ThinkingStyle::EnableThinkingBool,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "deepseek",
        default_model: "deepseek-chat",
        base_url: "https://api.deepseek.com/v1/chat/completions",
        thinking: ThinkingStyle::EnableThinkingBool,
        cached_field: CachedTokensField::PromptCacheHitTokens,
    },
    ProviderConf {
        id: "mimo",
        default_model: "MiMo",
        base_url: "https://api.xiaomimimo.com/v1/chat/completions",
        thinking: ThinkingStyle::ThinkingType,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "mimo-token-plan",
        default_model: "MiMo",
        base_url: "https://token-plan-cn.xiaomimimo.com/v1/chat/completions",
        thinking: ThinkingStyle::ThinkingType,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "zhipu",
        default_model: "glm-4.6",
        base_url: "https://open.bigmodel.cn/api/paas/v4/chat/completions",
        thinking: ThinkingStyle::ThinkingType,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "zhipu-coding-plan",
        default_model: "glm-4.6",
        base_url: "https://open.bigmodel.cn/api/coding/paas/v4/chat/completions",
        thinking: ThinkingStyle::ThinkingType,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "moonshot",
        default_model: "kimi-k3.1-pro",
        base_url: "https://api.moonshot.cn/v1/chat/completions",
        thinking: ThinkingStyle::EnableThinkingBool,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "volcengine",
        default_model: "doubao-seed-2-1-pro-260915",
        base_url: "https://ark.cn-beijing.volces.com/api/v3/chat/completions",
        thinking: ThinkingStyle::EnableThinkingBool,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "siliconflow",
        default_model: "deepseek-ai/DeepSeek-V3.2",
        base_url: "https://api.siliconflow.cn/v1/chat/completions",
        thinking: ThinkingStyle::EnableThinkingBool,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "gemini",
        default_model: "gemini-4-argon",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
        thinking: ThinkingStyle::EnableThinkingBool,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "openrouter",
        default_model: "openai/gpt-6-luna",
        base_url: "https://openrouter.ai/api/v1/chat/completions",
        thinking: ThinkingStyle::EnableThinkingBool,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
    ProviderConf {
        id: "ollama",
        default_model: "qwen3",
        base_url: "http://localhost:11434/v1/chat/completions",
        thinking: ThinkingStyle::EnableThinkingBool,
        cached_field: CachedTokensField::PromptTokensDetails,
    },
];

fn provider_by_id(id: &str) -> &'static ProviderConf {
    PROVIDERS.iter().find(|p| p.id == id).unwrap_or(&PROVIDERS[0])
}

/// 对齐 ChatService.createChatModelByConfig：provider 字符串 → 具体端点；baseUrl 统一补 /chat/completions
pub fn resolve_provider(provider: &str, model_type: &str, base_url: &str) -> &'static ProviderConf {
    let p = provider.to_lowercase();
    let conf = if p.contains("mimo") || p.contains("xiaomi") {
        if model_type == "token-plan" {
            provider_by_id("mimo-token-plan")
        } else {
            provider_by_id("mimo")
        }
    } else if p.contains("zhipu") || p.contains("bigmodel") || p.contains("glm") {
        if model_type == "coding-plan" {
            provider_by_id("zhipu-coding-plan")
        } else {
            provider_by_id("zhipu")
        }
    } else if p.contains("qwen") || p.contains("dashscope") || p.contains("tongyi") {
        provider_by_id("dashscope")
    } else if p.contains("deepseek") {
        provider_by_id("deepseek")
    } else if p.contains("moonshot") || p.contains("kimi") {
        provider_by_id("moonshot")
    } else if p.contains("volcengine") || p.contains("doubao") {
        provider_by_id("volcengine")
    } else if p.contains("siliconflow") {
        provider_by_id("siliconflow")
    } else if p.contains("gemini") || p.contains("google") {
        provider_by_id("gemini")
    } else if p.contains("openrouter") {
        provider_by_id("openrouter")
    } else if p.contains("ollama") {
        provider_by_id("ollama")
    } else {
        provider_by_id("openai")
    };
    // 自定义 baseUrl 时沿用 conf 的协议形态（thinking/cached 字段），仅替换端点
    if base_url.is_empty() {
        conf
    } else {
        // 返回带自定义端点的 conf 副本不可行（CONF 是 &'static），改为在 Client 构造时覆盖 endpoint
        conf
    }
}

// ───────────────────────── ChatCompletions 协议实现 ─────────────────────────

#[derive(Clone)]
pub struct ChatCompletions {
    http: reqwest::Client,
    pub api_key: String,
    pub model_name: String,
    endpoint: String,
    conf: &'static ProviderConf,
    pub temperature: f64,
    pub max_tokens: Option<u32>,
    pub thinking_mode: ThinkingMode,
    pub top_p: Option<f64>,
}

impl ChatCompletions {
    pub fn new(api_key: impl Into<String>, model_name: impl Into<String>, provider: &str, model_type: &str, base_url: &str) -> Self {
        let conf = resolve_provider(provider, model_type, base_url);
        let endpoint = if base_url.is_empty() {
            conf.base_url.to_string()
        } else {
            let b = base_url.trim_end_matches('/');
            if b.ends_with("/chat/completions") {
                b.to_string()
            } else {
                format!("{}/chat/completions", b)
            }
        };
        ChatCompletions {
            http: reqwest::Client::new(),
            api_key: api_key.into(),
            model_name: model_name.into(),
            endpoint,
            conf,
            temperature: 0.1,
            max_tokens: None,
            thinking_mode: ThinkingMode::Auto,
            top_p: None,
        }
    }

    /// 请求体（对齐 buildRequestBody：model/temperature/thinking/messages/stream/response_format/max_tokens/top_p/tools）
    fn build_request_body(
        &self,
        messages: &[ChatMessage],
        stream: bool,
        format: Option<&str>,
        tools: Option<&[ToolSpec]>,
    ) -> Value {
        let mut body = Map::new();
        body.insert("model".into(), json!(self.model_name));
        body.insert("temperature".into(), json!(self.temperature));
        match self.thinking_mode {
            ThinkingMode::Auto => {} // 不发思考参数：走模型默认值（强制思考模型收禁用参数会 400）
            ThinkingMode::On => match self.conf.thinking {
                ThinkingStyle::EnableThinkingBool => {
                    body.insert("enable_thinking".into(), json!(true));
                }
                ThinkingStyle::ThinkingType => {
                    body.insert("thinking".into(), json!({ "type": "enabled" }));
                }
            },
            ThinkingMode::Off => match self.conf.thinking {
                ThinkingStyle::EnableThinkingBool => {
                    body.insert("enable_thinking".into(), json!(false));
                }
                ThinkingStyle::ThinkingType => {
                    body.insert("thinking".into(), json!({ "type": "disabled" }));
                }
            },
        }
        let msgs: Vec<Value> = messages.iter().map(|m| m.build_request_message()).collect();
        body.insert("messages".into(), json!(msgs));
        body.insert("stream".into(), json!(stream));
        if let Some(f) = format {
            body.insert("response_format".into(), json!({ "type": f }));
        }
        if let Some(mt) = self.max_tokens {
            body.insert("max_tokens".into(), json!(mt));
        }
        if let Some(tp) = self.top_p {
            body.insert("top_p".into(), json!(tp));
        }
        if let Some(specs) = tools {
            if !specs.is_empty() {
                let arr: Vec<Value> = specs
                    .iter()
                    .map(|s| {
                        let schema: Value =
                            serde_json::from_str(&s.parameters_schema).unwrap_or(json!({ "type": "object", "properties": {} }));
                        json!({ "type": "function", "function": { "name": s.name, "description": s.description, "parameters": schema } })
                    })
                    .collect();
                body.insert("tools".into(), json!(arr));
                body.insert("tool_choice".into(), json!("auto"));
            }
        }
        Value::Object(body)
    }

    /// 同步（非流式）调用
    pub async fn chat(&self, messages: &[ChatMessage], format: Option<&str>) -> Result<ChatResponse> {
        let body = self.build_request_body(messages, false, format, None);
        let resp = self
            .http
            .post(&self.endpoint)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&body)
            .send()
            .await
            .context("模型请求发送失败")?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(anyhow!("模型请求失败 HTTP {} : {}", status.as_u16(), truncate_str(&text, 500)));
        }
        parse_non_streaming_response(&text)
    }

    /// 流式调用：返回 chunk 接收端（含 content/reasoning/tool_calls/usage 的 chunk 才发出，空帧过滤）
    pub async fn chat_stream(
        &self,
        messages: Vec<ChatMessage>,
        tools: Vec<ToolSpec>,
    ) -> Result<mpsc::Receiver<Result<ChatResponse>>> {
        let body = self.build_request_body(&messages, true, None, Some(&tools));
        let resp = self
            .http
            .post(&self.endpoint)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&body)
            .send()
            .await
            .context("模型流式请求发送失败")?;
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("模型请求失败 HTTP {} : {}", status.as_u16(), truncate_str(&text, 500)));
        }

        let cached_field = self.conf.cached_field;
        let (tx, rx) = mpsc::channel::<Result<ChatResponse>>(64);
        tokio::spawn(async move {
            let mut stream = resp.bytes_stream();
            let mut buf = Vec::new();
            loop {
                tokio::select! {
                    item = stream.next() => {
                        match item {
                            Some(Ok(bytes)) => buf.extend_from_slice(&bytes),
                            Some(Err(e)) => { let _ = tx.send(Err(anyhow!("模型流读取失败: {}", e))).await; break; }
                            None => break,
                        }
                    }
                }
                // 逐行解析缓冲
                while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                    let line: Vec<u8> = buf.drain(..=pos).collect();
                    let line = String::from_utf8_lossy(&line[..line.len().saturating_sub(1)]).trim().to_string();
                    if line.is_empty() {
                        continue;
                    }
                    let Some(data) = line.strip_prefix("data: ") else { continue };
                    let data = data.trim();
                    if data == "[DONE]" {
                        continue;
                    }
                    if let Some(chunk) = parse_streaming_chunk(data, cached_field) {
                        let has = chunk.content.chars().count() > 0
                            || chunk.reasoning_content.as_deref().map(|s| !s.is_empty()).unwrap_or(false)
                            || !chunk.tool_calls.is_empty()
                            || chunk.usage.is_some();
                        if has
                            && tx.send(Ok(chunk)).await.is_err() {
                                return; // 接收端取消
                            }
                    }
                    // 解析失败静默跳过（对齐 parseStreamingChunk 返回 null）
                }
            }
        });
        Ok(rx)
    }
}

fn truncate_str(s: &str, n: usize) -> &str {
    // 按字符边界截断
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

/// 解析非流式响应（对齐 parseNonStreamingResponse）
fn parse_non_streaming_response(text: &str) -> Result<ChatResponse> {
    let v: Value = serde_json::from_str(text).context("模型响应非 JSON")?;
    let choice = &v["choices"][0]["message"];
    let mut out = ChatResponse {
        content: choice["content"].as_str().unwrap_or_default().to_string(),
        reasoning_content: choice["reasoning_content"].as_str().map(|s| s.to_string()),
        tool_calls: parse_tool_calls(&choice["tool_calls"]),
        usage: parse_usage(&v["usage"], CachedTokensField::PromptTokensDetails),
        };
    if out.usage.is_some() {
        // 非流式也统一按 conf 字段名取 cached —— 但此处缺 conf，探测双字段
        if let Some(u) = out.usage.as_mut() {
            if u.cached_tokens.is_none() {
                if let Some(c) = v["usage"]["prompt_cache_hit_tokens"].as_i64() {
                    u.cached_tokens = Some(c);
                }
            }
        }
    }
    Ok(out)
}

/// 解析流式 chunk（对齐 parseStreamingChunk）：读 choices[0].delta 的 content/reasoning_content/tool_calls
fn parse_streaming_chunk(data: &str, cached_field: CachedTokensField) -> Option<ChatResponse> {
    let v: Value = serde_json::from_str(data).ok()?;
    let delta = &v["choices"][0]["delta"];
    let content = delta["content"].as_str().unwrap_or_default().to_string();
    let reasoning = delta["reasoning_content"].as_str().map(|s| s.to_string());
    let mut tool_calls = Vec::new();
    if let Some(arr) = delta["tool_calls"].as_array() {
        for tc in arr {
            tool_calls.push(ToolCallPayload {
                id: tc["id"].as_str().map(|s| s.to_string()),
                index: tc["index"].as_u64().map(|i| i as u32),
                name: tc["function"]["name"].as_str().map(|s| s.to_string()),
                arguments: tc["function"]["arguments"].as_str().unwrap_or_default().to_string(),
            });
        }
    }
    let usage = parse_usage(&v["usage"], cached_field);
    Some(ChatResponse { content, reasoning_content: reasoning, tool_calls, usage })
}

fn parse_tool_calls(arr: &Value) -> Vec<ToolCallPayload> {
    let mut out = Vec::new();
    if let Some(list) = arr.as_array() {
        for tc in list {
            out.push(ToolCallPayload {
                id: tc["id"].as_str().map(|s| s.to_string()),
                index: tc["index"].as_u64().map(|i| i as u32),
                name: tc["function"]["name"].as_str().map(|s| s.to_string()),
                arguments: tc["function"]["arguments"].as_str().unwrap_or_default().to_string(),
            });
        }
    }
    out
}

/// usage 解析（对齐 parseResponseMetadata）：cached 优先 prompt_tokens_details.cached_tokens，
/// 回退 prompt_cache_hit_tokens（DeepSeek）
fn parse_usage(v: &Value, cached_field: CachedTokensField) -> Option<ChatUsage> {
    if !v.is_object() {
        return None;
    }
    let mut u = ChatUsage {
        prompt_tokens: v["prompt_tokens"].as_i64().unwrap_or(0),
        completion_tokens: v["completion_tokens"].as_i64().unwrap_or(0),
        total_tokens: v["total_tokens"].as_i64().unwrap_or(0),
        cached_tokens: None,
    };
    u.cached_tokens = match cached_field {
        CachedTokensField::PromptTokensDetails => v["prompt_tokens_details"]["cached_tokens"].as_i64(),
        CachedTokensField::PromptCacheHitTokens => v["prompt_cache_hit_tokens"].as_i64(),
    }
    .or_else(|| v["prompt_tokens_details"]["cached_tokens"].as_i64())
    .or_else(|| v["prompt_cache_hit_tokens"].as_i64());
    Some(u)
}
