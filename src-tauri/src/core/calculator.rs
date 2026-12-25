use crate::models::{
    CalendarRaidRecord, DailySummary, MonthOverview, MonthStats, MonthlyAvgMode, PunchSession,
    RaidDuty, RaidDutyOverviewItem, RaidEntryMode, RaidOverview, RaidSession, RaidStatus,
    SessionStatus, SplitPunchRecord,
};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// 解析 "HH:MM" 格式的分界时间为距离 00:00 的分钟数（默认 240 即 04:00）
pub fn parse_cutoff_minutes(cutoff_time: &str) -> i64 {
    let parts: Vec<&str> = cutoff_time.split(':').collect();
    if parts.len() == 2 {
        if let (Ok(h), Ok(m)) = (parts[0].parse::<i64>(), parts[1].parse::<i64>()) {
            if (0..24).contains(&h) && (0..60).contains(&m) {
                return h * 60 + m;
            }
        }
    }
    240
}

fn local_naive_to_utc_ms(date: NaiveDate, cutoff_minutes: i64) -> i64 {
    let hour = (cutoff_minutes / 60) as u32;
    let minute = (cutoff_minutes % 60) as u32;
    let time = NaiveTime::from_hms_opt(hour, minute, 0)
        .unwrap_or_else(|| NaiveTime::from_hms_opt(4, 0, 0).expect("valid fallback time"));
    let naive_dt = date.and_time(time);
    match Local.from_local_datetime(&naive_dt) {
        chrono::LocalResult::Single(dt) => dt.timestamp_millis(),
        chrono::LocalResult::Ambiguous(dt, _) => dt.timestamp_millis(),
        chrono::LocalResult::None => {
            // 极少数夏令时跳变空洞时向后平移 1 小时兜底
            let shifted = naive_dt + Duration::hours(1);
            Local
                .from_local_datetime(&shifted)
                .earliest()
                .map(|dt| dt.timestamp_millis())
                .unwrap_or(0)
        }
    }
}

/// 返回某逻辑日 D 的真实时间区间 [start_ms, end_ms)
pub fn workday_bounds_ms(workday: NaiveDate, cutoff_minutes: i64) -> (i64, i64) {
    let start = local_naive_to_utc_ms(workday, cutoff_minutes);
    let next_day = workday.succ_opt().unwrap_or(workday);
    let end = local_naive_to_utc_ms(next_day, cutoff_minutes);
    (start, end)
}

/// 返回某逻辑月 (year, month) 的真实时间区间 [start_ms, end_ms)
pub fn month_bounds_ms(year: i32, month: u32, cutoff_minutes: i64) -> (i64, i64) {
    let first_day =
        NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_else(|| Local::now().date_naive());
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next_first_day = NaiveDate::from_ymd_opt(next_year, next_month, 1).unwrap_or(first_day);
    (
        local_naive_to_utc_ms(first_day, cutoff_minutes),
        local_naive_to_utc_ms(next_first_day, cutoff_minutes),
    )
}

/// 计算任意 UTC 毫秒时间戳归属的逻辑日
pub fn workday_of_timestamp(ts_ms: i64, cutoff_minutes: i64) -> NaiveDate {
    let dt = Local
        .timestamp_millis_opt(ts_ms)
        .single()
        .unwrap_or_else(Local::now);
    let shifted = dt - Duration::minutes(cutoff_minutes);
    shifted.date_naive()
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid month start");
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next_first = NaiveDate::from_ymd_opt(next_year, next_month, 1).expect("valid next month");
    (next_first - first).num_days().max(1) as u32
}

/// 合并重叠或相邻的时间区间（Interval Union），避免手动补卡重叠导致单日时长虚高
pub fn merge_intervals(mut intervals: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    intervals.retain(|(s, e)| e > s);
    if intervals.is_empty() {
        return Vec::new();
    }
    intervals.sort_by_key(|&(s, _)| s);

    let mut merged: Vec<(i64, i64)> = Vec::with_capacity(intervals.len());
    for (start, end) in intervals {
        if let Some(last) = merged.last_mut() {
            if start <= last.1 {
                if end > last.1 {
                    last.1 = end;
                }
                continue;
            }
        }
        merged.push((start, end));
    }
    merged
}

