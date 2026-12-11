//! CLI REPL 形态（对应 Java `CodeAgentCli.runInteractiveLoop`）：
//! `> ` 提示符、/workspaces(/ws)、/new [-w 序号|路径] [标题]、/img 附件槽（4 张×8MB）、
//! answer 按长度差增量打印。

use base64::Engine;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::agent::AgentResponse;
use crate::serve_client::ServeClient;

const MAX_ATTACHMENTS: usize = 4;
const MAX_ATTACHMENT_BYTES: i64 = 8 * 1024 * 1024;
const IMG_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif"];

pub fn run_repl(workspace: PathBuf, serve: ServeClient) -> anyhow::Result<()> {
    let Some(current) = serve.current_model_name() else {
        anyhow::bail!("错误: 未配置模型，请先运行 'nanook init' 初始化配置");
    };
    let _ = current;
    print_welcome(workspace.as_path(), &serve);

    let mut session_id: Option<String> = None;
    let pending_ids: Vec<String> = Vec::new();
    let pending_names: Vec<String> = Vec::new();
    let (mut pending_ids, mut pending_names) = (pending_ids, pending_names);

    loop {
        print!("> ");
        let _ = std::io::stdout().flush();
        let mut input = String::new();
        // Ok(0) = 输入源关闭（EOF：管道耗尽 / Ctrl+Z / 父进程关 stdin），与读错误同样退出，
        // 否则空输入 continue 会变成无阻塞死循环刷 "> "
        match std::io::stdin().read_line(&mut input) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let input = input.trim().to_string();
        if input.is_empty() {
            continue;
        }
        if input.eq_ignore_ascii_case("exit") || input.eq_ignore_ascii_case("quit") {
            break;
        }

        if let Some(cmd) = input.strip_prefix('/') {
            let (cmd, arg) = match cmd.split_once(' ') {
                Some((c, a)) => (c.to_lowercase(), a.trim().to_string()),
                None => (cmd.to_lowercase(), String::new()),
            };
            match cmd.as_str() {
                "workspaces" | "ws" => print_workspaces(&serve),
                "new" => {
                    let (ws_spec, title) = parse_new_arg(&arg);
                    let ws = match ws_spec {
                        Some(spec) => match resolve_workspace(&serve, &spec) {
                            Some(w) => Some(w),
                            None => continue,
                        },
                        None => None,
                    };
                    let sid = new_bound_session(&serve, title.as_deref().filter(|s| !s.is_empty()), ws.as_deref().map(Path::new).unwrap_or(workspace.as_path()));
                    session_id = Some(sid);
                }
                "img" => {
                    if arg.is_empty() {
                        if pending_ids.is_empty() {
                            println!("未挂附件。/img <图片路径> 挂载，随下条消息发送（最多 4 张）");
                        } else {
                            println!("已挂附件（下条消息发送）：");
                            for (i, n) in pending_names.iter().enumerate() {
                                println!("  {}. {}", i + 1, n);
                            }
                        }
                    } else {
                        if session_id.is_none() {
                            let sid = new_bound_session(&serve, None, workspace.as_path());
                            session_id = Some(sid);
                        }
                        attach_image(&serve, session_id.as_deref().unwrap(), &arg, &mut pending_ids, &mut pending_names);
                    }
                }
                "sessions" => {
                    for s in serve.sessions() {
                        println!("  {}  {}", s["id"].as_str().unwrap_or("?"), s["title"].as_str().unwrap_or(""));
                    }
                }
                other => println!("未知命令 /{}，可用：/workspaces、/new [-w 序号|路径] [标题]、/img <图片路径>；exit 退出", other),
            }
            continue;
        }

        // 首次输入创建会话并绑定启动目录
        if session_id.is_none() {
            let sid = new_bound_session(&serve, None, workspace.as_path());
            session_id = Some(sid);
        }
        let sid = session_id.clone().unwrap();

        let last_len = std::cell::Cell::new(0usize);
        let attach = if pending_ids.is_empty() { None } else { Some(pending_ids.clone()) };
        let result = serve.stream_chat(&sid, &input, None, false, attach, |r: &AgentResponse| {
            handle_response(r, &last_len);
        });
        if let Err(e) = result {
            println!("[错误] {}", e);
        }
        pending_ids.clear();
        pending_names.clear();
        println!();
    }
    Ok(())
}

fn print_welcome(workspace: &Path, serve: &ServeClient) {
    println!();
    println!(" Nanook CLI");
    println!();
    println!(" Workspace : {}", workspace.to_string_lossy());
    println!();
    println!(" Tools: {}  Models: {}", serve.agent_tools().len(), serve.models().len());
    println!();
    println!(" Type 'exit' to quit");
    println!();
}

