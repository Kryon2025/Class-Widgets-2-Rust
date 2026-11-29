//! 课表编辑器：原版 ScheduleEditor 的 Rust 版本（JSON 进出）。
//!
//! 语义对齐 src/core/schedule/editor.py：科目 / 时间线 / 条目 / 覆盖项的增删改，
//! 以及按周次解析出来的有效课表（含 override 优先级）。

use chrono::{Datelike, Duration, NaiveDate};
use cw2_core::schedule::model::{
    DayOfWeek, Entry, EntryType, MetaInfo, ScheduleData, Subject, Timeline, Timetable,
};
use cw2_core::week::{cycle_week_for, WeekRule};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

pub struct EditorState {
    pub schedule: ScheduleData,
    pub filename: String,
    pub dirty: bool,
    pub entries_revision: u64,
    pub overrides_revision: u64,
    pub version: u64,
    /// C++ 侧注入的本地化默认科目（新表 / 恢复默认用）
    pub default_subjects: Vec<Subject>,
    pub schedules_dir: PathBuf,
}

thread_local! {
    static EDITOR: RefCell<Option<EditorState>> = const { RefCell::new(None) };
}

fn uuid_like() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    format!("{:x}{:x}", nanos, pid)
}

fn generate_id(prefix: &str) -> String {
    format!("{prefix}_{}", uuid_like())
}

fn with_editor<R>(f: impl FnOnce(&mut EditorState) -> R) -> R {
    EDITOR.with(|slot| {
        let mut guard = slot.borrow_mut();
        let state = guard.as_mut().expect("editor 未初始化");
        f(state)
    })
}

fn bump(state: &mut EditorState) {
    state.version = state.version.wrapping_add(1);
}

pub fn default_subject_list() -> Vec<Subject> {
    // 名称由 C++ 侧（QCoreApplication::translate）注入；兜底用英文原名。
    vec![]
}

fn empty_schedule(state: &EditorState, start_date: &str, max_week_cycle: i64) -> ScheduleData {
    ScheduleData {
        meta: MetaInfo {
            id: generate_id("meta"),
            version: cw2_core::week::SCHEDULE_SCHEMA_VERSION,
            max_week_cycle,
            start_date: start_date.to_string(),
        },
        subjects: state.default_subjects.clone(),
        days: vec![],
        overrides: vec![],
    }
}

fn today() -> String {
    let now = cw2_core::schedule::service::now_local();
    format!("{:04}-{:02}-{:02}", now.year(), now.month(), now.day())
}

fn parse_day_of_week(value: &Value) -> Option<DayOfWeek> {
    match value {
        Value::Null => None,
        Value::Array(items) => {
            let list: Vec<i64> = items
                .iter()
                .filter_map(|item| item.as_i64())
                .filter(|n| *n >= 1 && *n <= 7)
                .collect();
            if list.is_empty() {
                None
            } else {
                Some(DayOfWeek::Many(list))
            }
        }
        Value::Number(number) => number.as_i64().filter(|n| *n >= 1).map(DayOfWeek::One),
        _ => None,
    }
}

fn parse_week_rule(value: &Value) -> Option<WeekRule> {
    match value {
        Value::Null => None,
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(WeekRule::Text(trimmed.to_string()))
            }
        }
        Value::Number(number) => number.as_i64().map(WeekRule::Cycle),
        Value::Array(items) => {
            let list: Vec<i64> = items.iter().filter_map(|item| item.as_i64()).collect();
            Some(WeekRule::Specific(list))
        }
        _ => None,
    }
}

fn parse_json(value: &str) -> Value {
    serde_json::from_str(value).unwrap_or(Value::Null)
}

fn subject_by_id<'a>(schedule: &'a ScheduleData, id: &str) -> Option<&'a Subject> {
    schedule.subjects.iter().find(|s| s.id == id)
}

