//! cxx 桥：把 core_api 的 JSON 接口暴露给 C++ 后端对象，
//! 并把 C++ 侧的后端对象注册成 QML 根上下文属性。

use rinui_host::cxx_qt_lib::{QObjectMutPtr, QVariant};
use rinui_host::cxx;
use rinui_host::RinUIHost;

#[cxx::bridge]
pub mod ffi {
    extern "Rust" {
        fn core_config_json() -> String;
        fn core_config_revision() -> u64;
        fn core_poll() -> u64;
        fn core_config_set(path: &str, value_json: &str) -> bool;
        fn core_config_is_locked(path: &str) -> bool;
        fn core_runtime_json() -> String;
        fn core_datetime_json() -> String;
        fn core_qml_dir() -> String;
        fn core_assets_dir() -> String;
        fn core_schedules_json() -> String;
        fn core_load_schedule(name: &str);
        fn core_reload();

        // ---- 课表编辑器 ----
        fn editor_version() -> u64;
        fn editor_state_json() -> String;
        fn editor_set_default_subjects(json: &str);
        fn editor_add_subject(name: &str, teacher: &str, icon: &str, color: &str, location: &str, is_local: bool) -> String;
        fn editor_update_subject(id: &str, name: &str, simplified: &str, teacher: &str, icon: &str, color: &str, location: &str, is_local: bool);
        fn editor_remove_subjects(ids_json: &str) -> i32;
        fn editor_add_day(day_of_week_json: &str, weeks_json: &str, date: &str) -> String;
        fn editor_update_day(id: &str, day_of_week_json: &str, weeks_json: &str, date: &str);
        fn editor_remove_day(id: &str);
        fn editor_duplicate_day(id: &str) -> String;
        fn editor_add_entry(day_id: &str, entry_type: &str, start_time: &str, end_time: &str, subject_id: &str, title: &str) -> String;
        fn editor_update_entry(id: &str, entry_type: &str, start_time: &str, end_time: &str, subject_id: &str, title: &str);
        fn editor_remove_entry(id: &str);
        fn editor_find_override(entry_id: &str, day_of_week_json: &str, weeks_json: &str) -> String;
        fn editor_add_override(entry_id: &str, day_of_week_json: &str, weeks_json: &str, subject_id: &str, title: &str) -> bool;
        fn editor_update_override(id: &str, subject_id: &str, title: &str) -> bool;
        fn editor_remove_override(id: &str) -> bool;
        fn editor_subject_name_by_id(id: &str) -> String;
        fn editor_effective_entries(week: i32) -> String;
        fn editor_override_title(entry_id: &str, week: i32, day_of_week: i32) -> String;
        fn editor_set_start_date(date: &str) -> bool;
        fn editor_set_timeline_settings(date: &str, max_weeks: i32) -> bool;
        fn editor_start_date() -> String;
        fn editor_restore_default_subjects() -> bool;
        fn editor_max_week_cycle() -> i32;
        fn editor_mark_saved();
        // ---- 课表导入 / 导出 ----
        fn import_validate(path: &str, format: &str) -> bool;
        fn import_max_week_cycle(path: &str, format: &str) -> i32;
        fn import_schedule_file(path: &str, format: &str, name: &str, start_date: &str, max_weeks: i32) -> bool;
        fn export_cses(path: &str, target: &str) -> bool;
        fn editor_save() -> bool;

        // ---- 课表文件管理 ----
        fn core_schedules_list_json() -> String;
        fn core_manager_current_name() -> String;
        fn core_manager_check_name(name: &str) -> bool;
        fn core_manager_name_taken(name: &str) -> bool;
        fn core_manager_duplicate_pair(src: &str, dest: &str) -> bool;
        fn core_data_dir() -> String;
        fn core_manager_create(name: &str, start_date: &str, max_weeks: i32) -> bool;
        fn core_manager_rename(old_name: &str, new_name: &str) -> bool;
        fn core_manager_duplicate(names_json: &str) -> bool;
        fn core_manager_delete(names_json: &str) -> bool;
        fn core_manager_save() -> bool;
        fn core_manager_reload();
        fn core_manager_export(names_json: &str, format: &str) -> bool;
        fn core_open_schedules_folder();
        fn core_open_settings();
        fn core_open_window(kind: &str);
        fn core_close_window(kind: &str);
        fn core_quit();
    }

