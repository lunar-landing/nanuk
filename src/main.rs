//! 入口 bin（对应 Java CodeAgentCli）：默认 serve / --tui / --cli / 子命令 serve|init。
//! TUI/CLI 经 ServeManager.ensureServe 拉起常驻服务后走 HTTP/SSE。

use clap::{Parser, Subcommand};
use std::path::PathBuf;

use nanuk::config;
use nanuk::serve_client::{ServeClient, ServeManager};

#[derive(Parser)]
#[command(name = "nanuk", version = nanuk::VERSION, about = "Nanuk - AI 编码助手（本地开发智能助手）")]
struct Cli {
    /// 工作区路径（CLI 模式默认当前目录，serve 模式默认复用最近打开的工作区）
    #[arg(short, long)]
    workspace: Option<PathBuf>,

    /// 服务端口（默认 9090）
    #[arg(short, long, default_value_t = 9090)]
    port: u16,

    /// 使用 CLI 交互模式（默认 serve 模式）
    #[arg(long)]
    cli: bool,

    /// 使用 TUI 终端交互模式（默认 serve 模式）
    #[arg(long)]
    tui: bool,

    /// serve 开放局域网访问（默认仅绑定 127.0.0.1 本机回环）
    #[arg(long)]
    lan: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// 启动 serve 常驻服务（REST/SSE API + 页面 + 定时任务调度；web 为兼容别名）
    Serve {
        /// 工作区路径（默认复用最近打开的工作区，无则在页面中选择）
        #[arg(short, long)]
        workspace: Option<PathBuf>,
        /// 服务端口（默认 9090）
        #[arg(short, long, default_value_t = 9090)]
        port: u16,
        /// 开放局域网访问（默认仅绑定 127.0.0.1 本机回环）
        #[arg(long)]
        lan: bool,
    },
    /// 初始化配置（交互式向导：选择模型厂商 + API Key）
    Init,
    /// 启动桌面形态说明（桌面壳为独立安装包：见 nanuk-desktop）
    Desktop,
}

fn main() {
    // 强制 UTF-8 输出（对齐 Java CLI/TUI 强制 UTF-8，规避中文 Windows GBK 乱码）
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Serve { workspace, port, lan }) => {
            let ws = workspace.or_else(config::latest_valid);
            run_serve(ws, port, lan);
        }
        Some(Command::Init) => {
            run_init();
        }
        Some(Command::Desktop) => {
            println!("桌面形态由 nanuk-desktop 安装包承载（Tauri 壳内嵌本程序 serve）。");
            println!("命令行当前形态：serve / --tui / --cli。");
        }
        None => {
            if cli.tui {
                let ws = cli.workspace.clone().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
                run_tui(&ws, cli.port);
            } else if cli.cli {
                let ws = cli.workspace.clone().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
                run_cli_repl(&ws, cli.port);
            } else {
                let ws = cli.workspace.or_else(config::latest_valid);
                run_serve(ws, cli.port, cli.lan);
            }
        }
    }
}

fn run_serve(workspace: Option<PathBuf>, port: u16, bind_lan: bool) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("构建 tokio 运行时失败");
    rt.block_on(async move {
        if let Err(e) = nanuk::server::start(workspace, port, bind_lan).await {
            eprintln!("启动 serve 服务失败: {}", e);
            std::process::exit(1);
        }
    });
}

fn run_tui(workspace: &std::path::Path, port: u16) {
    if let Err(e) = ServeManager::ensure_serve(workspace, port) {
        eprintln!("错误: {}", e);
        std::process::exit(1);
    }
    let serve = ServeClient::new(format!("http://localhost:{}", port));
    if let Err(e) = nanuk::tui::TuiApp::new(workspace.to_path_buf(), serve).run() {
        eprintln!("错误: {}", e);
        std::process::exit(1);
    }
}

fn run_cli_repl(workspace: &std::path::Path, port: u16) {
    if let Err(e) = ServeManager::ensure_serve(workspace, port) {
        eprintln!("错误: {}", e);
        std::process::exit(1);
    }
    let serve = ServeClient::new(format!("http://localhost:{}", port));
    if let Err(e) = nanuk::cli::run_repl(workspace.to_path_buf(), serve) {
        eprintln!("错误: {}", e);
        std::process::exit(1);
    }
}

/// init 向导（对齐 InitCommand：11 预设厂商 + 自定义）
fn run_init() {
    use std::io::Write;
    println!("Nanuk 初始化配置向导");
    println!();
    println!("选择模型厂商：");
    println!("  1. dashscope（通义千问）");
    println!("  2. openai");
    println!("  3. deepseek");
    println!("  4. zhipu（智谱）");
    println!("  5. claude");
    println!("  6. moonshot（Kimi）");
    println!("  7. volcengine（火山方舟·豆包）");
    println!("  8. siliconflow（硅基流动）");
    println!("  9. gemini（Google，OpenAI 兼容端点）");
    println!("  10. openrouter");
    println!("  11. ollama（本地）");
    println!("  12. 自定义");
    print!("请输入序号 [1-12]: ");
    let _ = std::io::stdout().flush();
    let mut choice = String::new();
    let _ = std::io::stdin().read_line(&mut choice);
    let (provider, default_model, default_base) = match choice.trim() {
        "1" => ("dashscope", "qwen-plus", ""),
        "2" => ("openai", "gpt-4o", "https://api.openai.com/v1"),
        "3" => ("deepseek", "deepseek-chat", "https://api.deepseek.com/v1"),
        "4" => ("zhipu", "glm-4.6", "https://open.bigmodel.cn/api/paas/v4"),
        "5" => ("claude", "claude-sonnet-4", ""),
        "6" => ("moonshot", "kimi-k3.1-pro", "https://api.moonshot.cn/v1"),
        "7" => ("volcengine", "doubao-seed-2-1-pro-260915", "https://ark.cn-beijing.volces.com/api/v3"),
        "8" => ("siliconflow", "deepseek-ai/DeepSeek-V3.2", "https://api.siliconflow.cn/v1"),
        "9" => ("gemini", "gemini-4-argon", "https://generativelanguage.googleapis.com/v1beta/openai"),
        "10" => ("openrouter", "openai/gpt-6-luna", "https://openrouter.ai/api/v1"),
        "11" => ("ollama", "qwen3", "http://localhost:11434/v1"),
        _ => ("openai", "", ""),
    };
    print!("请输入 API Key: ");
    let _ = std::io::stdout().flush();
    let mut api_key = String::new();
    let _ = std::io::stdin().read_line(&mut api_key);
    let api_key = api_key.trim().to_string();
    if api_key.is_empty() {
        eprintln!("API Key 不能为空");
        std::process::exit(1);
    }
    print!("请输入模型名 [{}]: ", default_model);
    let _ = std::io::stdout().flush();
    let mut model = String::new();
    let _ = std::io::stdin().read_line(&mut model);
    let model = if model.trim().is_empty() { default_model.to_string() } else { model.trim().to_string() };

    let display = format!("{}-{}", provider, &model[..model.chars().count().min(12)]);
    let cfg = config::build_init_config(provider, &api_key, &model, default_base, &display);
    match cfg.save() {
        Ok(_) => {
            println!();
            println!("配置已写入 {}", config::global_config_file().display());
            println!("运行 nanuk（默认 serve 模式）开始使用。");
        }
        Err(e) => {
            eprintln!("写入配置失败: {}", e);
            std::process::exit(1);
        }
    }
}
