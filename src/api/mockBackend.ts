import type {
  AppRuntimeInfo,
  AppSettings,
  AssetDataResponse,
  ImportPreview,
  ImportResult,
  LiveStatus,
  MonthOverview,
  PunchSession,
  SessionMutationResult,
  SessionSource,
  UpdateCheckResult,
} from "@/types";
import {
  computeMonthOverview,
  computeWorkdayDurationMs,
  parseCutoffMinutes,
  workdayOfTimestamp,
} from "@/utils/calculator";

const STORAGE_SESSIONS_KEY = "ffxivpunch_mock_sessions_v1";
const STORAGE_SETTINGS_KEY = "ffxivpunch_mock_settings_v1";
const STORAGE_ASSETS_KEY = "ffxivpunch_mock_assets_v1";

export function createDefaultSettings(): AppSettings {
  return {
    schemaVersion: 1,
    general: {
      autoStart: false,
      startMinimized: true,
      closeToTray: true,
      monitoredProcesses: ["ffxiv_dx11.exe", "ffxiv.exe"],
      pollIntervalSec: 3,
      minSessionDurationSec: 10,
    },
    data: {
      dayCutoffTime: "04:00",
      monthlyAvgMode: "active_days",
    },
    reminder: {
      dailyLimitMinutes: 0,
    },
    personalization: {
      characterName: "光之战士",
      avatarFile: null,
      themeMode: "system",
      backgroundFile: null,
      backgroundOpacity: 0.25,
      backgroundBlurPx: 8,
    },
  };
}

function seedDemoSessions(): PunchSession[] {
  const now = new Date();
  const y = now.getFullYear();
  const m = now.getMonth();
  const d = now.getDate();

  const make = (
    id: string,
    dayOffset: number,
    sh: number,
    sm: number,
    ehOffsetDay: number,
    eh: number,
    em: number,
    source: SessionSource = "AUTO",
    note = ""
  ): PunchSession => {
    const start = new Date(y, m, d - dayOffset, sh, sm, 0).getTime();
    const end = new Date(y, m, d - dayOffset + ehOffsetDay, eh, em, 0).getTime();
    return {
      id,
      startTime: start,
      endTime: end,
      lastSeenAt: end,
      source,
      status: "COMPLETED",
      processName: source === "AUTO" ? "ffxiv_dx11.exe" : null,
      note,
      createdAt: start,
      updatedAt: end,
    };
  };

  const list: PunchSession[] = [];
  if (d >= 4) {
    list.push(make("demo-1", 3, 20, 10, 0, 23, 45, "AUTO", "日随 + 零式清CD"));
    list.push(make("demo-2", 2, 19, 30, 1, 1, 20, "AUTO", "绝本开荒"));
    // 跨凌晨 4 点分界线演示记录
    list.push(make("demo-3", 2, 23, 0, 1, 5, 30, "AUTO", "通宵挖宝（跨04:00分界示例）"));
    list.push(make("demo-4", 1, 14, 15, 0, 17, 5, "MANUAL", "手动补录：金碟游乐场"));
  } else {
    list.push(make("demo-1", 0, 9, 0, 0, 11, 30, "AUTO", "每日随机任务"));
  }
  return list.filter((s) => (s.endTime ?? 0) <= Date.now());
}

function loadSessions(): PunchSession[] {
  try {
    const raw = localStorage.getItem(STORAGE_SESSIONS_KEY);
    if (raw) return JSON.parse(raw) as PunchSession[];
  } catch {
    // ignore
  }
  const seeded = seedDemoSessions();
  saveSessions(seeded);
  return seeded;
}

function saveSessions(sessions: PunchSession[]): void {
  try {
    localStorage.setItem(STORAGE_SESSIONS_KEY, JSON.stringify(sessions));
  } catch {
    // ignore
  }
}

function loadSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(STORAGE_SETTINGS_KEY);
    if (raw) return { ...createDefaultSettings(), ...(JSON.parse(raw) as AppSettings) };
  } catch {
    // ignore
  }
  const def = createDefaultSettings();
  saveSettings(def);
  return def;
}

