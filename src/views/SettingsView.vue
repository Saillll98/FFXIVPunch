<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  Sliders,
  Database,
  Bell,
  Palette,
  Info,
  FolderOpen,
  FolderSync,
  Upload,
  Download,
  RefreshCw,
  ExternalLink,
  Bug,
  MessageSquarePlus,
  Copy,
  ImagePlus,
  Trash2,
  Sun,
  Moon,
  Monitor,
  Send,
} from "lucide-vue-next";
import { useAppStore } from "@/stores/appStore";
import { api } from "@/api";
import type {
  ImportPreview,
  MonthlyAvgMode,
  ThemeMode,
  UpdateCheckResult,
  UpdateProgressEvent,
} from "@/types";
import AvatarCropperModal from "@/components/AvatarCropperModal.vue";
import ImportModal from "@/components/ImportModal.vue";

type SettingsSection = "general" | "data" | "reminder" | "personalization" | "about";

const store = useAppStore();
const activeSection = ref<SettingsSection>("general");

// 本地编辑态（避免输入过程频繁写盘）
const characterNameInput = ref(store.settings.personalization.characterName);
const processesText = ref(store.settings.general.monitoredProcesses.join(", "));
const mergeGapMinInput = ref<number>(
  Math.round((store.settings.general.mergeGapSec ?? 180) / 60)
);
const githubProxyInput = ref(store.settings.general.githubProxyUrl ?? "");
const reminderHoursInput = ref<number>(
  Number((store.settings.reminder.dailyLimitMinutes / 60).toFixed(2))
);

watch(
  () => store.settings,
  (s) => {
    characterNameInput.value = s.personalization.characterName;
    processesText.value = s.general.monitoredProcesses.join(", ");
    mergeGapMinInput.value = Math.round((s.general.mergeGapSec ?? 180) / 60);
    githubProxyInput.value = s.general.githubProxyUrl ?? "";
    reminderHoursInput.value = Number((s.reminder.dailyLimitMinutes / 60).toFixed(2));
  },
  { deep: true }
);

const cutoffOptions = computed(() => {
  const opts: string[] = [];
  for (let h = 0; h < 24; h++) {
    opts.push(`${String(h).padStart(2, "0")}:00`);
    opts.push(`${String(h).padStart(2, "0")}:30`);
  }
  return opts;
});

function cloneSettings() {
  return JSON.parse(JSON.stringify(store.settings)) as typeof store.settings;
}

async function toggleGeneralFlag(key: "autoStart" | "startMinimized" | "closeToTray") {
  const next = cloneSettings();
  next.general[key] = !next.general[key];
  await store.saveSettings(next);
}

async function saveMonitoredProcesses() {
  const list = processesText.value
    .split(/[,，\s]+/)
    .map((s) => s.trim())
    .filter(Boolean);
  if (list.length === 0) {
    store.pushToast("至少需要保留一个监控进程名", "warning");
    return;
  }
  const next = cloneSettings();
  next.general.monitoredProcesses = list;
  await store.saveSettings(next);
}

async function saveMergeGap() {
  const minutes = Math.max(0, Math.min(30, Math.round(Number(mergeGapMinInput.value) || 0)));
  mergeGapMinInput.value = minutes;
  const next = cloneSettings();
  next.general.mergeGapSec = minutes * 60;
  await store.saveSettings(next);
}

async function saveGithubProxy() {
  const next = cloneSettings();
  next.general.githubProxyUrl = githubProxyInput.value.trim();
  await store.saveSettings(next);
}

async function handleMigrateDataDir() {
  const target = await api.selectDirectory("选择新的数据缓存目录");
  if (!target) return;
  try {
    const newPath = await api.migrateDataDir(target);
    store.runtimeInfo.dataDir = newPath;
    store.pushToast(`数据目录已成功迁移至：${newPath}`, "success");
    await store.refreshMonth();
  } catch (err) {
    store.pushToast(`目录迁移失败：${String(err)}`, "error");
  }
}

async function handleCutoffChange(value: string) {
  const next = cloneSettings();
  next.data.dayCutoffTime = value;
  await store.saveSettings(next);
}

async function handleAvgModeChange(mode: MonthlyAvgMode) {
  const next = cloneSettings();
  next.data.monthlyAvgMode = mode;
  await store.saveSettings(next);
}

async function toggleShowRaidInCalendar() {
  const next = cloneSettings();
  next.data.showRaidInCalendar = !next.data.showRaidInCalendar;
  await store.saveSettings(next);
}

// 导入导出状态
const importModalOpen = ref(false);
const importFilePath = ref("");
const importFileName = ref("");
const importPreview = ref<ImportPreview | null>(null);
const importing = ref(false);

