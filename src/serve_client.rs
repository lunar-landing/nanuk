//! ServeManager + ServeClient（对齐 service/ServeManager.java + ServeClient.java）。
//! TUI/CLI 是 serve 的瘦客户端：ensureServe 探活 → spawn 自身分离进程 → HTTP/SSE 通道。

use anyhow::{anyhow, Result};
use base64::Engine;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::agent::AgentResponse;

pub struct ServeManager;

impl ServeManager {
    /// 探活：GET /api/config/model 返回 200 即存活
    pub fn alive(port: u16) -> bool {
        let url = format!("http://localhost:{}/api/config/model", port);
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(3))
            .build()
            .ok()
            .and_then(|c| c.get(&url).send().ok())
            .map(|r| r.status().as_u16() == 200)
            .unwrap_or(false)
    }

    /// 确保 serve 常驻（分离进程，stdout 追加 serve.log；对齐 ensureServe）
    pub fn ensure_serve(workspace: &Path, port: u16) -> Result<()> {
        if Self::alive(port) {
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|_| anyhow!("无法定位可执行文件（需以发布产物或 cargo 产物运行）"))?;
        let mut cmd = std::process::Command::new(exe);
        cmd.args(["serve", "-w", &workspace.to_string_lossy(), "-p", &port.to_string()]);

        // serve.log 追加
        let log_dir = crate::config::global_config_dir();
        let _ = std::fs::create_dir_all(&log_dir);
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_dir.join("serve.log"));
        match log {
            Ok(f) => {
                use std::process::Stdio;
                cmd.stdout(Stdio::from(f.try_clone()?)).stderr(Stdio::from(f)).stdin(Stdio::null());
            }
            Err(_) => {
                use std::process::Stdio;
                cmd.stdout(Stdio::null()).stderr(Stdio::null()).stdin(Stdio::null());
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x00000008 | 0x00000200); // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        }
        cmd.spawn().map_err(|e| anyhow!("拉起 serve 进程失败: {}", e))?;

        // 轮询就绪（60s 上限，500ms 间隔）
        for _ in 0..120 {
            std::thread::sleep(Duration::from_millis(500));
            if Self::alive(port) {
                return Ok(());
            }
        }
        Err(anyhow!("serve 启动超时（60s），请查看 ~/.nanook/serve.log"))
    }
}

pub struct ServeClient {
    pub base: String,
    http: reqwest::blocking::Client,
}

impl ServeClient {
    pub fn new(base: impl Into<String>) -> Self {
        ServeClient { base: base.into(), http: reqwest::blocking::Client::builder().timeout(Duration::from_secs(30 * 60)).build().unwrap_or_default() }
    }

