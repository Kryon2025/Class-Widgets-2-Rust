//! 课表运行时状态机。
//!
//! 移植自 src/core/schedule/runtime.py（不含 Qt 通知部分，状态变化通过事件返回）。

use super::model::{Entry, EntryType, MetaInfo, ScheduleData, Subject, Timeline};
use super::service::{now_local, ScheduleServices, ScheduleSettings};
use crate::week;
use chrono::{Datelike, NaiveDateTime, Timelike};

/// 一次刷新产生的状态快照。
#[derive(Debug, Clone)]
pub struct RuntimeSnapshot {
    pub current_time: NaiveDateTime,
    /// 应用 time_offset 后的内部计算时间
    pub offset_time: NaiveDateTime,
    pub day_of_week: i64,
    /// 自开学起的绝对周次
    pub current_week: i64,
    /// 周期内第几周
    pub current_week_of_cycle: i64,
    pub time_offset: i64,
    pub current_day: Option<Timeline>,
    pub current_entry: Option<Entry>,
    pub next_entries: Vec<Entry>,
    /// 剩余秒数
    pub remaining_seconds: i64,
    /// 当前条目进度 0.0 ~ 1.0（无当前条目时为 1.0）
    pub progress: f64,
    pub current_status: EntryType,
    pub current_subject: Option<Subject>,
    pub current_title: String,
    pub schedule_meta: Option<MetaInfo>,
}

impl Default for RuntimeSnapshot {
    fn default() -> Self {
        let now = now_local();
        Self {
            current_time: now,
            offset_time: now,
            day_of_week: 0,
            current_week: 0,
            current_week_of_cycle: 0,
            time_offset: 0,
            current_day: None,
            current_entry: None,
            next_entries: vec![],
            remaining_seconds: 0,
            progress: 0.0,
            current_status: EntryType::Free,
            current_subject: None,
            current_title: String::new(),
            schedule_meta: None,
        }
    }
}

/// 课表运行时：持有课表与配置，按需刷新出快照。
pub struct ScheduleRuntime {
    pub schedule: Option<ScheduleData>,
    pub settings: ScheduleSettings,
    previous_entry_id: Option<String>,
    previous_status: EntryType,
}

/// 刷新结果：快照 + 是否发生状态切换（用于触发通知）。
pub struct RefreshResult {
    pub snapshot: RuntimeSnapshot,
    /// 当前条目发生变化
    pub entry_changed: bool,
    /// 状态切换（含从无到有）
    pub status_changed: bool,
    /// 上一个状态（status_changed 时有效）
    pub previous_status: EntryType,
}

impl Default for ScheduleRuntime {
    fn default() -> Self {
        Self::new(ScheduleSettings::default())
    }
}

impl ScheduleRuntime {
    pub fn new(settings: ScheduleSettings) -> Self {
        Self {
            schedule: None,
            settings,
            previous_entry_id: None,
            previous_status: EntryType::Free,
        }
    }

    pub fn set_schedule(&mut self, schedule: ScheduleData) {
        self.schedule = Some(schedule);
    }

    /// 用当前时间刷新状态。
    pub fn refresh(&mut self) -> RefreshResult {
        self.refresh_at(now_local())
    }

    /// 用指定时间刷新（便于测试）。
    pub fn refresh_at(&mut self, now: NaiveDateTime) -> RefreshResult {
        let time_offset = self.settings.time_offset;
        let offset_time = now + chrono::Duration::seconds(time_offset);

        let mut snapshot = RuntimeSnapshot {
            current_time: now,
            offset_time,
            time_offset,
            ..RuntimeSnapshot::default()
        };

        let Some(schedule) = &self.schedule else {
            snapshot.current_status = EntryType::Free;
            let entry_changed = self.previous_entry_id.is_some();
            let status_changed = self.previous_status != EntryType::Free;
            self.previous_entry_id = None;
            self.previous_status = EntryType::Free;
            return RefreshResult {
                snapshot,
                entry_changed,
                status_changed,
                previous_status: self.previous_status,
            };
        };

        // 时间 / 周次
        snapshot.day_of_week = offset_time.weekday().num_days_from_monday() as i64 + 1;
        snapshot.current_week =
            week::get_week_number(&schedule.meta.start_date, (offset_time.year(), offset_time.month(), offset_time.day()));
        snapshot.current_week_of_cycle =
            week::get_cycle_week(snapshot.current_week, schedule.meta.max_week_cycle.max(1));
        snapshot.schedule_meta = Some(schedule.meta.clone());

        // 当天日程
        let day = ScheduleServices::get_day_entries(schedule, offset_time, &self.settings);
        if let Some(day) = &day {
            snapshot.current_entry = ScheduleServices::get_current_entry(day, offset_time).cloned();
            snapshot.next_entries = ScheduleServices::get_next_entries(day, offset_time)
                .into_iter()
                .cloned()
                .collect();
            snapshot.remaining_seconds =
                ScheduleServices::get_remaining_time(day, offset_time).num_seconds();
            snapshot.current_status =
                ScheduleServices::get_current_status(day, offset_time, self.settings.preparation_time);
            snapshot.current_subject =
                ScheduleServices::get_current_subject(day, &schedule.subjects, offset_time)
                    .cloned();
            snapshot.current_title = snapshot
                .current_entry
                .as_ref()
                .and_then(|e| e.title.clone())
                .unwrap_or_default();
            snapshot.current_day = Some(day.clone());
        } else {
            snapshot.current_status = EntryType::Free;
        }

        snapshot.progress = Self::progress_percent(snapshot.current_entry.as_ref(), offset_time);

        // 变化检测
        let current_id = snapshot.current_entry.as_ref().map(|e| e.id.clone());
        let entry_changed = current_id != self.previous_entry_id;
        let status_changed = snapshot.current_status != self.previous_status;
        let previous_status = self.previous_status;
        self.previous_entry_id = current_id;
        self.previous_status = snapshot.current_status;

        RefreshResult {
            snapshot,
            entry_changed,
            status_changed,
            previous_status,
        }
    }

    /// 当前条目进度（对应 runtime.get_progress_percent）。
    pub fn progress_percent(entry: Option<&Entry>, now: NaiveDateTime) -> f64 {
        let Some(entry) = entry else {
            return 1.0;
        };
        let (Some(start), Some(end)) = (
            super::service::parse_hm(&entry.start_time),
            super::service::parse_hm(&entry.end_time),
        ) else {
            return 1.0;
        };
        let Some(start_dt) = now.date().and_hms_opt(start.hour(), start.minute(), 0) else {
            return 1.0;
        };
        let Some(end_dt) = now.date().and_hms_opt(end.hour(), end.minute(), 0) else {
            return 1.0;
        };
        if now <= start_dt {
            return 0.0;
        }
        if now >= end_dt {
            return 1.0;
        }
        let total = (end_dt - start_dt).num_seconds().max(1) as f64;
        let elapsed = (now - start_dt).num_seconds().max(0) as f64;
        (elapsed / total * 100.0).round() / 100.0
    }
}

