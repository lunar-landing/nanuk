//! MCP 客户端（对齐 core/mcp/client，三 transport）。
//! 手写 JSON-RPC（协议面窄：initialize / tools/list / tools/call），规避 rmcp 依赖风险。
//! streamable-http：POST JSON-RPC（Accept: application/json, text/event-stream；响应 JSON 或 SSE 均解析）
//! http-sse：GET /sse 建 SSE 通道拿 message 端点 → POST 发送 → SSE 收响应
//! stdio：子进程 stdin/stdout 逐行 JSON-RPC

use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};

#[derive(Debug, Clone)]
pub struct McpToolDef {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

#[derive(Clone)]
pub enum McpTransport {
    StreamableHttp { url: String, headers: HashMap<String, String> },
    HttpSse { url: String, headers: HashMap<String, String> },
    Stdio { command: String, args: Vec<String>, cwd: Option<std::path::PathBuf> },
}

const PROTOCOL_VERSION: &str = "2024-11-05";
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// MCP 客户端连接
pub struct McpClient {
    transport: McpTransport,
    session_id: Mutex<Option<String>>,
    next_id: AtomicU64,
    tools: Mutex<Vec<McpToolDef>>,
    // stdio 子进程通道
    stdio_tx: Mutex<Option<mpsc::Sender<Value>>>,
    stdio_rx_pending: Mutex<Option<mpsc::UnboundedReceiver<Value>>>,
    /// stdio 子进程 pid（插件停用/卸载时终止子进程，释放目录占用）
    child_pid: Mutex<Option<u32>>,
}

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(REQUEST_TIMEOUT)
        .build()
        .unwrap_or_default()
}

impl McpClient {
    pub async fn connect(transport: McpTransport) -> Result<Arc<Self>> {
        let client = Arc::new(McpClient {
            transport,
            session_id: Mutex::new(None),
            next_id: AtomicU64::new(2),
            tools: Mutex::new(Vec::new()),
            stdio_tx: Mutex::new(None),
            stdio_rx_pending: Mutex::new(None),
            child_pid: Mutex::new(None),
        });
        match &client.transport {
            McpTransport::Stdio { command, args, cwd } => client.connect_stdio(command, args, cwd.clone()).await?,
            _ => {
                // streamable-http：initialize 请求（响应头带 session id 时记录）
                let init = json!({
                    "jsonrpc": "2.0", "id": 1, "method": "initialize",
                    "params": {
                        "protocolVersion": PROTOCOL_VERSION,
                        "capabilities": {},
                        "clientInfo": {"name": "nanuk-rs", "version": crate::VERSION}
                    }
                });
                let (resp, session) = client.http_rpc_raw(&init).await?;
                if !resp["result"]["protocolVersion"].is_string() || resp["error"].is_object() {
                    return Err(anyhow!("MCP initialize 失败: {}", resp["error"]));
                }
                if let Some(s) = session {
                    *client.session_id.lock().await = Some(s);
                }
                // initialized 通知
                let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
                client.http_rpc_raw(&note).await?;
            }
        }
        client.refresh_tools().await?;
        Ok(client)
    }

