//! TUI 终端形态（对应 Java `tui/TuiApp.java` 601 行）：
//! reedline 行编辑 + 手写 ANSI 渲染；渲染规则 1:1：
//! `❯` 提示符 / `⠋ 思考中…` 转轮等待（事件到达停轮清行）/ 思考正文展开打印（`::` 悬挂缩进，
//! 轮末折叠重绘收起为 `:: 思考（N 字）`）/ 工具行纯加粗名同行追加（无 ⏺）/ `⎿ 完成（N 字）` /
//! 空 answer 撤回半行 / 行缓冲整行输出不截 markdown / 打字机 / 块间空行 / 13 斜杠命令。

use base64::Engine;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::agent::{AgentResponse, StepType};
use crate::serve_client::ServeClient;

/// 主色调（对齐 Java 终态实色：暗薄荷 #4AAD80 / 弱化 #2E7D4F）
const ACCENT: &str = "\x1b[38;2;74;173;128m";
const ACCENT_DIM: &str = "\x1b[38;2;46;125;79m";
const DIM: &str = "\x1b[2m";
const BOLD: &str = "\x1b[1m";
const RED: &str = "\x1b[91m";
const RESET: &str = "\x1b[0m";
const CLEAR_LINE: &str = "\r\x1b[2K";
/// 清屏至光标行（含）——轮末折叠重绘用
const CLEAR_TO_END: &str = "\x1b[0J";
/// braille 转轮帧（对齐 Web 终端视图 spin 帧）
const SPIN_FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// 欢迎框 ASCII 艺术字（ANSI Shadow 字体）
const WELCOME_ART: [&str; 6] = [
    "██████╗  ██╗  ██╗  █████╗  ██████╗   ██████╗  ███████╗",
    "██╔══██╗ ██║  ██║ ██╔══██╗ ██╔══██╗ ██╔═══██╗ ██╔════╝",
    "██████╔╝ ███████║ ███████║ ██████╔╝ ██║   ██║ ███████╗",
    "██╔═══╝  ██╔══██║ ██╔══██║ ██╔══██╗ ██║   ██║ ╚════██║",
    "██║      ██║  ██║ ██║  ██║ ██║  ██║ ╚██████╔╝ ███████║",
    "╚═╝      ╚═╝  ╚═╝ ╚═╝  ╚═╝ ╚═╝  ╚═╝  ╚═════╝  ╚══════╝",
];

pub struct TuiApp {
    workspace: PathBuf,
    serve: ServeClient,
    session_id: Option<String>,
    pending_ids: Vec<String>,
    pending_names: Vec<String>,
    total_prompt: i64,
    total_cached: i64,
    total_completion: i64,
    current_model: Option<String>,
    read_only: bool,
}

impl TuiApp {
    pub fn new(workspace: PathBuf, serve: ServeClient) -> Self {
        TuiApp {
            workspace,
            serve,
            session_id: None,
            pending_ids: Vec::new(),
            pending_names: Vec::new(),
            total_prompt: 0,
            total_cached: 0,
            total_completion: 0,
            current_model: None,
            read_only: false,
        }
    }

    pub fn run(&mut self) -> anyhow::Result<()> {
        let Some(current) = self.serve.current_model_name() else {
            anyhow::bail!("错误: 未配置模型，请先运行 'nanook init' 初始化配置");
        };
        println!();
        for art in WELCOME_ART {
            println!("{}{}{}", ACCENT_DIM, art, RESET);
        }
        println!();
        println!(
            " {}NANOOK · TUI{}{} ── {} tools · {}{}",
            ACCENT,
            RESET,
            DIM,
            self.serve.agent_tools().len(),
            current,
            RESET
        );
        println!();
        println!("{} workspace: {}{}", DIM, self.workspace.to_string_lossy(), RESET);
        println!();

        let mut in_tui = true;
        // reedline 行编辑（补齐 JLine 对等：历史/箭头键；历史文件持久化）
        let hist_path = crate::config::global_config_dir().join("tui-history.txt");
        let mut editor = match reedline::FileBackedHistory::with_file(500, hist_path) {
            Ok(h) => reedline::Reedline::create().with_history(Box::new(h)),
            Err(_) => reedline::Reedline::create(),
        };
        let prompt = NanookPrompt;
        while in_tui {
            match editor.read_line(&prompt) {
                Ok(reedline::Signal::Success(line)) => {
                    let line = line.trim().to_string();
                    if line.is_empty() {
                        continue;
                    }
                    if line.starts_with('/') {
                        if self.dispatch_slash(&line)? {
                            break;
                        }
                        continue;
                    }
                    if self.session_id.is_none() {
                        self.ensure_session();
                    }
                    self.run_turn(&line);
                }
                Ok(reedline::Signal::CtrlD) | Ok(reedline::Signal::CtrlC) => break,
                Err(e) => {
                    println!("{}输入错误：{}{}", RED, e, RESET);
                }
                _ => continue,
            }
        }
        println!("{}会话与记忆已落盘，再见。{}", DIM, RESET);
        Ok(())
    }

