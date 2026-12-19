fn main() {
    // 品牌图标/源图变更必须触发 build.rs 重跑：否则 Windows 资源(.res)里的旧 icon
    // 不会被重嵌（tauri-build 默认不监听 icons/*.ico，任务栏/标题栏图标停留在初版）
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/bear-source.png");
    println!("cargo:rerun-if-changed=icons/build.js");
    // ui 服务页属远程来源（http://127.0.0.1:*），调 app 自定义命令须过 ACL：
    // 在此登记命令名，tauri-build 自动生成 allow-<command>/deny-<command> 权限，
    // capability（capabilities/remote-ui.json）里引用 allow-set-shell-theme 即可放行。
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&["set_shell_theme", "notify_task_complete", "notify_diag", "pet_hit_rects"]),
        ),
    )
    .expect("tauri build failed");
}
