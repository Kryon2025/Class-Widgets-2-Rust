//! 课表导入 / 导出：CSES YAML 与 CW2 JSON。
//!
//! CSES 解析使用一个只覆盖课表文件所需子集的最小 YAML 解析器
//! （映射、序列、标量、注释），避免引入额外依赖。

use cw2_core::schedule::model::{Entry, EntryType, MetaInfo, ScheduleData, Subject, Timeline};
use cw2_core::week::{WeekRule, SCHEDULE_SCHEMA_VERSION};
use serde_json::{json, Value};
use std::path::Path;

const SUBJECT_ICON: &str = "ic_fluent_book_20_regular";
const SUBJECT_COLORS: &[&str] = &[
    "#FF5722", "#3F51B5", "#2196F3", "#9C27B0", "#795548", "#00BCD4", "#4CAF50", "#8BC34A",
    "#009688", "#E91E63", "#F44336", "#FF9800", "#607D8B",
];

fn gen_id(prefix: &str) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{prefix}_{nanos:x}{:x}", std::process::id())
}

// ---------------------------------------------------------------- YAML 子集

#[derive(Debug, Clone)]
enum Yanked {
    Scalar(String),
    Map(Vec<(String, Yanked)>),
    Seq(Vec<Yanked>),
}

fn strip_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    for (index, ch) in line.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double => return &line[..index],
            _ => {}
        }
    }
    line
}

fn unquote(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        return trimmed[1..trimmed.len() - 1].to_string();
    }
    trimmed.to_string()
}

fn parse_scalar(text: &str) -> Yanked {
    Yanked::Scalar(unquote(text))
}

fn split_key(content: &str) -> Option<(String, String)> {
    let mut in_single = false;
    let mut in_double = false;
    for (index, ch) in content.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            ':' if !in_single && !in_double => {
                let key = content[..index].trim().to_string();
                let rest = content[index + 1..].trim().to_string();
                if key.is_empty() {
                    return None;
                }
                return Some((key, rest));
            }
            _ => {}
        }
    }
    None
}

struct YamlLine {
    indent: usize,
    content: String,
}

fn prepare(text: &str) -> Vec<YamlLine> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let without_comment = strip_comment(raw);
        let expanded = without_comment.replace('\t', "  ");
        if expanded.trim().is_empty() {
            continue;
        }
        let indent = expanded.chars().take_while(|c| *c == ' ').count();
        lines.push(YamlLine {
            indent,
            content: expanded[indent..].trim_end().to_string(),
        });
    }
    lines
}

fn parse_block(lines: &[YamlLine], index: &mut usize, indent: usize) -> Result<Yanked, String> {
    if *index >= lines.len() {
        return Ok(Yanked::Scalar(String::new()));
    }
    if lines[*index].content.starts_with("- ") || lines[*index].content == "-" {
        parse_seq(lines, index, indent)
    } else {
        parse_map(lines, index, indent)
    }
}

fn parse_seq(lines: &[YamlLine], index: &mut usize, indent: usize) -> Result<Yanked, String> {
    let mut items = Vec::new();
    while *index < lines.len()
        && lines[*index].indent == indent
        && (lines[*index].content.starts_with("- ") || lines[*index].content == "-")
    {
        let content = lines[*index].content[1..].trim().to_string();
        *index += 1;
        if content.is_empty() {
            let child_indent = if *index < lines.len() { lines[*index].indent } else { indent + 2 };
            let nested = parse_block(lines, index, child_indent)?;
            items.push(nested);
            continue;
        }
        if let Some((key, rest)) = split_key(&content) {
            let mut map: Vec<(String, Yanked)> = Vec::new();
            if rest.is_empty() {
                let child_indent = if *index < lines.len() { lines[*index].indent } else { indent + 2 };
                let nested = parse_block(lines, index, child_indent)?;
                map.push((key, nested));
            } else {
                map.push((key, parse_scalar(&rest)));
            }
            while *index < lines.len() && lines[*index].indent > indent {
                let item_indent = lines[*index].indent;
                if lines[*index].content.starts_with("- ") {
                    break;
                }
                let Some((k, v)) = split_key(&lines[*index].content) else {
                    *index += 1;
                    continue;
                };
                *index += 1;
                if v.is_empty() {
                    let child_indent = if *index < lines.len() { lines[*index].indent } else { item_indent + 1 };
                    let nested = parse_block(lines, index, child_indent)?;
                    map.push((k, nested));
                } else {
                    map.push((k, parse_scalar(&v)));
                }
            }
            items.push(Yanked::Map(map));
        } else {
            items.push(parse_scalar(&content));
        }
    }
    Ok(Yanked::Seq(items))
}

