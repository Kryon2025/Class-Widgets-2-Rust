//! Class Widgets 2 (Rust) 应用入口。
//!
//! 直接加载原版（Python/RinUI）QML 界面：qml-cw/ 由原版 src/qml 原样复制，
//! 上下文属性 Configs / AppCentral / WidgetsModel / CWThemeManager /
//! PathManager / WindowManager 由 native/cw2_qml_api.cpp 提供，
//! 数据面来自 cw2-core（见 core_api.rs）。

mod backend;
mod core_api;
mod editor;
mod import;
mod native_api;
mod tray;

use backend::qobject::cw2_schedule_backend_new;
use native_api::ffi;
use rinui_host::{
    AppIdentity, ConfigLocation, HostConfig, QmlSource, ResourceMode, RinUIHost, TranslationCatalog,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// 解析 QML 根目录（包含 MainInterface.qml 与 ClassWidgets/ 模块）。
fn resolve_qml_root() -> Result<PathBuf, String> {
    let candidates: Vec<PathBuf> = {
        let mut list = Vec::new();
        if let Ok(dir) = std::env::var("CW2_QML_DIR") {
            if !dir.is_empty() {
                list.push(PathBuf::from(dir));
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                list.push(parent.join("qml-cw"));
                list.push(parent.join("qml"));
            }
        }
        list.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("qml-cw"));
        list
    };
    for candidate in candidates {
        if candidate.join("MainInterface.qml").is_file() {
            return Ok(candidate);
        }
    }
    Err("找不到 qml-cw/MainInterface.qml（设置 CW2_QML_DIR 环境变量可覆盖）".into())
}

/// 解析 RinUI 资源根（其下应有 RinUI/qmldir）。优先可执行文件旁，其次源码目录。
fn resolve_rinui_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if parent.join("RinUI").join("qmldir").is_file() {
                return parent.to_path_buf();
            }
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// 解析资源目录（assets/images、assets/locales 等）。
fn resolve_assets_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let candidate = parent.join("assets");
            if candidate.is_dir() {
                return candidate;
            }
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// 兼容旧设置窗口：qml 目录下的 SettingsWindow.qml。
fn resolve_legacy_settings() -> Option<PathBuf> {
    let candidate = Path::new(env!("CARGO_MANIFEST_DIR")).join("qml").join("SettingsWindow.qml");
    candidate.is_file().then_some(candidate)
}

/// 从 configs.json 读取界面语言（默认 zh_CN）。
fn current_language(data_dir: &Path) -> String {
    let path = data_dir.join("configs").join("configs.json");
    if let Ok(text) = std::fs::read_to_string(path) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(language) = value
                .get("locale")
                .and_then(|locale| locale.get("language"))
                .and_then(|language| language.as_str())
            {
                if !language.is_empty() {
                    return language.to_string();
                }
            }
        }
    }
    "zh_CN".into()
}

#[cfg(windows)]
extern "system" {
    fn SetForegroundWindow(hwnd: *mut std::ffi::c_void) -> i32;
    fn SetWindowPos(hwnd: *mut std::ffi::c_void, insert_after: *mut std::ffi::c_void,
                    x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
}

/// 把窗口提到前台（打开设置/课表窗口时用）。
fn bring_to_front(window_id: usize) {
    #[cfg(windows)]
    unsafe {
        let hwnd = window_id as *mut std::ffi::c_void;
        // SWP_NOSIZE | SWP_NOMOVE | SWP_SHOWWINDOW，插入到 z 序顶端
        let insert_after = if std::env::var("CW2_TOPMOST").is_ok_and(|v| !v.is_empty()) {
            (-1isize) as *mut std::ffi::c_void // HWND_TOPMOST
        } else {
            std::ptr::null_mut() // HWND_TOP
        };
        SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040);
        SetForegroundWindow(hwnd);
    }
    #[cfg(not(windows))]
    let _ = window_id;
}

/// 原版二级窗口：kind → QML 相对路径。
fn window_relative_path(kind: &str) -> Option<&'static str> {
    match kind {
        "settings" => Some("ClassWidgets/Windows/Settings.qml"),
        "editor" => Some("ClassWidgets/Windows/Editor.qml"),
        "plaza" => Some("ClassWidgets/Windows/PluginPlaza.qml"),
        "whatsnew" => Some("ClassWidgets/Windows/WhatsNew.qml"),
        "debugger" => Some("Debugger/MainWindow.qml"),
        _ => None,
    }
}

/// 打开（或前置）原版二级窗口。
fn open_window(handle: &rinui_host::HostHandle, qml_root: &Path, kind: &str) {
    use rinui_host::cxx_qt_lib::QVariant;
    let Some(relative) = window_relative_path(kind) else {
        log::warn!("未知窗口类型: {kind}");
        return;
    };
    if let Some(root) = core_api::window_root(kind) {
        if handle.is_root_alive(root) {
            let _ = handle.set_root_property(root, "visible", &QVariant::from(&true));
            return;
        }
    }
    let path = qml_root.join(relative);
    match handle.load_secondary_window(&QmlSource::File(path)) {
        Ok(loaded) => {
            let _ = handle.set_root_property(loaded.root_id, "visible", &QVariant::from(&true));
            core_api::register_window(kind, loaded.root_id);
            for window in &loaded.windows {
                window.show();
                bring_to_front(window.win_id());
            }
            if let Ok(visible) = handle.get_root_property(loaded.root_id, "visible") {
                let geometry: Vec<String> = ["x", "y", "width", "height"]
                    .iter()
                    .map(|name| match handle.get_root_property(loaded.root_id, name) {
                        Ok(value) => format!("{name}={}", value.value::<i32>().unwrap_or(-1)),
                        Err(_) => format!("{name}=?"),
                    })
                    .collect();
                log::info!(
                    "窗口已打开: {kind} visible={:?} {}",
                    visible.value::<bool>().unwrap_or(false),
                    geometry.join(" ")
                );
            }
        }
        Err(err) => log::error!("打开窗口 {kind} 失败: {err}"),
    }
}

