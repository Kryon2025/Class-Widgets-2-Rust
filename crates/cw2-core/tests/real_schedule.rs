//! 集成测试：用真实课表文件（fork 仓库里的 New Schedule 1.json）验证解析与运行时。

use cw2_core::schedule::parser::ScheduleParser;
use cw2_core::schedule::runtime::ScheduleRuntime;
use cw2_core::schedule::service::ScheduleSettings;
use std::path::PathBuf;

fn real_schedule_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../主程序修改/Class-Widgets-2/configs/schedules/New Schedule 1.json")
}

#[test]
fn parse_real_schedule() {
    let path = real_schedule_path();
    if !path.exists() {
        eprintln!("skip: real schedule not found at {}", path.display());
        return;
    }
    let schedule = ScheduleParser::load(&path).expect("real schedule should parse");
    assert!(!schedule.subjects.is_empty(), "should have subjects");
    assert!(!schedule.days.is_empty(), "should have days");
    assert_eq!(schedule.meta.version, 1);
    println!(
        "subjects={}, days={}, overrides={}",
        schedule.subjects.len(),
        schedule.days.len(),
        schedule.overrides.len()
    );
}

#[test]
fn runtime_refresh_with_real_schedule() {
    let path = real_schedule_path();
    if !path.exists() {
        eprintln!("skip: real schedule not found at {}", path.display());
        return;
    }
    let schedule = ScheduleParser::load(&path).unwrap();
    let mut runtime = ScheduleRuntime::new(ScheduleSettings::default());
    runtime.set_schedule(schedule);
    let result = runtime.refresh();
    let snap = &result.snapshot;
    assert!(snap.current_week != 0, "week should be computed");
    assert!(
        snap.current_status.as_str() == "class"
            || snap.current_status.as_str() == "break"
            || snap.current_status.as_str() == "activity"
            || snap.current_status.as_str() == "free"
            || snap.current_status.as_str() == "preparation",
        "unexpected status {}",
        snap.current_status
    );
    println!(
        "status={}, week={}, cycle_week={}, remaining={}s, progress={}",
        snap.current_status,
        snap.current_week,
        snap.current_week_of_cycle,
        snap.remaining_seconds,
        snap.progress
    );
}
