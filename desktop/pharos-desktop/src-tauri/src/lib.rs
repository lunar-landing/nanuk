//! 桌面壳（对应 Java qualia-code-desktop 的 DesktopLauncher/MainWindow/BrowserPanel）：
//! 单实例锁 → 随机空闲端口 → 进程内嵌 nanuk server → WebView 加载 127.0.0.1:port；
//! 非本地链接转系统浏览器；服务不可达降级系统浏览器；窗口关闭即退出（serve 同进程内联）。

use std::sync::OnceLock;
use tauri::{Theme, WebviewUrl};

// 宠物 WebView 在内容底部预留透明区域，让右键菜单可以从右击点向下展开。
// pet.html 使用同一数值，窗口初始尺寸和默认落位也必须包含这段空间。
const PET_MENU_BOTTOM_SPACE: f64 = 160.0;
const PET_CONTENT_BASE_HEIGHT: f64 = 200.0;

/// 全局 AppHandle（第二实例唤醒线程用：setup 后置入）
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

/// 第二实例唤醒信号（命名事件）：窗口最小化进托盘后任务栏无入口，
/// 用户再点 exe 应把已运行实例的窗口唤回，而不是静默退出
#[cfg(windows)]
const SHOW_EVENT_NAME: &str = "Local\\dev.lunarlanding.nanuk.show";

/// 单实例文件锁（~/.nanuk/desktop.lock，对齐 Java DesktopLauncher）
fn acquire_single_instance() -> Result<std::fs::File, String> {
    let lock_path = nanuk::config::global_config_dir().join("desktop.lock");
    std::fs::create_dir_all(nanuk::config::global_config_dir()).map_err(|e| e.to_string())?;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|e| e.to_string())?;
    f.try_lock()
        .map_err(|e| format!("Nanuk 已在运行（desktop.lock 占用）：{:?}", e))?;
    Ok(f)
}

/// 端口策略：优先固定 7520，被占（上次实例未退净等）退回随机。
/// localStorage 按「源」隔离——随机端口 = 每次启动换源 = 个性化设置（主题/视图/语言/通知偏好）丢失，
/// 故内嵌 serve 必须尽量钉在同源端口上（2026-12-11 设置丢失根因）
fn pick_free_port() -> u16 {
    const PREFERRED: u16 = 7520;
    if std::net::TcpListener::bind(("127.0.0.1", PREFERRED)).is_ok() {
        return PREFERRED;
    }
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(PREFERRED)
}

fn is_local_url(s: &str) -> bool {
    s.starts_with("http://127.0.0.1") || s.starts_with("http://localhost")
}

/// 拉系统浏览器（外链拦截 + 服务不可达降级）：CREATE_NO_WINDOW 压掉 cmd 闪窗，
/// 「start ""  <url>」安全形式防 URL 被当窗口标题吃掉
#[cfg(windows)]
fn open_in_browser(url: &str) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("cmd")
        .args(["/c", "start", "", url])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn();
}