fn day_by_id_mut<'a>(schedule: &'a mut ScheduleData, id: &str) -> Option<&'a mut Timeline> {
    schedule.days.iter_mut().find(|d| d.id == id)
}

fn validate_time_range(start: &str, end: &str) -> bool {
    fn minutes(text: &str) -> Option<i64> {
        let mut parts = text.split(':');
        let hour: i64 = parts.next()?.trim().parse().ok()?;
        let minute: i64 = parts.next()?.trim().parse().ok()?;
        if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
            return None;
        }
        Some(hour * 60 + minute)
    }
    match (minutes(start), minutes(end)) {
        (Some(a), Some(b)) => b > a,
        _ => false,
    }
}

// ---------------------------------------------------------------- 初始化

pub fn init(schedule: ScheduleData, filename: String, schedules_dir: PathBuf) {
    let state = EditorState {
        schedule,
        filename,
        dirty: false,
        entries_revision: 0,
        overrides_revision: 0,
        version: 0,
        default_subjects: default_subject_list(),
        schedules_dir,
    };
    EDITOR.with(|slot| *slot.borrow_mut() = Some(state));
}

pub fn set_default_subjects(subjects_json: &str) {
    let value = parse_json(subjects_json);
    let subjects: Vec<Subject> = serde_json::from_value(value).unwrap_or_default();
    with_editor(|state| {
        if state.default_subjects.is_empty() {
            state.default_subjects = subjects.clone();
            // 新表还没有保存且没有科目时，直接补上默认科目
            if state.schedule.subjects.is_empty() {
                state.schedule.subjects = subjects;
                bump(state);
            }
        }
    });
}

/// 切换课表时重置编辑器状态。
pub fn load_schedule(schedule: ScheduleData, filename: String) {
    with_editor(|state| {
        state.schedule = schedule;
        state.filename = filename;
        state.dirty = false;
        state.entries_revision += 1;
        state.overrides_revision += 1;
        bump(state);
    });
}

pub fn version() -> u64 {
    with_editor(|state| state.version)
}

pub fn state_json() -> String {
    with_editor(|state| {
        let schedule = &state.schedule;
        let days: Vec<Value> = schedule
            .days
            .iter()
            .map(|day| serde_json::to_value(day).unwrap_or(Value::Null))
            .collect();
        let subjects = serde_json::to_value(&schedule.subjects).unwrap_or_else(|_| json!([]));
        let overrides = serde_json::to_value(&schedule.overrides).unwrap_or_else(|_| json!([]));
        let meta = serde_json::to_value(&schedule.meta).unwrap_or_else(|_| json!({}));
        json!({
            "meta": meta,
            "subjects": subjects,
            "days": days,
            "entriesData": days,
            "overrides": overrides,
            "dirty": state.dirty,
            "filename": state.filename,
            "entriesRevision": state.entries_revision,
            "overridesRevision": state.overrides_revision,
            "scheduleData": serde_json::to_value(schedule).unwrap_or(Value::Null),
            "path": format!("file:///{}/{}.json", state.schedules_dir.display(), state.filename),
        })
        .to_string()
    })
}

// ---------------------------------------------------------------- 科目

pub fn add_subject(
    name: &str,
    teacher: &str,
    icon: &str,
    color: &str,
    location: &str,
    is_local: bool,
) -> String {
    with_editor(|state| {
        let subject = Subject {
            id: generate_id("subj"),
            name: name.to_string(),
            simplified_name: None,
            teacher: if teacher.is_empty() { None } else { Some(teacher.to_string()) },
            icon: if icon.is_empty() { None } else { Some(icon.to_string()) },
            color: if color.is_empty() { None } else { Some(color.to_string()) },
            location: if location.is_empty() { None } else { Some(location.to_string()) },
            is_local_classroom: is_local,
        };
        let id = subject.id.clone();
        state.schedule.subjects.push(subject);
        bump(state);
        id
    })
}