fn parse_map(lines: &[YamlLine], index: &mut usize, indent: usize) -> Result<Yanked, String> {
    let mut map: Vec<(String, Yanked)> = Vec::new();
    while *index < lines.len() && lines[*index].indent == indent {
        let Some((key, rest)) = split_key(&lines[*index].content) else {
            *index += 1;
            continue;
        };
        *index += 1;
        if rest.is_empty() {
            if *index < lines.len() && lines[*index].indent > indent {
                let nested = parse_block(lines, index, lines[*index].indent)?;
                map.push((key, nested));
            } else {
                map.push((key, Yanked::Scalar(String::new())));
            }
        } else {
            map.push((key, parse_scalar(&rest)));
        }
    }
    Ok(Yanked::Map(map))
}

fn to_json(node: &Yanked) -> Value {
    match node {
        Yanked::Scalar(text) => {
            let trimmed = text.trim();
            if trimmed.eq_ignore_ascii_case("true") {
                return json!(true);
            }
            if trimmed.eq_ignore_ascii_case("false") {
                return json!(false);
            }
            if trimmed.eq_ignore_ascii_case("null") || trimmed == "~" {
                return Value::Null;
            }
            if let Ok(number) = trimmed.parse::<i64>() {
                return json!(number);
            }
            json!(text)
        }
        Yanked::Map(items) => {
            let mut object = serde_json::Map::new();
            for (key, value) in items {
                object.insert(key.clone(), to_json(value));
            }
            Value::Object(object)
        }
        Yanked::Seq(items) => Value::Array(items.iter().map(to_json).collect()),
    }
}

pub fn parse_yaml(text: &str) -> Result<Value, String> {
    let lines = prepare(text);
    if lines.is_empty() {
        return Ok(Value::Null);
    }
    let mut index = 0usize;
    let node = parse_block(&lines, &mut index, lines[0].indent)?;
    Ok(to_json(&node))
}

// ---------------------------------------------------------------- 导入

fn to_cw_time(text: &str) -> String {
    let trimmed = text.trim();
    let mut parts = trimmed.split(':');
    let hour = parts.next().unwrap_or("0").trim();
    let minute = parts.next().unwrap_or("0").trim();
    let hour_num: i32 = hour.parse().unwrap_or(0);
    let minute_num: i32 = minute.parse().unwrap_or(0);
    format!("{hour_num:02}:{minute_num:02}")
}

fn weeks_from(value: &Value) -> Option<WeekRule> {
    match value {
        Value::String(text) if !text.is_empty() && text != "all" => Some(WeekRule::Text(text.clone())),
        _ => None,
    }
}

pub fn load_document(path: &str, format: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    match format {
        "cses" => parse_yaml(&text),
        _ => serde_json::from_str(&text).map_err(|err| err.to_string()),
    }
}

pub fn validate(path: &str, format: &str) -> bool {
    let Ok(document) = load_document(path, format) else {
        return false;
    };
    match format {
        "cses" => {
            document.get("version").and_then(|v| v.as_i64()) == Some(1)
                && document.get("schedules").map(|v| v.is_array()).unwrap_or(false)
        }
        _ => document.get("meta").is_some() && document.get("days").is_some(),
    }
}

pub fn max_week_cycle(path: &str, format: &str) -> i64 {
    if format == "cses" {
        return 2;
    }
    let Ok(document) = load_document(path, "cw2") else {
        return 2;
    };
    document
        .get("meta")
        .and_then(|meta| meta.get("maxWeekCycle"))
        .and_then(|value| value.as_i64())
        .unwrap_or(2)
}