#[cfg(not(windows))]
fn open_in_browser(url: &str) {
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

pub fn run() {
    let _lock = match acquire_single_instance() {
        Ok(g) => g,
        Err(msg) => {
            // 已有实例在跑（可能正藏在托盘）：唤醒它显示窗口，本次启动退出
            #[cfg(windows)]
            signal_show_event();
            eprintln!("{}", msg);
            return;
        }
    };

    let port = pick_free_port();
    let workspace = nanuk::config::latest_valid();

    // 独立线程跑内嵌 server（自带 tokio 运行时）
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");
        rt.block_on(async move {
            // 桌面为本地应用:内嵌 serve 仅绑定 127.0.0.1(安全三件套;窗口即从 localhost 加载)
            if let Err(e) = nanuk::server::start(workspace, port, false).await {
                eprintln!("内嵌 serve 启动失败: {}", e);
                std::process::exit(1);
            }
        });
    });

    let base = format!("http://127.0.0.1:{}", port);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![set_shell_theme, notify_task_complete, notify_diag, update_check, update_install, pet_cmd, pet_hit_rects])
        .setup(move |app| {
            // 未打包 exe 弹 Windows Toast 的身份登记（HKCU AUMID + DisplayName/IconUri），幂等
            #[cfg(windows)]
            ensure_toast_identity();
            // 轮询服务就绪（最多 30s，对齐 waitForReady）；失败降级系统浏览器
            let probe_base = base.clone();
            for _ in 0..60 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if std::net::TcpStream::connect(format!("127.0.0.1:{}", port)).is_ok() {
                    break;
                }
            }
            if !std::net::TcpStream::connect(format!("127.0.0.1:{}", port)).is_ok() {
                open_in_browser(&probe_base);
                std::process::exit(0);
            }

            // 主窗口：直接以本地服务 URL 打开（对齐 MainWindow 加载 baseUrl）
            // 主题/底色与 ui 深色默认对齐：--bg-app #1b1b1c；标题栏经 Theme::Dark 走 DWM 深色，
            // 恢复旧契约「侧栏/工作区面板与外壳标题栏三方同色」，并消除 WebView 白闪
            // 主窗 URL 同样带时间戳：index.html 本身无哈希，靠它杜绝「改了前端桌面还是旧 UI」
            let cache_bust_main = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let url: tauri::Url = format!("{}?v={}", base, cache_bust_main).parse().expect("服务地址解析失败");
            let win = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(url))
                .title("Nanuk")
                .theme(Some(Theme::Dark))
                .background_color(tauri::window::Color(27, 27, 28, 255))
                .inner_size(1280.0, 800.0)
                .min_inner_size(640.0, 480.0)
                .on_navigation(move |nav_url| {
                    // 外链拦截：非本服务 URL 转系统浏览器（对齐 BrowserPanel LocationListener）
                    let s = nav_url.as_str();
                    if is_local_url(s) {
                        true
                    } else {
                        open_in_browser(s);
                        false
                    }
                })
                .build()?;
            // 启动外壳按夜间染（存储的日间偏好会在页面 initTheme 时经 set_shell_theme 推回来）
            apply_shell_theme(&win, false, false, None, None);
            let _ = win.set_focus();

            // 托盘：Nanuk 图标；左键单击恢复窗口，右键菜单「打开 / 退出」
            let open_item = tauri::menu::MenuItem::with_id(app, "open", "打开 Nanuk", true, None::<&str>)?;
            let quit_item = tauri::menu::MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let tray_menu = tauri::menu::Menu::with_items(app, &[&open_item, &quit_item])?;
            let _tray = tauri::tray::TrayIconBuilder::new()
                .icon(tauri::include_image!("icons/nanuk-256.png"))
                .tooltip("Nanuk")
                .menu(&tray_menu)
                .menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        button_state: tauri::tray::MouseButtonState::Up,
                        ..
                    } = event
                    {
                        restore_main_window(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => restore_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            // 最小化 → 隐藏进托盘：任务栏不留窗口（托盘图标 / 通知点击 / 再点 exe 均可唤回）
            let hide_win = win.clone();
            win.on_window_event(move |event| {
                if let tauri::WindowEvent::Resized(_) = event {
                    if hide_win.is_minimized().unwrap_or(false) {
                        let _ = hide_win.hide();
                    }
                }
            });

            // 桌面宠物：透明置顶无边框小窗（可拖动，多气泡任务卡；位置记忆 ~/.nanuk/pet-pos.json）
            // URL 带启动时间戳：任何按 URL 键控的缓存（WebView2 磁盘缓存/代理）都不可能命中旧页
            let cache_bust = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let pet_url: tauri::Url = format!("{}/pet.html?v={}", base, cache_bust).parse().expect("pet 地址解析失败");
            let pet_win = tauri::WebviewWindowBuilder::new(app, "pet", tauri::WebviewUrl::External(pet_url))
                .title("Nanuk Pet")
                .transparent(true)
                .decorations(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .shadow(false)
                .focused(false)
                .inner_size(360.0, PET_CONTENT_BASE_HEIGHT + PET_MENU_BOTTOM_SPACE)
                .build()?;
            apply_pet_config(&pet_win);
            restore_pet_position(app.handle(), &pet_win);
            // 启动即穿透：页面加载期空窗不挡背景点击；前端上报矩形后轮询线程按需翻回拦截
            let _ = pet_win.set_ignore_cursor_events(true);
            spawn_pet_clickthrough_thread(pet_win.clone());
            {
                let pw = pet_win.clone();
                let last_save = std::cell::Cell::new(std::time::Instant::now() - std::time::Duration::from_secs(2));
                pet_win.on_window_event(move |event| {
                    // 拖动结束/移动后记忆位置（防抖 1s：拖动中高频 Moved 不落盘）
                    if let tauri::WindowEvent::Moved(_) = event {
                        if last_save.get().elapsed() >= std::time::Duration::from_secs(1) {
                            last_save.set(std::time::Instant::now());
                            save_pet_position(&pw);
                        }
                    }
                });
            }

            // 第二实例唤醒监听（命名事件置位 → 显示主窗口）
            let _ = APP.set(app.handle().clone());
            spawn_show_event_thread();

            // 启动后台检查更新：等页面加载稳了（3s）再查 Gitee 更新清单，
            // 命中新版本推 nanuk-update-available 事件，由 ui 弹提示（失败静默，不打扰启动）
            let upd_app = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if let Some(info) = run_update_check(&upd_app) {
                    use tauri::Emitter;
                    let _ = upd_app.emit("nanuk-update-available", info);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Nanuk 桌面启动失败");
}

/// 检查更新（同步封装）：命中新版本返回元信息供事件推送；网络失败/端点不可达一律静默 None
fn run_update_check(app: &tauri::AppHandle) -> Option<serde_json::Value> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().ok()?;
    let update = tauri::async_runtime::block_on(updater.check()).ok()??;
    Some(serde_json::json!({
        "version": update.version,
        "notes": update.body.unwrap_or_default(),
        "currentVersion": update.current_version,
    }))
}

/// 设置→关于「检查更新」：命中返回 {version, notes, currentVersion}，无更新返回 null
#[tauri::command]
async fn update_check(app: tauri::AppHandle) -> Result<Option<serde_json::Value>, String> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| format!("更新组件不可用：{e}"))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("检查更新失败：{e}"))?;
    Ok(update.map(|u| {
        serde_json::json!({
            "version": u.version,
            "notes": u.body.unwrap_or_default(),
            "currentVersion": u.current_version,
        })
    }))
}

