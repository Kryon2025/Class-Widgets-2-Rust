//! 原版 QML 的后端桥接层：进程内单例的核心状态 + 暴露给 C++ 的 JSON 接口。
//!
//! Class Widgets 2 原版界面（QML）通过上下文属性 Configs / AppCentral /
//! WidgetsModel / CWThemeManager / PathManager / WindowManager 读取 Python 端
//! 状态。这里用 C++ QObject（native/cw2_qml_api.cpp）复刻这些对象，
//! 数据面统一由本模块提供（JSON 进出），保证与 cw2-core 的配置/运行时一致。

use cw2_core::config_store::ConfigStore;
use cw2_core::schedule::model::ScheduleData;
use cw2_core::schedule::parser::{ParseError, ScheduleParser};
use cw2_core::schedule::runtime::ScheduleRuntime;
use cw2_core::schedule::service::{now_local, ScheduleSettings};
use rinui_host::{cxx_qt_lib::QVariant, HostHandle, RootId};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

/// 运行期路径。
#[derive(Debug, Clone)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub qml_dir: PathBuf,
    pub assets_dir: PathBuf,
}

/// 核心状态：配置 + 课表 + 运行时。
pub struct State {
    pub paths: Paths,
    pub store: ConfigStore,
    pub schedule: Option<ScheduleData>,
    pub runtime: ScheduleRuntime,
    /// 配置/课表修订号，C++ 侧据此感知外部改动
    pub revision: u64,
    config_mtime: Option<std::time::SystemTime>,
    schedule_mtime: Option<std::time::SystemTime>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static HOST: RefCell<Option<HostHandle>> = const { RefCell::new(None) };
    static SETTINGS_OPENER: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    static MAIN_ROOT: RefCell<Option<RootId>> = const { RefCell::new(None) };
    static WINDOWS: RefCell<HashMap<String, RootId>> = RefCell::new(HashMap::new());
    static WINDOW_OPENER: RefCell<Option<Box<dyn Fn(&str)>>> = const { RefCell::new(None) };
}

/// 初始化全局核心状态（Qt 主线程，宿主创建前调用）。
pub fn init(paths: Paths) {
    let store = ConfigStore::load(paths.data_dir.join("configs").join("configs.json"));
    let config_mtime = mtime(&paths.data_dir.join("configs").join("configs.json"));
    let mut state = State {
        paths,
        store,
        schedule: None,
        runtime: ScheduleRuntime::default(),
        revision: 0,
        config_mtime,
        schedule_mtime: None,
    };
    state.apply_settings();
    load_schedule(&mut state);
    let schedules_dir = state.paths.data_dir.join("configs").join("schedules");
    let filename = state.store.config.schedule.current_schedule.clone();
    let initial = state
        .schedule
        .clone()
        .unwrap_or_else(crate::editor::empty_schedule_for_init);
    crate::editor::init(initial, filename, schedules_dir);
    STATE.with(|slot| *slot.borrow_mut() = Some(state));
}

/// 注入宿主句柄（用于退出）。
pub fn set_host(handle: HostHandle) {
    HOST.with(|slot| *slot.borrow_mut() = Some(handle));
}

/// 注册二级窗口打开器（由 main 注入：kind -> QML 文件）。
pub fn set_window_opener(opener: impl Fn(&str) + 'static) {
    WINDOW_OPENER.with(|slot| *slot.borrow_mut() = Some(Box::new(opener)));
}

/// 打开（或前置）一个二级窗口。
pub fn core_open_window(kind: &str) {
    WINDOW_OPENER.with(|slot| {
        if let Some(opener) = slot.borrow().as_ref() {
            opener(kind);
        }
    });
}

/// 记录二级窗口根对象（main 打开成功后调用）。
pub fn register_window(kind: &str, root: RootId) {
    WINDOWS.with(|slot| {
        slot.borrow_mut().insert(kind.to_string(), root);
    });
}

/// 取已登记的窗口根对象。
pub fn window_root(kind: &str) -> Option<RootId> {
    WINDOWS.with(|slot| slot.borrow().get(kind).copied())
}

