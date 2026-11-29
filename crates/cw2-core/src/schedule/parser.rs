//! 课表解析器。
//!
//! 移植自 src/core/parser/schedule.py。

use super::model::ScheduleData;
use crate::week::SCHEDULE_SCHEMA_VERSION;
use std::path::Path;

#[derive(Debug)]
pub enum ParseError {
    NotFound(String),
    Invalid(String),
    SchemaVersion(i64),
    Json(serde_json::Error),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::NotFound(p) => write!(f, "Schedule File not found: {p}"),
            ParseError::Invalid(msg) => write!(f, "Invalid Schedule File: {msg}"),
            ParseError::SchemaVersion(v) => {
                write!(f, "Unsupported schema version: {v}")
            }
            ParseError::Json(e) => write!(f, "JSON Decode Error: {e}"),
        }
    }
}

impl std::error::Error for ParseError {}

pub struct ScheduleParser;

impl ScheduleParser {
    /// 加载并校验课表文件。
    pub fn load(path: &Path) -> Result<ScheduleData, ParseError> {
        let raw = std::fs::read_to_string(path)
            .map_err(|_| ParseError::NotFound(path.display().to_string()))?;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ParseError::Invalid("empty file".into()));
        }
        let value: serde_json::Value =
            serde_json::from_str(trimmed).map_err(ParseError::Json)?;
        if !ScheduleData::validate(&value) {
            return Err(ParseError::Invalid("missing meta/version/startDate".into()));
        }
        let schedule: ScheduleData =
            serde_json::from_value(value).map_err(|e| ParseError::Invalid(e.to_string()))?;
        if schedule.meta.version != SCHEDULE_SCHEMA_VERSION {
            return Err(ParseError::SchemaVersion(schedule.meta.version));
        }
        Ok(schedule)
    }
}
