//! Class Widgets 2 核心逻辑（Rust 移植）。
//!
//! 对应 Python 版 src/core/：
//! - week：周次 / 周期计算与周规则判定（calculator.py + schedule/model.py 周规则部分）
//! - schedule：课表数据模型、解析器、服务层、运行时（model.py / parser / service.py / runtime.py）
//! - config：应用配置模型（config/model.py）

pub mod config;
pub mod config_store;
pub mod schedule;
pub mod week;

/// 应用版本（对应 src.__version__）。
pub const APP_VERSION: &str = "2.0.0.dev20261129";
/// 版本通道（对应 src.__version_type__）。
pub const APP_CHANNEL: &str = "alpha";