    async fn connect_stdio(&self, command: &str, args: &[String], cwd: Option<std::path::PathBuf>) -> Result<()> {
        let mut cmd = tokio::process::Command::new(command);
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        crate::util::hide_window_tokio(&mut cmd); // GUI 桌面进程 spawn MCP server（npx/node 等）会闪控制台窗
        cmd.args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        let mut child = cmd.spawn().map_err(|e| anyhow!("MCP stdio 进程启动失败: {}", e))?;
        if let Some(pid) = child.id() {
            *self.child_pid.lock().await = Some(pid);
        }
        let stdin = child.stdin.take().ok_or_else(|| anyhow!("stdin 不可用"))?;
        let (tx, rx) = mpsc::channel::<Value>(64);
        tokio::spawn(async move {
            let mut stdin = stdin;
            let mut rx = rx;
            use tokio::io::AsyncWriteExt;
            while let Some(msg) = rx.recv().await {
                let _ = stdin.write_all(format!("{}\n", msg).as_bytes()).await;
            }
        });
        let stdout = child.stdout.take().ok_or_else(|| anyhow!("stdout 不可用"))?;
        let (tx_out, rx_out) = mpsc::unbounded_channel::<Value>();
        tokio::spawn(async move {
            use tokio::io::{AsyncBufReadExt, BufReader};
            let mut lines = BufReader::new(stdout).lines();
            let mut child = child;
            loop {
                tokio::select! {
                    line = lines.next_line() => {
                        match line {
                            Ok(Some(l)) if !l.trim().is_empty() => {
                                if let Ok(v) = serde_json::from_str::<Value>(&l) {
                                    let _ = tx_out.send(v);
                                }
                            }
                            _ => break,
                        }
                    }
                    _ = child.wait() => break,
                }
            }
        });
        *self.stdio_tx.lock().await = Some(tx);
        *self.stdio_rx_pending.lock().await = Some(rx_out);

        let init = json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "nanuk-rs", "version": crate::VERSION}
            }
        });
        let resp = self.stdio_rpc(&init).await?;
        if resp["error"].is_object() {
            return Err(anyhow!("MCP initialize 失败: {}", resp["error"]));
        }
        let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        if let Some(tx) = self.stdio_tx.lock().await.as_ref() {
            let _ = tx.send(note).await;
        }
        Ok(())
    }

    /// HTTP JSON-RPC：解析 JSON 响应或 SSE 帧中的 data JSON；返回 (响应体, Mcp-Session-Id)
    async fn http_rpc_raw(&self, body: &Value) -> Result<(Value, Option<String>)> {
        let (url, headers) = match &self.transport {
            McpTransport::StreamableHttp { url, headers } => (url.clone(), headers.clone()),
            _ => return Err(anyhow!("非 HTTP transport")),
        };
        let mut req = http_client()
            .post(&url)
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .json(body);
        for (k, v) in &headers {
            req = req.header(k, v);
        }
        if let Some(s) = self.session_id.lock().await.clone() {
            req = req.header("Mcp-Session-Id", s);
        }
        let mut resp = req.send().await?.error_for_status()?;
        let session = resp
            .headers()
            .get("mcp-session-id")
            .or_else(|| resp.headers().get("Mcp-Session-Id"))
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        if !resp.status().is_success() {
            return Err(anyhow!("Unexpected MCP redirect"));
        }
        let Some(id) = body.get("id") else {
            return Ok((Value::Null, session));
        };
        let is_stream = resp.headers().get("content-type")
            .and_then(|v| v.to_str().ok()).is_some_and(|s| s.contains("text/event-stream"));
        let valid = |v: &Value| v["jsonrpc"] == "2.0" && v.get("id") == Some(id);
        if is_stream {
            // The stream can stay open after the RPC reply. Match its id before returning.
            let mut pending = Vec::new();
            while let Some(chunk) = resp.chunk().await? {
                pending.extend_from_slice(&chunk);
                let mut offset = 0;
                while let Some(n) = pending[offset..].iter().position(|b| *b == b'\n') {
                    let line = &pending[offset..offset+n];
                    offset += n+1;
                    if let Some(data) = line.strip_prefix(b"data:") {
                        if let Ok(v) = serde_json::from_slice::<Value>(data) {
                            if valid(&v) { return Ok((v, session)); }
                        }
                    }
                }
                pending.drain(..offset);
            }
        } else if let Ok(v) = resp.json::<Value>().await {
            if valid(&v) { return Ok((v, session)); }
        }
        Err(anyhow!("Invalid MCP response"))
    }

    async fn stdio_rpc(&self, body: &Value) -> Result<Value> {
        let id = body["id"].as_i64().unwrap_or(0);
        {
            let tx = self.stdio_tx.lock().await;
            let tx = tx.as_ref().ok_or_else(|| anyhow!("stdio 通道未建立"))?;
            tx.send(body.clone()).await.map_err(|_| anyhow!("stdio 通道关闭"))?;
        }
        let mut rx_guard = self.stdio_rx_pending.lock().await;
        let Some(rx) = rx_guard.as_mut() else { return Err(anyhow!("stdio 响应通道未建立")) };
        let deadline = tokio::time::Instant::now() + REQUEST_TIMEOUT;
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err(anyhow!("MCP 响应超时"));
            }
            match tokio::time::timeout(remaining, rx.recv()).await {
                Ok(Some(v)) => {
                    if v["id"].as_i64() == Some(id) {
                        return Ok(v);
                    }
                    // 通知/其他响应跳过
                }
                Ok(None) => return Err(anyhow!("MCP 进程已退出")),
                Err(_) => return Err(anyhow!("MCP 响应超时")),
            }
        }
    }

    pub async fn refresh_tools(&self) -> Result<()> {
        let req = json!({"jsonrpc": "2.0", "id": self.next_id.fetch_add(1, Ordering::SeqCst), "method": "tools/list", "params": {}});
        let resp = self.rpc(&req).await?;
        if !resp["result"]["tools"].is_array() || resp["error"].is_object() {
            return Err(anyhow!("Invalid MCP tools/list response"));
        }
        let mut tools = Vec::new();
        if let Some(arr) = resp["result"]["tools"].as_array() {
            for t in arr {
                tools.push(McpToolDef {
                    name: t["name"].as_str().unwrap_or_default().to_string(),
                    description: t["description"].as_str().unwrap_or_default().to_string(),
                    input_schema: t["inputSchema"].clone(),
                });
            }
        }
        *self.tools.lock().await = tools;
        Ok(())
    }

    async fn rpc(&self, body: &Value) -> Result<Value> {
        match &self.transport {
            McpTransport::Stdio { .. } => self.stdio_rpc(body).await,
            _ => {
                let (resp, _) = self.http_rpc_raw(body).await?;
                Ok(resp)
            }
        }
    }

    pub async fn tools(&self) -> Vec<McpToolDef> {
        self.tools.lock().await.clone()
    }

    /// 终止 stdio 子进程（插件停用/卸载时释放目录占用与资源）
    pub async fn terminate(&self) {
        let Some(pid) = *self.child_pid.lock().await else {
            return;
        };
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let _ = std::process::Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F", "/T"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = std::process::Command::new("kill").args(["-9", &pid.to_string()]).status();
        }
        *self.child_pid.lock().await = None;
    }

    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<String> {
        let req = json!({
            "jsonrpc": "2.0",
            "id": self.next_id.fetch_add(1, Ordering::SeqCst),
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments}
        });
        let resp = self.rpc(&req).await?;
        if let Some(err) = resp["error"].as_object() {
            return Err(anyhow!("MCP 工具调用失败: {}", err.get("message").and_then(|m| m.as_str()).unwrap_or("unknown")));
        }
        // 结果抽取 TextContent 拼接（对齐 McpToolAdapter.extractContent）
        let mut out = String::new();
        if let Some(content) = resp["result"]["content"].as_array() {
            for c in content {
                if c["type"].as_str() == Some("text") {
                    out.push_str(c["text"].as_str().unwrap_or_default());
                }
            }
        }
        Ok(out)
    }

    /// MCP 工具 → FunctionTool 适配（对齐 McpToolAdapter）
    pub fn adapt(self: &Arc<Self>) -> Vec<Arc<dyn crate::tools::FunctionTool>> {
        let tools = futures::executor::block_on(self.tools());
        tools
            .into_iter()
            .map(|def| {
                let client = self.clone();
                Arc::new(McpToolAdapter { client, def }) as Arc<dyn crate::tools::FunctionTool>
            })
            .collect()
    }
}

