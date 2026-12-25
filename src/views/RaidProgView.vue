<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  Plus,
  Swords,
  Pencil,
  Trash2,
  CheckCircle2,
  Flame,
  CalendarRange,
  BarChart2,
  Clock3,
  Zap,
  Inbox,
} from "lucide-vue-next";
import { useAppStore } from "@/stores/appStore";
import { api } from "@/api";
import type { RaidCategory, RaidDuty, RaidDutyOverviewItem, RaidSession } from "@/types";
import RaidDutyModal from "@/components/RaidDutyModal.vue";
import RaidSessionModal from "@/components/RaidSessionModal.vue";
import {
  formatDurationHours,
  formatDurationShort,
  formatWorkdayClock,
  formatWorkdayWithWeekday,
} from "@/utils/time";

const store = useAppStore();

// "ALL" 表示全部副本概览，否则为具体 duty.id
const selectedDutyId = ref<string>("ALL");
// "ALL" 表示全部时间，否则为 "YYYY-MM"
const selectedMonthFilter = ref<string>("ALL");

const dutyModalOpen = ref(false);
const editingDuty = ref<RaidDuty | null>(null);

const sessionModalOpen = ref(false);
const editingSession = ref<RaidSession | null>(null);

const duties = computed(() => store.raidOverview.duties);
const progDuties = computed(() => duties.value.filter((d) => d.duty.status === "PROG"));
const clearedDuties = computed(() => duties.value.filter((d) => d.duty.status === "CLEARED"));

// 如果当前选中的副本被删掉了，回退到全部概览
watch(duties, (list) => {
  if (selectedDutyId.value !== "ALL" && !list.some((d) => d.duty.id === selectedDutyId.value)) {
    selectedDutyId.value = list[0]?.duty.id ?? "ALL";
  }
});

// 切换副本时重置月份筛选为全部时间
watch(selectedDutyId, () => {
  selectedMonthFilter.value = "ALL";
});

const selectedDutyItem = computed<RaidDutyOverviewItem | null>(() => {
  if (selectedDutyId.value === "ALL") return null;
  return duties.value.find((d) => d.duty.id === selectedDutyId.value) ?? null;
});

const dutySessionsAll = computed(() => {
  const all = store.raidOverview.sessions;
  if (selectedDutyId.value === "ALL") return all;
  return all.filter((s) => s.dutyId === selectedDutyId.value);
});

const availableMonthsForCurrent = computed(() => {
  const set = new Set<string>();
  for (const s of dutySessionsAll.value) {
    if (s.workday.length >= 7) set.add(s.workday.slice(0, 7));
  }
  return Array.from(set).sort().reverse();
});

const filteredSessions = computed(() => {
  if (selectedMonthFilter.value === "ALL") return dutySessionsAll.value;
  return dutySessionsAll.value.filter((s) => s.workday.startsWith(selectedMonthFilter.value));
});

const filteredStats = computed(() => {
  const list = filteredSessions.value;
  const totalMs = list.reduce((acc, s) => acc + Math.max(0, s.durationMs), 0);
  const count = list.length;
  const avgMs = count > 0 ? Math.floor(totalMs / count) : 0;
  let firstWd: string | null = null;
  let lastWd: string | null = null;
  for (const s of list) {
    if (firstWd === null || s.workday < firstWd) firstWd = s.workday;
    if (lastWd === null || s.workday > lastWd) lastWd = s.workday;
  }
  return { totalMs, count, avgMs, firstWd, lastWd };
});

// 全部副本概览下，按时间筛选汇总各副本时长分布
const overviewDutyBreakdown = computed(() => {
  const sumMap = new Map<string, { durationMs: number; count: number }>();
  for (const s of filteredSessions.value) {
    const prev = sumMap.get(s.dutyId) ?? { durationMs: 0, count: 0 };
    prev.durationMs += Math.max(0, s.durationMs);
    prev.count += 1;
    sumMap.set(s.dutyId, prev);
  }
  const maxMs = Math.max(
    3600_000,
    ...Array.from(sumMap.values()).map((v) => v.durationMs)
  );
  return duties.value.map((item) => {
    const stat = sumMap.get(item.duty.id) ?? { durationMs: 0, count: 0 };
    return {
      item,
      durationMs: stat.durationMs,
      count: stat.count,
      percent: stat.durationMs > 0 ? Math.max(4, Math.round((stat.durationMs / maxMs) * 100)) : 0,
    };
  });
});