/// 下载并安装更新：NSIS 安装包静默升级（ed25519 验签由插件执行），
/// 进度经 nanuk-update-progress 事件推给 ui；完成后拉起新版本并退出旧进程
#[tauri::command]
async fn update_install(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| format!("更新组件不可用：{e}"))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("检查更新失败：{e}"))?
        .ok_or_else(|| "当前已是最新版本".to_string())?;
    let progress_app = app.clone();
    // on_chunk 回调给的是每段增量，这里累加成累计字节数再推事件（ui 直接算百分比）
    let downloaded = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let d2 = downloaded.clone();
    update
        .download_and_install(
            move |chunk, total| {
                use tauri::Emitter;
                let cur = d2.fetch_add(chunk as u64, std::sync::atomic::Ordering::Relaxed) + chunk as u64;
                let _ = progress_app.emit(
                    "nanuk-update-progress",
                    serde_json::json!({ "downloaded": cur, "total": total }),
                );
            },
            || {},
        )
        .await
        .map_err(|e| format!("安装更新失败：{e}"))?;
    app.restart();
    Ok(())
}

/// ui 切换主题时同步外壳：DWM 深浅模式 + WebView 底色 + Win11 标题栏染色
/// （日间标题栏 #f3f5f8 / 夜间 #12151c = ui 侧栏纵向渐变的顶色，
/// 维持「侧栏/工作区面板与外壳标题栏三方同顶色」契约——壳与侧栏在顶部无缝合龙）
#[tauri::command]
fn set_shell_theme(
    window: tauri::WebviewWindow,
    light: bool,
    ink_paper: Option<bool>,
    window_color: Option<String>,
    caption_color: Option<String>,
) {
    apply_shell_theme(
        &window,
        light,
        ink_paper.unwrap_or(false),
        window_color.as_deref(),
        caption_color.as_deref(),
    );
}