    fn ensure_session(&mut self) {
        let sid = self.serve.create_session(None).unwrap_or_default();
        if let Err(e) = self.serve.bind_session(&sid, &self.workspace.to_string_lossy()) {
            println!("{}工作空间绑定失败（回退默认沙箱）：{}{}", DIM, e, RESET);
        }
        self.session_id = Some(sid);
    }

    /// 单轮：思考转轮 → 思考正文展开打印 → 工具行/回答流式 → 轮末折叠重绘（思考收起为「:: 思考（N 字）」）
    fn run_turn(&mut self, input: &str) {
        let width = crossterm::terminal::size()
            .map(|(w, _)| (w as usize).max(20))
            .unwrap_or(80);
        let mut out = TurnOut::new(width);
        out.newline(); // 轮前空行（块间分隔）
        out.spin_arm(); // ⠋ 思考中…（转轮等待首事件）

        let mut answer_baseline = 0usize;
        let mut line_buf = String::new();
        let mut in_code_block = false;
        let mut group_active = false;
        let mut group_sizes: Vec<usize> = Vec::new();
        let mut tool_output_pending = false;
        let mut events: Vec<TurnEv> = Vec::new(); // 折叠重放账本
        let mut answer_full = String::new(); // 重放用完整回答

        let sid = self.session_id.clone().unwrap_or_default();
        let attach = if self.pending_ids.is_empty() { None } else { Some(self.pending_ids.clone()) };
        let model = self.current_model.clone();
        let read_only = self.read_only;

        // Esc 停止监视（生成期间武装）：crossterm 轮询按键，Esc → POST /api/chat/stop（服务端中断模型流并落盘部分回答）。
        // 监视线程消费生成期间的全部按键事件（Esc 之外的键入不缓存），轮末置位收回；事件源不可用则线程自退（停止降级为不可用）
        let esc_flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let esc_watcher = {
            let sid = sid.clone();
            let base = self.serve.base.clone();
            let flag = std::sync::Arc::clone(&esc_flag);
            std::thread::spawn(move || {
                let client = crate::serve_client::ServeClient::new(base);
                use crossterm::event::{Event, KeyCode, KeyEventKind, poll, read};
                loop {
                    if flag.load(std::sync::atomic::Ordering::SeqCst) {
                        break;
                    }
                    match poll(std::time::Duration::from_millis(150)) {
                        Ok(true) => {
                            let Ok(ev) = read() else { break };
                            if let Event::Key(k) = ev {
                                if k.kind == KeyEventKind::Press && k.code == KeyCode::Esc {
                                    let _ = client.stop_session(&sid);
                                    break;
                                }
                            }
                        }
                        Ok(false) => {}
                        Err(_) => break,
                    }
                }
            })
        };

        let result = self.serve.stream_chat(&sid, input, model.as_deref(), read_only, attach, |r: &AgentResponse| {
            if r.response_type == "step" {
                if let Some(step) = r.steps.first() {
                    match step.step_type {
                        StepType::Thought => {
                            let text = thought_text(step.content.as_deref().unwrap_or_default());
                            if !text.is_empty() {
                                out.spin_halt();
                                if group_active {
                                    flush_tool_group(&mut out, &mut group_active, &mut group_sizes, &mut tool_output_pending);
                                }
                                out.thought(&text); // 展开打印（:: 悬挂缩进弱色）
                                events.push(TurnEv::Thought(text.chars().count()));
                                tool_output_pending = true;
                            }
                        }
                        StepType::Action => {
                            out.spin_halt();
                            let name = step.tool_name.as_deref().unwrap_or("").to_string();
                            events.push(TurnEv::Action(name.clone()));
                            if group_active {
                                // 连续工具：追加在同一行（DIM 箭头 + 加粗名）
                                out.seg(&format!("{} → {}{}{}", DIM, RESET, BOLD, name));
                            } else {
                                if tool_output_pending {
                                    out.newline();
                                    tool_output_pending = false;
                                }
                                out.seg(&format!("{}{}{}", BOLD, name, RESET));
                                group_active = true;
                                group_sizes.clear();
                            }
                            let _ = std::io::stdout().flush();
                        }
                        StepType::Observation => {
                            let n = step.content.as_deref().map(|c| c.chars().count()).unwrap_or(0);
                            if group_active {
                                group_sizes.push(n);
                            } else {
                                out.line(&[format!("{}  ⎿ 完成（{} 字）{}", DIM, n, RESET)]);
                                tool_output_pending = true;
                            }
                            events.push(TurnEv::Observation(n));
                            out.spin_arm(); // 等待下一次模型调用（转轮重启）
                        }
                        StepType::Error => {
                            out.spin_halt();
                            flush_tool_group(&mut out, &mut group_active, &mut group_sizes, &mut tool_output_pending);
                            if tool_output_pending {
                                out.newline();
                                tool_output_pending = false;
                            }
                            let msg = step.content.as_deref().unwrap_or_default().to_string();
                            out.line(&[format!("{}[错误] {}{}", RED, msg, RESET)]);
                            tool_output_pending = true;
                            events.push(TurnEv::Error(msg));
                            out.spin_arm();
                        }
                        _ => {}
                    }
                }
            } else if r.response_type == "answer_delta" {
                // 增量帧（P1-2 主通道）：chunk 直接入行缓冲，并推进 baseline（收尾全量帧按差量打印，不重复）
                if let Some(delta) = &r.answer {
                    if !delta.is_empty() {
                        out.spin_halt();
                        flush_tool_group(&mut out, &mut group_active, &mut group_sizes, &mut tool_output_pending);
                        answer_baseline += delta.chars().count();
                        answer_full.push_str(delta);
                        line_buf.push_str(delta);
                        // 按行切分输出（整行缓冲不截半截）
                        while let Some(pos) = line_buf.find('\n') {
                            let line: String = line_buf.drain(..=pos).collect();
                            let line = line.trim_end_matches('\n');
                            emit_line_live(&mut out, &line, &mut in_code_block, &mut tool_output_pending);
                        }
                    }
                }
            } else if r.response_type == "answer" {
                if let Some(answer) = &r.answer {
                    if answer.is_empty() {
                        // 工具轮撤回：半行落行、重置基线与围栏状态
                        out.spin_halt();
                        flush_tool_group(&mut out, &mut group_active, &mut group_sizes, &mut tool_output_pending);
                        if !line_buf.is_empty() {
                            emit_line_live(&mut out, &line_buf, &mut in_code_block, &mut tool_output_pending);
                            line_buf.clear();
                        }
                        answer_baseline = 0;
                        answer_full.clear();
                        events.push(TurnEv::AnswerReset);
                        tool_output_pending = false;
                        in_code_block = false;
                        out.newline();
                    } else if answer.chars().count() > answer_baseline {
                        out.spin_halt();
                        flush_tool_group(&mut out, &mut group_active, &mut group_sizes, &mut tool_output_pending);
                        let delta: String = answer.chars().skip(answer_baseline).collect();
                        answer_baseline = answer.chars().count();
                        answer_full = answer.clone(); // 全量帧即完整回答（重放真值源）
                        line_buf.push_str(&delta);
                        // 按行切分输出（整行缓冲不截半截）
                        while let Some(pos) = line_buf.find('\n') {
                            let line: String = line_buf.drain(..=pos).collect();
                            let line = line.trim_end_matches('\n');
                            emit_line_live(&mut out, &line, &mut in_code_block, &mut tool_output_pending);
                        }
                    }
                } else if let Some(u) = &r.usage {
                    // 最终帧：累计用量
                    self.total_prompt += u.prompt_tokens;
                    self.total_completion += u.completion_tokens;
                    self.total_cached += u.cached_tokens.unwrap_or(0);
                }
            }
        });

        // 轮末收回 Esc 监视线程（须在任何提前 return 之前）
        esc_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        let _ = esc_watcher.join();

        if let Err(e) = result {
            // 对齐 Java catch：flush + 清行 + 清半行 + ✻ 本轮异常（异常轮不折叠，保留现场）
            out.spin_halt();
            flush_tool_group(&mut out, &mut group_active, &mut group_sizes, &mut tool_output_pending);
            out.cr();
            line_buf.clear();
            out.line(&[format!("{}✻ 本轮异常：{}{}", RED, e, RESET)]);
            return;
        }
        self.pending_ids.clear();
        self.pending_names.clear();
        // 轮末：flush 工具组 + 行缓冲 + 两个空行（块间空行）
        out.spin_halt();
        flush_tool_group(&mut out, &mut group_active, &mut group_sizes, &mut tool_output_pending);
        if !line_buf.is_empty() {
            emit_line_live(&mut out, &line_buf, &mut in_code_block, &mut tool_output_pending);
            line_buf.clear();
        }
        out.newline();
        out.newline();
        // 轮末折叠重绘：思考正文收起为「:: 思考（N 字）」（工具行/回答原样瞬时重放）
        collapse_turn(&mut out, &events, &answer_full);
    }

