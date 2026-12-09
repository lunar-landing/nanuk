//! 桌面壳（对应 Java qualia-code-desktop 的 DesktopLauncher/MainWindow/BrowserPanel）：
//! 单实例锁 → 随机空闲端口 → 进程内嵌 pharos server → WebView 加载 127.0.0.1:port；
//! 非本地链接转系统浏览器；服务不可达降级系统浏览器；窗口关闭即退出（serve 同进程内联）。

use tauri::{Theme, WebviewUrl};

/// 单实例文件锁（~/.pharos/desktop.lock，对齐 Java DesktopLauncher）
fn acquire_single_instance() -> Result<std::fs::File, String> {
    let lock_path = pharos::config::global_config_dir().join("desktop.lock");
    std::fs::create_dir_all(pharos::config::global_config_dir()).map_err(|e| e.to_string())?;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|e| e.to_string())?;
    f.try_lock()
        .map_err(|e| format!("Pharos 已在运行（desktop.lock 占用）：{:?}", e))?;
    Ok(f)
}

/// 随机空闲端口（对齐 pickFreePort）
fn pick_free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(19090)
}

fn is_local_url(s: &str) -> bool {
    s.starts_with("http://127.0.0.1") || s.starts_with("http://localhost")
}

pub fn run() {
    let _lock = match acquire_single_instance() {
        Ok(g) => g,
        Err(msg) => {
            eprintln!("{}", msg);
            return;
        }
    };

    let port = pick_free_port();
    let workspace = pharos::config::latest_valid();

    // 独立线程跑内嵌 server（自带 tokio 运行时）
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        rt.block_on(async move {
            if let Err(e) = pharos::server::start(workspace, port).await {
                eprintln!("内嵌 serve 启动失败: {}", e);
                std::process::exit(1);
            }
        });
    });

    let base = format!("http://127.0.0.1:{}", port);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![set_shell_theme])
        .setup(move |app| {
            // 轮询服务就绪（最多 30s，对齐 waitForReady）；失败降级系统浏览器
            let probe_base = base.clone();
            for _ in 0..60 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if std::net::TcpStream::connect(format!("127.0.0.1:{}", port)).is_ok() {
                    break;
                }
            }
            if !std::net::TcpStream::connect(format!("127.0.0.1:{}", port)).is_ok() {
                let _ = std::process::Command::new("cmd").args(["/c", "start", &probe_base]).spawn();
                std::process::exit(0);
            }

            // 主窗口：直接以本地服务 URL 打开（对齐 MainWindow 加载 baseUrl）
            // 主题/底色与 ui 深色默认对齐：--bg-app #080a10；标题栏经 Theme::Dark 走 DWM 深色，
            // 恢复旧契约「侧栏/工作区面板与外壳标题栏三方同色」，并消除 WebView 白闪
            let url: tauri::Url = base.parse().expect("服务地址解析失败");
            let win = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(url))
                .title("Pharos")
                .theme(Some(Theme::Dark))
                .background_color(tauri::window::Color(8, 10, 16, 255))
                .inner_size(1280.0, 800.0)
                .min_inner_size(640.0, 480.0)
                .on_navigation(move |nav_url| {
                    // 外链拦截：非本服务 URL 转系统浏览器（对齐 BrowserPanel LocationListener）
                    let s = nav_url.as_str();
                    if is_local_url(s) {
                        true
                    } else {
                        let _ = std::process::Command::new("cmd").args(["/c", "start", "", s]).spawn();
                        false
                    }
                })
                .build()?;
            // 启动外壳按夜间染（存储的日间偏好会在页面 initTheme 时经 set_shell_theme 推回来）
            apply_shell_theme(&win, false);
            let _ = win.set_focus();
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Pharos 桌面启动失败");
}

/// ui 切换主题时同步外壳：DWM 深浅模式 + WebView 底色 + Win11 标题栏染色
/// （日间标题栏 #f3f5f8 / 夜间 #12151c = ui 侧栏纵向渐变的顶色，
/// 维持「侧栏/工作区面板与外壳标题栏三方同顶色」契约——壳与侧栏在顶部无缝合龙）
#[tauri::command]
fn set_shell_theme(window: tauri::WebviewWindow, light: bool) {
    apply_shell_theme(&window, light);
}

fn apply_shell_theme(win: &tauri::WebviewWindow, light: bool) {
    let _ = win.set_theme(Some(if light { Theme::Light } else { Theme::Dark }));
    // WebView 底色跟随（夜间 #080a10 / 日间纯白），避免切主题/缩放窗口时露出错色边缘
    let (r, g, b) = if light { (255u8, 255, 255) } else { (8, 10, 16) };
    let _ = win.set_background_color(Some(tauri::window::Color(r, g, b, 255)));
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(h) = win.window_handle() {
            if let RawWindowHandle::Win32(h32) = h.as_raw() {
                let rgb = if light { (0xf3, 0xf5, 0xf8) } else { (0x12, 0x15, 0x1c) };
                set_caption_color(h32.hwnd.get(), rgb);
            }
        }
    }
}

/// DWM 标题栏染色（COLORREF = 0x00BBGGRR）
#[cfg(windows)]
fn set_caption_color(hwnd: isize, rgb: (u8, u8, u8)) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    const DWMWA_CAPTION_COLOR: u32 = 35;
    let mut color: u32 = (rgb.2 as u32) << 16 | (rgb.1 as u32) << 8 | rgb.0 as u32;
    unsafe {
        DwmSetWindowAttribute(hwnd as HWND, DWMWA_CAPTION_COLOR, &color as *const u32 as *const core::ffi::c_void, 4);
    }
}
