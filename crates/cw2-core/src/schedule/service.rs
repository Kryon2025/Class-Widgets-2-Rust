//! 课表服务层：按当前时间计算当天条目、当前/下一条目、剩余时间、状态。
//!
//! 移植自 src/core/schedule/service.py。

use super::model::{Entry, EntryType, ScheduleData, Subject, Timeline};
use crate::week;
use chrono::{Datelike, Local, NaiveDateTime, Timelike};

/// 运行时需要读取的配置切片（对应 AppCentral.configs.schedule）。
#[derive(Debug, Clone, Default)]
pub struct ScheduleSettings {
    /// 调休映射：date(YYYY-MM-DD) -> weekday(1-7)
    pub reschedule_day: serde_json::Map<String, serde_json::Value>,
    /// 临时换课：{date, day_of_week, week_of_cycle}
    pub class_swap: serde_json::Map<String, serde_json::Value>,
    /// 课前预备时长（分钟）
    pub preparation_time: i64,
    /// 时差偏移（秒）
    pub time_offset: i64,
}

pub struct ScheduleServices;

impl ScheduleServices {
    /// 返回当前日期对应的 Timeline（深拷贝、合并同星期多条、应用 override）。
    ///
    /// 带 date 的 Timeline 是指定日期时间线，优先于按星期和周次匹配的时间线。
    pub fn get_day_entries(
        schedule: &ScheduleData,
        now: NaiveDateTime,
        settings: &ScheduleSettings,
    ) -> Option<Timeline> {
        let date_str = now.format("%Y-%m-%d").to_string();

        // 指定日期时间线优先，不受 dayOfWeek/weeks 限制。
        let matched_day = schedule.days.iter().find(|d| d.date.as_deref() == Some(date_str.as_str()));

        let absolute_week = week::get_week_number(&schedule.meta.start_date, (now.year(), now.month(), now.day()));

        // 调休处理：优先使用调休映射表
        let weekday: i64 = match settings.reschedule_day.get(&date_str) {
            Some(v) => v.as_i64().unwrap_or_else(|| now.weekday().num_days_from_monday() as i64 + 1),
            None => now.weekday().num_days_from_monday() as i64 + 1,
        };

        let max_week_cycle = schedule.meta.max_week_cycle.max(1);
        let mut cycle_week = week::get_cycle_week(absolute_week, max_week_cycle);

        // 临时换课
        if settings.class_swap.get("date").and_then(|v| v.as_str()) == Some(date_str.as_str()) {
            if let Some(sw) = settings.class_swap.get("day_of_week").and_then(|v| v.as_i64()) {
                if (1..=7).contains(&sw) {
                    // weekday 被换课覆盖
                    return Self::build_day(
                        schedule,
                        now,
                        sw,
                        absolute_week,
                        max_week_cycle,
                        settings,
                        matched_day,
                        cycle_week_override(settings, cycle_week),
                    );
                }
            }
            if let Some(sw) = settings.class_swap.get("week_of_cycle").and_then(|v| v.as_i64()) {
                if (1..=max_week_cycle).contains(&sw) {
                    cycle_week = sw;
                }
            }
        }

        Self::build_day(
            schedule,
            now,
            weekday,
            absolute_week,
            max_week_cycle,
            settings,
            matched_day,
            Some(cycle_week),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build_day(
        schedule: &ScheduleData,
        _now: NaiveDateTime,
        weekday: i64,
        absolute_week: i64,
        max_week_cycle: i64,
        _settings: &ScheduleSettings,
        matched_day: Option<&Timeline>,
        cycle_week: Option<i64>,
    ) -> Option<Timeline> {
        let matched_days: Vec<&Timeline> = match matched_day {
            Some(day) => vec![day],
            None => {
                // 同一星期可有多条 Timeline（各自带 weeks 规则），全部作为当天基础合并；
                // 纯独立时间线（指定周/日期）据此可与普通周骨架并存。
                schedule
                    .days
                    .iter()
                    .filter(|day| {
                        day.date.is_none()
                            && day
                                .day_of_week
                                .as_ref()
                                .is_some_and(|d| d.contains(weekday))
                            && week::is_in_week(
                                day.weeks.as_ref(),
                                absolute_week,
                                max_week_cycle,
                                cycle_week,
                            )
                    })
                    .collect()
            }
        };

        if matched_days.is_empty() {
            return None;
        }

        // 合并所有命中的 Timeline entries（同一时间槽后者覆盖前者），再应用 override。
        let mut merged: std::collections::BTreeMap<(String, String), Entry> =
            std::collections::BTreeMap::new();
        for day in &matched_days {
            for entry in &day.entries {
                merged.insert((entry.start_time.clone(), entry.end_time.clone()), entry.clone());
            }
        }
        let mut entries: Vec<Entry> = merged.into_values().collect();
        entries.sort_by(|a, b| a.start_time.cmp(&b.start_time));

        // 应用 override 到副本
        for entry in &mut entries {
            let mut subject_overridden = false;
            let mut title_overridden = false;
            for ovr in &schedule.overrides {
                if ovr.entry_id != entry.id {
                    continue;
                }
                if !Self::override_applies(ovr, weekday, absolute_week, max_week_cycle, cycle_week) {
                    continue;
                }
                if let Some(sid) = &ovr.subject_id {
                    if !sid.is_empty() {
                        entry.subject_id = Some(sid.clone());
                        subject_overridden = true;
                    }
                }
                if let Some(t) = &ovr.title {
                    if !t.is_empty() {
                        entry.title = Some(t.clone());
                        title_overridden = true;
                    }
                }
                if let Some(s) = &ovr.start_time {
                    if !s.is_empty() {
                        entry.start_time = s.clone();
                    }
                }
                if let Some(e) = &ovr.end_time {
                    if !e.is_empty() {
                        entry.end_time = e.clone();
                    }
                }
            }
            if subject_overridden && !title_overridden {
                entry.title = None;
            }
        }

        let template = matched_days[0];
        Some(Timeline {
            id: template.id.clone(),
            entries,
            day_of_week: template.day_of_week.clone(),
            weeks: template.weeks.clone(),
            date: template.date.clone(),
        })
    }

    /// override 是否作用于指定星期/周次。
    pub fn override_applies(
        ovr: &crate::schedule::model::Timetable,
        weekday: i64,
        absolute_week: i64,
        max_week_cycle: i64,
        cycle_week: Option<i64>,
    ) -> bool {
        if let Some(dow) = &ovr.day_of_week {
            if !dow.contains(weekday) {
                return false;
            }
        }
        if ovr.weeks.is_some()
            && !week::is_in_week(ovr.weeks.as_ref(), absolute_week, max_week_cycle, cycle_week)
        {
            return false;
        }
        true
    }

    /// 当前时刻所在的条目（start <= t < end）。
    pub fn get_current_entry(day: &Timeline, now: NaiveDateTime) -> Option<&Entry> {
        let t = now.time();
        for entry in &day.entries {
            let (Some(start), Some(end)) = (parse_hm(&entry.start_time), parse_hm(&entry.end_time))
            else {
                continue;
            };
            if start <= t && t < end {
                return Some(entry);
            }
        }
        None
    }

    /// 当天所有可显示条目（class / activity，按开始时间排序）。
    pub fn get_all_entries(day: &Timeline) -> Vec<&Entry> {
        let mut entries: Vec<&Entry> = day
            .entries
            .iter()
            .filter(|e| matches!(e.entry_type, EntryType::Class | EntryType::Activity))
            .collect();
        entries.sort_by_key(|e| e.start_time.clone());
        entries
    }

    /// 接下来的条目（开始时间晚于当前，class / activity）。
    pub fn get_next_entries<'a>(day: &'a Timeline, now: NaiveDateTime) -> Vec<&'a Entry> {
        let t = now.time();
        let mut next: Vec<&Entry> = day
            .entries
            .iter()
            .filter(|e| {
                parse_hm(&e.start_time)
                    .map(|s| s > t)
                    .unwrap_or(false)
                    && matches!(e.entry_type, EntryType::Class | EntryType::Activity)
            })
            .collect();
        next.sort_by_key(|e| e.start_time.clone());
        next
    }