pub fn merged_duration_ms(intervals: Vec<(i64, i64)>) -> i64 {
    merge_intervals(intervals)
        .into_iter()
        .map(|(s, e)| (e - s).max(0))
        .sum()
}

/// 按每日打卡分界时间，将单条原始会话动态拆分为一个或多个逻辑日片段
pub fn split_session_by_cutoff(
    session: &PunchSession,
    cutoff_minutes: i64,
    now_ms: i64,
) -> Vec<SplitPunchRecord> {
    let is_running = session.status == SessionStatus::Running && session.end_time.is_none();
    let effective_end = session.end_time.unwrap_or(now_ms).max(session.start_time);

    let mut raw_parts: Vec<(NaiveDate, i64, i64, bool)> = Vec::new();
    let mut cursor = session.start_time;

    // 防止极端零长度会话丢失
    if effective_end == session.start_time {
        let wd = workday_of_timestamp(cursor, cutoff_minutes);
        raw_parts.push((wd, cursor, cursor, is_running));
    } else {
        while cursor < effective_end {
            let wd = workday_of_timestamp(cursor, cutoff_minutes);
            let (_, day_end) = workday_bounds_ms(wd, cutoff_minutes);
            let seg_end = effective_end.min(day_end);
            let part_is_running = is_running && seg_end == effective_end;
            raw_parts.push((wd, cursor, seg_end, part_is_running));

            if seg_end <= cursor {
                break;
            }
            cursor = seg_end;
        }
    }

    let total_parts = raw_parts.len() as u32;
    let is_split = total_parts > 1;

    raw_parts
        .into_iter()
        .enumerate()
        .map(|(idx, (wd, seg_start, seg_end, part_running))| {
            let part_idx = (idx as u32) + 1;
            let wd_str = wd.format("%Y-%m-%d").to_string();
            SplitPunchRecord {
                segment_id: if is_split {
                    format!("{}#{}", session.id, part_idx)
                } else {
                    session.id.clone()
                },
                original_session_id: session.id.clone(),
                workday: wd_str,
                start_time: seg_start,
                end_time: if part_running { None } else { Some(seg_end) },
                duration_ms: (seg_end - seg_start).max(0),
                source: session.source.clone(),
                status: if part_running {
                    SessionStatus::Running
                } else if session.status == SessionStatus::Running {
                    SessionStatus::Completed
                } else {
                    session.status.clone()
                },
                process_name: session.process_name.clone(),
                note: session.note.clone(),
                is_split,
                split_part_index: part_idx,
                split_part_total: total_parts,
                original_start_time: session.start_time,
                original_end_time: session.end_time,
            }
        })
        .collect()
}

/// 计算当前逻辑日的实时有效累计时长（去重合并后）
pub fn compute_workday_duration_ms(
    sessions: &[PunchSession],
    target_workday: NaiveDate,
    cutoff_minutes: i64,
    now_ms: i64,
) -> i64 {
    let (day_start, day_end) = workday_bounds_ms(target_workday, cutoff_minutes);
    let mut intervals = Vec::new();
    for s in sessions {
        let eff_end = s.end_time.unwrap_or(now_ms).max(s.start_time);
        let clip_start = s.start_time.max(day_start);
        let clip_end = eff_end.min(day_end);
        if clip_end > clip_start {
            intervals.push((clip_start, clip_end));
        }
    }
    merged_duration_ms(intervals)
}