struct McpToolAdapter {
    client: Arc<McpClient>,
    def: McpToolDef,
}

#[async_trait::async_trait]
impl crate::tools::FunctionTool for McpToolAdapter {
    fn name(&self) -> &str {
        &self.def.name
    }
    fn description(&self) -> &str {
        &self.def.description
    }
    fn parameters(&self) -> Vec<crate::tools::Parameter> {
        // inputSchema.properties → Parameter 列表（required 从 required 数组判断）
        let mut out = Vec::new();
        if let Some(props) = self.def.input_schema["properties"].as_object() {
            let required: Vec<String> = self.def.input_schema["required"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            for (k, v) in props {
                let ty = v["type"].as_str().unwrap_or("string").to_string();
                out.push(crate::tools::Parameter::new(
                    k.clone(),
                    v["description"].as_str().unwrap_or_default(),
                    ty,
                    required.iter().any(|r| r == k),
                ));
            }
        }
        out
    }
    fn is_read_only(&self) -> bool {
        false
    }
    async fn execute(&self, args: &serde_json::Map<String, Value>) -> String {
        match self.client.call_tool(&self.def.name, Value::Object(args.clone())).await {
            Ok(s) => s,
            Err(e) => format!("MCP 工具执行失败: {}", e),
        }
    }
}