pub fn update_subject(
    id: &str,
    name: &str,
    simplified: &str,
    teacher: &str,
    icon: &str,
    color: &str,
    location: &str,
    is_local: bool,
) {
    with_editor(|state| {
        let Some(subject) = state.schedule.subjects.iter_mut().find(|s| s.id == id) else {
            return;
        };
        if !name.is_empty() {
            subject.name = name.to_string();
        }
        if !simplified.is_empty() {
            subject.simplified_name = Some(simplified.to_string());
        }
        subject.icon = if icon.is_empty() { None } else { Some(icon.to_string()) };
        subject.color = if color.is_empty() { None } else { Some(color.to_string()) };
        subject.teacher = if teacher.is_empty() { None } else { Some(teacher.to_string()) };
        subject.location = if location.is_empty() { None } else { Some(location.to_string()) };
        subject.is_local_classroom = is_local;
        bump(state);
    })
}

pub fn remove_subjects(ids_json: &str) -> i32 {
    let ids: Vec<String> = serde_json::from_str(&ids_json).unwrap_or_default();
    with_editor(|state| {
        let before = state.schedule.subjects.len();
        state.schedule.subjects.retain(|s| !ids.contains(&s.id));
        for day in state.schedule.days.iter_mut() {
            day.entries.retain(|e| {
                e.subject_id
                    .as_ref()
                    .map(|sid| !ids.contains(sid))
                    .unwrap_or(true)
            });
        }
        let removed = (before - state.schedule.subjects.len()) as i32;
        if removed > 0 {
            state.entries_revision += 1;
            bump(state);
        }
        removed
    })
}

pub fn subject_name_by_id(id: &str) -> String {
    with_editor(|state| {
        subject_by_id(&state.schedule, id)
            .map(|s| s.name.clone())
            .unwrap_or_default()
    })
}

pub fn restore_default_subjects() -> bool {
    with_editor(|state| {
        let subjects = state.default_subjects.clone();
        state.schedule.subjects = subjects;
        bump(state);
        true
    })
}

// ---------------------------------------------------------------- 时间线

pub fn add_day(day_of_week_json: &str, weeks_json: &str, date: &str) -> String {
    with_editor(|state| {
        let day = Timeline {
            id: generate_id("day"),
            entries: vec![],
            day_of_week: parse_day_of_week(&parse_json(day_of_week_json)),
            weeks: parse_week_rule(&parse_json(weeks_json)),
            date: if date.is_empty() { None } else { Some(date.to_string()) },
        };
        let id = day.id.clone();
        state.schedule.days.push(day);
        state.entries_revision += 1;
        bump(state);
        id
    })
}

pub fn update_day(id: &str, day_of_week_json: &str, weeks_json: &str, date: &str) {
    with_editor(|state| {
        let Some(day) = day_by_id_mut(&mut state.schedule, id) else {
            return;
        };
        day.day_of_week = parse_day_of_week(&parse_json(day_of_week_json));
        let weeks_value = parse_json(weeks_json);
        if !weeks_value.is_null() {
            day.weeks = parse_week_rule(&weeks_value);
        }
        day.date = if date.is_empty() { None } else { Some(date.to_string()) };
        state.entries_revision += 1;
        bump(state);
    })
}

pub fn remove_day(id: &str) {
    with_editor(|state| {
        let before = state.schedule.days.len();
        state.schedule.days.retain(|d| d.id != id);
        if state.schedule.days.len() != before {
            state.entries_revision += 1;
            bump(state);
        }
    })
}

pub fn duplicate_day(id: &str) -> String {
    with_editor(|state| {
        let Some(original) = state.schedule.days.iter().find(|d| d.id == id).cloned() else {
            return String::new();
        };
        let mut clone = original;
        clone.id = generate_id("day");
        for entry in clone.entries.iter_mut() {
            entry.id = generate_id("entry");
        }
        let new_id = clone.id.clone();
        state.schedule.days.push(clone);
        state.entries_revision += 1;
        bump(state);
        new_id
    })
}