    fn post_json(&self, path: &str, body: &Value) -> Result<Value> {
        let resp = self.http.post(format!("{}{}", self.base, path)).json(body).send()?;
        let status = resp.status();
        let text = resp.text()?;
        if !status.is_success() {
            return Err(anyhow!("HTTP {}: {}", status.as_u16(), text.chars().take(200).collect::<String>()));
        }
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    fn get_json(&self, path: &str) -> Result<Value> {
        let resp = self.http.get(format!("{}{}", self.base, path)).send()?;
        let status = resp.status();
        let text = resp.text()?;
        if !status.is_success() {
            return Err(anyhow!("HTTP {}: {}", status.as_u16(), text.chars().take(200).collect::<String>()));
        }
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    pub fn current_model_name(&self) -> Option<String> {
        self.get_json("/api/config/model").ok().and_then(|v| {
            if v["configured"].as_bool() == Some(true) {
                v["name"].as_str().map(|s| s.to_string())
            } else {
                None
            }
        })
    }

    pub fn models(&self) -> Vec<Value> {
        self.get_json("/api/config").ok().and_then(|v| v["models"].as_array().cloned()).unwrap_or_default()
    }

    pub fn agent_tools(&self) -> Vec<String> {
        self.get_json("/api/chat/tools").ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    pub fn sessions(&self) -> Vec<Value> {
        self.get_json("/api/chat/sessions").ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    pub fn create_session(&self, title: Option<&str>) -> Result<String> {
        let body = serde_json::json!({"title": title.unwrap_or("")});
        let v = self.post_json("/api/chat/sessions", &body)?;
        Ok(v["id"].as_str().unwrap_or_default().to_string())
    }

    pub fn bind_session(&self, sid: &str, workspace: &str) -> Result<()> {
        self.post_json(&format!("/api/chat/sessions/{}/bind", sid), &serde_json::json!({"workspace": workspace}))?;
        Ok(())
    }

    /// 停止指定会话的生成（POST /api/chat/stop；TUI 生成期间 Esc 触发）
    pub fn stop_session(&self, session_id: &str) -> Result<()> {
        self.post_json("/api/chat/stop", &serde_json::json!({"sessionId": session_id}))?;
        Ok(())
    }

    pub fn workspace_info(&self) -> Value {
        self.get_json("/api/workspace").unwrap_or(Value::Null)
    }

    /// 附件上传（手工拼 multipart，对齐 Java ServeClient）
    pub fn upload_attachment(&self, session_id: &str, file: &Path) -> Result<String> {
        let bytes = std::fs::read(file)?;
        let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
        let boundary = "----nanook-boundary-7d1a2c";
        let mut body: Vec<u8> = Vec::new();
        body.extend_from_slice(format!("--{}\r\nContent-Disposition: form-data; name=\"sessionId\"\r\n\r\n{}\r\n", boundary, session_id).as_bytes());
        body.extend_from_slice(
            format!(
                "--{}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{}\"\r\nContent-Type: application/octet-stream\r\n\r\n",
                boundary, name
            )
            .as_bytes(),
        );
        body.extend_from_slice(&bytes);
        body.extend_from_slice(format!("\r\n--{}--\r\n", boundary).as_bytes());
        let url = format!("{}/api/attachments?sessionId={}", self.base, session_id);
        let resp = self
            .http
            .post(&url)
            .header("Content-Type", format!("multipart/form-data; boundary={}", boundary))
            .body(body)
            .send()?;
        let v: Value = resp.json()?;
        if v["status"].as_str() != Some("ready") {
            return Err(anyhow!("附件上传失败: {}", v["error"].as_str().unwrap_or("unknown")));
        }
        Ok(v["id"].as_str().unwrap_or_default().to_string())
    }

    /// 流式对话（POST /api/chat/stream，逐行解析 SSE；对齐 streamChat）
    pub fn stream_chat<F: FnMut(&AgentResponse)>(
        &self,
        session_id: &str,
        message: &str,
        model: Option<&str>,
        read_only: bool,
        attachment_ids: Option<Vec<String>>,
        mut on_response: F,
    ) -> Result<()> {
        let body = serde_json::json!({
            "sessionId": session_id,
            "message": message,
            "model": model.unwrap_or(""),
            "readOnly": read_only,
            "attachmentIds": attachment_ids.unwrap_or_default(),
            // 本地终端形态（TUI/CLI）无审批卡 UI 与应答通道，「每次询问」档会挂起死等 600s；
            // 终端=强信任场景直接走完全访问，审批职责归桌面端
            "perm": "full",
        });
        let resp = self.http.post(format!("{}/api/chat/stream", self.base)).json(&body).send()?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().unwrap_or_default();
            return Err(anyhow!("HTTP {}: {}", status.as_u16(), text.chars().take(200).collect::<String>()));
        }
        use std::io::Read;
        let mut stream = resp;
        let mut buf = Vec::new();
        let mut data_line = String::new();
        loop {
            let mut chunk = [0u8; 8192];
            let n = match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };
            buf.extend_from_slice(&chunk[..n]);
            while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = buf.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&line[..line.len().saturating_sub(1)]).trim().to_string();
                // SSE 帧：data: 行累积，空行分发（对齐 Java ServeClient 解析语义）
                if let Some(data) = line.strip_prefix("data:") {
                    let data = data.trim();
                    if !data.is_empty() {
                        if !data_line.is_empty() {
                            data_line.push('\n');
                        }
                        data_line.push_str(data);
                    }
                } else if !data_line.is_empty() {
                    // 空行 = 事件边界
                    let payload = std::mem::take(&mut data_line);
                    if payload == "[DONE]" {
                        return Ok(());
                    }
                    if let Ok(r) = serde_json::from_str::<AgentResponse>(&payload) {
                        on_response(&r);
                    }
                }
            }
        }
        Ok(())
    }
}

/// 生成只读探针 URL（调试用）
pub fn alive_url(port: u16) -> String {
    format!("http://localhost:{}/api/config/model", port)
}

#[allow(dead_code)]
fn _unused_b64() {
    let _ = base64::engine::general_purpose::STANDARD.encode("x");
}

#[allow(dead_code)]
fn _unused_path() {
    let _ = PathBuf::new();
}
