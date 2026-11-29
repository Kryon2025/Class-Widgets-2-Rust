//! 应用配置模型。
//!
//! 移植自 src/core/config/model.py（RootConfig 及其子模型）。
//! 使用 serde 默认值，缺失字段按原版默认值补全，未知字段忽略。

use serde::{Deserialize, Serialize};

pub type JsonData = serde_json::Value;

/// 根配置（对应 configs/configs.json）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RootConfig {
    pub app: AppConfig,
    pub locale: LocaleConfig,
    pub schedule: ScheduleConfig,
    pub preferences: PreferencesConfig,
    pub interactions: InteractionsConfig,
    pub plugins: PluginsConfig,
    pub network: NetworkConfig,
    pub notifications: NotificationsConfig,
}

impl Default for RootConfig {
    fn default() -> Self {
        Self {
            app: AppConfig::default(),
            locale: LocaleConfig::default(),
            schedule: ScheduleConfig::default(),
            preferences: PreferencesConfig::default(),
            interactions: InteractionsConfig::default(),
            plugins: PluginsConfig::default(),
            network: NetworkConfig::default(),
            notifications: NotificationsConfig::default(),
        }
    }
}

/// app 段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub debug_mode: bool,
    pub no_logs: bool,
    pub version: String,
    pub channel: String,
    pub tutorial_completed: bool,
    pub auto_startup: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            debug_mode: false,
            no_logs: false,
            version: crate::APP_VERSION.into(),
            channel: crate::APP_CHANNEL.into(),
            tutorial_completed: false,
            auto_startup: false,
        }
    }
}

/// locale 段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LocaleConfig {
    pub language: String,
}

impl Default for LocaleConfig {
    fn default() -> Self {
        Self {
            language: default_language(),
        }
    }
}

fn default_language() -> String {
    // 对应 QLocale.system().name()：读系统区域。
    std::env::var("LANG")
        .ok()
        .and_then(|v| v.split('.').next().map(|s| s.replace('-', "_")))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "zh_CN".into())
}

/// 小组件预设条目。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetEntry {
    #[serde(rename = "type_id")]
    pub type_id: String,
    #[serde(rename = "instance_id")]
    pub instance_id: String,
    #[serde(default)]
    pub settings: serde_json::Map<String, JsonData>,
}

/// schedule 段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleConfig {
    pub current_schedule: String,
    pub preparation_time: i64,
    pub default_duration: ScheduleDefaultDuration,
    pub time_offset: i64,
    pub reschedule_day: serde_json::Map<String, JsonData>,
    pub class_swap: serde_json::Map<String, JsonData>,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            current_schedule: "New Schedule 1".into(),
            preparation_time: 2,
            default_duration: ScheduleDefaultDuration::default(),
            time_offset: 0,
            reschedule_day: Default::default(),
            class_swap: Default::default(),
        }
    }
}

/// 课程默认时长（分钟）。原版字段名 class_ / break_。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleDefaultDuration {
    #[serde(rename = "class_")]
    pub class_: i64,
    #[serde(rename = "break_")]
    pub break_: i64,
    pub activity: i64,
}

impl Default for ScheduleDefaultDuration {
    fn default() -> Self {
        Self {
            class_: 40,
            break_: 10,
            activity: 30,
        }
    }
}

/// 对齐方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutAnchor {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Default for LayoutAnchor {
    fn default() -> Self {
        LayoutAnchor::TopCenter
    }
}

impl LayoutAnchor {
    pub fn as_str(self) -> &'static str {
        match self {
            LayoutAnchor::TopLeft => "top_left",
            LayoutAnchor::TopCenter => "top_center",
            LayoutAnchor::TopRight => "top_right",
            LayoutAnchor::BottomLeft => "bottom_left",
            LayoutAnchor::BottomCenter => "bottom_center",
            LayoutAnchor::BottomRight => "bottom_right",
        }
    }
    pub fn is_top(self) -> bool {
        matches!(self, LayoutAnchor::TopLeft | LayoutAnchor::TopCenter | LayoutAnchor::TopRight)
    }
    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "top_left" => LayoutAnchor::TopLeft,
            "top_right" => LayoutAnchor::TopRight,
            "bottom_left" => LayoutAnchor::BottomLeft,
            "bottom_center" => LayoutAnchor::BottomCenter,
            "bottom_right" => LayoutAnchor::BottomRight,
            _ => LayoutAnchor::TopCenter,
        }
    }
}

/// 窗口层级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZOrder {
    Top,
    Bottom,
    Normal,
}

impl Default for ZOrder {
    fn default() -> Self {
        ZOrder::Top
    }
}

/// 倒计时精度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountdownPrecision {
    Second,
    Minute,
}

impl Default for CountdownPrecision {
    fn default() -> Self {
        CountdownPrecision::Second
    }
}

/// 点击小组件触发的行为。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapAction {
    Hide,
    MiniMode,
    FloatingWidget,
}

impl Default for TapAction {
    fn default() -> Self {
        TapAction::Hide
    }
}

/// preferences 段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PreferencesConfig {
    pub current_theme: String,
    pub scale_factor: f64,
    pub opacity: f64,
    pub widget_corner_radius: f64,
    pub widgets_anchor: LayoutAnchor,
    pub widgets_offset_x: i64,
    pub widgets_offset_y: i64,
    pub widgets_layer: ZOrder,
    pub display: Option<String>,
    pub mini_mode: bool,
    pub lighting_effect: bool,
    pub countdown_precision: CountdownPrecision,
    #[serde(default = "default_shortcuts")]
    pub shortcuts: Vec<String>,
    #[serde(default = "default_widgets_presets")]
    pub widgets_presets: serde_json::Map<String, JsonData>,
    pub current_preset: String,
    pub font: String,
    pub font_weight: i64,
    pub floating_widget_x: Option<i64>,
    pub floating_widget_y: Option<i64>,
}