/// 任务完成系统通知（Windows Toast）：前端在窗口不可见时检测到定时任务新完成轮次后调用。
/// AUMID 已在启动时登记（ensure_toast_identity），通知左上角显示「Nanuk」+ 品牌图标。
/// 注意：不可加按钮/激活声明——unpackaged 应用无开始菜单快捷方式时，
/// 带 foreground 激活的 Toast 会被 Windows 整条静默拒收（实测对照确认）。
#[tauri::command]
fn notify_task_complete(
    app: tauri::AppHandle,
    title: String,
    body: String,
    session_id: Option<String>,
    stay: Option<String>,
    button_label: Option<String>,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        // 无条件提醒（用户拍板 12-11：不最小化/被遮盖/甚至正看着界面时，完成都要弹）。
        // 历史：曾按 is_visible/is_focused 静默「正在看」的场景，但用户发消息后窗口常驻焦点、
        // 人已走开——焦点≠在看，判不出现实，两轮放宽后干脆全弹（Toast 不抢焦点，代价可接受）。
        // stay = 设置页「通知·驻留时长」：short(默认约5秒) / long(约25秒) / sticky(常驻到手动关闭)
        show_task_toast(&app, &title, &body, session_id, stay, button_label)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, title, body, session_id, stay, button_label);
        Ok(())
    }
}

/// 诊断：平台对本 AUMID 的 Toast 裁决值 + 消失回执流水（TimedOut=横幅展示过）
#[tauri::command]
fn notify_diag() -> Result<String, String> {
    #[cfg(windows)]
    {
        use windows::core::HSTRING;
        use windows::UI::Notifications::{ToastNotificationManager, NotificationSetting};
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(NOTIFY_AUMID))
            .map_err(|e| e.to_string())?;
        let setting: NotificationSetting = notifier.Setting().map_err(|e| e.to_string())?;
        let events = TOAST_EVENTS.lock().map(|v| v.join(" | ")).unwrap_or_default();
        Ok(format!("{setting:?} | events: [{events}]"))
    }
    #[cfg(not(windows))]
    {
        Ok("n/a".into())
    }
}

/// 桌面通知 AUMID（与 tauri.conf.json identifier 一致）
#[cfg(windows)]
const NOTIFY_AUMID: &str = "dev.lunarlanding.nanuk";

/// Toast 消失回执（诊断）：TimedOut=横幅展示过且到时自动消失；无记录=横幅从未展示
#[cfg(windows)]
static TOAST_EVENTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

#[cfg(windows)]
fn toast_event(ts: u64, label: &str) {
    if let Ok(mut v) = TOAST_EVENTS.lock() {
        v.push(format!("{ts} {label}"));
        if v.len() > 10 {
            let drop = v.len() - 10;
            v.drain(0..drop);
        }
    }
}

#[cfg(windows)]
fn show_task_toast(
    app: &tauri::AppHandle,
    title: &str,
    body: &str,
    session_id: Option<String>,
    stay: Option<String>,
    button_label: Option<String>,
) -> Result<(), String> {
    use tauri::Emitter;
    use tauri_winrt_notification::{Duration, IconCrop, Scenario, Toast};

    let restore_app = app.clone();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // 驻留档位：long=加长（约25秒）；sticky=scenario reminder（横幅不自动消失，到手动关闭）。
    // reminder 无按钮时 Windows 按普通短驻留处理（实测 TimedOut）——常驻必须配 action 按钮，
    // 点「关闭」仅收掉通知（action=dismiss 走 on_activated 短路，不拉窗不跳会话）
    let sticky = stay.as_deref() == Some("sticky");
    let toast = {
        let base = Toast::new(NOTIFY_AUMID)
            .title(title)
            .text1(body)
            // 方形裁切：品牌图 PNG 自带圆角（20% 圆角方形），圆形裁切会把它削成圆——用户点名要方圆角
            .icon(&notify_icon_path(), IconCrop::Square, "Nanuk");
        let base = match stay.as_deref() {
            Some("long") => base.duration(Duration::Long),
            Some("sticky") => {
                let close = button_label.as_deref().unwrap_or("关闭");
                base.scenario(Scenario::Reminder).add_button(close, "dismiss")
            }
            _ => base,
        };
        base
    }
    .on_activated(move |action| {
        // 点「关闭」按钮（action=dismiss）：只收掉通知；正文/其他激活才拉窗跳会话
        if sticky && action.as_deref() == Some("dismiss") {
            return Ok(());
        }
        restore_main_window(&restore_app);
        if let Some(sid) = &session_id {
            let _ = restore_app.emit("nanuk-notify-open", Some(sid.clone()));
        }
        Ok(())
    })
    .on_dismissed(move |reason| {
        // 消失回执：TimedOut=横幅展示过且到时消失；UserCanceled=用户点掉；无回调=从未展示
        let label = match reason {
            Some(r) => format!("{r:?}"),
            None => "None".into(),
        };
        toast_event(ts, &format!("dismissed {label}"));
        Ok(())
    });
    toast.show().map_err(|e| e.to_string())?;
    toast_event(ts, "show() ok");
    Ok(())
}