/// 计算指定逻辑月的完整统计视图（供打卡记录、工时记录、日历与顶部汇总共用）
/// 注意：raid_records 仅用于日历角标与详情抽屉展示，绝不计入游戏总登录工时与月度统计指标。
pub fn compute_month_overview(
    sessions: &[PunchSession],
    raid_records: &[CalendarRaidRecord],
    year: i32,
    month: u32,
    cutoff_time: &str,
    avg_mode: MonthlyAvgMode,
    now_ms: i64,
) -> MonthOverview {
    let cutoff_minutes = parse_cutoff_minutes(cutoff_time);
    let current_wd = workday_of_timestamp(now_ms, cutoff_minutes);
    let total_days = days_in_month(year, month);

    // 按逻辑日聚合当月固定队开荒时长与次数（仅用于日历角标展示）
    let mut raid_by_day: HashMap<&str, (i64, u32)> = HashMap::new();
    for rec in raid_records {
        let entry = raid_by_day.entry(rec.workday.as_str()).or_insert((0, 0));
        entry.0 += rec.duration_ms.max(0);
        entry.1 += 1;
    }

    // 1. 拆分所有相关会话，筛选归属目标逻辑月的记录
    let mut month_records: Vec<SplitPunchRecord> = Vec::new();
    let mut day_segments: BTreeMap<NaiveDate, Vec<SplitPunchRecord>> = BTreeMap::new();

    for session in sessions {
        let parts = split_session_by_cutoff(session, cutoff_minutes, now_ms);
        for part in parts {
            if let Ok(wd) = NaiveDate::parse_from_str(&part.workday, "%Y-%m-%d") {
                if wd.year() == year && wd.month() == month {
                    day_segments.entry(wd).or_default().push(part.clone());
                    month_records.push(part);
                }
            }
        }
    }

    // 打卡记录默认按开始时间倒序
    month_records.sort_by_key(|a| std::cmp::Reverse(a.start_time));

    // 2. 生成整月每一天的汇总数据（按日期升序，供日历和工时记录直接使用）
    let mut daily_summaries: Vec<DailySummary> = Vec::with_capacity(total_days as usize);
    let mut month_total_duration_ms: i64 = 0;
    let mut ended_total_duration_ms: i64 = 0;
    let mut ended_days_count: u32 = 0;
    let mut ended_active_days_count: u32 = 0;
    let mut active_days_count: u32 = 0;
    let mut longest_day_duration_ms: Option<i64> = None;
    let mut longest_day_workday: Option<String> = None;

    for day in 1..=total_days {
        let wd = NaiveDate::from_ymd_opt(year, month, day).expect("valid day");
        let wd_str = wd.format("%Y-%m-%d").to_string();
        let is_ended = wd < current_wd;
        if is_ended {
            ended_days_count += 1;
        }

        if let Some(segments) = day_segments.get(&wd) {
            let mut intervals = Vec::with_capacity(segments.len());
            let mut earliest: Option<(i64, bool)> = None;
            let mut latest: Option<i64> = None;
            let mut is_running = false;

            for seg in segments {
                let seg_end = seg.end_time.unwrap_or(now_ms).max(seg.start_time);
                intervals.push((seg.start_time, seg_end));

                let is_cont = seg.is_split && seg.split_part_index > 1;
                match earliest {
                    None => earliest = Some((seg.start_time, is_cont)),
                    Some((e_time, _)) if seg.start_time < e_time => {
                        earliest = Some((seg.start_time, is_cont))
                    }
                    _ => {}
                }

                if seg.end_time.is_none() {
                    is_running = true;
                }
                match latest {
                    None => latest = Some(seg_end),
                    Some(l_time) if seg_end > l_time => latest = Some(seg_end),
                    _ => {}
                }
            }

            let day_duration = merged_duration_ms(intervals);
            month_total_duration_ms += day_duration;

            if day_duration > 0 {
                active_days_count += 1;
            }

            if is_ended {
                ended_total_duration_ms += day_duration;
                if day_duration > 0 {
                    ended_active_days_count += 1;
                    let is_new_record = match longest_day_duration_ms {
                        None => true,
                        Some(prev) => day_duration > prev,
                    };
                    if is_new_record {
                        longest_day_duration_ms = Some(day_duration);
                        longest_day_workday = Some(wd_str.clone());
                    }
                }
            }

            let (raid_ms, raid_cnt) = raid_by_day.get(wd_str.as_str()).copied().unwrap_or((0, 0));

            daily_summaries.push(DailySummary {
                workday: wd_str,
                earliest_login: earliest.map(|(t, _)| t),
                earliest_is_continuation: earliest.map(|(_, c)| c).unwrap_or(false),
                latest_logout: if is_running { None } else { latest },
                is_running,
                total_duration_ms: day_duration,
                session_count: segments.len() as u32,
                is_ended,
                raid_total_duration_ms: raid_ms,
                raid_session_count: raid_cnt,
            });
        } else {
            let (raid_ms, raid_cnt) = raid_by_day.get(wd_str.as_str()).copied().unwrap_or((0, 0));
            daily_summaries.push(DailySummary {
                workday: wd_str,
                earliest_login: None,
                earliest_is_continuation: false,
                latest_logout: None,
                is_running: false,
                total_duration_ms: 0,
                session_count: 0,
                is_ended,
                raid_total_duration_ms: raid_ms,
                raid_session_count: raid_cnt,
            });
        }
    }

    // 3. 计算月均工时（Q2：支持 active_days 默认 与 all_ended_days 两种模式）
    let avg_denominator_days = match avg_mode {
        MonthlyAvgMode::ActiveDays => ended_active_days_count,
        MonthlyAvgMode::AllEndedDays => ended_days_count,
    };
    let avg_duration_ms = if avg_denominator_days > 0 {
        Some(ended_total_duration_ms / (avg_denominator_days as i64))
    } else {
        None
    };

    MonthOverview {
        year,
        month,
        current_workday: current_wd.format("%Y-%m-%d").to_string(),
        cutoff_time: cutoff_time.to_string(),
        stats: MonthStats {
            total_duration_ms: month_total_duration_ms,
            ended_total_duration_ms,
            avg_duration_ms,
            avg_denominator_days,
            avg_mode,
            longest_day_duration_ms,
            longest_day_workday,
            active_days_count,
            total_records_count: month_records.len() as u32,
        },
        records: month_records,
        daily_summaries,
        raid_records: raid_records.to_vec(),
    }
}