    /// 斜杠命令（返回 true = 退出）
    fn dispatch_slash(&mut self, line: &str) -> anyhow::Result<bool> {
        let (cmd, arg) = match line.split_once(' ') {
            Some((c, a)) => (c[1..].to_lowercase(), a.trim().to_string()),
            None => (line[1..].to_lowercase(), String::new()),
        };
        match cmd.as_str() {
            "help" | "?" => {
                println!();
                println!("  {ACCENT}/help (?){RESET}                 {DIM}显示本帮助{RESET}");
                println!("  {ACCENT}/new [-w 序号|路径] [标题]{RESET}  {DIM}新建会话（可指定工作区）{RESET}");
                println!("  {ACCENT}/img <图片路径>{RESET}           {DIM}挂载图片附件（最多 4 张，随下条消息发送）{RESET}");
                println!("  {ACCENT}/workspaces (/ws){RESET}         {DIM}查看工作空间列表{RESET}");
                println!("  {ACCENT}/sessions{RESET}                 {DIM}列出全部会话{RESET}");
                println!("  {ACCENT}/switch <序号>{RESET}            {DIM}切换到指定会话{RESET}");
                println!("  {ACCENT}/model [名称]{RESET}             {DIM}查看/切换模型（下轮生效）{RESET}");
                println!("  {ACCENT}/models{RESET}                   {DIM}列出全部已配置模型{RESET}");
                println!("  {ACCENT}/mode{RESET}                     {DIM}智能体/只读问答模式切换{RESET}");
                println!("  {ACCENT}/usage{RESET}                    {DIM}查看本次累计 token 用量{RESET}");
                println!("  {ACCENT}/tools{RESET}                    {DIM}列出运行时工具{RESET}");
                println!("  {ACCENT}/clear{RESET}                    {DIM}清屏{RESET}");
                println!("  {ACCENT}Esc{RESET}                     {DIM}生成中：停止当前轮{RESET}");
                println!("  {ACCENT}/quit (/exit, /q){RESET}         {DIM}退出{RESET}");
                println!();
            }
            "quit" | "exit" | "q" => return Ok(true),
            "clear" => print!("\x1b[2J\x1b[H"),
            "workspaces" | "ws" => {
                let info = self.serve.workspace_info();
                println!();
                println!("{}工作空间列表（/new -w 序号|路径 [标题] 指定）：{}", DIM, RESET);
                if let Some(cur) = info["current"]["path"].as_str() {
                    println!("  启动目录：{}{}{}", ACCENT, cur, RESET);
                }
                if let Some(recent) = info["recent"].as_array() {
                    for (i, w) in recent.iter().enumerate() {
                        println!(
                            "  {}. {}{}  {}{}",
                            i + 1,
                            w["name"].as_str().unwrap_or(""),
                            DIM,
                            w["path"].as_str().unwrap_or(""),
                            RESET
                        );
                    }
                }
                println!();
            }
            "sessions" => {
                println!();
                println!("{}会话列表（/switch 序号 切换）：{}", DIM, RESET);
                for (i, s) in self.serve.sessions().iter().enumerate() {
                    let id = s["id"].as_str().unwrap_or("?");
                    let short: String = id.chars().take(8).collect();
                    let mark = if Some(id) == self.session_id.as_deref() {
                        format!("{} ←{}", ACCENT, RESET)
                    } else {
                        String::new()
                    };
                    println!("  {}. {}{} {}{}{}", i + 1, s["title"].as_str().unwrap_or(""), DIM, short, RESET, mark);
                }
                println!();
            }
            "switch" => {
                let idx: usize = match arg.parse() {
                    Ok(i) => i,
                    Err(_) => {
                        println!("{}用法：/switch 序号{}", RED, RESET);
                        return Ok(false);
                    }
                };
                let sessions = self.serve.sessions();
                if idx == 0 || idx > sessions.len() {
                    println!("{}序号超出范围{}", RED, RESET);
                } else {
                    self.session_id = sessions[idx - 1]["id"].as_str().map(|s| s.to_string());
                    println!("{}已切换：{}{}", DIM, self.session_id.as_deref().unwrap_or(""), RESET);
                }
            }
            "new" => {
                let (ws_spec, title) = if let Some(rest) = arg.strip_prefix("-w ") {
                    match rest.split_once(' ') {
                        Some((w, t)) => (Some(w.to_string()), Some(t.trim().to_string())),
                        None => (Some(rest.to_string()), None),
                    }
                } else {
                    (None, Some(arg.clone()))
                };
                let ws = match ws_spec {
                    Some(spec) => {
                        let info = self.serve.workspace_info();
                        let resolved = if spec.chars().all(|c| c.is_ascii_digit()) {
                            info["recent"].as_array().and_then(|r| {
                                let i: usize = spec.parse().ok()?;
                                r.get(i.checked_sub(1)?)?["path"].as_str().map(|s| s.to_string())
                            })
                        } else {
                            Some(spec.clone())
                        };
                        match resolved {
                            Some(w) => Some(w),
                            None => {
                                println!("{}工作空间无效{}", RED, RESET);
                                return Ok(false);
                            }
                        }
                    }
                    None => None,
                };
                let sid = match ws.as_deref() {
                    Some(w) => {
                        let sid = self.serve.create_session(title.as_deref()).unwrap_or_default();
                        let _ = self.serve.bind_session(&sid, &w);
                        sid
                    }
                    None => self.serve.create_session(title.as_deref()).unwrap_or_default(),
                };
                self.session_id = Some(sid.clone());
                let ws_suffix = ws.map(|w| format!(" → {}", w)).unwrap_or_default();
                println!("{}新会话：{}{}{}", DIM, sid, ws_suffix, RESET);
            }
            "img" => {
                if arg.is_empty() {
                    if self.pending_ids.is_empty() {
                        println!("{}未挂附件。/img <图片路径> 挂载，随下条消息发送（最多 4 张）{}", DIM, RESET);
                    } else {
                        for (i, n) in self.pending_names.iter().enumerate() {
                            println!("  {}. {}", i + 1, n);
                        }
                    }
                } else {
                    if self.session_id.is_none() {
                        self.ensure_session();
                    }
                    let sid = self.session_id.clone().unwrap();
                    let p = PathBuf::from(&arg);
                    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    let ok_size = std::fs::metadata(&p).map(|m| m.len() <= 8 * 1024 * 1024).unwrap_or(false);
                    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif") {
                        println!("{}不支持的格式{}", RED, RESET);
                    } else if !ok_size {
                        println!("{}文件超过 8MB{}", RED, RESET);
                    } else if self.pending_ids.len() >= 4 {
                        println!("{}最多挂 4 张{}", RED, RESET);
                    } else {
                        match self.serve.upload_attachment(&sid, &p) {
                            Ok(id) => {
                                self.pending_ids.push(id);
                                let n = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                                self.pending_names.push(n.clone());
                                println!("{}已挂 {}/4：{}（下条消息发送）{}", ACCENT_DIM, self.pending_ids.len(), n, RESET);
                            }
                            Err(e) => println!("{}上传失败：{}{}", RED, e, RESET),
                        }
                    }
                }
            }
            "model" => {
                if arg.is_empty() {
                    println!("{}当前模型：{}{}", DIM, self.current_model.as_deref().unwrap_or("(默认)"), RESET);
                } else {
                    let exists = self.serve.models().iter().any(|m| m["name"].as_str() == Some(arg.as_str()));
                    if !exists {
                        println!("{}切换失败：模型「{}」不存在，/models 查看可用模型{}", RED, arg, RESET);
                    } else {
                        self.current_model = Some(arg.clone());
                        println!("{}已切换模型（下轮生效）：{}{}", DIM, arg, RESET);
                    }
                }
            }
            "models" => {
                println!();
                println!("{}已配置模型（/model 名称 切换）：{}", DIM, RESET);
                for m in self.serve.models() {
                    println!(
                        "  {} · {} · {}",
                        m["name"].as_str().unwrap_or("?"),
                        m["provider"].as_str().unwrap_or("?"),
                        m["model"].as_str().unwrap_or("")
                    );
                }
                println!();
            }
            "mode" => {
                self.read_only = !self.read_only;
                println!(
                    "{}已切换为{}{}",
                    DIM,
                    if self.read_only { "只读问答模式（仅查询类工具可用）" } else { "智能体模式" },
                    RESET
                );
            }
            "usage" => {
                let hit = if self.total_prompt > 0 {
                    (self.total_cached as f64 * 100.0 / self.total_prompt as f64).round() as i64
                } else {
                    0
                };
                println!(
                    "{}本次运行累计：↑ {} · cached {}（{}%）· ↓ {}{}",
                    DIM, self.total_prompt, self.total_cached, hit, self.total_completion, RESET
                );
            }
            "tools" => {
                let tools = self.serve.agent_tools();
                println!();
                println!("{}已注册工具（{}）：{}", DIM, tools.len(), RESET);
                for t in &tools {
                    println!("  {}", t);
                }
                println!();
            }
            other => {
                println!("{}未知命令 /{}，/help 查看可用命令{}", RED, other, RESET);
            }
        }
        let _ = std::io::stdout().flush();
        Ok(false)
    }
}