    unsafe extern "C++" {
        include!("cw2_qml_api.h");

        type Cw2Backend;
        type Cw2Configs;
        type Cw2AppCentral;
        type Cw2WidgetsModel;
        type Cw2ThemeManager;
        type Cw2PathManager;
        type Cw2WindowManager;
        type Cw2UtilsBackend;
        type Cw2PluginManager;

        fn cw2_backend_new() -> UniquePtr<Cw2Backend>;
        /// 在光标位置弹出原版快捷面板（托盘点击走这里）。
        fn cw2_emit_toggle_panel();
        /// 延迟弹出快捷面板（调试用）。
        fn cw2_schedule_open_panel(delay_ms: i32);
        /// 抓取所有可见顶层窗口（调试用，目录取环境变量 CW2_GRAB_DIR）。
        fn cw2_grab_windows(delay_ms: i32);
        fn configs(self: &Cw2Backend) -> *mut Cw2Configs;
        #[cxx_name = "appCentral"]
        fn app_central(self: &Cw2Backend) -> *mut Cw2AppCentral;
        #[cxx_name = "widgetsModel"]
        fn widgets_model(self: &Cw2Backend) -> *mut Cw2WidgetsModel;
        #[cxx_name = "themeManager"]
        fn theme_manager(self: &Cw2Backend) -> *mut Cw2ThemeManager;
        #[cxx_name = "pathManager"]
        fn path_manager(self: &Cw2Backend) -> *mut Cw2PathManager;
        #[cxx_name = "windowManager"]
        fn window_manager(self: &Cw2Backend) -> *mut Cw2WindowManager;
        #[cxx_name = "utilsBackend"]
        fn utils_backend(self: &Cw2Backend) -> *mut Cw2UtilsBackend;
        #[cxx_name = "pluginManager"]
        fn plugin_manager(self: &Cw2Backend) -> *mut Cw2PluginManager;
    }
}


// ---------------------------------------------------------------- 课表编辑器