// ---------------------------------------------------------------- 条目

pub fn add_entry(
    day_id: &str,
    entry_type: &str,
    start_time: &str,
    end_time: &str,
    subject_id: &str,
    title: &str,
) -> String {
    if !validate_time_range(start_time, end_time) {
        return String::new();
    }
    with_editor(|state| {
        let Some(day) = day_by_id_mut(&mut state.schedule, day_id) else {
            return String::new();
        };
        let entry = Entry {
            id: generate_id("entry"),
            entry_type: match entry_type {
                "class" => EntryType::Class,
                "break" => EntryType::Break,
                "activity" => EntryType::Activity,
                "preparation" => EntryType::Preparation,
                _ => EntryType::Free,
            },
            start_time: start_time.to_string(),
            end_time: end_time.to_string(),
            subject_id: if subject_id.is_empty() { None } else { Some(subject_id.to_string()) },
            title: if title.is_empty() { None } else { Some(title.to_string()) },
        };
        let id = entry.id.clone();
        day.entries.push(entry);
        day.entries.sort_by(|a, b| a.start_time.cmp(&b.start_time));
        state.entries_revision += 1;
        bump(state);
        id
    })
}

pub fn update_entry(
    id: &str,
    entry_type: &str,
    start_time: &str,
    end_time: &str,
    subject_id: &str,
    title: &str,
) {
    with_editor(|state| {
        let mut changed = false;
        for day in state.schedule.days.iter_mut() {
            let Some(index) = day.entries.iter().position(|e| e.id == id) else {
                continue;
            };
            let entry = &mut day.entries[index];
            let next_start = if start_time.is_empty() {
                entry.start_time.clone()
            } else {
                start_time.to_string()
            };
            let next_end = if end_time.is_empty() {
                entry.end_time.clone()
            } else {
                end_time.to_string()
            };
            if (!start_time.is_empty() || !end_time.is_empty())
                && !validate_time_range(&next_start, &next_end)
            {
                return;
            }
            if !entry_type.is_empty() {
                entry.entry_type = match entry_type {
                    "class" => EntryType::Class,
                    "break" => EntryType::Break,
                    "activity" => EntryType::Activity,
                    "preparation" => EntryType::Preparation,
                    _ => EntryType::Free,
                };
            }
            entry.start_time = next_start;
            entry.end_time = next_end;
            entry.subject_id = if subject_id.is_empty() {
                None
            } else {
                Some(subject_id.to_string())
            };
            entry.title = if title.is_empty() { None } else { Some(title.to_string()) };
            day.entries.sort_by(|a, b| a.start_time.cmp(&b.start_time));
            changed = true;
            break;
        }
        if changed {
            state.entries_revision += 1;
            bump(state);
        }
    })
}

pub fn remove_entry(id: &str) {
    with_editor(|state| {
        let mut removed = false;
        for day in state.schedule.days.iter_mut() {
            let before = day.entries.len();
            day.entries.retain(|e| e.id != id);
            if day.entries.len() != before {
                removed = true;
                break;
            }
        }
        if removed {
            state.entries_revision += 1;
            bump(state);
        }
    })
}

// ---------------------------------------------------------------- 覆盖项

fn weeks_equal(left: &Option<WeekRule>, right: &Option<WeekRule>) -> bool {
    use cw2_core::week::NormalizedWeekRule;
    let norm = |rule: &Option<WeekRule>| -> NormalizedWeekRule {
        match rule {
            None => NormalizedWeekRule::All,
            Some(rule) => rule.normalized().unwrap_or(NormalizedWeekRule::All),
        }
    };
    norm(left) == norm(right)
}

fn day_of_week_equal(left: &Option<DayOfWeek>, right: &Option<DayOfWeek>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(a), Some(b)) => a.to_list() == b.to_list(),
        _ => false,
    }
}

