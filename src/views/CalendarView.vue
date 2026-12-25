<script setup lang="ts">
import { computed, ref } from "vue";
import { Plus, X, Clock, Swords } from "lucide-vue-next";
import { useAppStore } from "@/stores/appStore";
import type { DailySummary, RaidCategory } from "@/types";
import SessionModal from "@/components/SessionModal.vue";
import {
  formatDurationShort,
  formatWorkdayClock,
  formatWorkdayWithWeekday,
} from "@/utils/time";

const store = useAppStore();
const WEEK_HEADERS = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

const selectedWorkday = ref<string | null>(null);
const modalOpen = ref(false);

interface CalendarCell {
  empty: boolean;
  dayNumber?: number;
  summary?: DailySummary;
}

const calendarCells = computed<CalendarCell[]>(() => {
  const overview = store.monthOverview;
  if (!overview) return [];

  const firstDate = new Date(overview.year, overview.month - 1, 1);
  // 周一为首日：getDay() 0(日) -> 6, 1(一) -> 0, ...
  const leadingBlanks = (firstDate.getDay() + 6) % 7;

  const cells: CalendarCell[] = [];
  for (let i = 0; i < leadingBlanks; i++) {
    cells.push({ empty: true });
  }
  overview.dailySummaries.forEach((summary, idx) => {
    cells.push({
      empty: false,
      dayNumber: idx + 1,
      summary,
    });
  });

  while (cells.length % 7 !== 0) {
    cells.push({ empty: true });
  }
  return cells;
});

const selectedSummary = computed(() => {
  if (!selectedWorkday.value || !store.monthOverview) return null;
  return (
    store.monthOverview.dailySummaries.find((d) => d.workday === selectedWorkday.value) ?? null
  );
});

const selectedDayRecords = computed(() => {
  if (!selectedWorkday.value || !store.monthOverview) return [];
  return store.monthOverview.records.filter((r) => r.workday === selectedWorkday.value);
});

const showRaidBadges = computed(() => store.settings.data.showRaidInCalendar);

const selectedDayRaidRecords = computed(() => {
  if (!showRaidBadges.value || !selectedWorkday.value || !store.monthOverview) return [];
  return store.monthOverview.raidRecords.filter((r) => r.workday === selectedWorkday.value);
});

function raidCategoryLabel(cat: RaidCategory): string {
  if (cat === "ULTIMATE") return "绝本";
  if (cat === "SAVAGE") return "零式";
  return "其他";
}

function isDarkHeatCell(ms: number): boolean {
  return ms / 3_600_000 >= 6;
}

function heatLevelClass(ms: number): string {
  const hours = ms / 3_600_000;
  if (hours <= 0) {
    return "bg-white/55 dark:bg-slate-800/45 border-slate-200/70 dark:border-slate-700/50";
  }
  if (hours < 1.5) {
    return "bg-crystal-100/80 dark:bg-crystal-900/35 border-crystal-200/90 dark:border-crystal-800/70";
  }
  if (hours < 3.5) {
    return "bg-crystal-200/85 dark:bg-crystal-800/55 border-crystal-300 dark:border-crystal-700";
  }
  if (hours < 6) {
    return "bg-crystal-400/75 dark:bg-crystal-700/75 border-crystal-400 dark:border-crystal-600 text-slate-900 dark:text-white";
  }
  return "bg-crystal-600/90 dark:bg-crystal-600/90 border-crystal-600 text-white";
}

function openQuickAdd() {
  modalOpen.value = true;
}
</script>