fn cses_to_schedule(
    document: &Value,
    start_date: &str,
    max_weeks: i64,
    _name: &str,
) -> Result<ScheduleData, String> {
    let version = document.get("version").and_then(|v| v.as_i64()).unwrap_or(0);
    if version != 1 {
        return Err(format!("不支持的 CSES 版本: {version}"));
    }

    let mut subjects: Vec<Subject> = Vec::new();
    let mut subject_ids: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if let Some(items) = document.get("subjects").and_then(|v| v.as_array()) {
        for (index, item) in items.iter().enumerate() {
            let subject_name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("未命名科目")
                .to_string();
            let id = gen_id("subj");
            subject_ids.insert(subject_name.clone(), id.clone());
            subjects.push(Subject {
                id,
                name: subject_name,
                simplified_name: item
                    .get("simplified_name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                teacher: item.get("teacher").and_then(|v| v.as_str()).map(|s| s.to_string()),
                icon: Some(SUBJECT_ICON.into()),
                color: Some(SUBJECT_COLORS[index % SUBJECT_COLORS.len()].to_string()),
                location: item.get("room").and_then(|v| v.as_str()).map(|s| s.to_string()),
                is_local_classroom: true,
            });
        }
    }

    let mut days: Vec<Timeline> = Vec::new();
    if let Some(schedules) = document.get("schedules").and_then(|v| v.as_array()) {
        for schedule in schedules {
            let Some(enable_day) = schedule.get("enable_day").and_then(|v| v.as_i64()) else {
                continue;
            };
            if !(1..=7).contains(&enable_day) {
                continue;
            }
            let schedule_weeks = schedule.get("weeks").and_then(|v| v.as_str()).unwrap_or("all");
            let mut entries: Vec<Entry> = Vec::new();
            if let Some(classes) = schedule.get("classes").and_then(|v| v.as_array()) {
                for class in classes {
                    let subject_name = class
                        .get("subject")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let start_time = class.get("start_time").and_then(|v| v.as_str()).unwrap_or("08:00");
                    let end_time = class.get("end_time").and_then(|v| v.as_str()).unwrap_or("08:40");
                    let subject_id = subject_ids.get(&subject_name).cloned();
                    entries.push(Entry {
                        id: gen_id("entry"),
                        entry_type: EntryType::Class,
                        start_time: to_cw_time(start_time),
                        end_time: to_cw_time(end_time),
                        subject_id: subject_id.clone(),
                        title: if subject_id.is_none() && !subject_name.is_empty() {
                            Some(subject_name)
                        } else {
                            None
                        },
                    });
                }
            }
            entries.sort_by(|a, b| a.start_time.cmp(&b.start_time));
            days.push(Timeline {
                id: gen_id("day"),
                entries,
                day_of_week: Some(cw2_core::schedule::model::DayOfWeek::Many(vec![enable_day])),
                weeks: weeks_from(&json!(schedule_weeks)),
                date: None,
            });
        }
    }

    Ok(ScheduleData {
        meta: MetaInfo {
            id: gen_id("meta"),
            version: SCHEDULE_SCHEMA_VERSION,
            max_week_cycle: max_weeks.max(1),
            start_date: start_date.to_string(),
        },
        subjects,
        days,
        overrides: vec![],
    })
}

pub fn import_file(
    path: &str,
    format: &str,
    name: &str,
    start_date: &str,
    max_weeks: i64,
    schedules_dir: &Path,
) -> Result<(), String> {
    let document = load_document(path, format)?;
    let schedule = if format == "cses" {
        cses_to_schedule(&document, start_date, max_weeks, name)?
    } else {
        serde_json::from_value::<ScheduleData>(document).map_err(|err| err.to_string())?
    };
    let target = schedules_dir.join(format!("{name}.json"));
    let text = serde_json::to_string_pretty(&schedule).map_err(|err| err.to_string())?;
    std::fs::write(&target, text).map_err(|err| err.to_string())?;
    Ok(())
}

// ---------------------------------------------------------------- 导出

fn schedule_from_file(path: &str) -> Result<ScheduleData, String> {
    let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    serde_json::from_str(&text).map_err(|err| err.to_string())
}

fn yaml_quote(text: &str) -> String {
    if text.is_empty() {
        return "\"\"".into();
    }
    if text.chars().any(|c| ": #\"\'\\".contains(c)) {
        return format!("\"{}\"", text.replace('"', "\\\""));
    }
    text.to_string()
}

pub fn export_cses(path: &str, target: &str) -> Result<(), String> {
    let schedule = schedule_from_file(path)?;
    let mut out = String::new();
    out.push_str("version: 1\nsubjects:\n");
    for subject in &schedule.subjects {
        out.push_str(&format!("  - name: {}\n", yaml_quote(&subject.name)));
        if let Some(simplified) = &subject.simplified_name {
            out.push_str(&format!("    simplified_name: {}\n", yaml_quote(simplified)));
        }
        if let Some(teacher) = &subject.teacher {
            out.push_str(&format!("    teacher: {}\n", yaml_quote(teacher)));
        }
        if let Some(location) = &subject.location {
            out.push_str(&format!("    room: {}\n", yaml_quote(location)));
        }
    }
    out.push_str("schedules:\n");
    for day in &schedule.days {
        let day_numbers: Vec<i64> = match &day.day_of_week {
            Some(cw2_core::schedule::model::DayOfWeek::One(n)) => vec![*n],
            Some(cw2_core::schedule::model::DayOfWeek::Many(list)) => list.clone(),
            None => vec![],
        };
        let weeks_text = match &day.weeks {
            Some(WeekRule::Text(text)) => text.clone(),
            _ => "all".to_string(),
        };
        for dow in day_numbers {
            out.push_str("  - name: \"\"\n");
            out.push_str(&format!("    enable_day: {dow}\n"));
            out.push_str(&format!("    weeks: {weeks_text}\n"));
            out.push_str("    classes:\n");
            for entry in &day.entries {
                let subject_name = entry
                    .subject_id
                    .as_ref()
                    .and_then(|id| schedule.subjects.iter().find(|s| &s.id == id))
                    .map(|s| s.name.clone())
                    .or_else(|| entry.title.clone())
                    .unwrap_or_default();
                out.push_str(&format!("      - subject: {}\n", yaml_quote(&subject_name)));
                out.push_str(&format!("        start_time: \"{}\"\n", entry.start_time));
                out.push_str(&format!("        end_time: \"{}\"\n", entry.end_time));
            }
        }
    }
    std::fs::write(target, out).map_err(|err| err.to_string())
}
