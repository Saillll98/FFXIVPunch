import type {
  AppRuntimeInfo,
  AppSettings,
  AssetDataResponse,
  CalendarRaidRecord,
  ImportPreview,
  ImportResult,
  LiveStatus,
  MonthOverview,
  PunchSession,
  RaidCategory,
  RaidDuty,
  RaidEntryMode,
  RaidOverview,
  RaidSession,
  RaidStatus,
  SessionMutationResult,
  SessionSource,
  TodoCycleType,
  TodoOverview,
  UpdateCheckResult,
} from "@/types";
import { computeDailyCycle, computeWeeklyCycle } from "@/utils/todo";
import {
  computeMonthOverview,
  computeRaidOverview,
  computeWorkdayDurationMs,
  parseCutoffMinutes,
  workdayOfTimestamp,
} from "@/utils/calculator";

const STORAGE_SESSIONS_KEY = "ffxivpunch_mock_sessions_v1";
const STORAGE_SETTINGS_KEY = "ffxivpunch_mock_settings_v1";
const STORAGE_ASSETS_KEY = "ffxivpunch_mock_assets_v1";
const STORAGE_RAID_DUTIES_KEY = "ffxivpunch_mock_raid_duties_v1";
const STORAGE_RAID_SESSIONS_KEY = "ffxivpunch_mock_raid_sessions_v1";
const STORAGE_TODOS_KEY = "ffxivpunch_mock_todos_v1";

interface MockTodoRow {
  id: string;
  title: string;
  cycleType: TodoCycleType;
  note: string;
  sortOrder: number;
  completedCycleKey: string | null;
  completedAt: number | null;
}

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
      mergeGapSec: 180,
      githubProxyUrl: "",
    },
    data: {
      dayCutoffTime: "04:00",
      monthlyAvgMode: "active_days",
      showRaidInCalendar: true,
      dailyResetTime: "23:00",
      weeklyResetWeekday: 2,
      weeklyResetTime: "16:00",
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
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<AppSettings>;
      const def = createDefaultSettings();
      return {
        ...def,
        ...parsed,
        general: { ...def.general, ...(parsed.general ?? {}) },
        data: { ...def.data, ...(parsed.data ?? {}) },
        reminder: { ...def.reminder, ...(parsed.reminder ?? {}) },
        personalization: { ...def.personalization, ...(parsed.personalization ?? {}) },
      };
    }
  } catch {
    // ignore
  }
  const def = createDefaultSettings();
  saveSettings(def);
  return def;
}

function seedDemoRaidData(): { duties: RaidDuty[]; sessions: RaidSession[] } {
  const now = Date.now();
  const d = new Date();
  const y = d.getFullYear();
  const m = d.getMonth() + 1;
  const pad = (n: number) => String(n).padStart(2, "0");
  const wd = (dayOffset: number) => {
    const dt = new Date(y, m - 1, Math.max(1, d.getDate() - dayOffset));
    return `${dt.getFullYear()}-${pad(dt.getMonth() + 1)}-${pad(dt.getDate())}`;
  };

  const duties: RaidDuty[] = [
    {
      id: "demo-duty-1",
      name: "光暗未来绝境战（绝伊甸）",
      category: "ULTIMATE",
      status: "PROG",
      createdAt: now - 86400_000 * 14,
      updatedAt: now - 86400_000,
    },
    {
      id: "demo-duty-2",
      name: "阿卡狄亚零式 M1S~M4S",
      category: "SAVAGE",
      status: "CLEARED",
      createdAt: now - 86400_000 * 40,
      updatedAt: now - 86400_000 * 10,
    },
  ];

  const sessions: RaidSession[] = [
    {
      id: "demo-rs-1",
      dutyId: "demo-duty-1",
      entryMode: "RANGE",
      workday: wd(1),
      startTime: new Date(y, m - 1, Math.max(1, d.getDate() - 1), 20, 30, 0).getTime(),
      endTime: new Date(y, m - 1, Math.max(1, d.getDate() - 1), 22, 45, 0).getTime(),
      durationMs: 135 * 60_000,
      note: "P4 渡劫稳定见狂暴",
      createdAt: now - 86400_000,
      updatedAt: now - 86400_000,
    },
    {
      id: "demo-rs-2",
      dutyId: "demo-duty-1",
      entryMode: "DURATION",
      workday: wd(3),
      startTime: null,
      endTime: null,
      durationMs: 120 * 60_000,
      note: "1CD 复健 P3 机制",
      createdAt: now - 86400_000 * 3,
      updatedAt: now - 86400_000 * 3,
    },
    {
      id: "demo-rs-3",
      dutyId: "demo-duty-2",
      entryMode: "DURATION",
      workday: wd(6),
      startTime: null,
      endTime: null,
      durationMs: 180 * 60_000,
      note: "清 CD + 帮亲友渡劫",
      createdAt: now - 86400_000 * 6,
      updatedAt: now - 86400_000 * 6,
    },
  ];
  return { duties, sessions };
}