fn default_shortcuts() -> Vec<String> {
    vec![
        "com.classwidgets.settings".into(),
        "com.classwidgets.schedules".into(),
        "com.classwidgets.plugin-plaza".into(),
        "com.classwidgets.reschedule-day".into(),
        "com.classwidgets.class-swap".into(),
    ]
}

fn default_widgets_presets() -> serde_json::Map<String, JsonData> {
    use serde_json::json;
    let mut map = serde_json::Map::new();
    map.insert(
        "default".into(),
        json!([
            { "type_id": "classwidgets.time", "instance_id": "8ee721ef-ab36-4c23-834d-2c666a6739a3", "settings": {} },
            { "type_id": "classwidgets.dynamicNotification", "instance_id": "4ccfdd24-eac1-4be0-8a09-7271af818327", "settings": {} },
            { "type_id": "classwidgets.currentActivity", "instance_id": "87985398-2844-4c9e-b27d-6ea81cd0a2c6", "settings": {} }
        ]),
    );
    map
}

impl Default for PreferencesConfig {
    fn default() -> Self {
        Self {
            current_theme: "com.classwidgets.default".into(),
            scale_factor: 1.0,
            opacity: 1.0,
            widget_corner_radius: 22.0,
            widgets_anchor: LayoutAnchor::TopCenter,
            widgets_offset_x: 0,
            widgets_offset_y: 24,
            widgets_layer: ZOrder::Top,
            display: None,
            mini_mode: false,
            lighting_effect: true,
            countdown_precision: CountdownPrecision::Second,
            shortcuts: default_shortcuts(),
            widgets_presets: default_widgets_presets(),
            current_preset: "default".into(),
            font: "Microsoft YaHei".into(),
            font_weight: 600,
            floating_widget_x: None,
            floating_widget_y: None,
        }
    }
}

/// interactions.hide 段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HideInteractionsConfig {
    pub state: bool,
    pub in_class: bool,
    pub clicked: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub action: TapAction,
}

impl Default for HideInteractionsConfig {
    fn default() -> Self {
        Self {
            state: false,
            in_class: false,
            clicked: true,
            maximized: false,
            fullscreen: false,
            action: TapAction::Hide,
        }
    }
}

/// interactions 段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InteractionsConfig {
    pub hover_fade: bool,
    pub hide: HideInteractionsConfig,
    pub tapped_action: TapAction,
}

impl Default for InteractionsConfig {
    fn default() -> Self {
        Self {
            hover_fade: false,
            hide: HideInteractionsConfig::default(),
            tapped_action: TapAction::Hide,
        }
    }
}

/// plugins 段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginsConfig {
    pub enabled: Vec<String>,
    pub configs: serde_json::Map<String, JsonData>,
    pub pending_operations: Vec<JsonData>,
    pub auto_check_plaza_updates: bool,
    pub auto_install_plaza_updates: bool,
}

impl Default for PluginsConfig {
    fn default() -> Self {
        Self {
            enabled: vec!["builtin.classwidgets.widgets".into()],
            configs: Default::default(),
            pending_operations: vec![],
            auto_check_plaza_updates: true,
            auto_install_plaza_updates: false,
        }
    }
}

/// network 段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkConfig {
    #[serde(default = "default_mirrors")]
    pub mirrors: serde_json::Map<String, JsonData>,
    pub current_mirror: String,
    pub mirror_enabled: bool,
    pub releases_url: String,
    pub auto_check_updates: bool,
    pub plaza_url: String,
}

fn default_mirrors() -> serde_json::Map<String, JsonData> {
    use serde_json::json;
    let mut map = serde_json::Map::new();
    map.insert("gh_proxy".into(), json!("https://gh-proxy.com/"));
    map.insert("gitfast".into(), json!("https://gitfast.top/"));
    map
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            mirrors: default_mirrors(),
            current_mirror: "gh_proxy".into(),
            mirror_enabled: true,
            releases_url: "https://api.github.com/repos/Kryon2025/Class-Widgets-2-Rust/releases".into(),
            auto_check_updates: true,
            plaza_url: "https://plaza.cw.rinlit.cn".into(),
        }
    }
}

/// 单个通知提供者配置。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationProviderConfig {
    pub enabled: bool,
    pub use_system_notify: bool,
    pub use_app_notify: bool,
}

impl Default for NotificationProviderConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            use_system_notify: false,
            use_app_notify: true,
        }
    }
}

/// notifications 段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationsConfig {
    pub enabled: bool,
    pub default_sound: Option<String>,
    pub volume: f64,
    pub providers: serde_json::Map<String, JsonData>,
    pub default_duration: i64,
    #[serde(default = "default_level_sounds")]
    pub level_sounds: serde_json::Map<String, JsonData>,
}

fn default_level_sounds() -> serde_json::Map<String, JsonData> {
    use serde_json::json;
    let mut map = serde_json::Map::new();
    map.insert("0".into(), json!(""));
    map.insert("1".into(), json!(""));
    map.insert("2".into(), json!(""));
    map.insert("3".into(), json!(""));
    map
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_sound: None,
            volume: 0.7,
            providers: Default::default(),
            default_duration: 8000,
            level_sounds: default_level_sounds(),
        }
    }
}
