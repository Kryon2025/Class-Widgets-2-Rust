//! ScheduleBackend：把课表运行时与配置暴露给 QML 的 QObject。
//!
//! 对应 Python 版 AppCentral 暴露给 QML 的 scheduleRuntime / configs 上下文，
//! 并承担：配置写回（ConfigStore）、二级设置窗口、托盘动作执行。

use chrono::{Datelike, Timelike};
use cw2_core::config_store::ConfigStore;
use cw2_core::schedule::model::ScheduleData;
use cw2_core::schedule::parser::{ParseError, ScheduleParser};
use cw2_core::schedule::runtime::ScheduleRuntime;
use cw2_core::schedule::service::{ScheduleServices, ScheduleSettings};
use cxx_qt::CxxQtType;
use rinui_host::cxx_qt_lib::{QVariant, QString};
use rinui_host::{HostHandle, QmlSource, RootId};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::SystemTime;

#[cxx_qt::bridge(namespace = "cw2_app")]
pub mod qobject {
    #[namespace = ""]
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = rinui_host::cxx_qt_lib::QString;

        include!("backend_factory.h");
        pub fn cw2_schedule_backend_new() -> UniquePtr<ScheduleBackend>;
    }

    extern "RustQt" {
        #[qobject]
        type ScheduleBackend = super::ScheduleBackendRust;

        /// 刷新运行时并返回 JSON 快照（QML 每 500ms 调用）；同时轮询托盘动作。
        #[qinvokable]
        #[cxx_name = "tick"]
        fn tick(self: Pin<&mut ScheduleBackend>) -> QString;

        /// 返回 {year,month,day,weekday,hour,minute,second} 的 JSON。
        #[qinvokable]
        #[cxx_name = "getDateTime"]
        fn get_date_time(self: &ScheduleBackend) -> QString;

        /// 返回 preferences 段 JSON。
        #[qinvokable]
        #[cxx_name = "getPreferences"]
        fn get_preferences(self: &ScheduleBackend) -> QString;

        /// 返回整份 RootConfig JSON（设置窗口用）。
        #[qinvokable]
        #[cxx_name = "getConfig"]
        fn get_config(self: &ScheduleBackend) -> QString;

        /// 按点号路径写入配置并落盘（value 为 JSON 编码），返回是否成功。
        #[qinvokable]
        #[cxx_name = "setPreference"]
        fn set_preference(self: Pin<&mut ScheduleBackend>, path: QString, value: QString) -> bool;

        /// 打开（或前置）设置窗口。
        #[qinvokable]
        #[cxx_name = "openSettings"]
        fn open_settings(self: Pin<&mut ScheduleBackend>);

        /// 重新加载配置与课表文件。
        #[qinvokable]
        #[cxx_name = "reload"]
        fn reload(self: Pin<&mut ScheduleBackend>);

        /// 数据目录（configs 所在目录）。
        #[qinvokable]
        #[cxx_name = "dataDir"]
        fn data_dir(self: &ScheduleBackend) -> QString;
    }
}

pub use qobject::ScheduleBackend;

#[derive(Default)]
pub struct ScheduleBackendRust {
    data_dir: Option<PathBuf>,
    /// 配置存储（读写 configs.json，保留未知字段）
    store: Option<ConfigStore>,
    config_mtime: Option<SystemTime>,
    schedule_path: Option<PathBuf>,
    schedule_mtime: Option<SystemTime>,
    schedule: Option<ScheduleData>,
    runtime: ScheduleRuntime,
    /// 配置重载计数（QML 用它感知需要重新读取配置）
    config_generation: u64,
    /// 主机句柄（开设置窗口 / 退出）
    host: Option<HostHandle>,
    /// 设置窗口 QML 路径
    settings_qml: Option<PathBuf>,
    /// 已打开的设置窗口根对象
    settings_root: Option<RootId>,
    /// 托盘请求切换主窗口可见性（下次 tick 返回给 QML）
    pending_toggle: bool,
}