/// 宠物拖拽抓取偏移（cursor − 窗口左上，物理像素）：grab 时记、move 时用、release 清
static PET_GRAB: OnceLock<std::sync::Mutex<Option<(i32, i32)>>> = OnceLock::new();

fn pet_grab() -> &'static std::sync::Mutex<Option<(i32, i32)>> {
    PET_GRAB.get_or_init(|| std::sync::Mutex::new(None))
}

/// 宠物窗命中矩形表（窗口局部逻辑坐标 [x, y, w, h]）：pet.html 上报实际有内容的区域
/// （宠物形象/各任务卡/右键菜单）。轮询线程只在光标命中这些矩形时拦截鼠标，
/// 其余透明区域 set_ignore_cursor_events 放行点击——窗口尺寸不再遮挡背景。
/// 空表 = 整窗拦截（旧页/上报缺失时回退现状，不丢功能）。
static PET_HIT: OnceLock<std::sync::Mutex<Vec<[f64; 4]>>> = OnceLock::new();

fn pet_hit() -> &'static std::sync::Mutex<Vec<[f64; 4]>> {
    PET_HIT.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// pet.html 布局变化后上报命中矩形（CSS px，窗口左上为原点）
#[tauri::command]
fn pet_hit_rects(rects: Vec<[f64; 4]>) {
    *pet_hit().lock().unwrap() = rects;
}

/// 宠物窗点击穿透轮询（50ms）：光标在窗内且命中矩形表 → 拦截；否则放行。
/// 拖拽进行中强制拦截（move 指令靠 webview mousemove 驱动，穿透会拖丢）。
fn spawn_pet_clickthrough_thread(pet: tauri::WebviewWindow) {
    std::thread::spawn(move || {
        let mut ignore = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if !pet.is_visible().unwrap_or(false) {
                continue;
            }
            let desired = if pet_grab().lock().unwrap().is_some() {
                false
            } else {
                match (pet.cursor_position(), pet.outer_position(), pet.outer_size(), pet.scale_factor()) {
                    (Ok(cur), Ok(wp), Ok(sz), Ok(scale)) => {
                        let inside = cur.x >= wp.x as f64
                            && cur.x < wp.x as f64 + sz.width as f64
                            && cur.y >= wp.y as f64
                            && cur.y < wp.y as f64 + sz.height as f64;
                        if !inside {
                            true // 光标不在窗内：穿透态待命（不影响窗外行为）
                        } else {
                            let rects = pet_hit().lock().unwrap().clone();
                            if rects.is_empty() {
                                false
                            } else {
                                let lx = (cur.x - wp.x as f64) / scale;
                                let ly = (cur.y - wp.y as f64) / scale;
                                !rects.iter().any(|r| lx >= r[0] && lx < r[0] + r[2] && ly >= r[1] && ly < r[1] + r[3])
                            }
                        }
                    }
                    _ => false,
                }
            };
            if desired != ignore {
                if pet.set_ignore_cursor_events(desired).is_ok() {
                    ignore = desired;
                    eprintln!("[pet] click-through -> {desired}");
                }
            }
        }
    });
}