pub fn find_override(entry_id: &str, day_of_week_json: &str, weeks_json: &str) -> String {
    let day_of_week = parse_day_of_week(&parse_json(day_of_week_json));
    let weeks = parse_week_rule(&parse_json(weeks_json));
    with_editor(|state| {
        state
            .schedule
            .overrides
            .iter()
            .find(|o| {
                o.entry_id == entry_id
                    && day_of_week_equal(&o.day_of_week, &day_of_week)
                    && weeks_equal(&o.weeks, &weeks)
            })
            .map(|o| o.id.clone())
            .unwrap_or_default()
    })
}

pub fn add_override(
    entry_id: &str,
    day_of_week_json: &str,
    weeks_json: &str,
    subject_id: &str,
    title: &str,
) -> bool {
    with_editor(|state| {
        let override_item = Timetable {
            id: generate_id("override"),
            entry_id: entry_id.to_string(),
            day_of_week: parse_day_of_week(&parse_json(day_of_week_json)),
            weeks: parse_week_rule(&parse_json(weeks_json)),
            subject_id: if subject_id.is_empty() { None } else { Some(subject_id.to_string()) },
            title: if title.is_empty() { None } else { Some(title.to_string()) },
            start_time: None,
            end_time: None,
        };
        state.schedule.overrides.push(override_item);
        state.overrides_revision += 1;
        bump(state);
        true
    })
}

pub fn update_override(id: &str, subject_id: &str, title: &str) -> bool {
    with_editor(|state| {
        for item in state.schedule.overrides.iter_mut() {
            if item.id != id {
                continue;
            }
            item.subject_id = if subject_id.is_empty() {
                None
            } else {
                Some(subject_id.to_string())
            };
            item.title = if title.is_empty() { None } else { Some(title.to_string()) };
            state.overrides_revision += 1;
            bump(state);
            return true;
        }
        false
    })
}

pub fn remove_override(id: &str) -> bool {
    with_editor(|state| {
        let before = state.schedule.overrides.len();
        state.schedule.overrides.retain(|o| o.id != id);
        if state.schedule.overrides.len() != before {
            state.overrides_revision += 1;
            bump(state);
            true
        } else {
            false
        }
    })
}

fn override_priority(
    item: &Timetable,
    week_list: &[i64],
    day_of_week: i64,
    max_week_cycle: i64,
) -> Option<i32> {
    if let Some(days) = &item.day_of_week {
        if !days.contains(day_of_week) {
            return None;
        }
    }
    let Some(rule) = item.weeks.as_ref() else {
        return Some(1);
    };
    if !week_list.iter().any(|week| rule.matches(*week, max_week_cycle)) {
        return None;
    }
    match rule.normalized() {
        Some(cw2_core::week::NormalizedWeekRule::All) => Some(1),
        Some(cw2_core::week::NormalizedWeekRule::Specific(_)) => Some(3),
        Some(_) => Some(2),
        None => Some(1),
    }
}

fn resolve_entry(entry: &Entry, week_list: &[i64], day_of_week: i64, overrides: &[Timetable], max_week_cycle: i64) -> Value {
    let mut data = serde_json::to_value(entry).unwrap_or(Value::Null);
    let mut applicable: Vec<(i32, &Timetable)> = overrides
        .iter()
        .filter(|o| o.entry_id == entry.id)
        .filter_map(|o| override_priority(o, week_list, day_of_week, max_week_cycle).map(|p| (p, o)))
        .collect();
    applicable.sort_by_key(|(priority, _)| *priority);

    let mut subject_overridden = false;
    let mut title_overridden = false;
    let Some(map) = data.as_object_mut() else {
        return data;
    };
    for (_, item) in applicable {
        if let Some(subject_id) = item.subject_id.as_ref().filter(|s| !s.is_empty()) {
            map.insert("subjectId".into(), json!(subject_id));
            subject_overridden = true;
        }
        if let Some(title) = item.title.as_ref().filter(|t| !t.is_empty()) {
            map.insert("title".into(), json!(title));
            title_overridden = true;
        }
        if let Some(start) = item.start_time.as_ref().filter(|s| !s.is_empty()) {
            map.insert("startTime".into(), json!(start));
        }
        if let Some(end) = item.end_time.as_ref().filter(|s| !s.is_empty()) {
            map.insert("endTime".into(), json!(end));
        }
    }
    if subject_overridden && !title_overridden {
        map.insert("title".into(), Value::Null);
    }
    data
}