/// 聚合开荒记录总览（供「开荒记录」页面左侧副本列表、概览及右侧按月筛选使用）
pub fn compute_raid_overview(duties: Vec<RaidDuty>, sessions: Vec<RaidSession>) -> RaidOverview {
    let mut sessions_by_duty: HashMap<String, Vec<&RaidSession>> = HashMap::new();
    let mut months_set: BTreeSet<String> = BTreeSet::new();

    for s in &sessions {
        sessions_by_duty
            .entry(s.duty_id.clone())
            .or_default()
            .push(s);
        if s.workday.len() >= 7 {
            months_set.insert(s.workday[..7].to_string());
        }
    }

    let mut duty_items: Vec<RaidDutyOverviewItem> = duties
        .into_iter()
        .map(|duty| {
            let list = sessions_by_duty
                .get(&duty.id)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let total_duration_ms: i64 = list.iter().map(|s| s.duration_ms.max(0)).sum();
            let session_count = list.len() as u32;
            let avg_duration_ms = if session_count > 0 {
                total_duration_ms / (session_count as i64)
            } else {
                0
            };

            let first_workday = list
                .iter()
                .map(|s| s.workday.as_str())
                .min()
                .map(String::from);
            let last_workday = list
                .iter()
                .map(|s| s.workday.as_str())
                .max()
                .map(String::from);

            // 找到该副本最近一次使用起止时间模式的记录，用于下次弹窗记忆默认上下班时刻
            let last_range = list
                .iter()
                .filter(|s| {
                    s.entry_mode == RaidEntryMode::Range
                        && s.start_time.is_some()
                        && s.end_time.is_some()
                })
                .max_by_key(|s| (s.workday.as_str(), s.start_time.unwrap_or(0)));

            RaidDutyOverviewItem {
                duty,
                total_duration_ms,
                session_count,
                avg_duration_ms,
                first_workday,
                last_workday,
                last_range_start_time: last_range.and_then(|s| s.start_time),
                last_range_end_time: last_range.and_then(|s| s.end_time),
            }
        })
        .collect();

    // 排序：开荒中置顶，已过本在后；同状态内按最近打本日期/更新时间倒序
    duty_items.sort_by(|a, b| {
        let status_ord = |s: RaidStatus| match s {
            RaidStatus::Prog => 0u8,
            RaidStatus::Cleared => 1u8,
        };
        status_ord(a.duty.status)
            .cmp(&status_ord(b.duty.status))
            .then_with(|| b.last_workday.cmp(&a.last_workday))
            .then_with(|| b.duty.updated_at.cmp(&a.duty.updated_at))
    });

    let available_months: Vec<String> = months_set.into_iter().rev().collect();

    RaidOverview {
        duties: duty_items,
        sessions,
        available_months,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::SessionSource;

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

    fn make_session(id: &str, start: i64, end: Option<i64>) -> PunchSession {
        PunchSession {
            id: id.to_string(),
            start_time: start,
            end_time: end,
            last_seen_at: end.unwrap_or(start),
            source: SessionSource::Auto,
            status: if end.is_some() {
                SessionStatus::Completed
            } else {
                SessionStatus::Running
            },
            process_name: Some("ffxiv_dx11.exe".to_string()),
            note: String::new(),
            created_at: start,
            updated_at: end.unwrap_or(start),
        }
    }

    #[test]
    fn test_cross_cutoff_splits_into_two_records() {
        let s = make_session(
            "s1",
            local_ms(2026, 12, 18, 23, 0, 0),
            Some(local_ms(2026, 12, 19, 5, 30, 0)),
        );
        let parts = split_session_by_cutoff(&s, 240, local_ms(2026, 12, 19, 12, 0, 0));
        assert_eq!(parts.len(), 2);
        assert!(parts[0].is_split);
        assert_eq!(parts[0].workday, "2026-12-18");
        assert_eq!(parts[0].duration_ms, 5 * 3600 * 1000);
        assert_eq!(parts[1].workday, "2026-12-19");
        assert_eq!(parts[1].duration_ms, 90 * 60 * 1000);
        assert_eq!(parts[0].original_session_id, "s1");
        assert_eq!(parts[1].original_session_id, "s1");
    }

    #[test]
    fn test_interval_union_merges_overlaps() {
        let merged = merge_intervals(vec![(100, 300), (200, 500), (600, 700), (650, 680)]);
        assert_eq!(merged, vec![(100, 500), (600, 700)]);
        assert_eq!(merged_duration_ms(merged), 500);
    }

    #[test]
    fn test_month_stats_active_days_vs_all_ended_days_and_excludes_today_from_longest() {
        // 假设当前时间是 2026-12-05 15:00（逻辑日为 2026-12-05，已结束逻辑日为 1, 2, 3, 4 共 4 天）
        let now = local_ms(2026, 12, 5, 15, 0, 0);
        let sessions = vec![
            // 12-01: 2 小时
            make_session(
                "s1",
                local_ms(2026, 12, 1, 20, 0, 0),
                Some(local_ms(2026, 12, 1, 22, 0, 0)),
            ),
            // 12-03: 4 小时
            make_session(
                "s2",
                local_ms(2026, 12, 3, 20, 0, 0),
                Some(local_ms(2026, 12, 4, 0, 0, 0)),
            ),
            // 12-05 (今天): 6 小时（打破纪录，但不应计入“单日最长工时”和“月均工时”，但计入“本月总工时”）
            make_session(
                "s3",
                local_ms(2026, 12, 5, 8, 0, 0),
                Some(local_ms(2026, 12, 5, 14, 0, 0)),
            ),
        ];

        // 默认模式：active_days（已结束有记录天数 = 2 天，已结束总工时 = 6h -> 月均 3h）
        let overview_active = compute_month_overview(
            &sessions,
            &[],
            2026,
            12,
            "04:00",
            MonthlyAvgMode::ActiveDays,
            now,
        );
        assert_eq!(overview_active.stats.total_duration_ms, 12 * 3600 * 1000);
        assert_eq!(overview_active.stats.avg_denominator_days, 2);
        assert_eq!(overview_active.stats.avg_duration_ms, Some(3 * 3600 * 1000));
        assert_eq!(
            overview_active.stats.longest_day_duration_ms,
            Some(4 * 3600 * 1000)
        );
        assert_eq!(
            overview_active.stats.longest_day_workday.as_deref(),
            Some("2026-12-03")
        );

        // 备选模式：all_ended_days（已结束全部天数 = 4 天，已结束总工时 = 6h -> 月均 1.5h）
        let overview_all = compute_month_overview(
            &sessions,
            &[],
            2026,
            12,
            "04:00",
            MonthlyAvgMode::AllEndedDays,
            now,
        );
        assert_eq!(overview_all.stats.avg_denominator_days, 4);
        assert_eq!(overview_all.stats.avg_duration_ms, Some(90 * 60 * 1000));
    }

    #[test]
    fn test_first_day_of_month_has_no_ended_days() {
        let now = local_ms(2026, 12, 1, 18, 0, 0);
        let sessions = vec![make_session(
            "s1",
            local_ms(2026, 12, 1, 10, 0, 0),
            Some(local_ms(2026, 12, 1, 13, 0, 0)),
        )];
        let overview = compute_month_overview(
            &sessions,
            &[],
            2026,
            12,
            "04:00",
            MonthlyAvgMode::ActiveDays,
            now,
        );
        assert_eq!(overview.stats.total_duration_ms, 3 * 3600 * 1000);
        assert_eq!(overview.stats.avg_duration_ms, None);
        assert_eq!(overview.stats.longest_day_duration_ms, None);
    }

    #[test]
    fn test_raid_records_isolated_from_game_total_and_aggregated_correctly() {
        use crate::models::RaidCategory;

        let now = local_ms(2026, 12, 10, 12, 0, 0);
        let game_sessions = vec![make_session(
            "g1",
            local_ms(2026, 12, 5, 20, 0, 0),
            Some(local_ms(2026, 12, 5, 23, 0, 0)),
        )];
        let raid_records = vec![CalendarRaidRecord {
            session_id: "r1".to_string(),
            duty_id: "d1".to_string(),
            duty_name: "绝伊甸".to_string(),
            duty_category: RaidCategory::Ultimate,
            entry_mode: RaidEntryMode::Duration,
            workday: "2026-12-05".to_string(),
            start_time: None,
            end_time: None,
            duration_ms: 2 * 3600 * 1000,
            note: "P3渡劫".to_string(),
        }];

        let overview = compute_month_overview(
            &game_sessions,
            &raid_records,
            2026,
            12,
            "04:00",
            MonthlyAvgMode::ActiveDays,
            now,
        );
        // 主统计总工时仍为 3h，不重复叠加固定队 2h
        assert_eq!(overview.stats.total_duration_ms, 3 * 3600 * 1000);
        let day5 = overview
            .daily_summaries
            .iter()
            .find(|d| d.workday == "2026-12-05")
            .unwrap();
        assert_eq!(day5.total_duration_ms, 3 * 3600 * 1000);
        assert_eq!(day5.raid_total_duration_ms, 2 * 3600 * 1000);
        assert_eq!(day5.raid_session_count, 1);

        let duties = vec![
            RaidDuty {
                id: "d-cleared".to_string(),
                name: "绝欧米茄".to_string(),
                category: RaidCategory::Ultimate,
                status: RaidStatus::Cleared,
                created_at: 1,
                updated_at: 20,
            },
            RaidDuty {
                id: "d-prog".to_string(),
                name: "绝伊甸".to_string(),
                category: RaidCategory::Ultimate,
                status: RaidStatus::Prog,
                created_at: 2,
                updated_at: 10,
            },
        ];
        let raid_sessions = vec![
            RaidSession {
                id: "rs1".to_string(),
                duty_id: "d-prog".to_string(),
                entry_mode: RaidEntryMode::Duration,
                workday: "2026-11-28".to_string(),
                start_time: None,
                end_time: None,
                duration_ms: 2 * 3600 * 1000,
                note: "P1".to_string(),
                created_at: 1,
                updated_at: 1,
            },
            RaidSession {
                id: "rs2".to_string(),
                duty_id: "d-prog".to_string(),
                entry_mode: RaidEntryMode::Duration,
                workday: "2026-12-05".to_string(),
                start_time: None,
                end_time: None,
                duration_ms: 4 * 3600 * 1000,
                note: "P3".to_string(),
                created_at: 2,
                updated_at: 2,
            },
        ];
        let raid_ov = compute_raid_overview(duties, raid_sessions);
        // 开荒中应排在已过本之前
        assert_eq!(raid_ov.duties[0].duty.id, "d-prog");
        assert_eq!(raid_ov.duties[0].total_duration_ms, 6 * 3600 * 1000);
        assert_eq!(raid_ov.duties[0].avg_duration_ms, 3 * 3600 * 1000);
        assert_eq!(
            raid_ov.duties[0].first_workday.as_deref(),
            Some("2026-11-28")
        );
        assert_eq!(
            raid_ov.duties[0].last_workday.as_deref(),
            Some("2026-12-05")
        );
        assert_eq!(raid_ov.available_months, vec!["2026-12", "2026-11"]);
    }
}
