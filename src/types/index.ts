export type SessionSource = "AUTO" | "MANUAL" | "IMPORT";
export type SessionStatus = "RUNNING" | "COMPLETED" | "RECOVERED";
export type MonthlyAvgMode = "active_days" | "all_ended_days";
export type ThemeMode = "light" | "dark" | "system";
export type MainTab = "records" | "workhours" | "calendar" | "settings";

export interface PunchSession {
  id: string;
  startTime: number;
  endTime: number | null;
  lastSeenAt: number;
  source: SessionSource;
  status: SessionStatus;
  processName: string | null;
  note: string;
  createdAt: number;
  updatedAt: number;
}

export interface SplitPunchRecord {
  segmentId: string;
  originalSessionId: string;
  workday: string;
  startTime: number;
  endTime: number | null;
  durationMs: number;
  source: SessionSource;
  status: SessionStatus;
  processName: string | null;
  note: string;
  isSplit: boolean;
  splitPartIndex: number;
  splitPartTotal: number;
  originalStartTime: number;
  originalEndTime: number | null;
}

export interface DailySummary {
  workday: string;
  earliestLogin: number | null;
  earliestIsContinuation: boolean;
  latestLogout: number | null;
  isRunning: boolean;
  totalDurationMs: number;
  sessionCount: number;
  isEnded: boolean;
}

export interface MonthStats {
  totalDurationMs: number;
  endedTotalDurationMs: number;
  avgDurationMs: number | null;
  avgDenominatorDays: number;
  avgMode: MonthlyAvgMode;
  longestDayDurationMs: number | null;
  longestDayWorkday: string | null;
  activeDaysCount: number;
  totalRecordsCount: number;
}

export interface MonthOverview {
  year: number;
  month: number;
  currentWorkday: string;
  cutoffTime: string;
  stats: MonthStats;
  records: SplitPunchRecord[];
  dailySummaries: DailySummary[];
}

export interface LiveStatus {
  isOnline: boolean;
  activeSessionId: string | null;
  activeProcessName: string | null;
  sessionStartTime: number | null;
  currentWorkday: string;
  todayTotalDurationMs: number;
}

export interface SessionMutationResult {
  session: PunchSession;
  hasOverlap: boolean;
  overlapCount: number;
}

export interface GeneralSettings {
  autoStart: boolean;
  startMinimized: boolean;
  closeToTray: boolean;
  monitoredProcesses: string[];
  pollIntervalSec: number;
  minSessionDurationSec: number;
}

export interface DataSettings {
  dayCutoffTime: string;
  monthlyAvgMode: MonthlyAvgMode;
}

export interface ReminderSettings {
  dailyLimitMinutes: number;
}

export interface PersonalizationSettings {
  characterName: string;
  avatarFile: string | null;
  themeMode: ThemeMode;
  backgroundFile: string | null;
  backgroundOpacity: number;
  backgroundBlurPx: number;
}

export interface AppSettings {
  schemaVersion: number;
  general: GeneralSettings;
  data: DataSettings;
  reminder: ReminderSettings;
  personalization: PersonalizationSettings;
}

export interface AppRuntimeInfo {
  version: string;
  dataDir: string;
  appDir: string;
  repoUrl: string;
  bugReportUrl: string;
  featureRequestUrl: string;
}

export interface AssetDataResponse {
  avatarDataUrl: string | null;
  backgroundDataUrl: string | null;
}

export interface ImportPreview {
  format: string;
  totalRows: number;
  validRows: number;
  invalidRows: number;
  duplicateRows: number;
  newRows: number;
  errors: string[];
}

export interface ImportResult {
  importedCount: number;
  skippedCount: number;
  backupPath: string | null;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseUrl: string;
  releaseNotes: string;
}