/// 解析数据目录：CW2_DATA_DIR > 可移植(PORTABLE) > %LOCALAPPDATA% > ./data
pub fn resolve_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CW2_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if parent.join("PORTABLE").is_file() {
                return parent.join("data");
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.is_empty() {
            return PathBuf::from(local).join("Class_Widgets_2");
        }
    }
    PathBuf::from("data")
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

impl ScheduleBackend {
    /// 注入主机句柄与设置窗口路径（expose 之前调用）。
    pub fn attach_context(mut self: Pin<&mut Self>, host: HostHandle, settings_qml: PathBuf) {
        let mut rust = self.as_mut().rust_mut();
        rust.host = Some(host);
        rust.settings_qml = Some(settings_qml);
    }

    pub fn tick(self: Pin<&mut Self>) -> QString {
        let mut rust = self.rust_mut();
        rust.ensure_loaded();
        rust.drain_tray_actions();
        let json = rust.build_tick_json();
        QString::from(json.as_str())
    }

    pub fn get_date_time(&self) -> QString {
        let now = cw2_core::schedule::service::now_local();
        let json = serde_json::json!({
            "year": now.year(),
            "month": now.month(),
            "day": now.day(),
            "weekday": now.weekday().num_days_from_monday() + 1, // 1=周一..7=周日
            "hour": now.hour(),
            "minute": now.minute(),
            "second": now.second(),
        })
        .to_string();
        QString::from(json.as_str())
    }

    pub fn get_preferences(&self) -> QString {
        let json = self
            .rust()
            .store
            .as_ref()
            .map(|s| serde_json::to_string(&s.config.preferences).unwrap_or_else(|_| "{}".into()))
            .unwrap_or_else(|| "{}".into());
        QString::from(json.as_str())
    }

    pub fn get_config(&self) -> QString {
        let json = self
            .rust()
            .store
            .as_ref()
            .map(|s| serde_json::to_string(&s.config).unwrap_or_else(|_| "{}".into()))
            .unwrap_or_else(|| "{}".into());
        QString::from(json.as_str())
    }

    pub fn set_preference(self: Pin<&mut Self>, path: QString, value: QString) -> bool {
        let path = path.to_string();
        let value_str = value.to_string();
        // value 按 JSON 解析（QML 侧 JSON.stringify）；失败则按字符串处理
        let value_json = serde_json::from_str(&value_str)
            .unwrap_or(serde_json::Value::String(value_str.clone()));

        let mut rust = self.rust_mut();
        let Some(store) = rust.store.as_mut() else {
            return false;
        };
        if let Err(err) = store.set(&path, value_json) {
            log::warn!("配置写入被拒绝: {err}");
            return false;
        }
        if let Err(err) = store.save() {
            log::error!("配置保存失败: {err}");
            return false;
        }
        rust.config_mtime = mtime(store.path());
        rust.config_generation = rust.config_generation.wrapping_add(1);
        rust.apply_settings();
        if path == "schedule.current_schedule" {
            rust.load_schedule();
        }
        log::info!("配置已写入: {path} = {value_str}");
        true
    }

    pub fn open_settings(self: Pin<&mut Self>) {
        self.rust_mut().open_settings_inner();
    }

    pub fn reload(self: Pin<&mut Self>) {
        let mut rust = self.rust_mut();
        rust.config_mtime = None;
        rust.schedule_mtime = None;
        rust.load_config();
        rust.load_schedule();
    }

    pub fn data_dir(&self) -> QString {
        let dir = self
            .rust()
            .data_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        QString::from(dir.as_str())
    }
}

