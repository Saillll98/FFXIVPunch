use crate::core::calculator::parse_cutoff_minutes;
use crate::models::{TodoCycleType, TodoItem, TodoItemView, TodoOverview};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone};

fn local_dt_to_ms(date: NaiveDate, minutes_of_day: i64) -> i64 {
    let h = ((minutes_of_day / 60).clamp(0, 23)) as u32;
    let m = ((minutes_of_day % 60).clamp(0, 59)) as u32;
    let time = NaiveTime::from_hms_opt(h, m, 0).expect("valid time");
    let naive = date.and_time(time);
    match Local.from_local_datetime(&naive) {
        chrono::LocalResult::Single(dt) => dt.timestamp_millis(),
        chrono::LocalResult::Ambiguous(dt, _) => dt.timestamp_millis(),
        chrono::LocalResult::None => Local
            .from_local_datetime(&(naive + Duration::hours(1)))
            .earliest()
            .map(|dt| dt.timestamp_millis())
            .unwrap_or(0),
    }
}

/// 计算当前时刻所属的“每日待办周期键”与下一次重置的毫秒时间戳
pub fn compute_daily_cycle(now_ms: i64, reset_time_str: &str) -> (String, i64) {
    let reset_min = parse_cutoff_minutes(reset_time_str);
    let now_dt = Local
        .timestamp_millis_opt(now_ms)
        .single()
        .unwrap_or_else(Local::now);
    let today = now_dt.date_naive();
    let today_reset_ms = local_dt_to_ms(today, reset_min);

    let (cycle_start_date, next_reset_ms) = if now_ms >= today_reset_ms {
        let tomorrow = today.succ_opt().unwrap_or(today);
        (today, local_dt_to_ms(tomorrow, reset_min))
    } else {
        let yesterday = today.pred_opt().unwrap_or(today);
        (yesterday, today_reset_ms)
    };

    let key = format!(
        "D:{}T{:02}:{:02}",
        cycle_start_date.format("%Y-%m-%d"),
        reset_min / 60,
        reset_min % 60
    );
    (key, next_reset_ms)
}

/// 计算当前时刻所属的“每周待办周期键”与下一次重置的毫秒时间戳
/// `reset_weekday`: 1=周一 .. 7=周日（FF14 默认 2=周二 16:00）
pub fn compute_weekly_cycle(now_ms: i64, reset_weekday: u8, reset_time_str: &str) -> (String, i64) {
    let reset_min = parse_cutoff_minutes(reset_time_str);
    let target_wd = i64::from(reset_weekday.clamp(1, 7)); // 1..=7
    let now_dt = Local
        .timestamp_millis_opt(now_ms)
        .single()
        .unwrap_or_else(Local::now);
    let today = now_dt.date_naive();
    let current_wd = i64::from(today.weekday().number_from_monday()); // 1..=7

    let days_since = (current_wd - target_wd).rem_euclid(7);
    let candidate_date = today - Duration::days(days_since);
    let candidate_ms = local_dt_to_ms(candidate_date, reset_min);

    let (cycle_start_date, next_reset_ms) = if now_ms >= candidate_ms {
        let next_date = candidate_date + Duration::days(7);
        (candidate_date, local_dt_to_ms(next_date, reset_min))
    } else {
        let prev_date = candidate_date - Duration::days(7);
        (prev_date, candidate_ms)
    };

    let key = format!(
        "W:{}T{:02}:{:02}",
        cycle_start_date.format("%Y-%m-%d"),
        reset_min / 60,
        reset_min % 60
    );
    (key, next_reset_ms)
}