function loadRaidDuties(): RaidDuty[] {
  try {
    const raw = localStorage.getItem(STORAGE_RAID_DUTIES_KEY);
    if (raw) return JSON.parse(raw) as RaidDuty[];
  } catch {
    // ignore
  }
  const seeded = seedDemoRaidData();
  saveRaidDuties(seeded.duties);
  saveRaidSessions(seeded.sessions);
  return seeded.duties;
}

function saveRaidDuties(duties: RaidDuty[]): void {
  try {
    localStorage.setItem(STORAGE_RAID_DUTIES_KEY, JSON.stringify(duties));
  } catch {
    // ignore
  }
}

function loadRaidSessions(): RaidSession[] {
  try {
    const raw = localStorage.getItem(STORAGE_RAID_SESSIONS_KEY);
    if (raw) return JSON.parse(raw) as RaidSession[];
  } catch {
    // ignore
  }
  const seeded = seedDemoRaidData();
  saveRaidDuties(seeded.duties);
  saveRaidSessions(seeded.sessions);
  return seeded.sessions;
}

function saveRaidSessions(sessions: RaidSession[]): void {
  try {
    localStorage.setItem(STORAGE_RAID_SESSIONS_KEY, JSON.stringify(sessions));
  } catch {
    // ignore
  }
}

function seedDemoTodos(): MockTodoRow[] {
  const settings = loadSettings();
  const now = Date.now();
  const dailyKey = computeDailyCycle(now, settings.data.dailyResetTime).cycleKey;
  const weeklyKey = computeWeeklyCycle(
    now,
    settings.data.weeklyResetWeekday,
    settings.data.weeklyResetTime
  ).cycleKey;

  return [
    {
      id: "todo-d-1",
      title: "每日随机任务",
      cycleType: "DAILY",
      note: "练级 / 讨伐 / 团队 / 主随",
      sortOrder: 0,
      completedCycleKey: dailyKey,
      completedAt: now - 3600_000,
    },
    {
      id: "todo-d-2",
      title: "友好部族日常",
      cycleType: "DAILY",
      note: "每日 12 次受理权",
      sortOrder: 1,
      completedCycleKey: null,
      completedAt: null,
    },
    {
      id: "todo-d-3",
      title: "仙人微彩",
      cycleType: "DAILY",
      note: "金碟游乐场每日 3 次",
      sortOrder: 2,
      completedCycleKey: null,
      completedAt: null,
    },
    {
      id: "todo-w-1",
      title: "神典石周上限 (450)",
      cycleType: "WEEKLY",
      note: "每周二 16:00 重置",
      sortOrder: 0,
      completedCycleKey: weeklyKey,
      completedAt: now - 7200_000,
    },
    {
      id: "todo-w-2",
      title: "零式 / 大型任务清 CD",
      cycleType: "WEEKLY",
      note: "本周副本掉落进度",
      sortOrder: 1,
      completedCycleKey: weeklyKey,
      completedAt: now - 5400_000,
    },
    {
      id: "todo-w-3",
      title: "天书奇谈",
      cycleType: "WEEKLY",
      note: "伊迪亚希尔 9 枚贴纸",
      sortOrder: 2,
      completedCycleKey: null,
      completedAt: null,
    },
    {
      id: "todo-w-4",
      title: "老主顾交易",
      cycleType: "WEEKLY",
      note: "每周 12 次采集/制作交纳",
      sortOrder: 3,
      completedCycleKey: null,
      completedAt: null,
    },
    {
      id: "todo-w-5",
      title: "时尚品鉴",
      cycleType: "WEEKLY",
      note: "周五 16:00 开启，保底 6 万金碟币",
      sortOrder: 4,
      completedCycleKey: null,
      completedAt: null,
    },
    {
      id: "todo-w-6",
      title: "仙人彩开奖",
      cycleType: "WEEKLY",
      note: "周六 20:00 开奖领奖",
      sortOrder: 5,
      completedCycleKey: null,
      completedAt: null,
    },
  ];
}