async function handleStartImport() {
  const selected = await api.selectImportFile();
  if (!selected) return;
  try {
    const preview = await api.previewImport(selected.path, selected.content);
    importFilePath.value = selected.path;
    importFileName.value = selected.name || selected.path.split(/[\\/]/).pop() || selected.path;
    importPreview.value = preview;
    importModalOpen.value = true;
  } catch (err) {
    store.pushToast(`解析导入文件失败：${String(err)}`, "error");
  }
}

async function handleConfirmImport(mode: "merge" | "overwrite") {
  importing.value = true;
  try {
    const res = await api.executeImport(importFilePath.value, mode);
    importModalOpen.value = false;
    store.pushToast(
      `导入完成：新增 ${res.importedCount} 条，跳过重复 ${res.skippedCount} 条`,
      "success"
    );
    await Promise.all([
      store.refreshMonth(),
      store.refreshLiveStatus(),
      store.refreshRaidOverview(),
      store.refreshTodoOverview(),
    ]);
  } catch (err) {
    store.pushToast(`导入失败：${String(err)}`, "error");
  } finally {
    importing.value = false;
  }
}

async function handleExport(format: "json" | "csv") {
  try {
    const count = await api.exportData(format);
    if (count !== null) {
      store.pushToast(`已导出 ${count} 条记录 (${format.toUpperCase()})`, "success");
    }
  } catch (err) {
    store.pushToast(`导出失败：${String(err)}`, "error");
  }
}

async function saveReminderLimit() {
  const hours = Math.max(0, Math.min(24, Number(reminderHoursInput.value) || 0));
  const minutes = Math.round(hours * 60);
  const next = cloneSettings();
  next.reminder.dailyLimitMinutes = minutes;
  await store.saveSettings(next);
}

async function handleTestNotification() {
  try {
    await api.sendTestNotification();
    store.pushToast("已发送测试通知，请查看 Windows 右下角通知中心", "info");
  } catch (err) {
    store.pushToast(`发送通知失败：${String(err)}`, "error");
  }
}

// 个性化
async function saveCharacterName() {
  const next = cloneSettings();
  next.personalization.characterName = characterNameInput.value.trim() || "光之战士";
  await store.saveSettings(next);
}

async function changeThemeMode(mode: ThemeMode) {
  const next = cloneSettings();
  next.personalization.themeMode = mode;
  await store.saveSettings(next, true);
}

const cropperOpen = ref(false);
const rawAvatarImage = ref<string | null>(null);

function pickImageFile(onRead: (dataUrl: string) => void) {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = "image/png,image/jpeg,image/webp";
  input.onchange = () => {
    const file = input.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") {
        onRead(reader.result);
      }
    };
    reader.readAsDataURL(file);
  };
  input.click();
}

function handlePickAvatar() {
  pickImageFile((dataUrl) => {
    rawAvatarImage.value = dataUrl;
    cropperOpen.value = true;
  });
}

async function handleConfirmAvatar(croppedDataUrl: string) {
  cropperOpen.value = false;
  try {
    const saved = await api.uploadAvatar(croppedDataUrl);
    store.avatarDataUrl = saved;
    store.settings = await api.getSettings();
    store.pushToast("头像已更新", "success");
  } catch (err) {
    store.pushToast(`上传头像失败：${String(err)}`, "error");
  }
}

function handlePickBackground() {
  pickImageFile(async (dataUrl) => {
    try {
      const saved = await api.uploadBackground(dataUrl);
      store.backgroundDataUrl = saved;
      store.settings = await api.getSettings();
      store.pushToast("背景图片已更新", "success");
    } catch (err) {
      store.pushToast(`上传背景失败：${String(err)}`, "error");
    }
  });
}

async function handleClearBackground() {
  await api.clearBackground();
  store.backgroundDataUrl = null;
  store.settings = await api.getSettings();
  store.pushToast("已恢复默认背景", "info");
}

async function updateBackgroundStyle(opacity: number, blurPx: number) {
  const next = cloneSettings();
  next.personalization.backgroundOpacity = opacity;
  next.personalization.backgroundBlurPx = blurPx;
  await store.saveSettings(next, true);
}

// 关于与检查更新
const checkingUpdate = ref(false);
const updateResult = ref<UpdateCheckResult | null>(null);
const updatingInProgress = ref(false);
const updateProgress = ref<UpdateProgressEvent | null>(null);
let unlistenProgress: (() => void) | null = null;

onMounted(async () => {
  unlistenProgress = await api.listenUpdateProgress((payload) => {
    updateProgress.value = payload;
  });
});

onBeforeUnmount(() => {
  if (unlistenProgress) {
    unlistenProgress();
    unlistenProgress = null;
  }
});

