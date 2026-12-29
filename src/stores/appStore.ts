import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { api } from "@/api";
import { createDefaultSettings } from "@/api/mockBackend";
import type {
  AppRuntimeInfo,
  AppSettings,
  LiveStatus,
  MainTab,
  MonthOverview,
  RaidOverview,
  ThemeMode,
  TodoOverview,
} from "@/types";

export interface ToastItem {
  id: number;
  type: "success" | "info" | "warning" | "error";
  message: string;
}

export const useAppStore = defineStore("app", () => {
  const now = new Date();
  const activeTab = ref<MainTab>("records");
  const selectedYear = ref<number>(now.getFullYear());
  const selectedMonth = ref<number>(now.getMonth() + 1);

  const settings = ref<AppSettings>(createDefaultSettings());
  const runtimeInfo = ref<AppRuntimeInfo>({
    version: "0.3.0",
    dataDir: "",
    appDir: "",
    repoUrl: "https://github.com/Saillll98/FFXIVPunch",
    bugReportUrl: "https://github.com/Saillll98/FFXIVPunch/issues/new?template=bug_report.yml",
    featureRequestUrl:
      "https://github.com/Saillll98/FFXIVPunch/issues/new?template=feature_request.yml",
  });
  const avatarDataUrl = ref<string | null>(null);
  const backgroundDataUrl = ref<string | null>(null);
  const monthOverview = ref<MonthOverview | null>(null);
  const raidOverview = ref<RaidOverview>({
    duties: [],
    sessions: [],
    availableMonths: [],
  });
  const todoOverview = ref<TodoOverview | null>(null);
  const liveStatus = ref<LiveStatus>({
    isOnline: false,
    activeSessionId: null,
    activeProcessName: null,
    sessionStartTime: null,
    currentWorkday: "",
    todayTotalDurationMs: 0,
  });

  const nowTickMs = ref<number>(Date.now());
  const loadingMonth = ref<boolean>(false);
  const toasts = ref<ToastItem[]>([]);
  let toastSeq = 0;

  const isCurrentMonth = computed(() => {
    const today = new Date(nowTickMs.value);
    return (
      selectedYear.value === today.getFullYear() &&
      selectedMonth.value === today.getMonth() + 1
    );
  });

  const liveSessionElapsedMs = computed(() => {
    if (!liveStatus.value.isOnline || !liveStatus.value.sessionStartTime) return 0;
    return Math.max(0, nowTickMs.value - liveStatus.value.sessionStartTime);
  });

  function pushToast(message: string, type: ToastItem["type"] = "info"): void {
    const id = ++toastSeq;
    toasts.value.push({ id, type, message });
    window.setTimeout(() => {
      toasts.value = toasts.value.filter((t) => t.id !== id);
    }, 3600);
  }

  function applyTheme(mode: ThemeMode): void {
    const root = document.documentElement;
    const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
    const shouldDark = mode === "dark" || (mode === "system" && prefersDark);
    root.classList.toggle("dark", shouldDark);
  }

  async function refreshMonth(): Promise<void> {
    loadingMonth.value = true;
    try {
      monthOverview.value = await api.getMonthOverview(
        selectedYear.value,
        selectedMonth.value
      );
    } catch (err) {
      pushToast(`加载月度数据失败：${String(err)}`, "error");
    } finally {
      loadingMonth.value = false;
    }
  }

  async function refreshLiveStatus(): Promise<void> {
    try {
      liveStatus.value = await api.getLiveStatus();
    } catch {
      // ignore transient errors
    }
  }

  async function refreshRaidOverview(): Promise<void> {
    try {
      raidOverview.value = await api.getRaidOverview();
    } catch (err) {
      pushToast(`加载开荒记录失败：${String(err)}`, "error");
    }
  }

  async function refreshTodoOverview(): Promise<void> {
    try {
      todoOverview.value = await api.getTodoOverview();
    } catch (err) {
      pushToast(`加载待办清单失败：${String(err)}`, "error");
    }
  }

  async function initialize(): Promise<void> {
    const [loadedSettings, info, assets, live] = await Promise.all([
      api.getSettings(),
      api.getRuntimeInfo(),
      api.getAssetsData(),
      api.getLiveStatus(),
    ]);

    settings.value = loadedSettings;
    runtimeInfo.value = info;
    avatarDataUrl.value = assets.avatarDataUrl;
    backgroundDataUrl.value = assets.backgroundDataUrl;
    liveStatus.value = live;

    // 默认定位到当前逻辑日所属月份
    if (live.currentWorkday) {
      const [y, m] = live.currentWorkday.split("-").map(Number);
      if (y && m) {
        selectedYear.value = y;
        selectedMonth.value = m;
      }
    }

    applyTheme(settings.value.personalization.themeMode);
    await Promise.all([refreshMonth(), refreshRaidOverview(), refreshTodoOverview()]);

    // 监听系统浅深色变化
    window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
      if (settings.value.personalization.themeMode === "system") {
        applyTheme("system");
      }
    });

    // 每秒驱动在线计时器
    window.setInterval(() => {
      nowTickMs.value = Date.now();
    }, 1000);

    // 在线状态下每 30 秒刷新一次实时累计与月度概览
    window.setInterval(() => {
      if (liveStatus.value.isOnline) {
        void refreshLiveStatus();
        if (isCurrentMonth.value) {
          void refreshMonth();
        }
      }
    }, 30_000);

    // 订阅 Rust 后端实时事件
    await api.listenStatusChanged((nextLive) => {
      liveStatus.value = nextLive;
      void refreshMonth();
    });

    await api.listenReminderTriggered((payload) => {
      pushToast(payload.message, "warning");
    });
  }

  async function changeMonth(delta: number): Promise<void> {
    const d = new Date(selectedYear.value, selectedMonth.value - 1 + delta, 1);
    selectedYear.value = d.getFullYear();
    selectedMonth.value = d.getMonth() + 1;
    await refreshMonth();
  }

  async function jumpToMonth(year: number, month: number): Promise<void> {
    selectedYear.value = year;
    selectedMonth.value = month;
    await refreshMonth();
  }

  async function jumpToCurrentMonth(): Promise<void> {
    const live = await api.getLiveStatus();
    liveStatus.value = live;
    if (live.currentWorkday) {
      const [y, m] = live.currentWorkday.split("-").map(Number);
      await jumpToMonth(y, m);
    } else {
      const d = new Date();
      await jumpToMonth(d.getFullYear(), d.getMonth() + 1);
    }
  }

  async function saveSettings(next: AppSettings, silent = false): Promise<void> {
    const saved = await api.updateSettings(next);
    settings.value = saved;
    applyTheme(saved.personalization.themeMode);
    await Promise.all([refreshMonth(), refreshLiveStatus(), refreshTodoOverview()]);
    if (!silent) {
      pushToast("设置已保存", "success");
    }
  }

  return {
    activeTab,
    selectedYear,
    selectedMonth,
    settings,
    runtimeInfo,
    avatarDataUrl,
    backgroundDataUrl,
    monthOverview,
    raidOverview,
    todoOverview,
    liveStatus,
    nowTickMs,
    loadingMonth,
    toasts,
    isCurrentMonth,
    liveSessionElapsedMs,
    pushToast,
    applyTheme,
    initialize,
    refreshMonth,
    refreshLiveStatus,
    refreshRaidOverview,
    refreshTodoOverview,
    changeMonth,
    jumpToMonth,
    jumpToCurrentMonth,
    saveSettings,
  };
});