function categoryLabel(cat: RaidCategory): string {
  if (cat === "ULTIMATE") return "绝本";
  if (cat === "SAVAGE") return "零式";
  return "其他";
}

function categoryBadgeClass(cat: RaidCategory): string {
  if (cat === "ULTIMATE") {
    return "bg-violet-500/15 text-violet-700 dark:text-violet-300";
  }
  if (cat === "SAVAGE") {
    return "bg-crystal-500/15 text-crystal-700 dark:text-crystal-300";
  }
  return "bg-slate-500/15 text-slate-600 dark:text-slate-300";
}

function formatMonthLabel(ym: string): string {
  const [y, m] = ym.split("-");
  return `${y}年 ${m}月`;
}

function openCreateDuty() {
  editingDuty.value = null;
  dutyModalOpen.value = true;
}

function openEditDuty(duty: RaidDuty) {
  editingDuty.value = duty;
  dutyModalOpen.value = true;
}

function handleDutySaved(duty: RaidDuty) {
  if (!editingDuty.value) {
    selectedDutyId.value = duty.id;
  }
}

async function toggleDutyStatus(duty: RaidDuty) {
  const nextStatus = duty.status === "PROG" ? "CLEARED" : "PROG";
  try {
    await api.updateRaidDuty(duty.id, duty.name, duty.category, nextStatus);
    store.pushToast(
      nextStatus === "CLEARED" ? `恭喜过本「${duty.name}」！` : `已将「${duty.name}」设为开荒中`,
      "success"
    );
    await store.refreshRaidOverview();
  } catch (err) {
    store.pushToast(`更新状态失败：${String(err)}`, "error");
  }
}

async function handleDeleteDuty(duty: RaidDuty) {
  if (!window.confirm(`确定要删除副本「${duty.name}」及其全部开荒记录吗？`)) return;
  try {
    await api.deleteRaidDuty(duty.id);
    store.pushToast(`已删除副本「${duty.name}」`, "success");
    await Promise.all([store.refreshRaidOverview(), store.refreshMonth()]);
  } catch (err) {
    store.pushToast(`删除副本失败：${String(err)}`, "error");
  }
}

function openCreateSession() {
  if (duties.value.length === 0) {
    store.pushToast("请先新增一个副本，再记录打本时间", "warning");
    openCreateDuty();
    return;
  }
  editingSession.value = null;
  sessionModalOpen.value = true;
}

function openEditSession(session: RaidSession) {
  editingSession.value = session;
  sessionModalOpen.value = true;
}

async function handleDeleteSession(session: RaidSession) {
  if (!window.confirm("确定要删除这条开荒记录吗？")) return;
  try {
    await api.deleteRaidSession(session.id);
    store.pushToast("开荒记录已删除", "success");
    await Promise.all([store.refreshRaidOverview(), store.refreshMonth()]);
  } catch (err) {
    store.pushToast(`删除失败：${String(err)}`, "error");
  }
}
</script>