fn run() -> Result<i32, Box<dyn std::error::Error>> {
    env_logger::init();

    let qml_root = resolve_qml_root()?;
    let assets_dir = resolve_assets_dir();
    let data_dir = backend::resolve_data_dir();
    log::info!("QML 根目录: {}", qml_root.display());
    log::info!("资源目录: {}", assets_dir.display());
    log::info!("数据目录: {}", data_dir.display());

    core_api::init(core_api::Paths {
        data_dir: data_dir.clone(),
        qml_dir: qml_root.clone(),
        assets_dir: assets_dir.clone(),
    });

    let host_config = HostConfig {
        identity: AppIdentity::new("ClassWidgets", "2").with_version(env!("CARGO_PKG_VERSION")),
        resource_mode: ResourceMode::Filesystem(resolve_rinui_root()),
        config_location: ConfigLocation::Standard,
        locale: None,
        ..HostConfig::default()
    };

    let mut host = RinUIHost::new(host_config)?;

    // ---- 应用翻译（与原版 AppTranslator 一致：assets/locales/<locale>.qm）----
    let locales_dir = assets_dir.join("locales");
    if locales_dir.is_dir() {
        host.register_translation_catalog(TranslationCatalog::Directory {
            id: "classwidgets".into(),
            dir: locales_dir,
        })
        .map_err(|err| format!("注册翻译失败: {err}"))?;
    }
    let language = current_language(&data_dir);
    match host.set_language(&language) {
        Ok(result) => log::info!("界面语言: {}（RinUI: {}）", result.active_locale, result.rinui_locale),
        Err(err) => log::warn!("设置语言失败: {err}"),
    }

    // ---- 原版界面后端对象（与 Python 端 setContextProperty 对应）----
    let backend_objects = ffi::cw2_backend_new();
    native_api::expose(&mut host, &backend_objects)?;
    host.add_import_path(&qml_root.to_string_lossy());

    // ---- 旧设置窗口后端（settings.qml 仍使用 Backend.*）----
    let settings_path = resolve_legacy_settings();
    let mut legacy_backend = cw2_schedule_backend_new();
    if let (Some(obj), Some(settings)) = (legacy_backend.as_mut(), settings_path.clone()) {
        obj.attach_context(host.handle(), settings);
    }
    host.expose_qobject("Backend", legacy_backend)?;

    // WindowManager / 托盘 → 打开原版二级窗口（settings / editor / plaza / whatsnew / debugger）
    let handle = host.handle();
    let windows_root = qml_root.clone();
    core_api::set_window_opener(move |kind| open_window(&handle, &windows_root, kind));

    let main_qml = qml_root.join("MainInterface.qml");
    let loaded = host.load(&QmlSource::File(main_qml.clone()))?;
    log::info!("已加载原版主界面: {} 个根窗口", loaded.windows.len());
    core_api::set_main_root(loaded.root_id);

    // 启动引导：关闭 RinUI 的透明背景开关（宿主未实现二级窗口 Mica）
    let _ = host
        .handle()
        .load_secondary_window(&QmlSource::File(qml_root.join("_cw2_bootstrap.qml")));

    // 调试开关：启动后直接打开指定二级窗口（settings / editor / plaza ...）
    if let Ok(kind) = std::env::var("CW2_OPEN_WINDOW") {
        if !kind.is_empty() {
            core_api::core_open_window(&kind);
            log::info!("已请求打开窗口（调试开关）: {kind}");
        }
    }

    // 调试开关：启动后立即弹出原版快捷面板（用于验证面板布局）
    if std::env::var("CW2_OPEN_PANEL_ON_START").is_ok() {
        native_api::schedule_open_panel(1200);
        log::info!("已请求打开快捷面板（调试开关，1.2s 后）");
    }

    // 调试开关：导入一个课表文件，验证 CSES/JSON 解析
    if let Ok(path) = std::env::var("CW2_TEST_IMPORT") {
        if !path.is_empty() {
            let format = if path.to_lowercase().ends_with(".yaml") || path.to_lowercase().ends_with(".yml") {
                "cses"
            } else {
                "cw2"
            };
            let dir = data_dir.join("configs").join("schedules");
            let start = cw2_core::schedule::service::now_local();
            let start_date = start.format("%Y-%m-%d").to_string();
            match import::import_file(&path, format, "Imported Test", &start_date, 2, &dir) {
                Ok(()) => {
                    log::info!("测试导入成功: {path}");
                    core_api::core_load_schedule("Imported Test");
                }
                Err(err) => log::error!("测试导入失败: {err}"),
            }
        }
    }

    // 调试开关：逐页加载设置/课表页面，验证原版页面是否可用
    if std::env::var("CW2_PROBE_PAGES").is_ok() {
        let _ = host
            .handle()
            .load_secondary_window(&QmlSource::File(qml_root.join("_cw2_page_probe.qml")));
    }

    // 调试开关：延迟抓取所有窗口，便于不开桌面截图验证界面
    if std::env::var("CW2_GRAB_DIR").is_ok_and(|dir| !dir.is_empty()) {
        native_api::grab_windows(2500);
    }

    let _tray = match tray::create() {
        Ok(t) => {
            log::info!("托盘已创建");
            Some(t)
        }
        Err(err) => {
            log::warn!("托盘创建失败（继续运行）: {err}");
            None
        }
    };
    let _ = &backend_objects;

    Ok(host.exec())
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from((code & 0xFF) as u8),
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}