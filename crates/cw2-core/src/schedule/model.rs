//! 课表数据模型。
//!
//! 移植自 src/core/schedule/model.py。

use crate::week::{WeekRule, SCHEDULE_SCHEMA_VERSION};
use serde::{Deserialize, Serialize};

/// 条目类型（EntryType）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryType {
    Class,
    Break,
    Activity,
    Free,
    Preparation,
}

impl EntryType {
    pub fn as_str(self) -> &'static str {
        match self {
            EntryType::Class => "class",
            EntryType::Break => "break",
            EntryType::Activity => "activity",
            EntryType::Free => "free",
            EntryType::Preparation => "preparation",
        }
    }
}

impl std::fmt::Display for EntryType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 科目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub simplified_name: Option<String>,
    #[serde(default)]
    pub teacher: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default = "default_true")]
    pub is_local_classroom: bool,
}

fn default_true() -> bool {
    true
}

/// 时间线条目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    #[serde(rename = "type")]
    pub entry_type: EntryType,
    #[serde(rename = "startTime")]
    pub start_time: String,
    #[serde(rename = "endTime")]
    pub end_time: String,
    #[serde(default, rename = "subjectId")]
    pub subject_id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

/// 一天的时间线。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    pub id: String,
    pub entries: Vec<Entry>,
    /// 1~7；缺省为 null
    #[serde(default, rename = "dayOfWeek")]
    pub day_of_week: Option<DayOfWeek>,
    #[serde(default)]
    pub weeks: Option<WeekRule>,
    #[serde(default)]
    pub date: Option<String>,
}

/// dayOfWeek：单个数字或列表（原版 QML 两种都可能给）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DayOfWeek {
    One(i64),
    Many(Vec<i64>),
}

impl DayOfWeek {
    pub fn contains(&self, weekday: i64) -> bool {
        match self {
            DayOfWeek::One(n) => *n == weekday,
            DayOfWeek::Many(list) => list.contains(&weekday),
        }
    }
    /// 归一化为列表（原版 model_copy 前的兼容处理）。
    pub fn to_list(&self) -> Vec<i64> {
        match self {
            DayOfWeek::One(n) => vec![*n],
            DayOfWeek::Many(list) => list.clone(),
        }
    }
}

/// 课表元信息。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaInfo {
    pub id: String,
    #[serde(default = "default_schema_version")]
    pub version: i64,
    #[serde(rename = "maxWeekCycle")]
    pub max_week_cycle: i64,
    #[serde(rename = "startDate")]
    pub start_date: String,
}

fn default_schema_version() -> i64 {
    SCHEDULE_SCHEMA_VERSION
}

/// 覆盖条目（单课临时调整）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timetable {
    pub id: String,
    #[serde(rename = "entryId")]
    pub entry_id: String,
    #[serde(default, rename = "dayOfWeek")]
    pub day_of_week: Option<DayOfWeek>,
    #[serde(default)]
    pub weeks: Option<WeekRule>,
    #[serde(default, rename = "subjectId")]
    pub subject_id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, rename = "startTime")]
    pub start_time: Option<String>,
    #[serde(default, rename = "endTime")]
    pub end_time: Option<String>,
}

/// 完整课表数据。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleData {
    pub meta: MetaInfo,
    #[serde(default)]
    pub subjects: Vec<Subject>,
    #[serde(default)]
    pub days: Vec<Timeline>,
    #[serde(default)]
    pub overrides: Vec<Timetable>,
}

impl ScheduleData {
    /// 校验结构合法性（对应 ScheduleParser.validate + 版本检查）。
    pub fn validate(data: &serde_json::Value) -> bool {
        let Some(meta) = data.get("meta") else {
            return false;
        };
        meta.get("version").is_some() && meta.get("startDate").is_some()
    }
}
