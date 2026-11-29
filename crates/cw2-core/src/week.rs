//! 周次计算与周规则判定。
//!
//! 移植自 src/core/utils/calculator.py 与 src/core/schedule/model.py 中的
//! normalize_week_rule / week_rule_matches / cycle_week_for。

use serde::{Deserialize, Serialize};

/// 课表 schema 版本（对应 src.__SCHEDULE_SCHEMA_VERSION__）。
pub const SCHEDULE_SCHEMA_VERSION: i64 = 1;

/// 获取当前日期在开学后的第几周。
///
/// 开学日起为第 1 周；开学日前按周向前编号，不产生 0 周
/// （开学前 1~7 天 -> -1，前 8~14 天 -> -2）。
pub fn get_week_number(start_date: &str, current_date: (i32, u32, u32)) -> i64 {
    let Some(start) = parse_ymd(start_date) else {
        return 1;
    };
    let delta_days = days_between(start, current_date);
    if delta_days >= 0 {
        (delta_days / 7 + 1) as i64
    } else {
        -(((-delta_days) + 6) / 7) as i64
    }
}

/// 获取当前周在当前周期的第几周（1-based）。
pub fn get_cycle_week(week_number: i64, cycle: i64) -> i64 {
    let cycle = cycle.max(1);
    if week_number >= 1 {
        ((week_number - 1) % cycle) + 1
    } else {
        // Python 的 % 对负数返回非负余数，这里对齐。
        ((week_number % cycle) + cycle) % cycle + 1
    }
}

/// 返回绝对周次在周期内的位置（1-based），对应 cycle_week_for。
pub fn cycle_week_for(absolute_week: i64, max_week_cycle: i64) -> i64 {
    let cycle = max_week_cycle.max(1);
    if absolute_week >= 1 {
        ((absolute_week - 1) % cycle) + 1
    } else {
        ((absolute_week % cycle) + cycle) % cycle + 1
    }
}

/// 周规则：all / odd / even、周期内周次（int）、或绝对周次列表。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum WeekRule {
    /// 字符串形式："all" / "odd" / "even"，或 QML 字符串转换带来的 "1,4" / "[1,4]"
    Text(String),
    /// 周期内第几周
    Cycle(i64),
    /// 绝对周次列表
    Specific(Vec<i64>),
}

/// 归一化后的周规则。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizedWeekRule {
    All,
    Odd,
    Even,
    Cycle(i64),
    Specific(Vec<i64>),
}