<template>
  <div class="relative flex h-full gap-4 overflow-hidden">
    <!-- 日历主面板 -->
    <div class="glass-card flex flex-1 flex-col overflow-hidden p-4">
      <div class="mb-3 flex flex-wrap items-center justify-between gap-2 text-xs text-slate-500 dark:text-slate-400">
        <span>点击任意日期查看当日打卡明细或快捷补卡</span>
        <div class="flex items-center gap-1.5">
          <span>少</span>
          <span class="h-3 w-3 rounded bg-slate-200 dark:bg-slate-700" />
          <span class="h-3 w-3 rounded bg-crystal-100 dark:bg-crystal-900/60" />
          <span class="h-3 w-3 rounded bg-crystal-200 dark:bg-crystal-800" />
          <span class="h-3 w-3 rounded bg-crystal-400 dark:bg-crystal-700" />
          <span class="h-3 w-3 rounded bg-crystal-600" />
          <span>多</span>
        </div>
      </div>

      <!-- 星期表头 -->
      <div class="mb-2 grid grid-cols-7 gap-2 text-center text-xs font-semibold text-slate-500 dark:text-slate-400">
        <div v-for="w in WEEK_HEADERS" :key="w" class="py-1">{{ w }}</div>
      </div>

      <!-- 日期网格 -->
      <div class="grid flex-1 auto-rows-fr grid-cols-7 gap-2 overflow-y-auto">
        <template v-for="(cell, idx) in calendarCells" :key="idx">
          <div v-if="cell.empty" class="rounded-xl bg-transparent" />
          <button
            v-else-if="cell.summary"
            type="button"
            class="flex flex-col justify-between rounded-xl border p-2.5 text-left transition hover:scale-[1.01] hover:shadow-md"
            :class="[
              heatLevelClass(cell.summary.totalDurationMs),
              selectedWorkday === cell.summary.workday
                ? 'ring-2 ring-crystal-500 ring-offset-1 dark:ring-offset-slate-900'
                : '',
            ]"
            @click="selectedWorkday = cell.summary.workday"
          >
            <div class="flex items-center justify-between">
              <span class="font-mono text-sm font-bold">{{ cell.dayNumber }}</span>
              <span
                v-if="cell.summary.workday === store.monthOverview?.currentWorkday"
                class="rounded-full bg-emerald-500 px-1.5 py-0.5 text-[10px] font-semibold text-white"
              >
                今
              </span>
            </div>

            <div class="mt-2 flex items-end justify-between gap-1">
              <div
                v-if="cell.summary.totalDurationMs > 0"
                class="font-mono text-xs font-bold leading-tight"
              >
                {{ formatDurationShort(cell.summary.totalDurationMs) }}
              </div>
              <div v-else class="text-[11px] opacity-40">-</div>

              <!-- 固定队开荒小角标 -->
              <span
                v-if="showRaidBadges && cell.summary.raidSessionCount > 0"
                class="inline-flex items-center gap-0.5 rounded px-1 py-0.5 font-mono text-[10px] font-semibold leading-none"
                :class="
                  isDarkHeatCell(cell.summary.totalDurationMs)
                    ? 'bg-white/25 text-white'
                    : 'bg-violet-500/15 text-violet-700 dark:bg-violet-500/25 dark:text-violet-300'
                "
                :title="`当日固定队开荒 ${formatDurationShort(cell.summary.raidTotalDurationMs)}（${cell.summary.raidSessionCount}次）`"
              >
                <Swords class="h-2.5 w-2.5 shrink-0" />
                <span>{{ formatDurationShort(cell.summary.raidTotalDurationMs) }}</span>
              </span>
            </div>
          </button>
        </template>
      </div>
    </div>

    <!-- 右侧日期详情抽屉 -->
    <aside
      v-if="selectedWorkday && selectedSummary"
      class="glass-card flex w-80 shrink-0 flex-col overflow-hidden p-4"
    >
      <div class="mb-3 flex items-center justify-between border-b border-slate-200/70 pb-3 dark:border-slate-700/60">
        <div>
          <h3 class="text-sm font-bold text-slate-900 dark:text-slate-100">
            {{ formatWorkdayWithWeekday(selectedWorkday) }}
          </h3>
          <p class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
            当日总时长：
            <span class="font-mono font-bold text-crystal-600 dark:text-crystal-400">
              {{
                selectedSummary.totalDurationMs > 0
                  ? formatDurationShort(selectedSummary.totalDurationMs)
                  : "0m"
              }}
            </span>
          </p>
        </div>
        <button
          type="button"
          class="rounded-lg p-1 text-slate-500 hover:bg-slate-200/60 dark:hover:bg-slate-700"
          @click="selectedWorkday = null"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <div class="mb-3 grid grid-cols-2 gap-2 text-xs">
        <div class="rounded-lg bg-slate-100/80 p-2.5 dark:bg-slate-800/70">
          <div class="text-slate-500 dark:text-slate-400">最早登录</div>
          <div class="mt-1 font-mono font-semibold">
            {{ formatWorkdayClock(selectedSummary.earliestLogin, selectedWorkday, false) }}
          </div>
        </div>
        <div class="rounded-lg bg-slate-100/80 p-2.5 dark:bg-slate-800/70">
          <div class="text-slate-500 dark:text-slate-400">最晚下线</div>
          <div class="mt-1 font-mono font-semibold">
            {{
              selectedSummary.isRunning
                ? "进行中"
                : formatWorkdayClock(selectedSummary.latestLogout, selectedWorkday, false)
            }}
          </div>
        </div>
      </div>

      <div class="flex-1 space-y-2 overflow-y-auto pr-1">
        <div
          v-if="selectedDayRecords.length === 0 && selectedDayRaidRecords.length === 0"
          class="flex h-32 items-center justify-center text-xs text-slate-400"
        >
          当日暂无打卡记录
        </div>

        <template v-if="selectedDayRecords.length > 0">
          <div class="text-[11px] font-semibold text-slate-500 dark:text-slate-400">
            游戏打卡记录
          </div>
          <div
            v-for="rec in selectedDayRecords"
            :key="rec.segmentId"
            class="rounded-xl border border-slate-200/70 bg-white/75 p-2.5 text-xs dark:border-slate-700/60 dark:bg-slate-800/60"
          >
            <div class="flex items-center justify-between font-mono font-semibold">
              <span class="flex items-center gap-1">
                <Clock class="h-3.5 w-3.5 text-crystal-500" />
                {{ formatWorkdayClock(rec.startTime, rec.workday, false) }} -
                {{
                  rec.endTime === null
                    ? "进行中"
                    : formatWorkdayClock(rec.endTime, rec.workday, false)
                }}
              </span>
              <span class="text-crystal-600 dark:text-crystal-400">
                {{ formatDurationShort(rec.durationMs) }}
              </span>
            </div>
            <p v-if="rec.note" class="mt-1 text-slate-500 dark:text-slate-400">{{ rec.note }}</p>
          </div>
        </template>

        <!-- 固定队开荒记录独立区块（受设置项控制） -->
        <template v-if="selectedDayRaidRecords.length > 0">
          <div class="mt-3 flex items-center gap-1.5 text-[11px] font-semibold text-violet-600 dark:text-violet-400">
            <Swords class="h-3.5 w-3.5" />
            <span>固定队开荒记录（独立统计）</span>
          </div>
          <div
            v-for="raid in selectedDayRaidRecords"
            :key="raid.sessionId"
            class="rounded-xl border border-violet-300/60 bg-violet-50/70 p-2.5 text-xs dark:border-violet-700/50 dark:bg-violet-950/35"
          >
            <div class="flex items-center justify-between gap-2">
              <span class="truncate font-semibold text-slate-800 dark:text-slate-100">
                {{ raid.dutyName }}
              </span>
              <span class="shrink-0 font-mono font-bold text-violet-600 dark:text-violet-300">
                {{ formatDurationShort(raid.durationMs) }}
              </span>
            </div>
            <div class="mt-1 flex items-center gap-2 text-[11px] text-slate-500 dark:text-slate-400">
              <span class="rounded bg-violet-500/15 px-1.5 py-0.5 text-[10px] font-medium text-violet-700 dark:text-violet-300">
                {{ raidCategoryLabel(raid.dutyCategory) }}
              </span>
              <span v-if="raid.entryMode === 'RANGE' && raid.startTime && raid.endTime" class="font-mono">
                {{ formatWorkdayClock(raid.startTime, raid.workday, false) }} -
                {{ formatWorkdayClock(raid.endTime, raid.workday, false) }}
              </span>
              <span v-else>快捷时长录入</span>
            </div>
            <p v-if="raid.note" class="mt-1 text-slate-600 dark:text-slate-300">{{ raid.note }}</p>
          </div>
        </template>
      </div>

      <button type="button" class="btn-primary mt-3 w-full" @click="openQuickAdd">
        <Plus class="h-4 w-4" />
        <span>为此日补卡</span>
      </button>
    </aside>

    <SessionModal
      :open="modalOpen"
      :default-workday="selectedWorkday"
      @close="modalOpen = false"
    />
  </div>
</template>