/// 提示符（❯ 主题色由 reedline 终端样式接管，形态与 Java LineReader "❯ " 一致）
struct NanookPrompt;

impl reedline::Prompt for NanookPrompt {
    fn render_prompt_left(&self) -> std::borrow::Cow<str> {
        std::borrow::Cow::Borrowed("❯ ")
    }
    fn render_prompt_right(&self) -> std::borrow::Cow<str> {
        std::borrow::Cow::Borrowed("")
    }
    fn render_prompt_indicator(&self, _mode: reedline::PromptEditMode) -> std::borrow::Cow<str> {
        std::borrow::Cow::Borrowed("")
    }
    fn render_prompt_multiline_indicator(&self) -> std::borrow::Cow<str> {
        std::borrow::Cow::Borrowed("  ")
    }
    fn render_prompt_history_search_indicator(
        &self,
        _search: reedline::PromptHistorySearch,
    ) -> std::borrow::Cow<str> {
        std::borrow::Cow::Borrowed("搜索: ")
    }
}

/// flush 工具组（对齐 Java flushToolGroup）：换行结束工具行；仅单工具组补 ⎿ 完成行
fn flush_tool_group(out: &mut TurnOut, group_active: &mut bool, group_sizes: &mut Vec<usize>, tool_output_pending: &mut bool) {
    if !*group_active {
        return;
    }
    out.newline();
    if group_sizes.len() == 1 {
        out.line(&[format!("{}  ⎿ 完成（{} 字）{}", DIM, group_sizes[0], RESET)]);
    }
    group_sizes.clear();
    *group_active = false;
    *tool_output_pending = true;
}