function formatBytesMB(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "";
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

async function handleCheckUpdate() {
  checkingUpdate.value = true;
  updateProgress.value = null;
  try {
    updateResult.value = await api.checkForUpdates();
    if (updateResult.value.hasUpdate) {
      store.pushToast(`发现新版本 v${updateResult.value.latestVersion}`, "info");
    } else {
      store.pushToast("当前已是最新版本", "success");
    }
  } catch (err) {
    store.pushToast(`检查更新失败：${String(err)}`, "error");
  } finally {
    checkingUpdate.value = false;
  }
}

async function handleOneClickUpdate() {
  const res = updateResult.value;
  if (!res?.downloadUrl || !res.assetName) return;
  updatingInProgress.value = true;
  updateProgress.value = { downloaded: 0, total: res.assetSize, percent: 0, status: "downloading" };
  try {
    await api.downloadAndInstallUpdate(res.downloadUrl, res.assetName);
    store.pushToast("安装包已下载完成，正在拉起安装向导...", "success");
  } catch (err) {
    store.pushToast(`自动更新失败：${String(err)}`, "error");
    updateProgress.value = null;
  } finally {
    updatingInProgress.value = false;
  }
}

async function copyEnvInfo() {
  const text = `FFXIVPunch v${store.runtimeInfo.version}\nOS: ${navigator.userAgent}\nCutoff: ${store.settings.data.dayCutoffTime}`;
  try {
    await navigator.clipboard.writeText(text);
    store.pushToast("已复制版本与环境信息，可直接粘贴到 Issue", "success");
  } catch {
    store.pushToast("复制失败，请手动查看版本号", "warning");
  }
}

const navItems: Array<{ key: SettingsSection; label: string; icon: typeof Sliders }> = [
  { key: "general", label: "常规", icon: Sliders },
  { key: "data", label: "数据", icon: Database },
  { key: "reminder", label: "提醒", icon: Bell },
  { key: "personalization", label: "个性化", icon: Palette },
  { key: "about", label: "关于", icon: Info },
];
</script>

<template>
  <div class="flex h-full gap-4 overflow-hidden">
    <!-- 左侧二级导航 -->
    <nav class="glass-card flex w-44 shrink-0 flex-col gap-1 p-2.5">
      <button
        v-for="item in navItems"
        :key="item.key"
        type="button"
        class="flex items-center gap-2.5 rounded-xl px-3 py-2.5 text-sm font-medium transition"
        :class="
          activeSection === item.key
            ? 'bg-crystal-600 text-white shadow-sm'
            : 'text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800'
        "
        @click="activeSection = item.key"
      >
        <component :is="item.icon" class="h-4 w-4" />
        <span>{{ item.label }}</span>
      </button>
    </nav>

    <!-- 右侧内容区 -->
    <div class="glass-card flex-1 overflow-y-auto p-6">
      <!-- 1. 常规 -->
      <div v-if="activeSection === 'general'" class="max-w-2xl space-y-6">
        <div>
          <h2 class="text-base font-bold">常规设置</h2>
          <p class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            管理软件启动方式、后台托盘行为与本地目录路径
          </p>
        </div>

        <div class="space-y-3">
          <div class="flex items-center justify-between rounded-xl border border-slate-200/70 p-3.5 dark:border-slate-700/60">
            <div>
              <div class="text-sm font-semibold">开机自启动</div>
              <div class="text-xs text-slate-500 dark:text-slate-400">
                登录 Windows 时自动运行 FFXIVPunch 开始监测游戏
              </div>
            </div>
            <button
              type="button"
              role="switch"
              :aria-checked="store.settings.general.autoStart"
              class="relative h-6 w-11 rounded-full transition"
              :class="store.settings.general.autoStart ? 'bg-crystal-600' : 'bg-slate-300 dark:bg-slate-700'"
              @click="toggleGeneralFlag('autoStart')"
            >
              <span
                class="block h-5 w-5 translate-y-0.5 rounded-full bg-white shadow transition"
                :class="store.settings.general.autoStart ? 'translate-x-5' : 'translate-x-0.5'"
              />
            </button>
          </div>

          <div class="flex items-center justify-between rounded-xl border border-slate-200/70 p-3.5 dark:border-slate-700/60">
            <div>
              <div class="text-sm font-semibold">开机自启时静默最小化到系统托盘</div>
              <div class="text-xs text-slate-500 dark:text-slate-400">
                后台默默守护打卡，开机时不弹出主窗口打扰
              </div>
            </div>
            <button
              type="button"
              role="switch"
              :aria-checked="store.settings.general.startMinimized"
              class="relative h-6 w-11 rounded-full transition"
              :class="store.settings.general.startMinimized ? 'bg-crystal-600' : 'bg-slate-300 dark:bg-slate-700'"
              @click="toggleGeneralFlag('startMinimized')"
            >
              <span
                class="block h-5 w-5 translate-y-0.5 rounded-full bg-white shadow transition"
                :class="store.settings.general.startMinimized ? 'translate-x-5' : 'translate-x-0.5'"
              />
            </button>
          </div>

          <div class="flex items-center justify-between rounded-xl border border-slate-200/70 p-3.5 dark:border-slate-700/60">
            <div>
              <div class="text-sm font-semibold">关闭窗口时最小化到系统托盘</div>
              <div class="text-xs text-slate-500 dark:text-slate-400">
                点击右上角关闭按钮后继续在后台统计时长（可在托盘右键彻底退出）
              </div>
            </div>
            <button
              type="button"
              role="switch"
              :aria-checked="store.settings.general.closeToTray"
              class="relative h-6 w-11 rounded-full transition"
              :class="store.settings.general.closeToTray ? 'bg-crystal-600' : 'bg-slate-300 dark:bg-slate-700'"
              @click="toggleGeneralFlag('closeToTray')"
            >
              <span
                class="block h-5 w-5 translate-y-0.5 rounded-full bg-white shadow transition"
                :class="store.settings.general.closeToTray ? 'translate-x-5' : 'translate-x-0.5'"
              />
            </button>
          </div>
        </div>

        <div class="space-y-4">
          <div>
            <label class="mb-1.5 block text-xs font-semibold text-slate-600 dark:text-slate-300">
              数据缓存目录（存放 SQLite 数据库、头像、背景图与日志）
            </label>
            <div class="flex gap-2">
              <input
                :value="store.runtimeInfo.dataDir"
                type="text"
                readonly
                class="input-base flex-1 font-mono text-xs opacity-85"
              />
              <button
                type="button"
                class="btn-secondary shrink-0"
                @click="api.openLocalDirectory(store.runtimeInfo.dataDir)"
              >
                <FolderOpen class="h-4 w-4" />
                <span>打开</span>
              </button>
              <button type="button" class="btn-secondary shrink-0" @click="handleMigrateDataDir">
                <FolderSync class="h-4 w-4" />
                <span>更改目录</span>
              </button>
            </div>
          </div>

          <div>
            <label class="mb-1.5 block text-xs font-semibold text-slate-600 dark:text-slate-300">
              程序运行目录
            </label>
            <div class="flex gap-2">
              <input
                :value="store.runtimeInfo.appDir"
                type="text"
                readonly
                class="input-base flex-1 font-mono text-xs opacity-85"
              />
              <button
                type="button"
                class="btn-secondary shrink-0"
                @click="api.openLocalDirectory(store.runtimeInfo.appDir)"
              >
                <FolderOpen class="h-4 w-4" />
                <span>打开</span>
              </button>
            </div>
          </div>

          <div class="rounded-xl border border-slate-200/70 p-3.5 dark:border-slate-700/60">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div>
                <div class="text-sm font-semibold">短间隔掉线自动合并会话</div>
                <div class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                  90002 掉线、换号大退或闪退后在此分钟数内重连，将自动续接上一条打卡记录（填 0 关闭，范围 0~30 分钟）
                </div>
              </div>
              <div class="flex items-center gap-2">
                <input
                  v-model.number="mergeGapMinInput"
                  type="number"
                  min="0"
                  max="30"
                  class="input-base w-20 font-mono text-xs"
                />
                <span class="text-xs text-slate-500 dark:text-slate-400">分钟</span>
                <button type="button" class="btn-primary py-1.5 text-xs" @click="saveMergeGap">
                  保存
                </button>
              </div>
            </div>
          </div>

          <div>
            <label class="mb-1.5 block text-xs font-semibold text-slate-600 dark:text-slate-300">
              高级：监控的游戏进程名（英文逗号分隔）
            </label>
            <div class="flex gap-2">
              <input v-model="processesText" type="text" class="input-base flex-1 font-mono text-xs" />
              <button type="button" class="btn-primary shrink-0" @click="saveMonitoredProcesses">
                保存
              </button>
            </div>
            <p class="mt-1 text-[11px] text-slate-500 dark:text-slate-400">
              默认监测 ffxiv_dx11.exe 与 ffxiv.exe（已排除启动器，避免排队下载补丁误计工时）
            </p>
          </div>
        </div>
      </div>

      <!-- 2. 数据 -->
      <div v-else-if="activeSection === 'data'" class="max-w-2xl space-y-6">
        <div>
          <h2 class="text-base font-bold">数据与统计规则</h2>
          <p class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            自定义每日打卡分界点、月均工时口径以及备份数据的导入与导出
          </p>
        </div>

        <div class="space-y-4">
          <div class="rounded-xl border border-slate-200/70 p-4 dark:border-slate-700/60">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div>
                <div class="text-sm font-semibold">每日打卡分界时间</div>
                <div class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                  例如设为 04:00 时，次日凌晨 03:00 的登录记录归属前一天；跨分界线记录将自动拆分。修改后历史统计即时重算。
                </div>
              </div>
              <select
                :value="store.settings.data.dayCutoffTime"
                class="input-base w-28 font-mono"
                @change="handleCutoffChange(($event.target as HTMLSelectElement).value)"
              >
                <option v-for="t in cutoffOptions" :key="t" :value="t">{{ t }}</option>
              </select>
            </div>
          </div>

          <div class="rounded-xl border border-slate-200/70 p-4 dark:border-slate-700/60">
            <div class="mb-3">
              <div class="text-sm font-semibold">月均工时计算方式（仅计入已结束的自然日）</div>
              <div class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                选择计算月均工时时的分母口径
              </div>
            </div>
            <div class="space-y-2">
              <label
                class="flex cursor-pointer items-start gap-2.5 rounded-xl border p-3 text-xs transition"
                :class="
                  store.settings.data.monthlyAvgMode === 'active_days'
                    ? 'border-crystal-500 bg-crystal-50/70 dark:bg-crystal-950/30'
                    : 'border-slate-200 dark:border-slate-700'
                "
              >
                <input
                  type="radio"
                  name="avgMode"
                  value="active_days"
                  :checked="store.settings.data.monthlyAvgMode === 'active_days'"
                  class="mt-0.5 accent-crystal-600"
                  @change="handleAvgModeChange('active_days')"
                />
                <div>
                  <div class="font-semibold text-slate-800 dark:text-slate-100">
                    仅计算有登录记录的已结束逻辑日（默认）
                  </div>
                  <div class="text-slate-500 dark:text-slate-400">
                    仅将有登录游戏记录的已结束天数作为分母（出勤日日均）
                  </div>
                </div>
              </label>

              <label
                class="flex cursor-pointer items-start gap-2.5 rounded-xl border p-3 text-xs transition"
                :class="
                  store.settings.data.monthlyAvgMode === 'all_ended_days'
                    ? 'border-crystal-500 bg-crystal-50/70 dark:bg-crystal-950/30'
                    : 'border-slate-200 dark:border-slate-700'
                "
              >
                <input
                  type="radio"
                  name="avgMode"
                  value="all_ended_days"
                  :checked="store.settings.data.monthlyAvgMode === 'all_ended_days'"
                  class="mt-0.5 accent-crystal-600"
                  @change="handleAvgModeChange('all_ended_days')"
                />
                <div>
                  <div class="font-semibold text-slate-800 dark:text-slate-100">
                    按所有已结束的逻辑日计算
                  </div>
                  <div class="text-slate-500 dark:text-slate-400">
                    未登录游戏的日子按 0 小时计入分母（自然日日均）
                  </div>
                </div>
              </label>
            </div>
          </div>

          <div class="flex items-center justify-between rounded-xl border border-slate-200/70 p-4 dark:border-slate-700/60">
            <div>
              <div class="text-sm font-semibold">在月度日历中显示固定队开荒记录</div>
              <div class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                开启后，打过固定队的日期格会显示小角标并在右侧抽屉展示当日开荒明细；关闭则完全隐藏
              </div>
            </div>
            <button
              type="button"
              role="switch"
              :aria-checked="store.settings.data.showRaidInCalendar"
              class="relative h-6 w-11 shrink-0 rounded-full transition"
              :class="
                store.settings.data.showRaidInCalendar
                  ? 'bg-crystal-600'
                  : 'bg-slate-300 dark:bg-slate-700'
              "
              @click="toggleShowRaidInCalendar"
            >
              <span
                class="block h-5 w-5 translate-y-0.5 rounded-full bg-white shadow transition"
                :class="
                  store.settings.data.showRaidInCalendar ? 'translate-x-5' : 'translate-x-0.5'
                "
              />
            </button>
          </div>

          <div class="rounded-xl border border-slate-200/70 p-4 dark:border-slate-700/60">
            <div class="mb-3">
              <div class="text-sm font-semibold">数据导入与导出</div>
              <div class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
                JSON 全量备份同时包含打卡流水、固定队开荒记录与日常/周常待办清单（向下兼容旧版备份），另支持 CSV 报表导入导出
              </div>
            </div>
            <div class="flex flex-wrap gap-2.5">
              <button type="button" class="btn-primary" @click="handleStartImport">
                <Upload class="h-4 w-4" />
                <span>数据导入 (JSON / CSV)</span>
              </button>
              <button type="button" class="btn-secondary" @click="handleExport('json')">
                <Download class="h-4 w-4" />
                <span>导出 JSON 备份</span>
              </button>
              <button type="button" class="btn-secondary" @click="handleExport('csv')">
                <Download class="h-4 w-4" />
                <span>导出 CSV 表格</span>
              </button>
            </div>
          </div>
        </div>
      </div>

      <!-- 3. 提醒 -->
      <div v-else-if="activeSection === 'reminder'" class="max-w-2xl space-y-6">
        <div>
          <h2 class="text-base font-bold">工时提醒</h2>
          <p class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            合理安排游戏时间，当日累计时长超过阈值后发送一次 Windows 系统提醒
          </p>
        </div>

        <div class="rounded-xl border border-slate-200/70 p-4 dark:border-slate-700/60">
          <label class="mb-2 block text-sm font-semibold">
            每日工时提醒阈值（小时，填 0 关闭）
          </label>
          <div class="flex flex-wrap items-center gap-3">
            <input
              v-model.number="reminderHoursInput"
              type="number"
              min="0"
              max="24"
              step="0.5"
              class="input-base w-32 font-mono"
            />
            <span class="text-sm text-slate-500 dark:text-slate-400">小时 / 日</span>
            <button type="button" class="btn-primary" @click="saveReminderLimit">保存阈值</button>
            <button type="button" class="btn-secondary" @click="handleTestNotification">
              <Send class="h-4 w-4" />
              <span>发送测试通知</span>
            </button>
          </div>
          <p class="mt-2.5 text-xs text-slate-500 dark:text-slate-400">
            当前状态：
            <span class="font-semibold text-crystal-600 dark:text-crystal-400">
              {{
                store.settings.reminder.dailyLimitMinutes > 0
                  ? `已开启（当日超过 ${(store.settings.reminder.dailyLimitMinutes / 60).toFixed(1)} 小时提醒一次）`
                  : "已关闭"
              }}
            </span>
          </p>
        </div>
      </div>

      <!-- 4. 个性化 -->
      <div v-else-if="activeSection === 'personalization'" class="max-w-2xl space-y-6">
        <div>
          <h2 class="text-base font-bold">个性化外观</h2>
          <p class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            自定义角色 ID、头像、主题色彩与窗口背景图片
          </p>
        </div>

        <!-- 角色 ID 与头像 -->
        <div class="rounded-xl border border-slate-200/70 p-4 dark:border-slate-700/60">
          <div class="flex flex-wrap items-center gap-5">
            <div class="flex flex-col items-center gap-2">
              <div class="h-20 w-20 overflow-hidden rounded-full border-2 border-crystal-500/70 shadow-md">
                <img
                  v-if="store.avatarDataUrl"
                  :src="store.avatarDataUrl"
                  alt="头像"
                  class="h-full w-full object-cover"
                />
                <div
                  v-else
                  class="flex h-full w-full items-center justify-center bg-gradient-to-br from-crystal-500 to-indigo-600 text-2xl font-bold text-white"
                >
                  {{ characterNameInput.slice(0, 1) || "光" }}
                </div>
              </div>
              <button type="button" class="btn-secondary text-xs" @click="handlePickAvatar">
                上传头像
              </button>
            </div>

            <div class="min-w-[220px] flex-1 space-y-2">
              <label class="block text-xs font-semibold text-slate-600 dark:text-slate-300">
                角色 ID / 昵称
              </label>
              <div class="flex gap-2">
                <input
                  v-model="characterNameInput"
                  type="text"
                  maxlength="32"
                  placeholder="请输入角色 ID"
                  class="input-base flex-1"
                />
                <button type="button" class="btn-primary shrink-0" @click="saveCharacterName">
                  保存
                </button>
              </div>
              <p class="text-[11px] text-slate-500 dark:text-slate-400">
                将显示于主界面右上角，上传的头像会自动裁剪并拷贝保存在本地数据目录
              </p>
            </div>
          </div>
        </div>

        <!-- 颜色模式 -->
        <div class="rounded-xl border border-slate-200/70 p-4 dark:border-slate-700/60">
          <div class="mb-3 text-sm font-semibold">软件颜色模式</div>
          <div class="grid grid-cols-3 gap-2.5">
            <button
              v-for="mode in [
                { key: 'light', label: '浅色模式', icon: Sun },
                { key: 'dark', label: '深色模式', icon: Moon },
                { key: 'system', label: '跟随系统', icon: Monitor },
              ]"
              :key="mode.key"
              type="button"
              class="flex flex-col items-center gap-2 rounded-xl border p-3 text-xs font-medium transition"
              :class="
                store.settings.personalization.themeMode === mode.key
                  ? 'border-crystal-500 bg-crystal-50/80 text-crystal-700 dark:bg-crystal-950/40 dark:text-crystal-300'
                  : 'border-slate-200 hover:bg-slate-50 dark:border-slate-700 dark:hover:bg-slate-800'
              "
              @click="changeThemeMode(mode.key as ThemeMode)"
            >
              <component :is="mode.icon" class="h-5 w-5" />
              <span>{{ mode.label }}</span>
            </button>
          </div>
        </div>

        <!-- 背景图片 -->
        <div class="rounded-xl border border-slate-200/70 p-4 dark:border-slate-700/60">
          <div class="mb-3 flex items-center justify-between">
            <div>
              <div class="text-sm font-semibold">自定义背景图片</div>
              <div class="text-xs text-slate-500 dark:text-slate-400">
                支持上传您喜爱的艾欧泽亚风景截图，搭配透明度和毛玻璃效果保持文字清晰
              </div>
            </div>
            <div class="flex gap-2">
              <button type="button" class="btn-secondary" @click="handlePickBackground">
                <ImagePlus class="h-4 w-4" />
                <span>上传背景</span>
              </button>
              <button
                v-if="store.backgroundDataUrl"
                type="button"
                class="btn-secondary text-rose-600 dark:text-rose-400"
                @click="handleClearBackground"
              >
                <Trash2 class="h-4 w-4" />
                <span>清除</span>
              </button>
            </div>
          </div>

          <div v-if="store.backgroundDataUrl" class="mt-4 space-y-3 border-t border-slate-200/70 pt-3 dark:border-slate-700/60">
            <div class="flex items-center gap-3 text-xs">
              <span class="w-24 text-slate-600 dark:text-slate-300">背景透明度</span>
              <input
                :value="store.settings.personalization.backgroundOpacity"
                type="range"
                min="0.05"
                max="0.9"
                step="0.05"
                class="flex-1 accent-crystal-600"
                @input="
                  updateBackgroundStyle(
                    Number(($event.target as HTMLInputElement).value),
                    store.settings.personalization.backgroundBlurPx
                  )
                "
              />
              <span class="w-12 text-right font-mono">
                {{ Math.round(store.settings.personalization.backgroundOpacity * 100) }}%
              </span>
            </div>

            <div class="flex items-center gap-3 text-xs">
              <span class="w-24 text-slate-600 dark:text-slate-300">背景模糊度</span>
              <input
                :value="store.settings.personalization.backgroundBlurPx"
                type="range"
                min="0"
                max="24"
                step="1"
                class="flex-1 accent-crystal-600"
                @input="
                  updateBackgroundStyle(
                    store.settings.personalization.backgroundOpacity,
                    Number(($event.target as HTMLInputElement).value)
                  )
                "
              />
              <span class="w-12 text-right font-mono">
                {{ store.settings.personalization.backgroundBlurPx }}px
              </span>
            </div>
          </div>
        </div>
      </div>

      <!-- 5. 关于 -->
      <div v-else class="max-w-2xl space-y-6">
        <div class="flex items-center gap-4">
          <div class="flex h-14 w-14 items-center justify-center rounded-2xl bg-gradient-to-br from-crystal-500 to-indigo-600 text-xl font-black text-white shadow-lg">
            FF
          </div>
          <div>
            <h2 class="text-lg font-bold">FFXIVPunch</h2>
            <p class="text-xs text-slate-500 dark:text-slate-400">
              版本 v{{ store.runtimeInfo.version }} · MIT License 开源软件 · Win10 / Win11
            </p>
          </div>
        </div>

        <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          <button
            type="button"
            class="btn-secondary justify-between px-4 py-3"
            @click="api.openExternalUrl(store.runtimeInfo.repoUrl)"
          >
            <span class="flex items-center gap-2">
              <ExternalLink class="h-4 w-4 text-crystal-500" />
              <span>项目地址 (GitHub)</span>
            </span>
            <span class="text-xs text-slate-400">打开</span>
          </button>

          <button
            type="button"
            class="btn-secondary justify-between px-4 py-3"
            @click="api.openExternalUrl(store.runtimeInfo.bugReportUrl)"
          >
            <span class="flex items-center gap-2">
              <Bug class="h-4 w-4 text-rose-500" />
              <span>报告 BUG</span>
            </span>
            <span class="text-xs text-slate-400">Issue</span>
          </button>

          <button
            type="button"
            class="btn-secondary justify-between px-4 py-3"
            @click="api.openExternalUrl(store.runtimeInfo.featureRequestUrl)"
          >
            <span class="flex items-center gap-2">
              <MessageSquarePlus class="h-4 w-4 text-emerald-500" />
              <span>提意见 / 功能建议</span>
            </span>
            <span class="text-xs text-slate-400">Feedback</span>
          </button>

          <button
            type="button"
            class="btn-secondary justify-between px-4 py-3"
            :disabled="checkingUpdate"
            @click="handleCheckUpdate"
          >
            <span class="flex items-center gap-2">
              <RefreshCw class="h-4 w-4 text-amber-500" :class="{ 'animate-spin': checkingUpdate }" />
              <span>{{ checkingUpdate ? "正在检查更新..." : "检查更新" }}</span>
            </span>
            <span class="text-xs text-slate-400">Releases</span>
          </button>
        </div>

        <div
          v-if="updateResult"
          class="rounded-xl border border-slate-200/80 bg-slate-50/80 p-4 text-xs dark:border-slate-700/70 dark:bg-slate-800/70"
        >
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div>
              <span class="font-semibold">
                {{
                  updateResult.hasUpdate
                    ? `发现新版本 v${updateResult.latestVersion}`
                    : `当前 v${updateResult.currentVersion} 已是最新`
                }}
              </span>
              <span
                v-if="updateResult.hasUpdate && updateResult.assetName"
                class="ml-2 font-mono text-[11px] text-slate-500 dark:text-slate-400"
              >
                {{ updateResult.assetName }}
                <template v-if="updateResult.assetSize">
                  ({{ formatBytesMB(updateResult.assetSize) }})
                </template>
              </span>
            </div>

            <div v-if="updateResult.hasUpdate" class="flex items-center gap-2">
              <button
                v-if="updateResult.downloadUrl && updateResult.assetName"
                type="button"
                class="btn-primary py-1.5 text-xs"
                :disabled="updatingInProgress"
                @click="handleOneClickUpdate"
              >
                <Download class="h-3.5 w-3.5" />
                <span>{{ updatingInProgress ? "正在下载更新..." : "一键下载并安装" }}</span>
              </button>
              <button
                type="button"
                class="btn-secondary py-1.5 text-xs"
                @click="api.openExternalUrl(updateResult.releaseUrl)"
              >
                浏览器下载
              </button>
            </div>
          </div>

          <!-- 实时下载进度条 -->
          <div v-if="updateProgress" class="mt-3 space-y-1.5">
            <div class="flex items-center justify-between text-[11px]">
              <span class="font-medium text-crystal-600 dark:text-crystal-400">
                {{
                  updateProgress.status === "installing"
                    ? "下载完成，正在拉起安装向导并退出当前版本..."
                    : "正在下载安装包..."
                }}
              </span>
              <span class="font-mono text-slate-500 dark:text-slate-400">
                {{ formatBytesMB(updateProgress.downloaded) }}
                <template v-if="updateProgress.total">
                  / {{ formatBytesMB(updateProgress.total) }}
                </template>
                <template v-if="updateProgress.percent !== null">
                  ({{ updateProgress.percent }}%)
                </template>
              </span>
            </div>
            <div class="h-2 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-700">
              <div
                class="h-full rounded-full bg-gradient-to-r from-crystal-500 to-indigo-500 transition-all duration-150"
                :style="{ width: `${updateProgress.percent ?? 100}%` }"
              />
            </div>
          </div>

          <p
            v-if="updateResult.releaseNotes"
            class="mt-2.5 whitespace-pre-line text-slate-600 dark:text-slate-300"
          >
            {{ updateResult.releaseNotes }}
          </p>
        </div>

        <!-- 可选 GitHub 下载加速前缀 -->
        <div class="rounded-xl border border-slate-200/70 p-3.5 text-xs dark:border-slate-700/60">
          <label class="mb-1.5 block font-semibold text-slate-700 dark:text-slate-200">
            一键更新下载加速前缀（可选，留空则直连 GitHub）
          </label>
          <div class="flex gap-2">
            <input
              v-model="githubProxyInput"
              type="text"
              placeholder="例如：https://gh-proxy.com/"
              class="input-base flex-1 font-mono text-xs"
            />
            <button type="button" class="btn-secondary shrink-0 text-xs" @click="saveGithubProxy">
              保存
            </button>
          </div>
          <p class="mt-1 text-[11px] text-slate-500 dark:text-slate-400">
            国内直连 GitHub Release 下载安装包较慢时，可填入公共或自建 GitHub 加速前缀
          </p>
        </div>

        <div class="flex items-center justify-between rounded-xl border border-slate-200/70 p-3.5 text-xs dark:border-slate-700/60">
          <span class="text-slate-500 dark:text-slate-400">反馈问题时可一键复制版本与环境摘要</span>
          <button type="button" class="btn-secondary text-xs" @click="copyEnvInfo">
            <Copy class="h-3.5 w-3.5" />
            <span>复制环境信息</span>
          </button>
        </div>
      </div>
    </div>

    <AvatarCropperModal
      :open="cropperOpen"
      :image-src="rawAvatarImage"
      @close="cropperOpen = false"
      @confirm="handleConfirmAvatar"
    />

    <ImportModal
      :open="importModalOpen"
      :file-name="importFileName"
      :preview="importPreview"
      :importing="importing"
      @close="importModalOpen = false"
      @confirm="handleConfirmImport"
    />
  </div>
</template>