/// 关闭二级窗口（隐藏并保留实例，下次直接复用）。
pub fn core_close_window(kind: &str) {
    let root = window_root(kind);
    let Some(root) = root else { return };
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            let _ = host.set_root_property(root, "visible", &QVariant::from(&false));
        }
    });
}

/// 记录主窗口根对象（托盘「显示 / 隐藏小组件」需要）。
pub fn set_main_root(id: RootId) {
    MAIN_ROOT.with(|slot| *slot.borrow_mut() = Some(id));
}

/// 托盘「显示 / 隐藏小组件」：翻转根窗口 visible。
fn toggle_main_window() {
    let root = MAIN_ROOT.with(|slot| *slot.borrow());
    HOST.with(|slot| {
        let guard = slot.borrow();
        let Some(host) = guard.as_ref() else { return };
        let Some(root) = root else { return };
        if let Ok(current) = host.get_root_property(root, "visible") {
            let visible = current.value::<bool>().unwrap_or(true);
            let _ = host.set_root_property(root, "visible", &QVariant::from(&(!visible)));
        }
    });
}

/// 处理托盘动作（在主线程轮询，由 C++ 侧周期调用）。
fn drain_tray_actions() {
    for action in crate::tray::poll_actions() {
        match action {
            crate::tray::TrayAction::OpenPanel => crate::native_api::emit_toggle_panel(),
        }
    }
}

/// 注册「打开设置窗口」回调（由 main 注入，避免核心层依赖宿主窗口实现）。
pub fn set_settings_opener(opener: impl Fn() + 'static) {
    SETTINGS_OPENER.with(|slot| *slot.borrow_mut() = Some(Box::new(opener)));
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|slot| {
        let mut guard = slot.borrow_mut();
        let state = guard.as_mut().expect("core_api::init 未调用");
        f(state)
    })
}

impl State {
    fn apply_settings(&mut self) {
        let s = &self.store.config.schedule;
        self.runtime.settings = ScheduleSettings {
            reschedule_day: s.reschedule_day.clone(),
            class_swap: s.class_swap.clone(),
            preparation_time: s.preparation_time,
            time_offset: s.time_offset,
        };
    }

