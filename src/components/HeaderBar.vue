<script setup lang="ts">
import { computed, ref } from "vue";
import { ChevronLeft, ChevronRight, CalendarDays, Clock, Trophy, Flame } from "lucide-vue-next";
import { useAppStore } from "@/stores/appStore";
import { formatDurationHours, formatDurationShort, formatHms } from "@/utils/time";

const store = useAppStore();
const showMonthPicker = ref(false);

const stats = computed(() => store.monthOverview?.stats ?? null);

const monthTotalText = computed(() => {
  if (!stats.value) return "--";
  return formatDurationHours(stats.value.totalDurationMs);
});

const monthAvgText = computed(() => {
  if (!stats.value) return "--";
  return formatDurationHours(stats.value.avgDurationMs);
});

const monthAvgTooltip = computed(() => {
  if (!stats.value) return "正在加载月均工时...";
  const modeLabel =
    stats.value.avgMode === "active_days"
      ? "仅计入已结束且有登录记录的逻辑日"
      : "计入本月所有已结束的逻辑日";
  if (stats.value.avgDenominatorDays === 0) {
    return `${modeLabel}（本月暂无符合条件的已结束自然日）`;
  }
  return `${modeLabel}：已结束总工时 ${formatDurationShort(
    stats.value.endedTotalDurationMs
  )} ÷ ${stats.value.avgDenominatorDays} 天`;
});

const longestDayText = computed(() => {
  if (!stats.value) return "--";
  return formatDurationHours(stats.value.longestDayDurationMs);
});

const longestDayTooltip = computed(() => {
  if (!stats.value || !stats.value.longestDayWorkday || stats.value.longestDayDurationMs === null) {
    return "仅计入已结束的自然日（不含今日），暂无记录";
  }
  return `仅计入已结束自然日（不含今日）：${stats.value.longestDayWorkday}（${formatDurationShort(
    stats.value.longestDayDurationMs
  )}）`;
});

const liveTooltip = computed(() => {
  if (store.liveStatus.isOnline) {
    return `游戏中 (${store.liveStatus.activeProcessName ?? "FF14"}) · 本次已在线 ${formatHms(
      store.liveSessionElapsedMs
    )}`;
  }
  return `当前未检测到游戏运行 · 今日累计 ${formatDurationShort(
    store.liveStatus.todayTotalDurationMs
  )}`;
});

const avatarInitial = computed(() => {
  const name = store.settings.personalization.characterName?.trim() || "光";
  return name.slice(0, 1).toUpperCase();
});

const pickerYear = ref(store.selectedYear);

function togglePicker() {
  pickerYear.value = store.selectedYear;
  showMonthPicker.value = !showMonthPicker.value;
}

async function selectYearMonth(month: number) {
  showMonthPicker.value = false;
  await store.jumpToMonth(pickerYear.value, month);
}

function goToPersonalization() {
  store.activeTab = "settings";
}
</script>