fn handle_response(r: &AgentResponse, last_len: &std::cell::Cell<usize>) {
    if r.response_type == "step" {
        if let Some(step) = r.steps.first() {
            use crate::agent::StepType::*;
            match step.step_type {
                Thought => println!("\n[思考] {}", extract_thought(step.content.as_deref().unwrap_or_default())),
                Action => println!("\n[行动] 调用工具: {}", step.tool_name.as_deref().unwrap_or("")),
                Observation => {}
                Error => println!("\n[错误] {}", step.content.as_deref().unwrap_or_default()),
                _ => {}
            }
        }
    } else if r.response_type == "answer" {
        if let Some(answer) = &r.answer {
            let l = last_len.get();
            if answer.chars().count() > l {
                let delta: String = answer.chars().skip(l).collect();
                print!("{}", delta);
                let _ = std::io::stdout().flush();
                last_len.set(answer.chars().count());
            }
        }
    }
}

fn extract_thought(content: &str) -> String {
    if content.is_empty() {
        return String::new();
    }
    if let Ok(v) = serde_json::from_str::<Value>(content) {
        if let Some(t) = v["thought"].as_str() {
            return t.to_string();
        }
    }
    content.trim().to_string()
}

fn print_workspaces(serve: &ServeClient) {
    let info = serve.workspace_info();
    println!();
    println!("工作空间列表（/new -w 序号|路径 [标题] 指定）：");
    if let Some(cur) = info["current"].as_object() {
        println!("  启动目录：{}", cur["path"].as_str().unwrap_or(""));
    }
    if let Some(recent) = info["recent"].as_array() {
        for (i, w) in recent.iter().enumerate() {
            println!("  {}. {}  {}", i + 1, w["name"].as_str().unwrap_or(""), w["path"].as_str().unwrap_or(""));
        }
    }
    println!();
}

fn parse_new_arg(arg: &str) -> (Option<String>, Option<String>) {
    if let Some(rest) = arg.strip_prefix("-w ") {
        let rest = rest.trim();
        match rest.split_once(' ') {
            Some((ws, title)) => (Some(ws.to_string()), Some(title.trim().to_string())),
            None => (Some(rest.to_string()), None),
        }
    } else {
        (None, Some(arg.to_string()))
    }
}

fn resolve_workspace(serve: &ServeClient, spec: &str) -> Option<String> {
    if !spec.is_empty() && spec.chars().all(|c| c.is_ascii_digit()) {
        let info = serve.workspace_info();
        let recent = info["recent"].as_array()?;
        let idx: usize = spec.parse().ok()?;
        if idx == 0 || idx > recent.len() {
            println!("工作空间序号超出范围，/workspaces 查看列表");
            return None;
        }
        return recent[idx - 1]["path"].as_str().map(|s| s.to_string());
    }
    if !Path::new(spec).is_dir() {
        println!("工作空间目录不存在：{}", spec);
        return None;
    }
    Some(spec.to_string())
}

fn new_bound_session(serve: &ServeClient, title: Option<&str>, ws: &Path) -> String {
    let sid = serve.create_session(title).unwrap_or_default();
    match serve.bind_session(&sid, &ws.to_string_lossy()) {
        Ok(_) => {}
        Err(e) => println!("工作空间绑定失败（回退默认沙箱）：{}", e),
    }
    println!("新会话：{} → {}", sid, ws.to_string_lossy());
    sid
}

fn attach_image(serve: &ServeClient, sid: &str, path_str: &str, ids: &mut Vec<String>, names: &mut Vec<String>) {
    let p = PathBuf::from(path_str);
    if !p.is_file() {
        println!("文件不存在：{}", path_str);
        return;
    }
    let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !IMG_EXTS.contains(&ext.as_str()) {
        println!("不支持的格式：{}（支持 png/jpg/jpeg/webp/gif）", name);
        return;
    }
    let size = std::fs::metadata(&p).map(|m| m.len() as i64).unwrap_or(0);
    if size > MAX_ATTACHMENT_BYTES {
        println!("文件超过 8MB：{}", name);
        return;
    }
    if ids.len() >= MAX_ATTACHMENTS {
        println!("最多挂 4 张，先发消息清空附件槽");
        return;
    }
    match serve.upload_attachment(sid, &p) {
        Ok(id) => {
            ids.push(id);
            names.push(name.clone());
            println!("已挂 {}/4：{}（下条消息发送）", ids.len(), name);
        }
        Err(e) => println!("上传失败：{}", e),
    }
}

#[allow(dead_code)]
fn _unused_b64() {
    let _ = base64::engine::general_purpose::STANDARD.encode("x");
}