<template>
  <div class="flex h-full gap-4 overflow-hidden">
    <!-- 左侧：副本管理栏 -->
    <aside class="glass-card flex w-64 shrink-0 flex-col overflow-hidden p-3">
      <button type="button" class="btn-primary mb-3 w-full" @click="openCreateDuty">
        <Plus class="h-4 w-4" />
        <span>新增副本</span>
      </button>

      <!-- 全部副本概览 -->
      <button
        type="button"
        class="mb-2 flex items-center justify-between rounded-xl px-3 py-2.5 text-left text-sm font-semibold transition"
        :class="
          selectedDutyId === 'ALL'
            ? 'bg-crystal-600 text-white shadow-sm'
            : 'text-slate-700 hover:bg-slate-100 dark:text-slate-200 dark:hover:bg-slate-800'
        "
        @click="selectedDutyId = 'ALL'"
      >
        <span class="flex items-center gap-2">
          <BarChart2 class="h-4 w-4" />
          <span>全部副本概览</span>
        </span>
        <span class="font-mono text-xs opacity-85">{{ duties.length }}</span>
      </button>

      <div class="flex-1 space-y-3 overflow-y-auto pr-0.5">
        <div
          v-if="duties.length === 0"
          class="flex h-40 flex-col items-center justify-center gap-2 text-center text-xs text-slate-400"
        >
          <Swords class="h-8 w-8 opacity-40" />
          <span>还没有自定义副本<br />点击上方“新增副本”开始记录</span>
        </div>

        <!-- 开荒中分组 -->
        <div v-if="progDuties.length > 0">
          <div class="mb-1.5 flex items-center gap-1.5 px-2 text-[11px] font-semibold uppercase tracking-wide text-amber-600 dark:text-amber-400">
            <Flame class="h-3.5 w-3.5" />
            <span>开荒中 ({{ progDuties.length }})</span>
          </div>
          <div class="space-y-1">
            <div
              v-for="item in progDuties"
              :key="item.duty.id"
              class="group relative flex cursor-pointer items-center justify-between gap-2 rounded-xl px-3 py-2.5 transition"
              :class="
                selectedDutyId === item.duty.id
                  ? 'bg-crystal-600 text-white shadow-sm'
                  : 'text-slate-700 hover:bg-slate-100 dark:text-slate-200 dark:hover:bg-slate-800'
              "
              @click="selectedDutyId = item.duty.id"
            >
              <div class="min-w-0 flex-1">
                <div class="truncate text-sm font-semibold">{{ item.duty.name }}</div>
                <div class="mt-1 flex items-center gap-1.5 text-[11px]">
                  <span
                    class="rounded px-1.5 py-0.5 font-medium"
                    :class="
                      selectedDutyId === item.duty.id
                        ? 'bg-white/20 text-white'
                        : categoryBadgeClass(item.duty.category)
                    "
                  >
                    {{ categoryLabel(item.duty.category) }}
                  </span>
                  <span class="font-mono opacity-80">
                    {{ formatDurationHours(item.totalDurationMs) }}
                  </span>
                </div>
              </div>

              <div class="flex shrink-0 items-center gap-0.5 opacity-0 transition group-hover:opacity-100">
                <button
                  type="button"
                  class="rounded p-1 hover:bg-black/10 dark:hover:bg-white/10"
                  title="编辑副本"
                  @click.stop="openEditDuty(item.duty)"
                >
                  <Pencil class="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  class="rounded p-1 hover:bg-rose-500/20"
                  title="删除副本"
                  @click.stop="handleDeleteDuty(item.duty)"
                >
                  <Trash2 class="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          </div>
        </div>

        <!-- 已过本分组 -->
        <div v-if="clearedDuties.length > 0">
          <div class="mb-1.5 flex items-center gap-1.5 px-2 text-[11px] font-semibold uppercase tracking-wide text-emerald-600 dark:text-emerald-400">
            <CheckCircle2 class="h-3.5 w-3.5" />
            <span>已过本 ({{ clearedDuties.length }})</span>
          </div>
          <div class="space-y-1">
            <div
              v-for="item in clearedDuties"
              :key="item.duty.id"
              class="group relative flex cursor-pointer items-center justify-between gap-2 rounded-xl px-3 py-2.5 transition"
              :class="
                selectedDutyId === item.duty.id
                  ? 'bg-crystal-600 text-white shadow-sm'
                  : 'text-slate-700 hover:bg-slate-100 dark:text-slate-200 dark:hover:bg-slate-800'
              "
              @click="selectedDutyId = item.duty.id"
            >
              <div class="min-w-0 flex-1">
                <div class="truncate text-sm font-semibold">{{ item.duty.name }}</div>
                <div class="mt-1 flex items-center gap-1.5 text-[11px]">
                  <span
                    class="rounded px-1.5 py-0.5 font-medium"
                    :class="
                      selectedDutyId === item.duty.id
                        ? 'bg-white/20 text-white'
                        : categoryBadgeClass(item.duty.category)
                    "
                  >
                    {{ categoryLabel(item.duty.category) }}
                  </span>
                  <span class="font-mono opacity-80">
                    {{ formatDurationHours(item.totalDurationMs) }}
                  </span>
                </div>
              </div>

              <div class="flex shrink-0 items-center gap-0.5 opacity-0 transition group-hover:opacity-100">
                <button
                  type="button"
                  class="rounded p-1 hover:bg-black/10 dark:hover:bg-white/10"
                  title="编辑副本"
                  @click.stop="openEditDuty(item.duty)"
                >
                  <Pencil class="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  class="rounded p-1 hover:bg-rose-500/20"
                  title="删除副本"
                  @click.stop="handleDeleteDuty(item.duty)"
                >
                  <Trash2 class="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </aside>

    <!-- 右侧：统计与流水工作台 -->
    <section class="flex flex-1 flex-col gap-4 overflow-hidden">
      <!-- 顶部标题、状态与月份筛选 -->
      <div class="glass-card flex flex-wrap items-center justify-between gap-3 px-5 py-3.5">
        <div class="flex flex-wrap items-center gap-2.5">
          <template v-if="selectedDutyItem">
            <h2 class="text-base font-bold text-slate-900 dark:text-slate-100">
              {{ selectedDutyItem.duty.name }}
            </h2>
            <span
              class="rounded-md px-2 py-0.5 text-xs font-semibold"
              :class="categoryBadgeClass(selectedDutyItem.duty.category)"
            >
              {{ categoryLabel(selectedDutyItem.duty.category) }}
            </span>
            <button
              type="button"
              class="inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-semibold transition"
              :class="
                selectedDutyItem.duty.status === 'PROG'
                  ? 'bg-amber-500/15 text-amber-700 hover:bg-amber-500/25 dark:text-amber-300'
                  : 'bg-emerald-500/15 text-emerald-700 hover:bg-emerald-500/25 dark:text-emerald-300'
              "
              title="点击切换开荒中 / 已过本"
              @click="toggleDutyStatus(selectedDutyItem.duty)"
            >
              <component
                :is="selectedDutyItem.duty.status === 'PROG' ? Flame : CheckCircle2"
                class="h-3.5 w-3.5"
              />
              <span>{{ selectedDutyItem.duty.status === "PROG" ? "开荒中" : "已过本" }}</span>
            </button>
          </template>
          <template v-else>
            <BarChart2 class="h-5 w-5 text-crystal-500" />
            <h2 class="text-base font-bold text-slate-900 dark:text-slate-100">
              全部副本开荒总览
            </h2>
          </template>
        </div>

        <div class="flex flex-wrap items-center gap-2.5">
          <!-- 按月份筛选（默认全部时间） -->
          <div class="flex items-center gap-1.5 text-xs">
            <CalendarRange class="h-4 w-4 text-slate-400" />
            <select
              v-model="selectedMonthFilter"
              class="input-base w-36 py-1.5 text-xs font-medium"
            >
              <option value="ALL">全部时间</option>
              <option v-for="ym in availableMonthsForCurrent" :key="ym" :value="ym">
                {{ formatMonthLabel(ym) }}
              </option>
            </select>
          </div>

          <button type="button" class="btn-primary py-1.5" @click="openCreateSession">
            <Plus class="h-4 w-4" />
            <span>记录本次打本</span>
          </button>
        </div>
      </div>

      <!-- 4 个核心统计卡片 -->
      <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <div class="glass-card px-4 py-3">
          <div class="text-xs text-slate-500 dark:text-slate-400">
            {{ selectedMonthFilter === "ALL" ? "累计开荒总时长" : "该月开荒时长" }}
          </div>
          <div class="mt-1 font-mono text-xl font-bold text-crystal-600 dark:text-crystal-400">
            {{ filteredStats.totalMs > 0 ? formatDurationShort(filteredStats.totalMs) : "0h" }}
          </div>
        </div>

        <div class="glass-card px-4 py-3">
          <div class="text-xs text-slate-500 dark:text-slate-400">出勤次数</div>
          <div class="mt-1 font-mono text-xl font-bold text-slate-800 dark:text-slate-100">
            {{ filteredStats.count }} <span class="text-xs font-normal text-slate-400">次</span>
          </div>
        </div>

        <div class="glass-card px-4 py-3">
          <div class="text-xs text-slate-500 dark:text-slate-400">单次平均时长</div>
          <div class="mt-1 font-mono text-xl font-bold text-slate-800 dark:text-slate-100">
            {{ filteredStats.count > 0 ? formatDurationHours(filteredStats.avgMs) : "--" }}
          </div>
        </div>

        <div class="glass-card px-4 py-3">
          <div class="text-xs text-slate-500 dark:text-slate-400">开荒日期跨度</div>
          <div class="mt-1.5 font-mono text-xs font-semibold text-slate-700 dark:text-slate-200">
            <template v-if="filteredStats.firstWd && filteredStats.lastWd">
              {{ filteredStats.firstWd.slice(5) }} ~ {{ filteredStats.lastWd.slice(5) }}
            </template>
            <template v-else>--</template>
          </div>
        </div>
      </div>

      <!-- 主内容列表区 -->
      <div class="glass-card flex-1 overflow-y-auto p-4">
        <!-- 模式 A：全部副本概览占比 -->
        <template v-if="selectedDutyId === 'ALL'">
          <div
            v-if="overviewDutyBreakdown.length === 0"
            class="flex h-56 flex-col items-center justify-center gap-3 text-slate-400"
          >
            <Swords class="h-12 w-12 opacity-50" />
            <p class="text-sm">暂无开荒副本，点击左侧“新增副本”创建您的第一个固定队目标吧！</p>
          </div>

          <div v-else class="space-y-3">
            <div class="text-xs font-semibold text-slate-500 dark:text-slate-400">
              各副本工时分布（点击任意副本查看详细打本流水）
            </div>
            <div
              v-for="row in overviewDutyBreakdown"
              :key="row.item.duty.id"
              class="cursor-pointer rounded-xl border border-slate-200/70 bg-white/70 p-3.5 transition hover:border-crystal-400/80 hover:shadow-sm dark:border-slate-700/60 dark:bg-slate-800/50"
              @click="selectedDutyId = row.item.duty.id"
            >
              <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2">
                  <span class="font-semibold text-slate-800 dark:text-slate-100">
                    {{ row.item.duty.name }}
                  </span>
                  <span
                    class="rounded px-1.5 py-0.5 text-[11px] font-medium"
                    :class="categoryBadgeClass(row.item.duty.category)"
                  >
                    {{ categoryLabel(row.item.duty.category) }}
                  </span>
                  <span
                    class="rounded-full px-2 py-0.5 text-[10px] font-semibold"
                    :class="
                      row.item.duty.status === 'PROG'
                        ? 'bg-amber-500/15 text-amber-700 dark:text-amber-300'
                        : 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                    "
                  >
                    {{ row.item.duty.status === "PROG" ? "开荒中" : "已过本" }}
                  </span>
                </div>
                <div class="flex items-center gap-3 text-xs">
                  <span class="text-slate-500 dark:text-slate-400">{{ row.count }} 次出勤</span>
                  <span class="font-mono text-sm font-bold text-crystal-600 dark:text-crystal-400">
                    {{ row.durationMs > 0 ? formatDurationShort(row.durationMs) : "0h" }}
                  </span>
                </div>
              </div>
              <div class="h-2 w-full overflow-hidden rounded-full bg-slate-200/80 dark:bg-slate-700/70">
                <div
                  class="h-full rounded-full transition-all duration-300"
                  :class="
                    row.item.duty.category === 'ULTIMATE'
                      ? 'bg-gradient-to-r from-violet-500 to-fuchsia-500'
                      : 'bg-gradient-to-r from-crystal-500 to-indigo-500'
                  "
                  :style="{ width: `${row.percent}%` }"
                />
              </div>
            </div>
          </div>
        </template>

        <!-- 模式 B：具体副本打本记录流水 -->
        <template v-else>
          <div
            v-if="filteredSessions.length === 0"
            class="flex h-56 flex-col items-center justify-center gap-3 text-slate-400"
          >
            <Inbox class="h-11 w-11 opacity-55" />
            <p class="text-sm">当前筛选范围内暂无打本记录，点击右上角“记录本次打本”添加吧</p>
          </div>

          <div v-else class="divide-y divide-slate-200/60 dark:divide-slate-700/50">
            <div
              v-for="rec in filteredSessions"
              :key="rec.id"
              class="group flex flex-wrap items-center justify-between gap-3 py-3 transition hover:bg-crystal-50/40 dark:hover:bg-slate-800/40 px-2 rounded-lg"
            >
              <div class="flex flex-wrap items-center gap-3">
                <span class="w-28 font-mono text-xs font-bold text-slate-700 dark:text-slate-200">
                  {{ formatWorkdayWithWeekday(rec.workday) }}
                </span>

                <template v-if="rec.entryMode === 'RANGE' && rec.startTime && rec.endTime">
                  <span class="inline-flex items-center gap-1.5 font-mono text-sm font-semibold text-slate-800 dark:text-slate-100">
                    <Clock3 class="h-3.5 w-3.5 text-crystal-500" />
                    {{ formatWorkdayClock(rec.startTime, rec.workday, false) }}
                    <span class="text-slate-400">→</span>
                    {{ formatWorkdayClock(rec.endTime, rec.workday, false) }}
                  </span>
                </template>
                <template v-else>
                  <span class="inline-flex items-center gap-1 rounded-md bg-violet-500/15 px-2 py-0.5 text-xs font-medium text-violet-700 dark:text-violet-300">
                    <Zap class="h-3 w-3" />
                    快捷时长录入
                  </span>
                </template>

                <span
                  v-if="rec.note"
                  class="max-w-[300px] truncate text-xs text-slate-500 dark:text-slate-400"
                  :title="rec.note"
                >
                  {{ rec.note }}
                </span>
              </div>

              <div class="flex items-center gap-3">
                <span class="font-mono text-sm font-bold text-violet-600 dark:text-violet-400">
                  {{ formatDurationShort(rec.durationMs) }}
                </span>
                <div class="flex items-center gap-1 opacity-70 transition group-hover:opacity-100">
                  <button
                    type="button"
                    class="rounded-lg p-1.5 text-slate-500 transition hover:bg-slate-200/70 hover:text-crystal-600 dark:text-slate-400 dark:hover:bg-slate-700"
                    title="编辑记录"
                    @click="openEditSession(rec)"
                  >
                    <Pencil class="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    class="rounded-lg p-1.5 text-slate-500 transition hover:bg-rose-100 hover:text-rose-600 dark:text-slate-400 dark:hover:bg-rose-950/60 dark:hover:text-rose-400"
                    title="删除记录"
                    @click="handleDeleteSession(rec)"
                  >
                    <Trash2 class="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            </div>
          </div>
        </template>
      </div>
    </section>

    <RaidDutyModal
      :open="dutyModalOpen"
      :editing-duty="editingDuty"
      @close="dutyModalOpen = false"
      @saved="handleDutySaved"
    />

    <RaidSessionModal
      :open="sessionModalOpen"
      :duties="duties"
      :default-duty-id="selectedDutyId === 'ALL' ? (duties[0]?.duty.id ?? null) : selectedDutyId"
      :editing-session="editingSession"
      @close="sessionModalOpen = false"
    />
  </div>
</template>
