import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AppRuntimeInfo,
  AppSettings,
  AssetDataResponse,
  ImportPreview,
  ImportResult,
  LiveStatus,
  MonthOverview,
  RaidCategory,
  RaidDuty,
  RaidEntryMode,
  RaidOverview,
  RaidSession,
  RaidStatus,
  SessionMutationResult,
  TodoCycleType,
  TodoOverview,
  UpdateCheckResult,
  UpdateProgressEvent,
} from "@/types";
import { mockBackend } from "./mockBackend";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export const api = {
  async getMonthOverview(year: number, month: number): Promise<MonthOverview> {
    if (!isTauriRuntime()) return mockBackend.getMonthOverview(year, month);
    return invoke<MonthOverview>("get_month_overview", { year, month });
  },

  async getLiveStatus(): Promise<LiveStatus> {
    if (!isTauriRuntime()) return mockBackend.getLiveStatus();
    return invoke<LiveStatus>("get_live_status");
  },

  async createManualSession(
    startTime: number,
    endTime: number,
    note: string
  ): Promise<SessionMutationResult> {
    if (!isTauriRuntime()) return mockBackend.createManualSession(startTime, endTime, note);
    return invoke<SessionMutationResult>("create_manual_session", {
      startTime,
      endTime,
      note,
    });
  },

  async updateSession(
    id: string,
    startTime: number,
    endTime: number,
    note: string
  ): Promise<SessionMutationResult> {
    if (!isTauriRuntime()) return mockBackend.updateSession(id, startTime, endTime, note);
    return invoke<SessionMutationResult>("update_session", {
      id,
      startTime,
      endTime,
      note,
    });
  },

  async deleteSession(id: string): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.deleteSession(id);
    return invoke<void>("delete_session", { id });
  },

  async getSettings(): Promise<AppSettings> {
    if (!isTauriRuntime()) return mockBackend.getSettings();
    return invoke<AppSettings>("get_settings");
  },

  async updateSettings(newSettings: AppSettings): Promise<AppSettings> {
    if (!isTauriRuntime()) return mockBackend.updateSettings(newSettings);
    return invoke<AppSettings>("update_settings", { newSettings });
  },

  async getRuntimeInfo(): Promise<AppRuntimeInfo> {
    if (!isTauriRuntime()) return mockBackend.getRuntimeInfo();
    return invoke<AppRuntimeInfo>("get_runtime_info");
  },

  async getAssetsData(): Promise<AssetDataResponse> {
    if (!isTauriRuntime()) return mockBackend.getAssetsData();
    return invoke<AssetDataResponse>("get_assets_data");
  },

  async uploadAvatar(dataUrl: string): Promise<string> {
    if (!isTauriRuntime()) return mockBackend.uploadAvatar(dataUrl);
    return invoke<string>("upload_avatar", { dataUrl });
  },

  async uploadBackground(dataUrl: string): Promise<string> {
    if (!isTauriRuntime()) return mockBackend.uploadBackground(dataUrl);
    return invoke<string>("upload_background", { dataUrl });
  },

  async clearBackground(): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.clearBackground();
    return invoke<void>("clear_background");
  },

  async selectDirectory(title: string): Promise<string | null> {
    if (!isTauriRuntime()) {
      const input = window.prompt(title, "D:\\FFXIVPunchData");
      return input?.trim() || null;
    }
    const selected = await openDialog({ directory: true, multiple: false, title });
    return typeof selected === "string" ? selected : null;
  },

  async migrateDataDir(targetPath: string): Promise<string> {
    if (!isTauriRuntime()) return mockBackend.migrateDataDir(targetPath);
    return invoke<string>("migrate_data_dir", { targetPath });
  },

  async selectImportFile(): Promise<{ path: string; content?: string; name?: string } | null> {
    if (!isTauriRuntime()) {
      return new Promise((resolve) => {
        const input = document.createElement("input");
        input.type = "file";
        input.accept = ".json,.csv";
        input.onchange = async () => {
          const file = input.files?.[0];
          if (!file) {
            resolve(null);
            return;
          }
          const content = await file.text();
          resolve({ path: file.name, content, name: file.name });
        };
        input.click();
      });
    }
    const selected = await openDialog({
      multiple: false,
      title: "选择要导入的打卡数据文件",
      filters: [{ name: "FFXIVPunch 数据文件", extensions: ["json", "csv"] }],
    });
    return typeof selected === "string" ? { path: selected } : null;
  },

  async previewImport(filePath: string, browserContent?: string): Promise<ImportPreview> {
    if (!isTauriRuntime()) {
      return mockBackend.previewImportFromText(browserContent ?? "", filePath);
    }
    return invoke<ImportPreview>("preview_import", { filePath });
  },

  async executeImport(filePath: string, mode: "merge" | "overwrite"): Promise<ImportResult> {
    if (!isTauriRuntime()) {
      return mockBackend.executeImportCached(mode);
    }
    return invoke<ImportResult>("execute_import", { filePath, mode });
  },

  async exportData(format: "json" | "csv"): Promise<number | null> {
    if (!isTauriRuntime()) {
      return mockBackend.exportDataBrowser(format);
    }
    const ext = format === "csv" ? "csv" : "json";
    const targetPath = await saveDialog({
      title: `导出 ${ext.toUpperCase()} 打卡数据`,
      defaultPath: `FFXIVPunch-export.${ext}`,
      filters: [{ name: ext.toUpperCase(), extensions: [ext] }],
    });
    if (!targetPath) return null;
    return invoke<number>("export_data", { format, targetPath });
  },

  async sendTestNotification(): Promise<void> {
    if (!isTauriRuntime()) {
      return;
    }
    return invoke<void>("send_test_notification");
  },

  async checkForUpdates(): Promise<UpdateCheckResult> {
    if (!isTauriRuntime()) return mockBackend.checkForUpdates();
    return invoke<UpdateCheckResult>("check_for_updates");
  },

  async downloadAndInstallUpdate(downloadUrl: string, assetName: string): Promise<void> {
    if (!isTauriRuntime()) {
      window.open(downloadUrl, "_blank", "noopener,noreferrer");
      return;
    }
    return invoke<void>("download_and_install_update", { downloadUrl, assetName });
  },

  async listenUpdateProgress(cb: (payload: UpdateProgressEvent) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<UpdateProgressEvent>("punch://update-progress", (e) => cb(e.payload));
  },

  async openExternalUrl(url: string): Promise<void> {
    if (!isTauriRuntime()) {
      window.open(url, "_blank", "noopener,noreferrer");
      return;
    }
    await openUrl(url);
  },

  async openLocalDirectory(path: string): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke<void>("open_local_directory", { path });
  },

  async listenStatusChanged(cb: (live: LiveStatus) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen<LiveStatus>("punch://status-changed", (e) => cb(e.payload));
  },

  async listenReminderTriggered(
    cb: (payload: { workday: string; limitMinutes: number; message: string }) => void
  ): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return () => {};
    return listen("punch://reminder-triggered", (e) =>
      cb(e.payload as { workday: string; limitMinutes: number; message: string })
    );
  },

  // ==================== 开荒记录（固定队）接口 ====================

  async getRaidOverview(): Promise<RaidOverview> {
    if (!isTauriRuntime()) return mockBackend.getRaidOverview();
    return invoke<RaidOverview>("get_raid_overview");
  },

  async createRaidDuty(
    name: string,
    category: RaidCategory,
    status: RaidStatus
  ): Promise<RaidDuty> {
    if (!isTauriRuntime()) return mockBackend.createRaidDuty(name, category, status);
    return invoke<RaidDuty>("create_raid_duty", { name, category, status });
  },

  async updateRaidDuty(
    id: string,
    name: string,
    category: RaidCategory,
    status: RaidStatus
  ): Promise<RaidDuty> {
    if (!isTauriRuntime()) return mockBackend.updateRaidDuty(id, name, category, status);
    return invoke<RaidDuty>("update_raid_duty", { id, name, category, status });
  },

  async deleteRaidDuty(id: string): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.deleteRaidDuty(id);
    return invoke<void>("delete_raid_duty", { id });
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
    if (!isTauriRuntime()) return mockBackend.createRaidSession(params);
    return invoke<RaidSession>("create_raid_session", params);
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
    if (!isTauriRuntime()) return mockBackend.updateRaidSession(params);
    return invoke<RaidSession>("update_raid_session", params);
  },

  async deleteRaidSession(id: string): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.deleteRaidSession(id);
    return invoke<void>("delete_raid_session", { id });
  },

  // ==================== 日常/周常待办清单接口 ====================

  async getTodoOverview(): Promise<TodoOverview> {
    if (!isTauriRuntime()) return mockBackend.getTodoOverview();
    return invoke<TodoOverview>("get_todo_overview");
  },

  async createTodoItem(title: string, cycleType: TodoCycleType, note: string): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.createTodoItem(title, cycleType, note);
    await invoke("create_todo_item", { title, cycleType, note });
  },

  async updateTodoItem(
    id: string,
    title: string,
    cycleType: TodoCycleType,
    note: string
  ): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.updateTodoItem(id, title, cycleType, note);
    await invoke("update_todo_item", { id, title, cycleType, note });
  },

  async toggleTodoItem(
    id: string,
    cycleType: TodoCycleType,
    completed: boolean
  ): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.toggleTodoItem(id, cycleType, completed);
    return invoke<void>("toggle_todo_item", { id, cycleType, completed });
  },

  async deleteTodoItem(id: string): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.deleteTodoItem(id);
    return invoke<void>("delete_todo_item", { id });
  },

  async resetTodoCycle(cycleType: TodoCycleType): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.resetTodoCycle(cycleType);
    return invoke<void>("reset_todo_cycle", { cycleType });
  },

  async reorderTodoItems(orderedIds: string[]): Promise<void> {
    if (!isTauriRuntime()) return mockBackend.reorderTodoItems(orderedIds);
    return invoke<void>("reorder_todo_items", { orderedIds });
  },
};