/// 行渲染（流式，打字机；平移旧 emit_line）：工具输出待空行分隔；围栏行弱色并翻转状态；
/// 代码块整行主题色缩进；标题加粗；行内 `code`/**bold**
fn emit_line_live(out: &mut TurnOut, line: &str, in_code_block: &mut bool, tool_output_pending: &mut bool) {
    if *tool_output_pending {
        out.newline();
        *tool_output_pending = false;
    }
    if line.is_empty() {
        out.newline();
        return;
    }
    if line.starts_with("```") {
        *in_code_block = !*in_code_block;
        out.line(&[format!("{}{}{}", DIM, line, RESET)]);
        return;
    }
    let styled = if is_heading(line) {
        format!("{}{}{}", BOLD, line, RESET)
    } else {
        style_inline(line)
    };
    out.typewriter_line(&styled);
}

/// 行渲染（折叠重放用，瞬时无打字机；其余口径同 emit_line_live）
fn emit_line_instant(out: &mut TurnOut, line: &str, in_code_block: &mut bool, tool_output_pending: &mut bool) {
    if *tool_output_pending {
        out.newline();
        *tool_output_pending = false;
    }
    if line.is_empty() {
        out.newline();
        return;
    }
    if line.starts_with("```") {
        *in_code_block = !*in_code_block;
        out.line(&[format!("{}{}{}", DIM, line, RESET)]);
        return;
    }
    let styled = if is_heading(line) {
        format!("{}{}{}", BOLD, line, RESET)
    } else {
        style_inline(line)
    };
    out.line(&[styled]);
}