/// 宠物窗控制命令（设置页 / pet.html 调用）：
/// apply=按配置应用显隐 / show / hide=临时隐藏 / disable=持久化关闭 / grab|move|release=手动拖拽三段（位移用真实
/// OS 光标在 Rust 侧计算） / fit=按气泡数调窗口高度（宽恒 360） / reset=回默认右下角
#[tauri::command]
fn pet_cmd(app: tauri::AppHandle, action: String, height: Option<f64>) -> Result<serde_json::Value, String> {
    use tauri::Manager;
    let win = app.get_webview_window("pet").ok_or("宠物窗口不存在")?;
    match action.as_str() {
        "apply" => apply_pet_config(&win),
        "show" => {
            let _ = win.show();
        }
        "hide" => {
            let _ = win.hide();
        }
        "disable" => {
            let mut cfg = nanuk::config::Config::load().map_err(|e| e.to_string())?;
            let mut pet = cfg.pet.unwrap_or_default();
            pet.enabled = false;
            cfg.pet = Some(pet);
            cfg.save().map_err(|e| e.to_string())?;
            let _ = win.hide();
        }
        "grab" => {
            let cur = win.cursor_position().map_err(|e| e.to_string())?;
            let wp = win.outer_position().map_err(|e| e.to_string())?;
            *pet_grab().lock().unwrap() = Some((cur.x as i32 - wp.x, cur.y as i32 - wp.y));
        }
        "move" => {
            let g = *pet_grab().lock().unwrap();
            if let Some((gx, gy)) = g {
                let cur = win.cursor_position().map_err(|e| e.to_string())?;
                let _ = win.set_position(tauri::PhysicalPosition::new(cur.x as i32 - gx, cur.y as i32 - gy));
            }
        }
        "release" => {
            *pet_grab().lock().unwrap() = None;
            save_pet_position(&win);
        }
        "fit" => {
            // 底边锚定 + 原子提交：SetWindowPos 单次调用同时改位置与尺寸，
            // 消除「先挪后长」两步可视帧（展开时宠物上弹后落下的抖动根因）。
            let scale = win.scale_factor().unwrap_or(1.0);
            let h = height
                .unwrap_or(PET_CONTENT_BASE_HEIGHT + PET_MENU_BOTTOM_SPACE)
                .clamp(180.0, 900.0);
            let mut new_h_phys = (h * scale).round() as i32;
            #[cfg(windows)]
            {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                if let Ok(handle) = win.window_handle() {
                    if let RawWindowHandle::Win32(h32) = handle.as_raw() {
                        let hwnd = h32.hwnd.get();
                        let atomic = unsafe {
                            use windows_sys::Win32::Foundation::{HWND, RECT};
                            use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoA, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
                            use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
                            let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                            if GetWindowRect(hwnd as HWND, &mut rect) != 0 {
                                let cur_w = rect.right - rect.left;
                                let cur_h = rect.bottom - rect.top;
                                let d = new_h_phys - cur_h;
                                let mut new_top = rect.top - d;
                                // 工作区顶钳制：宠物停靠屏幕上沿时向上生长会探出屏幕，
                                // 越界部分改为收窄高度贴顶（直播卡在底部永远完整可见）。
                                let hmon = MonitorFromWindow(hwnd as HWND, MONITOR_DEFAULTTONEAREST);
                                if !hmon.is_null() {
                                    let mut mi = MONITORINFO {
                                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                                        rcMonitor: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                                        rcWork: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                                        dwFlags: 0,
                                    };
                                    if GetMonitorInfoA(hmon, &mut mi) != 0 && new_top < mi.rcWork.top {
                                        let overflow = mi.rcWork.top - new_top;
                                        if new_h_phys - overflow >= 180 {
                                            new_h_phys -= overflow;
                                            new_top = mi.rcWork.top;
                                        }
                                    }
                                }
                                eprintln!("[pet] fit atomic {} -> {} (dy={})", cur_h, new_h_phys, rect.top - new_top);
                                SetWindowPos(hwnd as HWND, 0 as HWND, rect.left, new_top, cur_w, new_h_phys, SWP_NOZORDER | SWP_NOACTIVATE) != 0
                            } else {
                                false
                            }
                        };
                        if atomic {
                            return Ok(serde_json::json!({ "ok": true, "anchor": "bottom" }));
                        }
                    }
                }
            }
            // 非 Windows / Win32 失败回退：逻辑坐标两步（先挪后长）
            let old_h = win.outer_size().map(|s| s.height as f64 / scale).unwrap_or(h);
            let delta = h - old_h;
            if delta.abs() > 0.5 {
                let wp = win.outer_position().map_err(|e| e.to_string())?;
                let _ = win.set_position(tauri::PhysicalPosition::new(wp.x, (wp.y as f64 - delta * scale).round() as i32));
            }
            let _ = win.set_size(tauri::LogicalSize::new(360.0, h));
        }
        "open_main" => {
            restore_main_window(&app);
        }
        "open_settings" => {
            use tauri::Emitter;
            restore_main_window(&app);
            let _ = app.emit("nanuk-open-pet-settings", ());
        }
        "reset" => {
            let scale = win.scale_factor().unwrap_or(1.0);
            if let Some((x, y)) = default_pet_position(&app, scale) {
                let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
                save_pet_position(&win);
            }
        }
        _ => return Err(format!("未知动作: {action}")),
    }
    Ok(serde_json::json!({ "ok": true }))
}