impl WeekRule {
    /// 归一化为内部判定形态（对应 Python 的 normalize_week_rule）。
    pub fn normalized(&self) -> Option<NormalizedWeekRule> {
        match self {
            WeekRule::Text(text) => {
                let t = text.trim().to_lowercase();
                match t.as_str() {
                    "all" => return Some(NormalizedWeekRule::All),
                    "odd" => return Some(NormalizedWeekRule::Odd),
                    "even" => return Some(NormalizedWeekRule::Even),
                    _ => {}
                }
                // "[1,4]" 形式
                if t.starts_with('[') && t.ends_with(']') {
                    let inner = &t[1..t.len() - 1];
                    if inner.trim().is_empty() {
                        return Some(NormalizedWeekRule::Specific(vec![]));
                    }
                    let mut weeks: Vec<i64> = Vec::new();
                    for part in inner.split(',') {
                        let Ok(n) = part.trim().parse::<i64>() else {
                            return None;
                        };
                        if n >= 1 && !weeks.contains(&n) {
                            weeks.push(n);
                        }
                    }
                    weeks.sort_unstable();
                    return Some(NormalizedWeekRule::Specific(weeks));
                }
                // "1,4" 形式：所有部分都能解析且 >= 1 才算成功
                if t.contains(',') {
                    let parts: Vec<&str> = t.split(',').collect();
                    let mut weeks: Vec<i64> = Vec::new();
                    let mut ok = true;
                    for part in &parts {
                        match part.trim().parse::<i64>() {
                            Ok(n) if n >= 1 => {
                                if !weeks.contains(&n) {
                                    weeks.push(n);
                                }
                            }
                            _ => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok && weeks.len() == parts.len() {
                        weeks.sort_unstable();
                        return Some(NormalizedWeekRule::Specific(weeks));
                    }
                }
                // 纯数字字符串
                if let Ok(n) = t.parse::<i64>() {
                    return if n >= 1 {
                        Some(NormalizedWeekRule::Cycle(n))
                    } else {
                        None
                    };
                }
                None
            }
            WeekRule::Cycle(n) => {
                if *n >= 1 {
                    Some(NormalizedWeekRule::Cycle(*n))
                } else {
                    None
                }
            }
            WeekRule::Specific(list) => {
                let mut weeks: Vec<i64> = Vec::new();
                for item in list {
                    if *item >= 1 && !weeks.contains(item) {
                        weeks.push(*item);
                    }
                }
                weeks.sort_unstable();
                Some(NormalizedWeekRule::Specific(weeks))
            }
        }
    }

    /// 判断周规则是否覆盖指定绝对周次（对应 week_rule_matches）。
    pub fn matches(&self, absolute_week: i64, max_week_cycle: i64) -> bool {
        match self.normalized() {
            None => true,
            Some(NormalizedWeekRule::All) => true,
            Some(NormalizedWeekRule::Odd) => absolute_week % 2 == 1,
            Some(NormalizedWeekRule::Even) => absolute_week % 2 == 0,
            Some(NormalizedWeekRule::Cycle(n)) => {
                cycle_week_for(absolute_week, max_week_cycle) == n
            }
            Some(NormalizedWeekRule::Specific(list)) => list.contains(&absolute_week),
        }
    }
}

/// 判断周规则是否覆盖指定周次（服务层 _is_in_week 用）。
///
/// - rule 为 None：匹配（weeks is None）
/// - 归一化失败（present-but-unusable）：不匹配
/// - int 规则：优先用调用方算好的 cycle_week 比对
pub fn is_in_week(
    rule: Option<&WeekRule>,
    absolute_week: i64,
    max_week_cycle: i64,
    cycle_week: Option<i64>,
) -> bool {
    let Some(rule) = rule else {
        return true;
    };
    match rule.normalized() {
        None => false,
        Some(NormalizedWeekRule::Cycle(_)) => match (rule.normalized(), cycle_week) {
            (Some(NormalizedWeekRule::Cycle(n)), Some(cw)) => cw == n,
            _ => rule.matches(absolute_week, max_week_cycle),
        },
        Some(_) => rule.matches(absolute_week, max_week_cycle),
    }
}

/// "YYYY-MM-DD" -> (year, month, day)
fn parse_ymd(s: &str) -> Option<(i32, u32, u32)> {
    let mut it = s.trim().split('-');
    let y = it.next()?.parse().ok()?;
    let m = it.next()?.parse().ok()?;
    let d = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None;
    }
    Some((y, m, d))
}

/// 两个日期之间的天数（current - start），儒略日差值。
fn days_between(start: (i32, u32, u32), current: (i32, u32, u32)) -> i64 {
    fn to_jdn(y: i32, m: u32, d: u32) -> i64 {
        let a = (14 - m as i64) / 12;
        let yy = y as i64 + 4800 - a;
        let mm = m as i64 + 12 * a - 3;
        d as i64
            + (153 * mm + 2) / 5
            + 365 * yy
            + yy / 4
            - yy / 100
            + yy / 400
            - 32045
    }
    to_jdn(current.0, current.1, current.2) - to_jdn(start.0, start.1, start.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn week_number_after_start() {
        // 2026-09-01 起
        assert_eq!(get_week_number("2026-09-01", (2026, 9, 1)), 1);
        assert_eq!(get_week_number("2026-09-01", (2026, 9, 7)), 1);
        assert_eq!(get_week_number("2026-09-01", (2026, 9, 8)), 2);
        assert_eq!(get_week_number("2026-09-01", (2026, 9, 14)), 2);
        assert_eq!(get_week_number("2026-09-01", (2026, 9, 15)), 3);
    }

    #[test]
    fn week_number_before_start() {
        // 开学前 1~7 天 -> -1，8~14 天 -> -2
        assert_eq!(get_week_number("2026-09-01", (2026, 8, 31)), -1);
        assert_eq!(get_week_number("2026-09-01", (2026, 8, 25)), -1);
        assert_eq!(get_week_number("2026-09-01", (2026, 8, 24)), -2);
    }

    #[test]
    fn cycle_week_positive_and_negative() {
        assert_eq!(get_cycle_week(1, 2), 1);
        assert_eq!(get_cycle_week(2, 2), 2);
        assert_eq!(get_cycle_week(3, 2), 1);
        // 负周次：-1 -> 2(双周), -2 -> 1(单周)
        assert_eq!(get_cycle_week(-1, 2), 2);
        assert_eq!(get_cycle_week(-2, 2), 1);
    }

    #[test]
    fn week_rule_forms() {
        let all = WeekRule::Text("all".into());
        let odd = WeekRule::Text("odd".into());
        let even = WeekRule::Text("even".into());
        assert!(all.matches(5, 2));
        assert!(odd.matches(1, 2));
        assert!(!odd.matches(2, 2));
        assert!(even.matches(2, 2));
        assert!(!even.matches(3, 2));

        // int = 周期内第几周
        let cycle2 = WeekRule::Cycle(2);
        assert!(cycle2.matches(2, 2));
        assert!(cycle2.matches(4, 2));
        assert!(!cycle2.matches(3, 2));

        // 列表 = 绝对周次
        let list = WeekRule::Specific(vec![1, 4]);
        assert!(list.matches(1, 2));
        assert!(list.matches(4, 2));
        assert!(!list.matches(2, 2));

        // QML 字符串转换形式
        let csv = WeekRule::Text("1,4".into());
        assert_eq!(csv.normalized(), Some(NormalizedWeekRule::Specific(vec![1, 4])));
        let bracketed = WeekRule::Text("[2,3]".into());
        assert_eq!(bracketed.normalized(), Some(NormalizedWeekRule::Specific(vec![2, 3])));
    }

    #[test]
    fn is_in_week_semantics() {
        // None 规则匹配
        assert!(is_in_week(None, 5, 2, Some(1)));
        // 不可用规则不匹配（present-but-unusable）
        let bad = WeekRule::Text("garbage".into());
        assert!(!is_in_week(Some(&bad), 5, 2, Some(1)));
        // int 规则优先用 cycle_week
        let cycle_rule = WeekRule::Cycle(2);
        assert!(is_in_week(Some(&cycle_rule), 4, 2, Some(2)));
        assert!(!is_in_week(Some(&cycle_rule), 4, 2, Some(1)));
        // 无 cycle_week 时退回绝对周次换算
        assert!(is_in_week(Some(&cycle_rule), 2, 2, None));
    }
}