    /// 剩余时间：当前条目到结束，否则下一条目到开始，否则 0。
    pub fn get_remaining_time(day: &Timeline, now: NaiveDateTime) -> chrono::Duration {
        if let Some(current) = Self::get_current_entry(day, now) {
            if let Some(end) = parse_hm(&current.end_time) {
                let end_dt = now
                    .date()
                    .and_hms_opt(end.hour(), end.minute(), 0)
                    .unwrap_or(now);
                let d = end_dt - now;
                return if d.num_seconds() > 0 { d } else { chrono::Duration::zero() };
            }
        }
        let upcoming = Self::get_next_entries(day, now);
        if let Some(first) = upcoming.first() {
            if let Some(start) = parse_hm(&first.start_time) {
                let start_dt = now
                    .date()
                    .and_hms_opt(start.hour(), start.minute(), 0)
                    .unwrap_or(now);
                let d = start_dt - now;
                return if d.num_seconds() > 0 { d } else { chrono::Duration::zero() };
            }
        }
        chrono::Duration::zero()
    }

    /// 当前状态：预备期内 -> preparation，否则当前条目类型，无则 free。
    pub fn get_current_status(
        day: &Timeline,
        now: NaiveDateTime,
        prep_min: i64,
    ) -> EntryType {
        let upcoming = Self::get_next_entries(day, now);
        if let Some(first) = upcoming.first() {
            if let Some(start) = parse_hm(&first.start_time) {
                if let Some(start_dt) = now.date().and_hms_opt(start.hour(), start.minute(), 0) {
                    let prep_start = start_dt - chrono::Duration::minutes(prep_min.max(0));
                    let now_floor = now.with_nanosecond(0).unwrap_or(now);
                    if prep_start <= now_floor {
                        return EntryType::Preparation;
                    }
                }
            }
        }
        match Self::get_current_entry(day, now) {
            Some(e) => e.entry_type,
            None => EntryType::Free,
        }
    }