    fn bump(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
}

fn mtime(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

fn schedule_path(state: &State, name: &str) -> PathBuf {
    state
        .paths
        .data_dir
        .join("configs")
        .join("schedules")
        .join(format!("{name}.json"))
}

fn load_schedule(state: &mut State) {
    let name = state.store.config.schedule.current_schedule.clone();
    let path = schedule_path(state, &name);
    state.schedule_mtime = mtime(&path);
    match ScheduleParser::load(&path) {
        Ok(schedule) => {
            log::info!("课表已加载: {}", path.display());
            state.runtime.set_schedule(schedule.clone());
            state.schedule = Some(schedule);
        }
        Err(ParseError::NotFound(_)) => {
            log::warn!("课表文件不存在: {}", path.display());
            state.runtime.schedule = None;
            state.schedule = None;
        }
        Err(err) => {
            log::error!("课表加载失败: {err}");
            state.runtime.schedule = None;
            state.schedule = None;
        }
    }
}

/// 安装配置 / 课表改动后的联动。
fn after_config_changed(state: &mut State, path: &str) {
    state.apply_settings();
    if path == "schedule.current_schedule" || path.starts_with("schedule.reschedule_day") || path.starts_with("schedule.class_swap") || path == "schedule.preparation_time" || path == "schedule.time_offset" {
        load_schedule(state);
    }
    state.bump();
}

/// 深度合并：以强类型配置为底，用原始 JSON 覆盖（保留未知字段）。
fn merge_json(base: &mut Value, overlay: &Value) {
    match (base, overlay) {
        (Value::Object(base_map), Value::Object(overlay_map)) => {
            for (key, value) in overlay_map {
                match base_map.get_mut(key) {
                    Some(slot) => merge_json(slot, value),
                    None => {
                        base_map.insert(key.clone(), value.clone());
                    }
                }
            }
        }
        (base_slot, overlay_value) => *base_slot = overlay_value.clone(),
    }
}

fn config_value(state: &State) -> Value {
    let mut value = serde_json::to_value(&state.store.config).unwrap_or_else(|_| json!({}));
    merge_json(&mut value, state.store.raw());
    value
}

// ---------------------------------------------------------------- 对外接口

pub fn core_init(data_dir: &str, qml_dir: &str, assets_dir: &str) {
    init(Paths {
        data_dir: PathBuf::from(data_dir),
        qml_dir: PathBuf::from(qml_dir),
        assets_dir: PathBuf::from(assets_dir),
    });
}

pub fn core_config_json() -> String {
    with_state(|state| config_value(state).to_string())
}

pub fn core_config_revision() -> u64 {
    with_state(|state| state.revision)
}

pub fn core_config_set(path: &str, value_json: &str) -> bool {
    let value = serde_json::from_str::<Value>(value_json).unwrap_or(Value::Null);
    with_state(|state| {
        if let Err(err) = state.store.set(path, value) {
            log::warn!("配置写入被拒绝: {err}");
            return false;
        }
        if let Err(err) = state.store.save() {
            log::error!("配置保存失败: {err}");
            return false;
        }
        state.config_mtime = mtime(&state.paths.data_dir.join("configs").join("configs.json"));
        after_config_changed(state, path);
        true
    })
}

pub fn core_config_is_locked(_path: &str) -> bool {
    // 原版 isKeyLocked 用于防止编辑后立即被运行时覆盖；Rust 侧重载逻辑已避开，
    // 这里恒为 false（QML 侧因此可以自由写回）。
    false
}

pub fn core_runtime_json() -> String {
    with_state(|state| {
        let result = state.runtime.refresh();
        let snap = result.snapshot;

        let subjects = state
            .runtime
            .schedule
            .as_ref()
            .map(|s| s.subjects.clone())
            .unwrap_or_default();
        let subjects_json = serde_json::to_value(&subjects).unwrap_or_else(|_| json!([]));

        let meta_json = snap
            .schedule_meta
            .as_ref()
            .and_then(|m| serde_json::to_value(m).ok())
            .unwrap_or_else(|| json!({}));

        let day_entries = snap
            .current_day
            .as_ref()
            .map(|day| serde_json::to_value(&day.entries).unwrap_or_else(|_| json!([])))
            .unwrap_or_else(|| json!([]));

        let current_entry = snap
            .current_entry
            .as_ref()
            .and_then(|e| serde_json::to_value(e).ok())
            .unwrap_or_else(|| json!({}));

        let next_entries = serde_json::to_value(&snap.next_entries).unwrap_or_else(|_| json!([]));

        let current_subject = snap
            .current_subject
            .as_ref()
            .and_then(|s| serde_json::to_value(s).ok())
            .unwrap_or_else(|| json!({}));

        let remaining = snap.remaining_seconds.max(0);

        json!({
            "currentTime": format!("{:02}:{:02}:{:02}", snap.current_time.format("%H"), snap.current_time.format("%M"), snap.current_time.format("%S")),
            "currentDate": {
                "year": chrono::Datelike::year(&snap.current_time),
                "month": chrono::Datelike::month(&snap.current_time),
                "day": chrono::Datelike::day(&snap.current_time),
            },
            "currentDayOfWeek": snap.day_of_week,
            "currentWeek": snap.current_week,
            "currentWeekOfCycle": snap.current_week_of_cycle,
            "subjects": subjects_json,
            "scheduleMeta": meta_json,
            "currentDayEntries": day_entries,
            "currentEntry": current_entry,
            "nextEntries": next_entries,
            "timeOffset": snap.time_offset,
            "remainingTime": { "minute": remaining / 60, "second": remaining % 60 },
            "progress": snap.progress,
            "currentStatus": snap.current_status.as_str(),
            "currentSubject": current_subject,
            "currentTitle": snap.current_title,
        })
        .to_string()
    })
}

pub fn core_datetime_json() -> String {
    with_state(|state| {
        let result = state.runtime.refresh();
        let t = result.snapshot.offset_time;
        json!({
            "hour": format!("{:02}", chrono::Timelike::hour(&t)),
            "minute": format!("{:02}", chrono::Timelike::minute(&t)),
            "second": format!("{:02}", chrono::Timelike::second(&t)),
            "year": chrono::Datelike::year(&t),
            "month": chrono::Datelike::month(&t),
            "day": chrono::Datelike::day(&t),
            "weekday": chrono::Datelike::weekday(&t).num_days_from_monday() + 1,
        })
        .to_string()
    })
}

/// 检查磁盘上的配置/课表是否被外部改动；有变化则重载并返回新修订号。
pub fn core_poll() -> u64 {
    drain_tray_actions();
    with_state(|state| {
        let config_path = state.paths.data_dir.join("configs").join("configs.json");
        let current = mtime(&config_path);
        if current != state.config_mtime {
            state.config_mtime = current;
            state.store = ConfigStore::load(&config_path);
            state.apply_settings();
            load_schedule(state);
            state.bump();
            return state.revision;
        }
        let name = state.store.config.schedule.current_schedule.clone();
        let schedule_current = mtime(&schedule_path(state, &name));
        if schedule_current != state.schedule_mtime {
            load_schedule(state);
            sync_editor(state);
            state.bump();
        }
        state.revision
    })
}

pub fn core_qml_dir() -> String {
    with_state(|state| state.paths.qml_dir.display().to_string())
}

pub fn core_assets_dir() -> String {
    with_state(|state| state.paths.assets_dir.display().to_string())
}

pub fn core_schedules_json() -> String {
    with_state(|state| {
        let dir = state.paths.data_dir.join("configs").join("schedules");
        let mut names: Vec<String> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("json") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        names.push(stem.to_string());
                    }
                }
            }
        }
        names.sort();
        let list: Vec<Value> = names
            .into_iter()
            .map(|name| json!({ "name": name, "readonly": false }))
            .collect();
        json!({ "schedules": list, "current": state.store.config.schedule.current_schedule })
            .to_string()
    })
}