function loadTodos(): MockTodoRow[] {
  try {
    const raw = localStorage.getItem(STORAGE_TODOS_KEY);
    if (raw) return JSON.parse(raw) as MockTodoRow[];
  } catch {
    // ignore
  }
  const seeded = seedDemoTodos();
  saveTodos(seeded);
  return seeded;
}

function saveTodos(list: MockTodoRow[]): void {
  try {
    localStorage.setItem(STORAGE_TODOS_KEY, JSON.stringify(list));
  } catch {
    // ignore
  }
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
    const dutiesMap = new Map(loadRaidDuties().map((d) => [d.id, d]));
    const raidRecords: CalendarRaidRecord[] = loadRaidSessions()
      .map((rs) => {
        const duty = dutiesMap.get(rs.dutyId);
        if (!duty) return null;
        return {
          sessionId: rs.id,
          dutyId: duty.id,
          dutyName: duty.name,
          dutyCategory: duty.category,
          entryMode: rs.entryMode,
          workday: rs.workday,
          startTime: rs.startTime,
          endTime: rs.endTime,
          durationMs: rs.durationMs,
          note: rs.note,
        };
      })
      .filter((x): x is CalendarRaidRecord => x !== null);

    return computeMonthOverview(
      sessions,
      year,
      month,
      settings.data.dayCutoffTime,
      settings.data.monthlyAvgMode,
      Date.now(),
      raidRecords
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
      version: "0.3.0",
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
      currentVersion: "0.3.0",
      latestVersion: "0.3.0",
      hasUpdate: false,
      releaseUrl: "https://github.com/Saillll98/FFXIVPunch/releases",
      releaseNotes: "当前已是最新版本（浏览器预览模式）。",
      downloadUrl: null,
      assetName: null,
      assetSize: null,
    };
  },

  async getRaidOverview(): Promise<RaidOverview> {
    const duties = loadRaidDuties();
    const validDutyIds = new Set(duties.map((d) => d.id));
    const sessions = loadRaidSessions().filter((s) => validDutyIds.has(s.dutyId));
    return computeRaidOverview(duties, sessions);
  },

  async createRaidDuty(
    name: string,
    category: RaidCategory,
    status: RaidStatus
  ): Promise<RaidDuty> {
    const trimmed = name.trim();
    if (!trimmed) throw new Error("副本名称不能为空");
    const now = Date.now();
    const duty: RaidDuty = {
      id: `duty-${now}-${Math.random().toString(36).slice(2, 7)}`,
      name: trimmed.slice(0, 48),
      category,
      status,
      createdAt: now,
      updatedAt: now,
    };
    const list = loadRaidDuties();
    list.push(duty);
    saveRaidDuties(list);
    return duty;
  },

  async updateRaidDuty(
    id: string,
    name: string,
    category: RaidCategory,
    status: RaidStatus
  ): Promise<RaidDuty> {
    const trimmed = name.trim();
    if (!trimmed) throw new Error("副本名称不能为空");
    const list = loadRaidDuties();
    const target = list.find((d) => d.id === id);
    if (!target) throw new Error("未找到要更新的副本");
    target.name = trimmed.slice(0, 48);
    target.category = category;
    target.status = status;
    target.updatedAt = Date.now();
    saveRaidDuties(list);
    return target;
  },

  async deleteRaidDuty(id: string): Promise<void> {
    saveRaidDuties(loadRaidDuties().filter((d) => d.id !== id));
    saveRaidSessions(loadRaidSessions().filter((s) => s.dutyId !== id));
  },

  async createRaidSession(params: {
    dutyId: string;
    entryMode: RaidEntryMode;
    workday: string;
    startTime: number | null;
    endTime: number | null;
    durationMs: number;
    note: string;
  }): Promise<RaidSession> {
    const settings = loadSettings();
    let workday = params.workday;
    let durationMs = params.durationMs;
    if (params.entryMode === "RANGE") {
      if (params.startTime === null || params.endTime === null || params.endTime <= params.startTime) {
        throw new Error("结束时间必须晚于开始时间");
      }
      durationMs = params.endTime - params.startTime;
      workday = workdayOfTimestamp(
        params.startTime,
        parseCutoffMinutes(settings.data.dayCutoffTime)
      );
    } else if (durationMs <= 0) {
      throw new Error("打本时长必须大于 0");
    }

    const now = Date.now();
    const created: RaidSession = {
      id: `rs-${now}-${Math.random().toString(36).slice(2, 7)}`,
      dutyId: params.dutyId,
      entryMode: params.entryMode,
      workday,
      startTime: params.entryMode === "RANGE" ? params.startTime : null,
      endTime: params.entryMode === "RANGE" ? params.endTime : null,
      durationMs,
      note: params.note.trim().slice(0, 120),
      createdAt: now,
      updatedAt: now,
    };
    const list = loadRaidSessions();
    list.push(created);
    saveRaidSessions(list);
    return created;
  },

  async updateRaidSession(params: {
    id: string;
    dutyId: string;
    entryMode: RaidEntryMode;
    workday: string;
    startTime: number | null;
    endTime: number | null;
    durationMs: number;
    note: string;
  }): Promise<RaidSession> {
    const settings = loadSettings();
    let workday = params.workday;
    let durationMs = params.durationMs;
    if (params.entryMode === "RANGE") {
      if (params.startTime === null || params.endTime === null || params.endTime <= params.startTime) {
        throw new Error("结束时间必须晚于开始时间");
      }
      durationMs = params.endTime - params.startTime;
      workday = workdayOfTimestamp(
        params.startTime,
        parseCutoffMinutes(settings.data.dayCutoffTime)
      );
    } else if (durationMs <= 0) {
      throw new Error("打本时长必须大于 0");
    }

    const list = loadRaidSessions();
    const target = list.find((s) => s.id === params.id);
    if (!target) throw new Error("未找到要更新的开荒记录");
    target.dutyId = params.dutyId;
    target.entryMode = params.entryMode;
    target.workday = workday;
    target.startTime = params.entryMode === "RANGE" ? params.startTime : null;
    target.endTime = params.entryMode === "RANGE" ? params.endTime : null;
    target.durationMs = durationMs;
    target.note = params.note.trim().slice(0, 120);
    target.updatedAt = Date.now();
    saveRaidSessions(list);
    return target;
  },

  async deleteRaidSession(id: string): Promise<void> {
    saveRaidSessions(loadRaidSessions().filter((s) => s.id !== id));
  },

  async getTodoOverview(): Promise<TodoOverview> {
    const settings = loadSettings();
    const now = Date.now();
    const daily = computeDailyCycle(now, settings.data.dailyResetTime);
    const weekly = computeWeeklyCycle(
      now,
      settings.data.weeklyResetWeekday,
      settings.data.weeklyResetTime
    );
    const rows = [...loadTodos()].sort((a, b) => a.sortOrder - b.sortOrder);

    const mapView = (r: MockTodoRow) => {
      const expected = r.cycleType === "DAILY" ? daily.cycleKey : weekly.cycleKey;
      const isCompleted = r.completedCycleKey === expected;
      return {
        id: r.id,
        title: r.title,
        cycleType: r.cycleType,
        note: r.note,
        sortOrder: r.sortOrder,
        isCompleted,
        completedAt: isCompleted ? r.completedAt : null,
      };
    };

    return {
      dailyCycleKey: daily.cycleKey,
      nextDailyResetAt: daily.nextResetAt,
      dailyResetTime: settings.data.dailyResetTime,
      weeklyCycleKey: weekly.cycleKey,
      nextWeeklyResetAt: weekly.nextResetAt,
      weeklyResetWeekday: settings.data.weeklyResetWeekday,
      weeklyResetTime: settings.data.weeklyResetTime,
      dailyItems: rows.filter((r) => r.cycleType === "DAILY").map(mapView),
      weeklyItems: rows.filter((r) => r.cycleType === "WEEKLY").map(mapView),
    };
  },

  async createTodoItem(title: string, cycleType: TodoCycleType, note: string): Promise<void> {
    const trimmed = title.trim();
    if (!trimmed) throw new Error("待办标题不能为空");
    const list = loadTodos();
    const same = list.filter((x) => x.cycleType === cycleType);
    const nextOrder = same.length > 0 ? Math.max(...same.map((x) => x.sortOrder)) + 1 : 0;
    list.push({
      id: `todo-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      title: trimmed.slice(0, 60),
      cycleType,
      note: note.trim().slice(0, 120),
      sortOrder: nextOrder,
      completedCycleKey: null,
      completedAt: null,
    });
    saveTodos(list);
  },

  async updateTodoItem(
    id: string,
    title: string,
    cycleType: TodoCycleType,
    note: string
  ): Promise<void> {
    const trimmed = title.trim();
    if (!trimmed) throw new Error("待办标题不能为空");
    const list = loadTodos();
    const target = list.find((x) => x.id === id);
    if (!target) throw new Error("未找到待办项");
    target.title = trimmed.slice(0, 60);
    target.cycleType = cycleType;
    target.note = note.trim().slice(0, 120);
    saveTodos(list);
  },

  async toggleTodoItem(
    id: string,
    cycleType: TodoCycleType,
    completed: boolean
  ): Promise<void> {
    const settings = loadSettings();
    const now = Date.now();
    const list = loadTodos();
    const target = list.find((x) => x.id === id);
    if (!target) return;
    if (completed) {
      const key =
        cycleType === "DAILY"
          ? computeDailyCycle(now, settings.data.dailyResetTime).cycleKey
          : computeWeeklyCycle(
              now,
              settings.data.weeklyResetWeekday,
              settings.data.weeklyResetTime
            ).cycleKey;
      target.completedCycleKey = key;
      target.completedAt = now;
    } else {
      target.completedCycleKey = null;
      target.completedAt = null;
    }
    saveTodos(list);
  },

  async deleteTodoItem(id: string): Promise<void> {
    saveTodos(loadTodos().filter((x) => x.id !== id));
  },

  async resetTodoCycle(cycleType: TodoCycleType): Promise<void> {
    const list = loadTodos();
    for (const item of list) {
      if (item.cycleType === cycleType) {
        item.completedCycleKey = null;
        item.completedAt = null;
      }
    }
    saveTodos(list);
  },

  async reorderTodoItems(orderedIds: string[]): Promise<void> {
    const list = loadTodos();
    const orderMap = new Map(orderedIds.map((id, idx) => [id, idx]));
    for (const item of list) {
      const next = orderMap.get(item.id);
      if (next !== undefined) item.sortOrder = next;
    }
    saveTodos(list);
  },
};