fn is_heading(line: &str) -> bool {
    match line.strip_prefix('#') {
        Some(rest) => rest.starts_with(' ') || rest.is_empty(),
        None => false,
    }
}

/// 行内样式（对齐 Java styleInline）：`code` → 主题绿，**粗体** → 加粗
fn style_inline(line: &str) -> String {
    let re = regex::Regex::new(r"(`[^`]+`|\*\*[^*]+\*\*)").unwrap();
    let mut out = String::new();
    let mut last = 0usize;
    for c in re.captures_iter(line) {
        let m = c.get(0).unwrap();
        out.push_str(&line[last..m.start()]);
        let tok = m.as_str();
        if tok.starts_with('`') {
            out.push_str(ACCENT);
            out.push_str(&tok[1..tok.len() - 1]);
            out.push_str(RESET);
        } else {
            out.push_str(BOLD);
            out.push_str(&tok[2..tok.len() - 2]);
            out.push_str(RESET);
        }
        last = m.end();
    }
    out.push_str(&line[last..]);
    out
}

/// 思考等待转轮（braille 帧 + 「思考中…」）：独立线程驱动帧动画，事件到达先停线程（≤90ms 内返回）再动光标
struct Spinner {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Spinner {
    fn new() -> Self {
        Spinner { stop: Arc::new(AtomicBool::new(false)), handle: None }
    }

    fn start(&mut self) {
        self.stop_thread();
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Arc::clone(&stop);
        self.handle = Some(std::thread::spawn(move || {
            let mut i = 0usize;
            while !stop.load(Ordering::Relaxed) {
                print!("{}{}{}{} {}思考中…{}", CLEAR_LINE, ACCENT, SPIN_FRAMES[i], RESET, DIM, RESET);
                let _ = std::io::stdout().flush();
                std::thread::sleep(Duration::from_millis(90));
                i = (i + 1) % SPIN_FRAMES.len();
            }
        }));
    }