fn editor_version() -> u64 {
    crate::editor::version()
}
fn editor_state_json() -> String {
    crate::editor::state_json()
}
fn editor_set_default_subjects(json: &str) {
    crate::editor::set_default_subjects(json)
}
fn editor_add_subject(
    name: &str,
    teacher: &str,
    icon: &str,
    color: &str,
    location: &str,
    is_local: bool,
) -> String {
    crate::editor::add_subject(name, teacher, icon, color, location, is_local)
}
fn editor_update_subject(
    id: &str,
    name: &str,
    simplified: &str,
    teacher: &str,
    icon: &str,
    color: &str,
    location: &str,
    is_local: bool,
) {
    crate::editor::update_subject(id, name, simplified, teacher, icon, color, location, is_local)
}
fn editor_remove_subjects(ids_json: &str) -> i32 {
    crate::editor::remove_subjects(ids_json)
}
fn editor_add_day(day_of_week_json: &str, weeks_json: &str, date: &str) -> String {
    crate::editor::add_day(day_of_week_json, weeks_json, date)
}
fn editor_update_day(id: &str, day_of_week_json: &str, weeks_json: &str, date: &str) {
    crate::editor::update_day(id, day_of_week_json, weeks_json, date)
}
fn editor_remove_day(id: &str) {
    crate::editor::remove_day(id)
}
fn editor_duplicate_day(id: &str) -> String {
    crate::editor::duplicate_day(id)
}
fn editor_add_entry(
    day_id: &str,
    entry_type: &str,
    start_time: &str,
    end_time: &str,
    subject_id: &str,
    title: &str,
) -> String {
    crate::editor::add_entry(day_id, entry_type, start_time, end_time, subject_id, title)
}
fn editor_update_entry(
    id: &str,
    entry_type: &str,
    start_time: &str,
    end_time: &str,
    subject_id: &str,
    title: &str,
) {
    crate::editor::update_entry(id, entry_type, start_time, end_time, subject_id, title)
}
fn editor_remove_entry(id: &str) {
    crate::editor::remove_entry(id)
}
fn editor_find_override(entry_id: &str, day_of_week_json: &str, weeks_json: &str) -> String {
    crate::editor::find_override(entry_id, day_of_week_json, weeks_json)
}
fn editor_add_override(
    entry_id: &str,
    day_of_week_json: &str,
    weeks_json: &str,
    subject_id: &str,
    title: &str,
) -> bool {
    crate::editor::add_override(entry_id, day_of_week_json, weeks_json, subject_id, title)
}
fn editor_update_override(id: &str, subject_id: &str, title: &str) -> bool {
    crate::editor::update_override(id, subject_id, title)
}
fn editor_remove_override(id: &str) -> bool {
    crate::editor::remove_override(id)
}
fn editor_subject_name_by_id(id: &str) -> String {
    crate::editor::subject_name_by_id(id)
}
fn editor_effective_entries(week: i32) -> String {
    crate::editor::effective_entries(week as i64)
}
fn editor_override_title(entry_id: &str, week: i32, day_of_week: i32) -> String {
    crate::editor::get_override_title(entry_id, week as i64, day_of_week as i64)
}
fn editor_set_start_date(date: &str) -> bool {
    crate::editor::set_start_date(date)
}
fn editor_set_timeline_settings(date: &str, max_weeks: i32) -> bool {
    crate::editor::set_timeline_settings(date, max_weeks as i64)
}
fn editor_start_date() -> String {
    crate::editor::start_date()
}
fn editor_restore_default_subjects() -> bool {
    crate::editor::restore_default_subjects()
}
fn editor_max_week_cycle() -> i32 {
    crate::editor::max_week_cycle() as i32
}
fn editor_mark_saved() {
    crate::editor::mark_saved()
}

fn schedules_dir() -> std::path::PathBuf {
    crate::core_api::core_data_dir_path().join("configs").join("schedules")
}

fn import_validate(path: &str, format: &str) -> bool {
    crate::import::validate(path, format)
}

fn import_max_week_cycle(path: &str, format: &str) -> i32 {
    crate::import::max_week_cycle(path, format) as i32
}

fn import_schedule_file(
    path: &str,
    format: &str,
    name: &str,
    start_date: &str,
    max_weeks: i32,
) -> bool {
    match crate::import::import_file(path, format, name, start_date, max_weeks as i64, &schedules_dir()) {
        Ok(()) => {
            crate::core_api::core_load_schedule(name);
            true
        }
        Err(err) => {
            log::warn!("导入课表失败: {err}");
            false
        }
    }
}

fn export_cses(path: &str, target: &str) -> bool {
    match crate::import::export_cses(path, target) {
        Ok(()) => true,
        Err(err) => {
            log::warn!("导出课表失败: {err}");
            false
        }
    }
}
fn editor_save() -> bool {
    crate::editor::save()
}

// ---------------------------------------------------------------- 课表文件管理

fn core_schedules_list_json() -> String {
    crate::core_api::core_schedules_list_json()
}
fn core_manager_current_name() -> String {
    crate::core_api::core_manager_current_name()
}
fn core_manager_check_name(name: &str) -> bool {
    crate::core_api::core_manager_check_name(name)
}
fn core_manager_name_taken(name: &str) -> bool {
    crate::core_api::core_manager_name_taken(name)
}
fn core_manager_duplicate_pair(src: &str, dest: &str) -> bool {
    crate::core_api::core_manager_duplicate_pair(src, dest)
}
fn core_data_dir() -> String {
    crate::core_api::core_data_dir()
}
fn core_manager_create(name: &str, start_date: &str, max_weeks: i32) -> bool {
    crate::core_api::core_manager_create(name, start_date, max_weeks as i64)
}
fn core_manager_rename(old_name: &str, new_name: &str) -> bool {
    crate::core_api::core_manager_rename(old_name, new_name)
}
fn core_manager_duplicate(names_json: &str) -> bool {
    crate::core_api::core_manager_duplicate(names_json)
}
fn core_manager_delete(names_json: &str) -> bool {
    crate::core_api::core_manager_delete(names_json)
}
fn core_manager_save() -> bool {
    crate::core_api::core_manager_save()
}
fn core_manager_reload() {
    crate::core_api::core_manager_reload()
}
fn core_manager_export(names_json: &str, format: &str) -> bool {
    crate::core_api::core_manager_export(names_json, format)
}
fn core_open_schedules_folder() {
    crate::core_api::core_open_schedules_folder()
}