<template>
  <header class="glass-panel relative z-20 flex flex-wrap items-center justify-between gap-3 px-5 py-3">
    <!-- 左上角：月份切换 + 统计摘要 -->
    <div class="flex flex-wrap items-center gap-3">
      <!-- 月份切换器 -->
      <div class="relative flex items-center gap-1 rounded-xl border border-slate-200/80 bg-white/80 p-1 dark:border-slate-700/80 dark:bg-slate-800/80">
        <button
          type="button"
          class="rounded-lg p-1.5 text-slate-600 transition hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-700"
          title="上一月"
          @click="store.changeMonth(-1)"
        >
          <ChevronLeft class="h-4 w-4" />
        </button>

        <button
          type="button"
          class="flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-sm font-semibold text-slate-800 transition hover:bg-slate-100 dark:text-slate-100 dark:hover:bg-slate-700"
          @click="togglePicker"
        >
          <CalendarDays class="h-4 w-4 text-crystal-500" />
          <span>{{ store.selectedYear }}年 {{ String(store.selectedMonth).padStart(2, "0") }}月</span>
        </button>

        <button
          type="button"
          class="rounded-lg p-1.5 text-slate-600 transition hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-700"
          title="下一月"
          @click="store.changeMonth(1)"
        >
          <ChevronRight class="h-4 w-4" />
        </button>

        <button
          v-if="!store.isCurrentMonth"
          type="button"
          class="ml-0.5 rounded-lg bg-crystal-500/15 px-2 py-1 text-xs font-medium text-crystal-700 transition hover:bg-crystal-500/25 dark:text-crystal-300"
          @click="store.jumpToCurrentMonth"
        >
          本月
        </button>

        <!-- 年月快捷选择浮层 -->
        <div
          v-if="showMonthPicker"
          class="absolute left-0 top-12 z-30 w-60 rounded-xl border border-slate-200 bg-white p-3 shadow-xl dark:border-slate-700 dark:bg-slate-900"
        >
          <div class="mb-2.5 flex items-center justify-between">
            <button
              type="button"
              class="rounded p-1 hover:bg-slate-100 dark:hover:bg-slate-800"
              @click="pickerYear--"
            >
              <ChevronLeft class="h-4 w-4" />
            </button>
            <span class="text-sm font-semibold">{{ pickerYear }}年</span>
            <button
              type="button"
              class="rounded p-1 hover:bg-slate-100 dark:hover:bg-slate-800"
              @click="pickerYear++"
            >
              <ChevronRight class="h-4 w-4" />
            </button>
          </div>
          <div class="grid grid-cols-3 gap-1.5">
            <button
              v-for="m in 12"
              :key="m"
              type="button"
              class="rounded-lg py-1.5 text-xs font-medium transition"
              :class="
                pickerYear === store.selectedYear && m === store.selectedMonth
                  ? 'bg-crystal-600 text-white'
                  : 'text-slate-700 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800'
              "
              @click="selectYearMonth(m)"
            >
              {{ m }}月
            </button>
          </div>
        </div>
      </div>

      <!-- 核心指标：本月总工时 / 月均工时 / 单日最长 -->
      <div class="flex flex-wrap items-center gap-2">
        <div
          class="flex items-center gap-1.5 rounded-xl border border-slate-200/70 bg-white/70 px-3 py-1.5 text-xs dark:border-slate-700/70 dark:bg-slate-800/70"
          :title="stats ? `本月累计登录 ${formatDurationShort(stats.totalDurationMs)}（出勤 ${stats.activeDaysCount} 天）` : ''"
        >
          <Flame class="h-3.5 w-3.5 text-amber-500" />
          <span class="text-slate-500 dark:text-slate-400">本月总计</span>
          <span class="font-mono text-sm font-bold text-slate-800 dark:text-slate-100">
            {{ monthTotalText }}
          </span>
        </div>

        <div
          class="flex items-center gap-1.5 rounded-xl border border-slate-200/70 bg-white/70 px-3 py-1.5 text-xs dark:border-slate-700/70 dark:bg-slate-800/70"
          :title="monthAvgTooltip"
        >
          <Clock class="h-3.5 w-3.5 text-crystal-500" />
          <span class="text-slate-500 dark:text-slate-400">月均工时</span>
          <span class="font-mono text-sm font-bold text-slate-800 dark:text-slate-100">
            {{ monthAvgText }}
          </span>
        </div>

        <div
          class="flex items-center gap-1.5 rounded-xl border border-slate-200/70 bg-white/70 px-3 py-1.5 text-xs dark:border-slate-700/70 dark:bg-slate-800/70"
          :title="longestDayTooltip"
        >
          <Trophy class="h-3.5 w-3.5 text-emerald-500" />
          <span class="text-slate-500 dark:text-slate-400">单日最长</span>
          <span class="font-mono text-sm font-bold text-slate-800 dark:text-slate-100">
            {{ longestDayText }}
          </span>
        </div>
      </div>
    </div>

    <!-- 右上角：在线状态 + 角色 ID + 头像 -->
    <button
      type="button"
      class="group flex items-center gap-3 rounded-xl px-2 py-1 text-right transition hover:bg-slate-200/50 dark:hover:bg-slate-800/70"
      :title="liveTooltip"
      @click="goToPersonalization"
    >
      <div class="flex flex-col items-end">
        <span class="max-w-[140px] truncate text-sm font-semibold text-slate-800 dark:text-slate-100">
          {{ store.settings.personalization.characterName }}
        </span>
        <span class="flex items-center gap-1.5 text-xs">
          <span class="relative flex h-2 w-2">
            <span
              v-if="store.liveStatus.isOnline"
              class="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-75"
            />
            <span
              class="relative inline-flex h-2 w-2 rounded-full"
              :class="store.liveStatus.isOnline ? 'bg-emerald-500' : 'bg-slate-400'"
            />
          </span>
          <span
            :class="
              store.liveStatus.isOnline
                ? 'font-mono font-medium text-emerald-600 dark:text-emerald-400'
                : 'text-slate-500 dark:text-slate-400'
            "
          >
            {{
              store.liveStatus.isOnline
                ? `打卡中 ${formatHms(store.liveSessionElapsedMs)}`
                : "未登录"
            }}
          </span>
        </span>
      </div>

      <div
        class="relative h-10 w-10 overflow-hidden rounded-full border-2 shadow-sm transition group-hover:scale-105"
        :class="
          store.liveStatus.isOnline
            ? 'border-emerald-400/90'
            : 'border-crystal-400/60 dark:border-crystal-500/50'
        "
      >
        <img
          v-if="store.avatarDataUrl"
          :src="store.avatarDataUrl"
          alt="角色头像"
          class="h-full w-full object-cover"
        />
        <div
          v-else
          class="flex h-full w-full items-center justify-center bg-gradient-to-br from-crystal-500 to-indigo-600 text-base font-bold text-white"
        >
          {{ avatarInitial }}
        </div>
      </div>
    </button>
  </header>
</template>