fn override_title(entry_id: &str, week_list: &[i64], day_of_week: i64, overrides: &[Timetable], max_week_cycle: i64) -> String {
    let mut titles: Vec<(i32, String)> = overrides
        .iter()
        .filter(|o| o.entry_id == entry_id)
        .filter_map(|o| {
            let priority = override_priority(o, week_list, day_of_week, max_week_cycle)?;
            let title = o.title.clone().filter(|t| !t.is_empty())?;
            Some((priority, title))
        })
        .collect();
    titles.sort_by_key(|(priority, _)| *priority);
    titles.pop().map(|(_, title)| title).unwrap_or_default()
}

pub fn effective_entries(week: i64) -> String {
    with_editor(|state| {
        let schedule = &state.schedule;
        let week_list = vec![week];
        let max_week_cycle = schedule.meta.max_week_cycle.max(1);
        let mut columns: Vec<Vec<Value>> = Vec::new();

        for day_of_week in 1..=7i64 {
            let date_str = NaiveDate::parse_from_str(&schedule.meta.start_date, "%Y-%m-%d")
                .ok()
                .map(|start| start + Duration::days((week - 1) * 7))
                .map(|block| block - Duration::days(block.weekday().num_days_from_monday() as i64))
                .map(|week_start| week_start + Duration::days(day_of_week - 1))
                .map(|date| date.format("%Y-%m-%d").to_string());

            let mut matched: Vec<(i32, &Timeline)> = Vec::new();
            for candidate in &schedule.days {
                if let Some(date) = candidate.date.as_ref().filter(|_| date_str.is_some()) {
                    if Some(date) == date_str.as_ref() {
                        matched.push((4, candidate));
                    }
                    continue;
                }
                let day_match = candidate
                    .day_of_week
                    .as_ref()
                    .map(|days| days.contains(day_of_week))
                    .unwrap_or(true);
                let week_match = candidate
                    .weeks
                    .as_ref()
                    .map(|rule| week_list.iter().any(|w| rule.matches(*w, max_week_cycle)))
                    .unwrap_or(true);
                if day_match && week_match {
                    let priority = match candidate.weeks.as_ref().and_then(|r| r.normalized()) {
                        None | Some(cw2_core::week::NormalizedWeekRule::All) => 1,
                        Some(cw2_core::week::NormalizedWeekRule::Specific(_)) => 3,
                        _ => 2,
                    };
                    matched.push((priority, candidate));
                }
            }

            if matched.is_empty() {
                columns.push(vec![]);
                continue;
            }
            matched.sort_by_key(|(priority, _)| *priority);

            let mut merged: std::collections::BTreeMap<(String, String), &Entry> =
                std::collections::BTreeMap::new();
            for (_, day) in matched {
                for entry in &day.entries {
                    if entry.entry_type == EntryType::Class {
                        merged.insert(
                            (entry.start_time.clone(), entry.end_time.clone()),
                            entry,
                        );
                    }
                }
            }

            let overrides: Vec<Timetable> = schedule
                .overrides
                .iter()
                .filter(|o| merged.values().any(|e| e.id == o.entry_id))
                .cloned()
                .collect();

            let column: Vec<Value> = merged
                .values()
                .map(|entry| resolve_entry(entry, &week_list, day_of_week, &overrides, max_week_cycle))
                .collect();
            columns.push(column);
        }
        serde_json::to_string(&columns).unwrap_or_else(|_| "[]".into())
    })
}