/// 课表切换/重载后同步给编辑器。
fn sync_editor(state: &State) {
    if let Some(schedule) = state.schedule.clone() {
        crate::editor::load_schedule(
            schedule,
            state.store.config.schedule.current_schedule.clone(),
        );
    }
}

pub fn core_load_schedule(name: &str) {
    with_state(|state| {
        let value = json!(name);
        if let Err(err) = state.store.set("schedule.current_schedule", value) {
            log::warn!("切换课表失败: {err}");
            return;
        }
        let _ = state.store.save();
        load_schedule(state);
        sync_editor(state);
        state.bump();
    })
}

pub fn core_reload() {
    with_state(|state| {
        let config_path = state.paths.data_dir.join("configs").join("configs.json");
        state.store = ConfigStore::load(config_path);
        state.apply_settings();
        load_schedule(state);
        sync_editor(state);
        state.bump();
    });
}

// ---------------------------------------------------------------- 课表文件管理

fn schedules_dir() -> PathBuf {
    with_state(|state| state.paths.data_dir.clone())
        .join("configs")
        .join("schedules")
}

/// 课表列表（{name, readonly}）。
pub fn core_schedules_list_json() -> String {
    serde_json::to_string(&crate::editor::list_schedules(&schedules_dir()))
        .unwrap_or_else(|_| "[]".into())
}

pub fn core_manager_current_name() -> String {
    with_state(|state| state.store.config.schedule.current_schedule.clone())
}

/// 数据目录（PathBuf 版本，供 Rust 内部使用）。
pub fn core_data_dir_path() -> PathBuf {
    with_state(|state| state.paths.data_dir.clone())
}

pub fn core_data_dir() -> String {
    with_state(|state| state.paths.data_dir.display().to_string())
}

/// 课表名是否已被占用（对应原版 checkNameExists）。
pub fn core_manager_name_taken(name: &str) -> bool {
    !name.is_empty() && schedules_dir().join(format!("{name}.json")).exists()
}

/// 复制课表到指定名称。
pub fn core_manager_duplicate_pair(src: &str, dest: &str) -> bool {
    if src.is_empty() || dest.is_empty() || src == dest {
        return false;
    }
    let dir = schedules_dir();
    let source = dir.join(format!("{src}.json"));
    let target = dir.join(format!("{dest}.json"));
    if !source.exists() || target.exists() {
        return false;
    }
    std::fs::copy(&source, &target).is_ok()
}