pub fn build_todo_overview(
    items: Vec<TodoItem>,
    daily_reset_time: &str,
    weekly_reset_weekday: u8,
    weekly_reset_time: &str,
    now_ms: i64,
) -> TodoOverview {
    let (daily_key, next_daily_reset_at) = compute_daily_cycle(now_ms, daily_reset_time);
    let (weekly_key, next_weekly_reset_at) =
        compute_weekly_cycle(now_ms, weekly_reset_weekday, weekly_reset_time);

    let mut daily_items = Vec::new();
    let mut weekly_items = Vec::new();

    for item in items {
        let expected_key = match item.cycle_type {
            TodoCycleType::Daily => &daily_key,
            TodoCycleType::Weekly => &weekly_key,
        };
        let is_completed = item.completed_cycle_key.as_deref() == Some(expected_key.as_str());
        let view = TodoItemView {
            id: item.id,
            title: item.title,
            cycle_type: item.cycle_type,
            note: item.note,
            sort_order: item.sort_order,
            is_completed,
            completed_at: if is_completed {
                item.completed_at
            } else {
                None
            },
        };
        match item.cycle_type {
            TodoCycleType::Daily => daily_items.push(view),
            TodoCycleType::Weekly => weekly_items.push(view),
        }
    }

    TodoOverview {
        daily_cycle_key: daily_key,
        next_daily_reset_at,
        daily_reset_time: daily_reset_time.to_string(),
        weekly_cycle_key: weekly_key,
        next_weekly_reset_at,
        weekly_reset_weekday,
        weekly_reset_time: weekly_reset_time.to_string(),
        daily_items,
        weekly_items,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_ms(y: i32, m: u32, d: u32, hh: u32, mm: u32, ss: u32) -> i64 {
        let naive = NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(hh, mm, ss)
            .unwrap();
        Local
            .from_local_datetime(&naive)
            .earliest()
            .unwrap()
            .timestamp_millis()
    }

    #[test]
    fn test_daily_cycle_resets_precisely_at_2300() {
        let before = local_ms(2026, 12, 29, 22, 59, 59);
        let after = local_ms(2026, 12, 29, 23, 0, 0);

        let (k1, next1) = compute_daily_cycle(before, "23:00");
        let (k2, next2) = compute_daily_cycle(after, "23:00");

        assert_eq!(k1, "D:2026-12-28T23:00");
        assert_eq!(next1, after);
        assert_eq!(k2, "D:2026-12-29T23:00");
        assert_eq!(next2, local_ms(2026, 12, 30, 23, 0, 0));
    }

    #[test]
    fn test_weekly_cycle_resets_precisely_at_tuesday_1600() {
        // 2026-12-29 是周二
        let before = local_ms(2026, 12, 29, 15, 59, 59);
        let after = local_ms(2026, 12, 29, 16, 0, 0);

        let (k1, next1) = compute_weekly_cycle(before, 2, "16:00");
        let (k2, next2) = compute_weekly_cycle(after, 2, "16:00");

        assert_eq!(k1, "W:2026-12-22T16:00");
        assert_eq!(next1, after);
        assert_eq!(k2, "W:2026-12-29T16:00");
        assert_eq!(next2, local_ms(2027, 1, 5, 16, 0, 0));
    }

    #[test]
    fn test_completed_item_automatically_resets_in_next_cycle() {
        let before = local_ms(2026, 12, 29, 22, 30, 0);
        let after = local_ms(2026, 12, 29, 23, 5, 0);
        let (k_before, _) = compute_daily_cycle(before, "23:00");

        let item = TodoItem {
            id: "t1".to_string(),
            title: "每日随机任务".to_string(),
            cycle_type: TodoCycleType::Daily,
            note: String::new(),
            sort_order: 0,
            completed_cycle_key: Some(k_before),
            completed_at: Some(before),
            created_at: before,
            updated_at: before,
        };

        let ov_before = build_todo_overview(vec![item.clone()], "23:00", 2, "16:00", before);
        assert!(ov_before.daily_items[0].is_completed);

        let ov_after = build_todo_overview(vec![item], "23:00", 2, "16:00", after);
        assert!(!ov_after.daily_items[0].is_completed);
    }
}