pub fn get_override_title(entry_id: &str, week: i64, day_of_week: i64) -> String {
    with_editor(|state| {
        let schedule = &state.schedule;
        override_title(
            entry_id,
            &[week],
            day_of_week,
            &schedule.overrides,
            schedule.meta.max_week_cycle.max(1),
        )
    })
}

// ---------------------------------------------------------------- 元信息

pub fn set_start_date(date: &str) -> bool {
    if NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
        return false;
    }
    with_editor(|state| {
        state.schedule.meta.start_date = date.to_string();
        bump(state);
        true
    })
}

pub fn set_timeline_settings(date: &str, max_weeks: i64) -> bool {
    if NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() || max_weeks < 1 {
        return false;
    }
    with_editor(|state| {
        state.schedule.meta.start_date = date.to_string();
        state.schedule.meta.max_week_cycle = max_weeks;
        bump(state);
        true
    })
}

pub fn start_date() -> String {
    with_editor(|state| {
        if state.schedule.meta.start_date.is_empty() {
            today()
        } else {
            state.schedule.meta.start_date.clone()
        }
    })
}

pub fn max_week_cycle() -> i64 {
    with_editor(|state| state.schedule.meta.max_week_cycle.max(1))
}

pub fn mark_saved() {
    with_editor(|state| {
        if state.dirty {
            state.dirty = false;
            bump(state);
        }
    })
}

pub fn save() -> bool {
    with_editor(|state| {
        let path = state
            .schedules_dir
            .join(format!("{}.json", state.filename));
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = match serde_json::to_string_pretty(&state.schedule) {
            Ok(text) => text,
            Err(err) => {
                log::error!("课表序列化失败: {err}");
                return false;
            }
        };
        match std::fs::write(&path, json) {
            Ok(()) => {
                state.dirty = false;
                bump(state);
                true
            }
            Err(err) => {
                log::error!("课表保存失败: {err}");
                false
            }
        }
    })
}

pub fn current_schedule() -> Option<ScheduleData> {
    EDITOR.with(|slot| slot.borrow().as_ref().map(|s| s.schedule.clone()))
}

pub fn current_filename() -> String {
    EDITOR.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|s| s.filename.clone())
            .unwrap_or_default()
    })
}

pub fn schedules_dir() -> Option<PathBuf> {
    EDITOR.with(|slot| slot.borrow().as_ref().map(|s| s.schedules_dir.clone()))
}

/// 课表文件列表：{ name, readonly }
pub fn list_schedules(dir: &Path) -> Vec<Value> {
    let mut names: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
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
    names
        .into_iter()
        .map(|name| json!({ "name": name, "readonly": false }))
        .collect()
}

pub fn new_schedule(state_defaults: &[Subject], start_date: &str, max_week_cycle: i64) -> ScheduleData {
    ScheduleData {
        meta: MetaInfo {
            id: generate_id("meta"),
            version: cw2_core::week::SCHEDULE_SCHEMA_VERSION,
            max_week_cycle,
            start_date: start_date.to_string(),
        },
        subjects: state_defaults.to_vec(),
        days: vec![],
        overrides: vec![],
    }
}

pub fn empty_schedule_for_init() -> ScheduleData {
    ScheduleData {
        meta: MetaInfo {
            id: generate_id("meta"),
            version: cw2_core::week::SCHEDULE_SCHEMA_VERSION,
            max_week_cycle: 2,
            start_date: format!("{}-09-01", chrono::Datelike::year(&cw2_core::schedule::service::now_local())),
        },
        subjects: vec![],
        days: vec![],
        overrides: vec![],
    }
}

pub fn cycle_week(absolute: i64, cycle: i64) -> i64 {
    cycle_week_for(absolute, cycle)
}