    /// 当前条目对应的科目。
    pub fn get_current_subject<'a>(
        day: &Timeline,
        subjects: &'a [Subject],
        now: NaiveDateTime,
    ) -> Option<&'a Subject> {
        let current = Self::get_current_entry(day, now)?;
        let sid = current.subject_id.as_deref()?;
        if sid.is_empty() {
            return None;
        }
        subjects.iter().find(|s| s.id == sid)
    }

    /// 按 id 查科目。
    pub fn get_subject<'a>(subject_id: &str, subjects: &'a [Subject]) -> Option<&'a Subject> {
        if subject_id.is_empty() {
            return None;
        }
        subjects.iter().find(|s| s.id == subject_id)
    }
}

fn cycle_week_override(settings: &ScheduleSettings, cycle_week: i64) -> Option<i64> {
    let _ = settings;
    Some(cycle_week)
}

/// 解析 "HH:MM"。pub(crate) 供 runtime 复用。
pub fn parse_hm(s: &str) -> Option<chrono::NaiveTime> {
    let s = s.trim();
    let mut it = s.split(':');
    let h: u32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None;
    }
    chrono::NaiveTime::from_hms_opt(h, m, 0)
}

/// 当前本地时间（无时区处理，与原版 datetime.now() 一致）。
pub fn now_local() -> NaiveDateTime {
    Local::now().naive_local()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::model::*;
    use chrono::NaiveDate;

    fn sample_schedule() -> ScheduleData {
        let json = r#"{
            "meta": { "id": "m1", "version": 1, "maxWeekCycle": 2, "startDate": "2026-09-01" },
            "subjects": [
                { "id": "math", "name": "Mathematics", "teacher": "Prof. Smith" },
                { "id": "chinese", "name": "Chinese" }
            ],
            "days": [
                {
                    "id": "Mon-All",
                    "dayOfWeek": 1,
                    "weeks": "all",
                    "entries": [
                        { "id": "e1", "type": "class", "subjectId": "math", "startTime": "08:00", "endTime": "08:40" },
                        { "id": "e2", "type": "break", "title": "Break", "startTime": "08:40", "endTime": "08:50" },
                        { "id": "e3", "type": "class", "subjectId": "chinese", "startTime": "08:50", "endTime": "09:30" }
                    ]
                },
                {
                    "id": "Tue-Even",
                    "dayOfWeek": 2,
                    "weeks": [2],
                    "entries": [
                        { "id": "e4", "type": "activity", "title": "Meeting", "startTime": "14:00", "endTime": "15:30" }
                    ]
                }
            ],
            "overrides": []
        }"#;
        serde_json::from_str(json).unwrap()
    }

    fn dt(y: i32, m: u32, d: u32, h: u32, min: u32) -> chrono::NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(h, min, 0)
            .unwrap()
    }

    #[test]
    fn day_entries_monday() {
        let s = sample_schedule();
        let settings = ScheduleSettings::default();
        // 2026-09-07 是周一（开学第 1 周）
        let now = dt(2026, 9, 7, 8, 10);
        let day = ScheduleServices::get_day_entries(&s, now, &settings).unwrap();
        assert_eq!(day.entries.len(), 3);
        let current = ScheduleServices::get_current_entry(&day, now).unwrap();
        assert_eq!(current.id, "e1");
        assert_eq!(
            ScheduleServices::get_current_status(&day, now, 2),
            EntryType::Class
        );
        let subject =
            ScheduleServices::get_current_subject(&day, &s.subjects, now).unwrap();
        assert_eq!(subject.name, "Mathematics");
    }

    #[test]
    fn preparation_window() {
        let s = sample_schedule();
        let settings = ScheduleSettings::default();
        let now = dt(2026, 9, 7, 8, 49); // 下一节 08:50 开始，预备 2 分钟
        let day = ScheduleServices::get_day_entries(&s, now, &settings).unwrap();
        assert_eq!(
            ScheduleServices::get_current_status(&day, now, 2),
            EntryType::Preparation
        );
        // 不在预备期时是课间休息
        let now2 = dt(2026, 9, 7, 8, 45);
        assert_eq!(
            ScheduleServices::get_current_status(&day, now2, 2),
            EntryType::Break
        );
    }

    #[test]
    fn even_week_only_matches_cycle_week_2() {
        let s = sample_schedule();
        let settings = ScheduleSettings::default();
        // 2026-09-01 是周二、开学第 1 周：weeks=[2] 不匹配
        let now = dt(2026, 9, 1, 14, 10);
        assert!(ScheduleServices::get_day_entries(&s, now, &settings).is_none());
        // 第 2 周的周二（2026-09-08）：匹配
        let now2 = dt(2026, 9, 8, 14, 10);
        let day = ScheduleServices::get_day_entries(&s, now2, &settings).unwrap();
        assert_eq!(day.entries.len(), 1);
        assert_eq!(day.entries[0].id, "e4");
    }

    #[test]
    fn reschedule_map_overrides_weekday() {
        let s = sample_schedule();
        let mut settings = ScheduleSettings::default();
        // 2026-09-09（周三）调休为周一
        settings
            .reschedule_day
            .insert("2026-09-09".into(), serde_json::json!(1));
        let now = dt(2026, 9, 9, 8, 10);
        let day = ScheduleServices::get_day_entries(&s, now, &settings).unwrap();
        assert_eq!(day.entries.len(), 3);
    }

    #[test]
    fn remaining_time_and_progress() {
        let s = sample_schedule();
        let settings = ScheduleSettings::default();
        let now = dt(2026, 9, 7, 8, 10);
        let day = ScheduleServices::get_day_entries(&s, now, &settings).unwrap();
        let remaining = ScheduleServices::get_remaining_time(&day, now);
        // 距 08:40 还有 30 分钟
        assert_eq!(remaining.num_seconds(), 30 * 60);
        let entry = ScheduleServices::get_current_entry(&day, now).unwrap();
        let progress = crate::schedule::runtime::ScheduleRuntime::progress_percent(Some(entry), now);
        // 08:00-08:40 已过 10 分钟 = 0.25
        assert!((progress - 0.25).abs() < 0.01, "progress={progress}");
    }

    #[test]
    fn next_entries_sorted() {
        let s = sample_schedule();
        let settings = ScheduleSettings::default();
        let now = dt(2026, 9, 7, 8, 10);
        let day = ScheduleServices::get_day_entries(&s, now, &settings).unwrap();
        let next = ScheduleServices::get_next_entries(&day, now);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].id, "e3"); // break 不算 next
    }
}