pub fn core_manager_check_name(name: &str) -> bool {
    !name.is_empty() && !schedules_dir().join(format!("{name}.json")).exists()
}

pub fn core_manager_create(name: &str, start_date: &str, max_weeks: i64) -> bool {
    if !core_manager_check_name(name) || max_weeks < 1 {
        return false;
    }
    if chrono::NaiveDate::parse_from_str(start_date, "%Y-%m-%d").is_err() {
        return false;
    }
    let defaults = crate::editor::current_schedule()
        .map(|schedule| schedule.subjects)
        .unwrap_or_default();
    let schedule = crate::editor::new_schedule(&defaults, start_date, max_weeks);
    let path = schedules_dir().join(format!("{name}.json"));
    let Ok(text) = serde_json::to_string_pretty(&schedule) else {
        return false;
    };
    if std::fs::write(&path, text).is_err() {
        return false;
    }
    core_load_schedule(name);
    true
}

pub fn core_manager_rename(old_name: &str, new_name: &str) -> bool {
    if new_name.is_empty() || old_name == new_name {
        return false;
    }
    let source = schedules_dir().join(format!("{old_name}.json"));
    let target = schedules_dir().join(format!("{new_name}.json"));
    if !source.exists() || target.exists() {
        return false;
    }
    if std::fs::rename(&source, &target).is_err() {
        return false;
    }
    let current = core_manager_current_name();
    if current == old_name {
        core_load_schedule(new_name);
    }
    true
}

pub fn core_manager_duplicate(names_json: &str) -> bool {
    let names: Vec<String> = serde_json::from_str(names_json).unwrap_or_default();
    let dir = schedules_dir();
    let mut copied = false;
    for name in names {
        let source = dir.join(format!("{name}.json"));
        if !source.exists() {
            continue;
        }
        let mut candidate = format!("{name} (Copy)");
        let mut index = 2;
        while dir.join(format!("{candidate}.json")).exists() {
            candidate = format!("{name} (Copy) {index}");
            index += 1;
        }
        if std::fs::copy(&source, dir.join(format!("{candidate}.json"))).is_ok() {
            copied = true;
        }
    }
    copied
}

pub fn core_manager_delete(names_json: &str) -> bool {
    let names: Vec<String> = serde_json::from_str(names_json).unwrap_or_default();
    let current = core_manager_current_name();
    let dir = schedules_dir();
    let mut deleted = false;
    for name in names {
        if name == current {
            continue;
        }
        let path = dir.join(format!("{name}.json"));
        if path.exists() && std::fs::remove_file(&path).is_ok() {
            deleted = true;
        }
    }
    deleted
}

pub fn core_manager_save() -> bool {
    crate::editor::save()
}

pub fn core_manager_reload() {
    let name = core_manager_current_name();
    core_load_schedule(&name);
}

pub fn core_manager_export(names_json: &str, _format: &str) -> bool {
    // 导出依赖文件选择对话框（原版走 QFileDialog + CSES 转换），暂未实现。
    log::warn!("导出课表暂未实现: {names_json}");
    false
}

pub fn core_open_schedules_folder() {
    let dir = schedules_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.display().to_string().replace('\\', "/");
    let _ = QDesktopOpener::open(&path);
}

/// 极简壳：用系统默认程序打开目录。
struct QDesktopOpener;

impl QDesktopOpener {
    fn open(path: &str) -> Result<(), ()> {
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("explorer").arg(path).spawn();
            return Ok(());
        }
        #[allow(unreachable_code)]
        Err(())
    }
}

/// 当前时间（供通知/调试使用）。
pub fn core_now_string() -> String {
    now_local().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn core_open_settings() {
    SETTINGS_OPENER.with(|slot| {
        if let Some(opener) = slot.borrow().as_ref() {
            opener();
        } else {
            log::warn!("设置窗口回调未注册");
        }
    });
}

pub fn core_quit() {
    HOST.with(|slot| {
        if let Some(host) = slot.borrow().as_ref() {
            host.schedule_quit(0);
        }
    });
}