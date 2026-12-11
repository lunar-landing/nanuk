//! bash 工具冒烟：Unix 语法必须在工作区内真实可用。
//! 背景（2026-12-10「空工作区」误判实录）：Windows 分支曾用 PowerShell5.1 跑
//! `ls -la && find …`——&& 是解析错误、stderr 又被整体丢弃，模型据此误判工作区为空。

use nanook::tools::build_file_tools;

#[tokio::test]
async fn bash_runs_unix_syntax_in_workspace() {
    let dir = std::env::temp_dir().join(format!("nanook_bash_smoke_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("hello.txt"), "hi").unwrap();

    let tools = build_file_tools(&dir);
    let tool = tools.iter().find(|t| t.name() == "bash").expect("bash 工具应注册");
    let args = serde_json::json!({ "command": "ls && cat hello.txt && echo DONE" });
    let out = tool.execute(args.as_object().unwrap()).await;

    assert!(out.contains("hello.txt"), "应列出文件，实际输出：{}", out);
    assert!(out.contains("DONE"), "&& 链应全部执行，实际输出：{}", out);
    assert!(!out.contains("退出码"), "不应失败，实际输出：{}", out);

    let _ = std::fs::remove_dir_all(&dir);
}
