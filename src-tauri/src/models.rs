use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_OWNER: &str = "Saillll98";
pub const REPO_NAME: &str = "FFXIVPunch";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SessionSource {
    Auto,
    Manual,
    Import,
}

impl SessionSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::Manual => "MANUAL",
            Self::Import => "IMPORT",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.to_uppercase().as_str() {
            "MANUAL" => Self::Manual,
            "IMPORT" => Self::Import,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SessionStatus {
    Running,
    Completed,
    Recovered,
}

impl SessionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Running => "RUNNING",
            Self::Completed => "COMPLETED",
            Self::Recovered => "RECOVERED",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.to_uppercase().as_str() {
            "RUNNING" => Self::Running,
            "RECOVERED" => Self::Recovered,
            _ => Self::Completed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PunchSession {
    pub id: String,
    pub start_time: i64,
    pub end_time: Option<i64>,
    pub last_seen_at: i64,
    pub source: SessionSource,
    pub status: SessionStatus,
    pub process_name: Option<String>,
    pub note: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 打卡记录页展示用的单条记录（跨分界线时已按分界点拆分）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitPunchRecord {
    pub segment_id: String,
    pub original_session_id: String,
    pub workday: String,
    pub start_time: i64,
    pub end_time: Option<i64>,
    pub duration_ms: i64,
    pub source: SessionSource,
    pub status: SessionStatus,
    pub process_name: Option<String>,
    pub note: String,
    pub is_split: bool,
    pub split_part_index: u32,
    pub split_part_total: u32,
    pub original_start_time: i64,
    pub original_end_time: Option<i64>,
}

/// 逻辑日汇总（工时记录与日历共用）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailySummary {
    pub workday: String,
    pub earliest_login: Option<i64>,
    pub earliest_is_continuation: bool,
    pub latest_logout: Option<i64>,
    pub is_running: bool,
    pub total_duration_ms: i64,
    pub session_count: u32,
    pub is_ended: bool,
    pub raid_total_duration_ms: i64,
    pub raid_session_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthStats {
    pub total_duration_ms: i64,
    pub ended_total_duration_ms: i64,
    pub avg_duration_ms: Option<i64>,
    pub avg_denominator_days: u32,
    pub avg_mode: MonthlyAvgMode,
    pub longest_day_duration_ms: Option<i64>,
    pub longest_day_workday: Option<String>,
    pub active_days_count: u32,
    pub total_records_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthOverview {
    pub year: i32,
    pub month: u32,
    pub current_workday: String,
    pub cutoff_time: String,
    pub stats: MonthStats,
    pub records: Vec<SplitPunchRecord>,
    pub daily_summaries: Vec<DailySummary>,
    pub raid_records: Vec<CalendarRaidRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveStatus {
    pub is_online: bool,
    pub active_session_id: Option<String>,
    pub active_process_name: Option<String>,
    pub session_start_time: Option<i64>,
    pub current_workday: String,
    pub today_total_duration_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMutationResult {
    pub session: PunchSession,
    pub has_overlap: bool,
    pub overlap_count: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MonthlyAvgMode {
    ActiveDays,
    AllEndedDays,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Light,
    Dark,
    System,
}

fn default_merge_gap_sec() -> u64 {
    180
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettings {
    pub auto_start: bool,
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub monitored_processes: Vec<String>,
    pub poll_interval_sec: u64,
    pub min_session_duration_sec: u64,
    #[serde(default = "default_merge_gap_sec")]
    pub merge_gap_sec: u64,
    #[serde(default)]
    pub github_proxy_url: String,
}

fn default_show_raid_in_calendar() -> bool {
    true
}

fn default_daily_reset_time() -> String {
    "23:00".to_string()
}

fn default_weekly_reset_weekday() -> u8 {
    2
}

fn default_weekly_reset_time() -> String {
    "16:00".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSettings {
    pub day_cutoff_time: String,
    pub monthly_avg_mode: MonthlyAvgMode,
    #[serde(default = "default_show_raid_in_calendar")]
    pub show_raid_in_calendar: bool,
    #[serde(default = "default_daily_reset_time")]
    pub daily_reset_time: String,
    #[serde(default = "default_weekly_reset_weekday")]
    pub weekly_reset_weekday: u8,
    #[serde(default = "default_weekly_reset_time")]
    pub weekly_reset_time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderSettings {
    pub daily_limit_minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalizationSettings {
    pub character_name: String,
    pub avatar_file: Option<String>,
    pub theme_mode: ThemeMode,
    pub background_file: Option<String>,
    pub background_opacity: f32,
    pub background_blur_px: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub schema_version: u32,
    pub general: GeneralSettings,
    pub data: DataSettings,
    pub reminder: ReminderSettings,
    pub personalization: PersonalizationSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            general: GeneralSettings {
                auto_start: false,
                start_minimized: true,
                close_to_tray: true,
                monitored_processes: vec!["ffxiv_dx11.exe".to_string(), "ffxiv.exe".to_string()],
                poll_interval_sec: 3,
                min_session_duration_sec: 10,
                merge_gap_sec: 180,
                github_proxy_url: String::new(),
            },
            data: DataSettings {
                day_cutoff_time: "04:00".to_string(),
                monthly_avg_mode: MonthlyAvgMode::ActiveDays,
                show_raid_in_calendar: true,
                daily_reset_time: "23:00".to_string(),
                weekly_reset_weekday: 2,
                weekly_reset_time: "16:00".to_string(),
            },
            reminder: ReminderSettings {
                daily_limit_minutes: 0,
            },
            personalization: PersonalizationSettings {
                character_name: "光之战士".to_string(),
                avatar_file: None,
                theme_mode: ThemeMode::System,
                background_file: None,
                background_opacity: 0.25,
                background_blur_px: 8,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRuntimeInfo {
    pub version: String,
    pub data_dir: String,
    pub app_dir: String,
    pub repo_url: String,
    pub bug_report_url: String,
    pub feature_request_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetDataResponse {
    pub avatar_data_url: Option<String>,
    pub background_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub format: String,
    pub total_rows: usize,
    pub valid_rows: usize,
    pub invalid_rows: usize,
    pub duplicate_rows: usize,
    pub new_rows: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported_count: usize,
    pub skipped_count: usize,
    pub backup_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub release_notes: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
    pub status: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TodoCycleType {
    Daily,
    Weekly,
}

impl TodoCycleType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Daily => "DAILY",
            Self::Weekly => "WEEKLY",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.to_uppercase().as_str() {
            "WEEKLY" => Self::Weekly,
            _ => Self::Daily,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    pub id: String,
    pub title: String,
    pub cycle_type: TodoCycleType,
    pub note: String,
    pub sort_order: i32,
    pub completed_cycle_key: Option<String>,
    pub completed_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoItemView {
    pub id: String,
    pub title: String,
    pub cycle_type: TodoCycleType,
    pub note: String,
    pub sort_order: i32,
    pub is_completed: bool,
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoOverview {
    pub daily_cycle_key: String,
    pub next_daily_reset_at: i64,
    pub daily_reset_time: String,
    pub weekly_cycle_key: String,
    pub next_weekly_reset_at: i64,
    pub weekly_reset_weekday: u8,
    pub weekly_reset_time: String,
    pub daily_items: Vec<TodoItemView>,
    pub weekly_items: Vec<TodoItemView>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RaidCategory {
    Ultimate,
    Savage,
    Other,
}

impl RaidCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ultimate => "ULTIMATE",
            Self::Savage => "SAVAGE",
            Self::Other => "OTHER",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.to_uppercase().as_str() {
            "ULTIMATE" => Self::Ultimate,
            "OTHER" => Self::Other,
            _ => Self::Savage,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RaidStatus {
    Prog,
    Cleared,
}

impl RaidStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Prog => "PROG",
            Self::Cleared => "CLEARED",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.to_uppercase().as_str() {
            "CLEARED" => Self::Cleared,
            _ => Self::Prog,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RaidEntryMode {
    Range,
    Duration,
}

impl RaidEntryMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Range => "RANGE",
            Self::Duration => "DURATION",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value.to_uppercase().as_str() {
            "DURATION" => Self::Duration,
            _ => Self::Range,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidDuty {
    pub id: String,
    pub name: String,
    pub category: RaidCategory,
    pub status: RaidStatus,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidSession {
    pub id: String,
    pub duty_id: String,
    pub entry_mode: RaidEntryMode,
    pub workday: String,
    pub start_time: Option<i64>,
    pub end_time: Option<i64>,
    pub duration_ms: i64,
    pub note: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidDutyOverviewItem {
    pub duty: RaidDuty,
    pub total_duration_ms: i64,
    pub session_count: u32,
    pub avg_duration_ms: i64,
    pub first_workday: Option<String>,
    pub last_workday: Option<String>,
    pub last_range_start_time: Option<i64>,
    pub last_range_end_time: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaidOverview {
    pub duties: Vec<RaidDutyOverviewItem>,
    pub sessions: Vec<RaidSession>,
    pub available_months: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarRaidRecord {
    pub session_id: String,
    pub duty_id: String,
    pub duty_name: String,
    pub duty_category: RaidCategory,
    pub entry_mode: RaidEntryMode,
    pub workday: String,
    pub start_time: Option<i64>,
    pub end_time: Option<i64>,
    pub duration_ms: i64,
    pub note: String,
}