/// 读取宠物配置（未配置回退默认：开启·中号·全透明度·气泡开）
fn pet_config() -> nanuk::config::PetConfig {
    match nanuk::config::Config::load() {
        Ok(c) => {
            eprintln!("[pet] config loaded, pet={:?}", c.pet);
            c.pet.unwrap_or_default()
        }
        Err(e) => {
            eprintln!("[pet] config load FAILED: {e}");
            nanuk::config::PetConfig::default()
        }
    }
}

/// 按配置应用宠物窗属性（显隐；尺寸由 pet.html 按任务数经 fit 动作管理）
fn apply_pet_config(win: &tauri::WebviewWindow) {
    let pet = pet_config();
    let r = if pet.enabled { win.show() } else { win.hide() };
    eprintln!("[pet] apply enabled={} win={:?}", pet.enabled, r);
}

/// 宠物窗位置记忆文件（物理像素坐标，随桌面壳同目录 ~/.nanuk/）
fn pet_pos_file() -> std::path::PathBuf {
    nanuk::config::global_config_dir().join("pet-pos.json")
}

/// 默认落位：主屏右下角（托盘一侧），物理像素
fn default_pet_position(app: &tauri::AppHandle, scale: f64) -> Option<(i32, i32)> {
    let mon = app.primary_monitor().ok()??;
    let size = mon.size();
    let w = 180.0 * scale;
    let h = (PET_CONTENT_BASE_HEIGHT + PET_MENU_BOTTOM_SPACE) * scale;
    let x = (size.width as f64 - w - 24.0 * scale).max(0.0);
    // 窗口底边贴近屏幕底部，透明缓冲区位于宠物和窗口底边之间。
    let y = (size.height as f64 - h).max(0.0);
    Some((x as i32, y as i32))
}

/// 恢复位置：有记忆用记忆，否则落默认右下角
fn restore_pet_position(app: &tauri::AppHandle, win: &tauri::WebviewWindow) {
    let scale = win.scale_factor().unwrap_or(1.0);
    let saved = std::fs::read_to_string(pet_pos_file())
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| Some((v["x"].as_i64()?, v["y"].as_i64()?)));
    match saved {
        Some((x, y)) => {
            let _ = win.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
            #[cfg(windows)]
            clamp_pet_into_work_area(win);
        }
        None => {
            if let Some((x, y)) = default_pet_position(app, scale) {
                let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
            }
        }
    }
}