impl ScheduleBackendRust {
    /// 首次初始化：解析数据目录、加载配置与课表；之后按 mtime 热重载。
    fn ensure_loaded(&mut self) {
        if self.data_dir.is_none() {
            let dir = resolve_data_dir();
            self.data_dir = Some(dir);
            self.load_config();
            self.load_schedule();
        }
        // 文件热重载：配置或课表被外部修改时自动重读
        let config_path = self.store.as_ref().map(|s| s.path().to_path_buf());
        let config_changed = match (&config_path, self.config_mtime) {
            (Some(p), Some(old)) => mtime(p).map(|m| m > old).unwrap_or(false),
            (Some(p), None) => p.exists(),
            _ => false,
        };
        if config_changed {
            self.load_config();
            self.load_schedule(); // current_schedule 可能变了
        } else {
            let schedule_changed = match (&self.schedule_path, self.schedule_mtime) {
                (Some(p), Some(old)) => mtime(p).map(|m| m > old).unwrap_or(false),
                (Some(p), None) => p.exists(),
                _ => false,
            };
            if schedule_changed {
                self.load_schedule();
            }
        }
    }

    fn load_config(&mut self) {
        let Some(dir) = self.data_dir.clone() else {
            return;
        };
        let path = dir.join("configs").join("configs.json");
        if path.exists() {
            log::info!("配置已加载: {}", path.display());
        } else {
            log::info!("configs.json 不存在，使用默认配置: {}", path.display());
        }
        self.store = Some(ConfigStore::load(&path));
        self.config_generation = self.config_generation.wrapping_add(1);
        self.apply_settings();
        self.config_mtime = mtime(&path);
    }

    fn apply_settings(&mut self) {
        let Some(store) = &self.store else {
            return;
        };
        let s = &store.config.schedule;
        self.runtime.settings = ScheduleSettings {
            reschedule_day: s.reschedule_day.clone(),
            class_swap: s.class_swap.clone(),
            preparation_time: s.preparation_time,
            time_offset: s.time_offset,
        };
    }

    fn load_schedule(&mut self) {
        let Some(dir) = self.data_dir.clone() else {
            return;
        };
        let name = self
            .store
            .as_ref()
            .map(|s| s.config.schedule.current_schedule.clone())
            .unwrap_or_else(|| "New Schedule 1".into());
        let path = dir.join("configs").join("schedules").join(format!("{name}.json"));
        self.schedule_path = Some(path.clone());
        match ScheduleParser::load(&path) {
            Ok(schedule) => {
                log::info!("课表已加载: {}", path.display());
                self.runtime.set_schedule(schedule.clone());
                self.schedule = Some(schedule);
            }
            Err(ParseError::NotFound(_)) => {
                log::warn!("课表文件不存在: {}", path.display());
                self.runtime.schedule = None;
                self.schedule = None;
            }
            Err(err) => {
                log::error!("课表加载失败: {err}");
                self.runtime.schedule = None;
                self.schedule = None;
            }
        }
        self.schedule_mtime = mtime(&path);
    }

    /// 打开（或前置）设置窗口；已打开则复用。
    fn open_settings_inner(&mut self) {
        let Some(host) = self.host.clone() else {
            log::warn!("HostHandle 未注入，无法打开设置窗口");
            return;
        };
        // 已有存活窗口 → 置为可见并前置
        if let Some(id) = self.settings_root {
            if host.is_root_alive(id) {
                let shown = host.set_root_property(
                    id,
                    "visible",
                    &QVariant::from(&true),
                );
                if shown.is_ok() {
                    return;
                }
            }
        }
        let Some(path) = self.settings_qml.clone() else {
            log::warn!("设置窗口 QML 路径未配置");
            return;
        };
        match host.load_secondary_window(&QmlSource::File(path)) {
            Ok(loaded) => {
                log::info!("设置窗口已打开");
                self.settings_root = Some(loaded.root_id);
            }
            Err(err) => log::error!("打开设置窗口失败: {err}"),
        }
    }

    /// 轮询并执行托盘动作（tick 内调用，保证在 Qt 主线程）。
    fn drain_tray_actions(&mut self) {
        for action in crate::tray::poll_actions() {
            // 托盘动作统一由 core_api 的轮询处理（这里消费掉避免重复）
            let _ = action;
        }
    }