fn core_config_json() -> String {
    crate::core_api::core_config_json()
}
fn core_config_revision() -> u64 {
    crate::core_api::core_config_revision()
}
fn core_poll() -> u64 {
    crate::core_api::core_poll()
}
fn core_config_set(path: &str, value_json: &str) -> bool {
    crate::core_api::core_config_set(path, value_json)
}
fn core_config_is_locked(path: &str) -> bool {
    crate::core_api::core_config_is_locked(path)
}
fn core_runtime_json() -> String {
    crate::core_api::core_runtime_json()
}
fn core_datetime_json() -> String {
    crate::core_api::core_datetime_json()
}
fn core_qml_dir() -> String {
    crate::core_api::core_qml_dir()
}
fn core_assets_dir() -> String {
    crate::core_api::core_assets_dir()
}
fn core_schedules_json() -> String {
    crate::core_api::core_schedules_json()
}
fn core_load_schedule(name: &str) {
    crate::core_api::core_load_schedule(name)
}
fn core_reload() {
    crate::core_api::core_reload()
}
fn core_open_settings() {
    crate::core_api::core_open_settings()
}
fn core_open_window(kind: &str) {
    crate::core_api::core_open_window(kind)
}
fn core_close_window(kind: &str) {
    crate::core_api::core_close_window(kind)
}
fn core_quit() {
    crate::core_api::core_quit()
}

/// 把一个 C++ QObject 指针包成 QVariant（供上下文属性使用）。
fn object_variant<T>(ptr: *mut T) -> QVariant {
    let raw = ptr as *mut rinui_host::cxx_qt::QObject;
    // SAFETY: 指针由 Cw2Backend 持有并保证生命周期长于宿主引擎；
    // QVariant 只保存指针，不接管所有权。
    let holder = unsafe { QObjectMutPtr::from_raw(raw) };
    QVariant::from(&holder)
}

/// 弹出原版快捷面板（托盘点击）。
pub fn emit_toggle_panel() {
    ffi::cw2_emit_toggle_panel();
}

/// 延迟弹出快捷面板（调试用）。
pub fn schedule_open_panel(delay_ms: i32) {
    ffi::cw2_schedule_open_panel(delay_ms);
}

/// 抓取所有可见顶层窗口到 CW2_GRAB_DIR（调试用）。
pub fn grab_windows(delay_ms: i32) {
    ffi::cw2_grab_windows(delay_ms);
}

/// 把所有后端对象注册为 QML 根上下文属性（与原版 setContextProperty 一一对应）。
pub fn expose(host: &mut RinUIHost, backend: &ffi::Cw2Backend) -> Result<(), String> {
    let entries: [(&str, QVariant); 8] = [
        ("Configs", object_variant(backend.configs())),
        ("AppCentral", object_variant(backend.app_central())),
        ("WidgetsModel", object_variant(backend.widgets_model())),
        ("CWThemeManager", object_variant(backend.theme_manager())),
        ("PathManager", object_variant(backend.path_manager())),
        ("WindowManager", object_variant(backend.window_manager())),
        ("UtilsBackend", object_variant(backend.utils_backend())),
        ("PluginManager", object_variant(backend.plugin_manager())),
    ];
    for (name, value) in entries {
        host.set_context_property_variant(name, &value)
            .map_err(|err| format!("注册 {name} 失败: {err}"))?;
    }
    Ok(())
}