    fn stop_thread(&mut self) {
        if let Some(h) = self.handle.take() {
            self.stop.store(true, Ordering::Relaxed);
            let _ = h.join();
        }
    }
}

/// 轮事件账本：折叠重放的真值源（思考只记字数，正文不进账本）
enum TurnEv {
    Thought(usize),
    Action(String),
    Observation(usize),
    Error(String),
    AnswerReset,
}

/// 轮输出账本：行式渲染的行/列计数器，供轮末折叠重绘精确回退光标。
/// rows=本轮已占用终端行数；col=游标可见列（同行追加的终端自动换行兜底计数）；
/// on_row=游标所在行是否已计入 rows（false=全新空行边缘）；spinner=转轮打开在当前行上。
struct TurnOut {
    width: usize,
    rows: usize,
    col: usize,
    on_row: bool,
    spinner: bool,
    spin: Spinner,
}

impl TurnOut {
    fn new(width: usize) -> Self {
        TurnOut { width, rows: 0, col: 0, on_row: false, spinner: false, spin: Spinner::new() }
    }

    /// 游标所在行若为全新空行边缘则计入 rows（首写认领）
    fn claim(&mut self) {
        if !self.on_row {
            self.rows += 1;
            self.on_row = true;
        }
    }

    /// 等待动画：必要时软收当前行（工具组行保持逻辑打开，仅视觉断行）后在本行开转轮
    fn spin_arm(&mut self) {
        if self.spinner {
            return;
        }
        if self.col > 0 {
            self.newline();
        }
        self.claim();
        self.spinner = true;
        self.col = 8; // 「⠋ 思考中…」可见宽（1+1+3×2）
        self.spin.start();
    }

    /// 停转轮并清行（该行保留在账本中，由后续输出复用）
    fn spin_halt(&mut self) {
        self.spin.stop_thread();
        if self.spinner {
            print!("{}", CLEAR_LINE);
            self.spinner = false;
            self.col = 0;
            let _ = std::io::stdout().flush();
        }
    }

    /// 换行：全新边缘认领为空行；已计行则原样闭合
    fn newline(&mut self) {
        if self.spinner {
            self.spinner = false;
        }
        if !self.on_row {
            self.rows += 1;
        }
        self.col = 0;
        self.on_row = false;
        println!();
    }

    /// 回车清行（半行撤回）
    fn cr(&mut self) {
        if self.spinner {
            self.spinner = false;
        }
        self.col = 0;
        print!("{}", CLEAR_LINE);
        let _ = std::io::stdout().flush();
    }

    /// 行内可见写（工具名同行追加/续行）：ANSI 零宽跳过，含终端自动换行的行列计数兜底
    fn seg(&mut self, styled: &str) {
        if self.spinner {
            print!("{}", CLEAR_LINE);
            self.spinner = false;
            self.col = 0;
        } else {
            self.claim();
        }
        print!("{}", styled);
        let mut esc = false;
        for c in styled.chars() {
            if esc {
                if c.is_ascii_alphabetic() {
                    esc = false;
                }
                continue;
            }
            if c == '\x1b' {
                esc = true;
                continue;
            }
            let w = char_w(c);
            if w > 0 && self.col + w > self.width {
                self.rows += 1;
                self.col = 0;
            }
            self.col += w;
        }
        let _ = std::io::stdout().flush();
    }

    /// 整逻辑行（调用方折好视觉行数组）；空切片=空行；行尾换行，出参游标在全新行边缘。
    /// 转轮打开时首视觉行复用转轮行（清行改写，不新增账本行）。
    fn line(&mut self, rows: &[String]) {
        if self.col > 0 {
            self.newline();
        }
        if self.spinner {
            print!("{}", CLEAR_LINE);
            self.spinner = false;
            self.col = 0;
        }
        if rows.is_empty() {
            self.newline();
            return;
        }
        for r in rows {
            self.claim();
            print!("{}", r);
            self.newline();
        }
    }

    /// 打字机整行（流式回答；ANSI 序列原子跳过；长行 1ms 否则 3ms，对齐 Java styled.length()>160）
    fn typewriter_line(&mut self, styled: &str) {
        if self.col > 0 {
            self.newline();
        }
        if self.spinner {
            print!("{}", CLEAR_LINE);
            self.spinner = false;
            self.col = 0;
        }
        self.claim();
        let delay = if styled.chars().count() > 160 { 1 } else { 3 };
        let mut chars = styled.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                // 原子输出转义序列
                let mut seq = String::new();
                seq.push(c);
                while let Some(&nc) = chars.peek() {
                    seq.push(nc);
                    chars.next();
                    if nc.is_ascii_alphabetic() {
                        break;
                    }
                }
                print!("{}", seq);
            } else {
                let w = char_w(c);
                if w > 0 && self.col + w > self.width {
                    self.rows += 1;
                    self.col = 0;
                }
                self.col += w;
                print!("{}", c);
                std::thread::sleep(Duration::from_millis(delay));
            }
        }
        self.newline();
        let _ = std::io::stdout().flush();
    }

    /// 思考正文展开：`:: ` 前缀 + 悬挂缩进折行，弱色（与 Web/Java :: 思考行同语言）
    fn thought(&mut self, text: &str) {
        let budget = self.width.saturating_sub(3).max(12);
        let mut rows: Vec<String> = Vec::new();
        for raw in text.replace('\r', "").split('\n') {
            for chunk in wrap_vis(raw, budget) {
                if rows.is_empty() {
                    rows.push(format!(":: {}", chunk));
                } else {
                    rows.push(format!("   {}", chunk));
                }
            }
        }
        if rows.is_empty() {
            return;
        }
        let styled: Vec<String> = rows.iter().map(|r| format!("{}{}{}", DIM, r, RESET)).collect();
        self.line(&styled);
    }
}