    fn build_tick_json(&mut self) -> String {
        let result = self.runtime.refresh();
        let snap = &result.snapshot;
        let subjects = self
            .schedule
            .as_ref()
            .map(|s| s.subjects.as_slice())
            .unwrap_or(&[]);

        let entry_json = |e: &cw2_core::schedule::model::Entry| {
            serde_json::json!({
                "id": e.id,
                "type": e.entry_type.as_str(),
                "startTime": e.start_time,
                "endTime": e.end_time,
                "title": e.title,
                "subjectId": e.subject_id,
            })
        };

        let subject_json = |sid: &Option<String>| -> serde_json::Value {
            match sid.as_deref().and_then(|id| ScheduleServices::get_subject(id, subjects)) {
                Some(sub) => serde_json::json!({
                    "name": sub.name,
                    "simplifiedName": sub.simplified_name,
                    "teacher": sub.teacher,
                    "icon": sub.icon,
                    "color": sub.color,
                    "location": sub.location,
                    "isLocalClassroom": sub.is_local_classroom,
                }),
                None => serde_json::Value::Null,
            }
        };

        let next: Vec<serde_json::Value> = snap
            .next_entries
            .iter()
            .map(|e| {
                let mut v = entry_json(e);
                v["subject"] = subject_json(&e.subject_id);
                if let Some(obj) = v.as_object_mut() {
                    if let Some(sub) = e
                        .subject_id
                        .as_deref()
                        .and_then(|id| ScheduleServices::get_subject(id, subjects))
                    {
                        obj.insert("subjectName".into(), serde_json::json!(sub.name));
                    }
                }
                v
            })
            .collect();

        let day_entries: Vec<serde_json::Value> = snap
            .current_day
            .as_ref()
            .map(|day| {
                ScheduleServices::get_all_entries(day)
                    .into_iter()
                    .map(|e| {
                        let mut v = entry_json(e);
                        if let Some(sub) = e
                            .subject_id
                            .as_deref()
                            .and_then(|id| ScheduleServices::get_subject(id, subjects))
                        {
                            if let Some(obj) = v.as_object_mut() {
                                obj.insert("subjectName".into(), serde_json::json!(sub.name));
                            }
                        }
                        v
                    })
                    .collect()
            })
            .unwrap_or_default();

        let remaining_min = snap.remaining_seconds.div_euclid(60).max(0);
        let remaining_sec = snap.remaining_seconds.rem_euclid(60);

        let schedule_name = self
            .store
            .as_ref()
            .map(|s| s.config.schedule.current_schedule.clone())
            .unwrap_or_default();
        let schedule_exists = self.schedule.is_some();
        // 托盘「显示/隐藏」请求：一次性返回给 QML
        let toggle = self.pending_toggle;
        self.pending_toggle = false;

        serde_json::json!({
            "hasSchedule": schedule_exists,
            "scheduleName": schedule_name,
            "configGeneration": self.config_generation,
            "toggleVisible": toggle,
            "dayOfWeek": snap.day_of_week,
            "week": snap.current_week,
            "cycleWeek": snap.current_week_of_cycle,
            "time": snap.offset_time.format("%H:%M:%S").to_string(),
            "date": snap.offset_time.format("%Y-%m-%d").to_string(),
            "status": snap.current_status.as_str(),
            "entry": snap.current_entry.as_ref().map(entry_json),
            "subject": subject_json(
                &snap.current_entry.as_ref().and_then(|e| e.subject_id.clone())
            ),
            "title": snap.current_title,
            "remaining": { "minute": remaining_min, "second": remaining_sec },
            "progress": snap.progress,
            "nextEntries": next,
            "dayEntries": day_entries,
            "entryChanged": result.entry_changed,
            "statusChanged": result.status_changed,
        })
        .to_string()
    }
}