/// 把宠物窗整体钳回所在显示器的工作区（历史遗留越界位置/拖拽出屏的恢复口）
#[cfg(windows)]
fn clamp_pet_into_work_area(win: &tauri::WebviewWindow) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(handle) = win.window_handle() {
        if let RawWindowHandle::Win32(h32) = handle.as_raw() {
            let hwnd = h32.hwnd.get();
            unsafe {
                use windows_sys::Win32::Foundation::{HWND, RECT};
                use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoA, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
                use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
                let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                if GetWindowRect(hwnd as HWND, &mut rect) == 0 {
                    return;
                }
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                let hmon = MonitorFromWindow(hwnd as HWND, MONITOR_DEFAULTTONEAREST);
                if hmon.is_null() {
                    return;
                }
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    rcMonitor: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                    rcWork: RECT { left: 0, top: 0, right: 0, bottom: 0 },
                    dwFlags: 0,
                };
                if GetMonitorInfoA(hmon, &mut mi) == 0 {
                    return;
                }
                let wa = &mi.rcWork;
                if rect.left >= wa.left && rect.top >= wa.top && rect.right <= wa.right && rect.bottom <= wa.bottom {
                    return; // 已在工作区内，不动
                }
                let new_left = (rect.left).max(wa.left).min((wa.right - w).max(wa.left));
                let new_top = (rect.top).max(wa.top).min((wa.bottom - h).max(wa.top));
                eprintln!("[pet] restore clamp {} {} -> {} {}", rect.left, rect.top, new_left, new_top);
                SetWindowPos(hwnd as HWND, 0 as HWND, new_left, new_top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }
}

fn save_pet_position(win: &tauri::WebviewWindow) {
    if let Ok(pos) = win.outer_position() {
        let dir = nanuk::config::global_config_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(pet_pos_file(), format!(r#"{{"x":{},"y":{}}}"#, pos.x, pos.y));
    }
}

/// 唤回主窗口（托盘点击 / 菜单「打开」/ 通知点击 / 第二实例唤醒共用）：
/// 先 show 再 unminimize——窗口处于「隐藏且最小化」态时该顺序才能完整恢复
fn restore_main_window(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

/// 第二实例唤醒监听：等命名事件置位 → 恢复主窗口（进程级常驻）
#[cfg(windows)]
fn spawn_show_event_thread() {
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
    std::thread::spawn(move || {
        let name: Vec<u16> = SHOW_EVENT_NAME.encode_utf16().chain([0]).collect();
        let handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if handle.is_null() {
            return;
        }
        loop {
            unsafe { WaitForSingleObject(handle, INFINITE) };
            if let Some(app) = APP.get() {
                // 第二次点击 exe 只唤回已有窗口，保留用户当前页面与会话。
                restore_main_window(app);
            }
        }
    });
}

/// 通知已运行实例显示窗口（第二实例启动时调用）
#[cfg(windows)]
fn signal_show_event() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    let name: Vec<u16> = SHOW_EVENT_NAME.encode_utf16().chain([0]).collect();
    unsafe {
        let handle = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if !handle.is_null() {
            SetEvent(handle);
            CloseHandle(handle);
        }
    }
}

/// 通知点击：从最小化/后台拉起主窗口并聚焦

/// AUMID 登记（未打包应用弹 Toast 的官方姿势，微软文档 send-local-toast-other-apps）：
/// HKCU\Software\Classes\AppUserModelId\<AUMID> 写 DisplayName（通知显示名）与 IconUri；幂等。
#[cfg(windows)]
fn ensure_toast_identity() {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey(format!(r"Software\Classes\AppUserModelId\{NOTIFY_AUMID}")) {
        let _ = key.set_value("DisplayName", &"Nanuk");
        let _ = key.set_value("IconUri", &notify_icon_path().to_string_lossy().to_string());
    }
}

/// 通知图标落盘：内嵌前端品牌图（64px png）写入 ~/.nanuk，Toast 用绝对路径引用
#[cfg(windows)]
fn notify_icon_path() -> std::path::PathBuf {
    let dir = nanuk::config::global_config_dir();
    let path = dir.join("desktop-notify.png");
    if !path.exists() {
        let png = include_bytes!("../../../../ui/public/brand-64.png");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, png);
    }
    path
}

fn parse_hex_rgb(value: &str) -> Option<(u8, u8, u8)> {
    let value = value.trim().trim_start_matches('#');
    if value.len() != 6 {
        return None;
    }
    Some((
        u8::from_str_radix(&value[0..2], 16).ok()?,
        u8::from_str_radix(&value[2..4], 16).ok()?,
        u8::from_str_radix(&value[4..6], 16).ok()?,
    ))
}

fn apply_shell_theme(
    win: &tauri::WebviewWindow,
    light: bool,
    ink_paper: bool,
    window_color: Option<&str>,
    caption_color: Option<&str>,
) {
    let _ = win.set_theme(Some(if light { Theme::Light } else { Theme::Dark }));
    // WebView 底色跟随（夜间 #1b1b1c / 日间纯白），避免切主题/缩放窗口时露出错色边缘
    let default_window = if ink_paper { (241u8, 237, 228) } else if light { (255u8, 255, 255) } else { (27u8, 27, 28) };
    let (r, g, b) = window_color.and_then(parse_hex_rgb).unwrap_or(default_window);
    let _ = win.set_background_color(Some(tauri::window::Color(r, g, b, 255)));
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(h) = win.window_handle() {
            if let RawWindowHandle::Win32(h32) = h.as_raw() {
                let default_caption = if ink_paper { (0xe8, 0xe1, 0xd5) } else if light { (0xf7, 0xf7, 0xf7) } else { (0x15, 0x15, 0x16) };
                let rgb = caption_color.and_then(parse_hex_rgb).unwrap_or(default_caption);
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