/// 轮末折叠重绘：光标回退至本轮块顶并清屏至末，重放折叠形态（思考正文 → 单行字数，工具行/回答瞬时重放）。
/// 块顶滚出视口（超长轮次）或光标位置不可得时保留展开态不重绘（滚回区无法触达，避免重影）。
fn collapse_turn(out: &mut TurnOut, events: &[TurnEv], answer: &str) {
    if out.rows == 0 {
        return;
    }
    let Ok((_, cur_row)) = crossterm::cursor::position() else {
        return;
    };
    if (cur_row as usize) + 1 < out.rows {
        return; // 块顶已滚出视口
    }
    print!("\x1b[{}F\r{}", out.rows, CLEAR_TO_END);
    let _ = std::io::stdout().flush();

    // 重放（瞬时输出；行计数无需回传，走全新账本仅为复用折行/换行原语）
    let mut rp = TurnOut::new(out.width);
    rp.newline(); // 轮前空行
    let mut group_active = false;
    let mut group_sizes: Vec<usize> = Vec::new();
    let mut tpen = false;
    let mut icb = false;
    for ev in events {
        match ev {
            TurnEv::Thought(n) => {
                if group_active {
                    flush_tool_group(&mut rp, &mut group_active, &mut group_sizes, &mut tpen);
                }
                rp.line(&[format!("{}:: 思考（{} 字）{}", DIM, n, RESET)]);
                tpen = true;
            }
            TurnEv::Action(name) => {
                if group_active {
                    rp.seg(&format!("{} → {}{}{}", DIM, RESET, BOLD, name));
                } else {
                    if tpen {
                        rp.newline();
                        tpen = false;
                    }
                    rp.seg(&format!("{}{}{}", BOLD, name, RESET));
                    group_active = true;
                    group_sizes.clear();
                }
            }
            TurnEv::Observation(n) => {
                if group_active {
                    group_sizes.push(*n);
                } else {
                    rp.line(&[format!("{}  ⎿ 完成（{} 字）{}", DIM, n, RESET)]);
                    tpen = true;
                }
            }
            TurnEv::Error(msg) => {
                flush_tool_group(&mut rp, &mut group_active, &mut group_sizes, &mut tpen);
                if tpen {
                    rp.newline();
                    tpen = false;
                }
                rp.line(&[format!("{}[错误] {}{}", RED, msg, RESET)]);
                tpen = true;
            }
            TurnEv::AnswerReset => {
                flush_tool_group(&mut rp, &mut group_active, &mut group_sizes, &mut tpen);
                tpen = false;
                icb = false;
                rp.newline();
            }
        }
    }
    flush_tool_group(&mut rp, &mut group_active, &mut group_sizes, &mut tpen);
    if !answer.is_empty() {
        for line in answer.split('\n') {
            emit_line_instant(&mut rp, line, &mut icb, &mut tpen);
        }
    }
    rp.newline();
    rp.newline();
}

/// 思考正文提取（对齐 Web extractThought / cli extract_thought：content 为 {"thought": "..."} JSON，非 JSON 原样返回）
fn thought_text(content: &str) -> String {
    if content.is_empty() {
        return String::new();
    }
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(content) {
        if let Some(t) = v["thought"].as_str() {
            return t.to_string();
        }
    }
    content.trim().to_string()
}

/// 字符可见宽（CJK/全角=2；控制/零宽=0）
fn char_w(c: char) -> usize {
    unicode_width::UnicodeWidthChar::width(c).unwrap_or(0)
}

/// 按显示宽度贪心折行（无 ANSI 输入，调用方自行上色；空文本返回单个空块）
fn wrap_vis(text: &str, width: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut w = 0usize;
    for c in text.chars() {
        let cw = char_w(c);
        if w + cw > width && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
            w = 0;
        }
        cur.push(c);
        w += cw;
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

#[allow(dead_code)]
fn _unused() {
    let _ = base64::engine::general_purpose::STANDARD.encode("x");
}