function saveSettings(settings: AppSettings): void {
  try {
    localStorage.setItem(STORAGE_SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // ignore
  }
}

function loadAssets(): AssetDataResponse {
  try {
    const raw = localStorage.getItem(STORAGE_ASSETS_KEY);
    if (raw) return JSON.parse(raw) as AssetDataResponse;
  } catch {
    // ignore
  }
  return { avatarDataUrl: null, backgroundDataUrl: null };
}

function saveAssets(assets: AssetDataResponse): void {
  try {
    localStorage.setItem(STORAGE_ASSETS_KEY, JSON.stringify(assets));
  } catch {
    // ignore
  }
}

let mockDataDir = "C:\\Users\\Demo\\AppData\\Roaming\\FFXIVPunch";
let cachedImportRows: Array<{
  id?: string;
  startTime: number;
  endTime: number;
  source: SessionSource;
  note: string;
}> = [];

export const mockBackend = {
  async getMonthOverview(year: number, month: number): Promise<MonthOverview> {
    const settings = loadSettings();
    const sessions = loadSessions();
    return computeMonthOverview(
      sessions,
      year,
      month,
      settings.data.dayCutoffTime,
      settings.data.monthlyAvgMode,
      Date.now()
    );
  },

  async getLiveStatus(): Promise<LiveStatus> {
    const settings = loadSettings();
    const sessions = loadSessions();
    const now = Date.now();
    const cutoffMin = parseCutoffMinutes(settings.data.dayCutoffTime);
    const wd = workdayOfTimestamp(now, cutoffMin);
    const todayTotal = computeWorkdayDurationMs(sessions, wd, cutoffMin, now);
    return {
      isOnline: false,
      activeSessionId: null,
      activeProcessName: null,
      sessionStartTime: null,
      currentWorkday: wd,
      todayTotalDurationMs: todayTotal,
    };
  },

  async createManualSession(
    startTime: number,
    endTime: number,
    note: string
  ): Promise<SessionMutationResult> {
    if (endTime <= startTime) throw new Error("结束时间必须晚于开始时间");
    if (endTime > Date.now() + 60_000) throw new Error("不允许添加未来的打卡时段");

    const sessions = loadSessions();
    const overlapCount = sessions.filter(
      (s) => s.startTime < endTime && (s.endTime === null || s.endTime > startTime)
    ).length;

    const now = Date.now();
    const created: PunchSession = {
      id: `manual-${now}-${Math.random().toString(36).slice(2, 8)}`,
      startTime,
      endTime,
      lastSeenAt: endTime,
      source: "MANUAL",
      status: "COMPLETED",
      processName: null,
      note: note.trim(),
      createdAt: now,
      updatedAt: now,
    };
    sessions.push(created);
    saveSessions(sessions);
    return { session: created, hasOverlap: overlapCount > 0, overlapCount };
  },

  async updateSession(
    id: string,
    startTime: number,
    endTime: number,
    note: string
  ): Promise<SessionMutationResult> {
    if (endTime <= startTime) throw new Error("结束时间必须晚于开始时间");
    if (endTime > Date.now() + 60_000) throw new Error("结束时间不能晚于当前时间");

    const sessions = loadSessions();
    const target = sessions.find((s) => s.id === id);
    if (!target) throw new Error("未找到要编辑的打卡记录");

    const overlapCount = sessions.filter(
      (s) => s.id !== id && s.startTime < endTime && (s.endTime === null || s.endTime > startTime)
    ).length;

    target.startTime = startTime;
    target.endTime = endTime;
    target.lastSeenAt = endTime;
    target.note = note.trim();
    target.updatedAt = Date.now();
    saveSessions(sessions);
    return { session: target, hasOverlap: overlapCount > 0, overlapCount };
  },

  async deleteSession(id: string): Promise<void> {
    const sessions = loadSessions().filter((s) => s.id !== id);
    saveSessions(sessions);
  },

  async getSettings(): Promise<AppSettings> {
    return loadSettings();
  },

  async updateSettings(newSettings: AppSettings): Promise<AppSettings> {
    saveSettings(newSettings);
    return newSettings;
  },

  async getRuntimeInfo(): Promise<AppRuntimeInfo> {
    return {
      version: "0.1.1",
      dataDir: mockDataDir,
      appDir: "C:\\Program Files\\FFXIVPunch",
      repoUrl: "https://github.com/Saillll98/FFXIVPunch",
      bugReportUrl:
        "https://github.com/Saillll98/FFXIVPunch/issues/new?template=bug_report.yml",
      featureRequestUrl:
        "https://github.com/Saillll98/FFXIVPunch/issues/new?template=feature_request.yml",
    };
  },

  async getAssetsData(): Promise<AssetDataResponse> {
    return loadAssets();
  },

  async uploadAvatar(dataUrl: string): Promise<string> {
    const assets = loadAssets();
    assets.avatarDataUrl = dataUrl;
    saveAssets(assets);
    const settings = loadSettings();
    settings.personalization.avatarFile = "assets/avatar.webp";
    saveSettings(settings);
    return dataUrl;
  },

  async uploadBackground(dataUrl: string): Promise<string> {
    const assets = loadAssets();
    assets.backgroundDataUrl = dataUrl;
    saveAssets(assets);
    const settings = loadSettings();
    settings.personalization.backgroundFile = "assets/background.webp";
    saveSettings(settings);
    return dataUrl;
  },

  async clearBackground(): Promise<void> {
    const assets = loadAssets();
    assets.backgroundDataUrl = null;
    saveAssets(assets);
    const settings = loadSettings();
    settings.personalization.backgroundFile = null;
    saveSettings(settings);
  },

  async migrateDataDir(targetPath: string): Promise<string> {
    mockDataDir = targetPath;
    return targetPath;
  },

  async previewImportFromText(content: string, fileName: string): Promise<ImportPreview> {
    const errors: string[] = [];
    const parsed: typeof cachedImportRows = [];
    const isJson = fileName.toLowerCase().endsWith(".json") || content.trim().startsWith("{");

    if (isJson) {
      const obj = JSON.parse(content);
      const list = Array.isArray(obj) ? obj : obj.sessions;
      if (!Array.isArray(list)) throw new Error("JSON 文件缺少 sessions 数组");
      list.forEach((row: Record<string, string>, idx: number) => {
        const s = new Date(row.startTime || row.start_time).getTime();
        const e = new Date(row.endTime || row.end_time).getTime();
        if (Number.isNaN(s) || Number.isNaN(e) || e <= s) {
          errors.push(`第 ${idx + 1} 条时间无效`);
          return;
        }
        parsed.push({
          id: row.id,
          startTime: s,
          endTime: e,
          source: (row.source as SessionSource) || "IMPORT",
          note: row.note || "",
        });
      });
    } else {
      const lines = content.split(/\r?\n/).filter((l) => l.trim().length > 0);
      for (let i = 1; i < lines.length; i++) {
        const cols = lines[i].split(",").map((c) => c.trim().replace(/^"|"$/g, ""));
        const s = new Date(cols[0]).getTime();
        const e = new Date(cols[1]).getTime();
        if (Number.isNaN(s) || Number.isNaN(e) || e <= s) {
          errors.push(`第 ${i + 1} 行时间无效`);
          continue;
        }
        parsed.push({
          startTime: s,
          endTime: e,
          source: (cols[2] as SessionSource) || "IMPORT",
          note: cols[3] || "",
        });
      }
    }

    cachedImportRows = parsed;
    const existing = loadSessions();
    const idSet = new Set(existing.map((s) => s.id));
    const pairSet = new Set(existing.map((s) => `${s.startTime}-${s.endTime}`));
    let dup = 0;
    for (const row of parsed) {
      if ((row.id && idSet.has(row.id)) || pairSet.has(`${row.startTime}-${row.endTime}`)) {
        dup++;
      }
    }

    return {
      format: isJson ? "json" : "csv",
      totalRows: parsed.length + errors.length,
      validRows: parsed.length,
      invalidRows: errors.length,
      duplicateRows: dup,
      newRows: Math.max(0, parsed.length - dup),
      errors: errors.slice(0, 20),
    };
  },

  async executeImportCached(mode: "merge" | "overwrite"): Promise<ImportResult> {
    let sessions = mode === "overwrite" ? [] : loadSessions();
    const idSet = new Set(sessions.map((s) => s.id));
    const pairSet = new Set(sessions.map((s) => `${s.startTime}-${s.endTime}`));
    let importedCount = 0;
    let skippedCount = 0;
    const now = Date.now();

    for (const row of cachedImportRows) {
      if ((row.id && idSet.has(row.id)) || pairSet.has(`${row.startTime}-${row.endTime}`)) {
        skippedCount++;
        continue;
      }
      const id = row.id || `imp-${now}-${Math.random().toString(36).slice(2, 8)}`;
      sessions.push({
        id,
        startTime: row.startTime,
        endTime: row.endTime,
        lastSeenAt: row.endTime,
        source: row.source,
        status: "COMPLETED",
        processName: null,
        note: row.note,
        createdAt: now,
        updatedAt: now,
      });
      idSet.add(id);
      pairSet.add(`${row.startTime}-${row.endTime}`);
      importedCount++;
    }
    saveSessions(sessions);
    return { importedCount, skippedCount, backupPath: null };
  },

  async exportDataBrowser(format: "json" | "csv"): Promise<number> {
    const sessions = loadSessions().filter((s) => s.endTime !== null);
    let content = "";
    let mime = "application/json";
    let ext = "json";

    if (format === "csv") {
      mime = "text/csv;charset=utf-8";
      ext = "csv";
      const rows = ["start_time,end_time,source,note"];
      for (const s of sessions) {
        rows.push(
          `${new Date(s.startTime).toISOString()},${new Date(s.endTime!).toISOString()},${s.source},"${s.note.replace(/"/g, '""')}"`
        );
      }
      content = rows.join("\n");
    } else {
      content = JSON.stringify(
        {
          app: "FFXIVPunch",
          formatVersion: 1,
          exportedAt: new Date().toISOString(),
          sessions: sessions.map((s) => ({
            id: s.id,
            startTime: new Date(s.startTime).toISOString(),
            endTime: new Date(s.endTime!).toISOString(),
            source: s.source,
            note: s.note,
          })),
        },
        null,
        2
      );
    }

    const blob = new Blob([content], { type: mime });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `FFXIVPunch-export.${ext}`;
    a.click();
    URL.revokeObjectURL(url);
    return sessions.length;
  },

  async checkForUpdates(): Promise<UpdateCheckResult> {
    return {
      currentVersion: "0.1.1",
      latestVersion: "0.1.1",
      hasUpdate: false,
      releaseUrl: "https://github.com/Saillll98/FFXIVPunch/releases",
      releaseNotes: "当前已是最新版本（浏览器预览模式）。",
    };
  },
};
