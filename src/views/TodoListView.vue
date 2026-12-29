<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  Plus,
  Check,
  RotateCcw,
  Pencil,
  Trash2,
  ArrowUp,
  ArrowDown,
  Sun,
  CalendarClock,
  SlidersHorizontal,
} from "lucide-vue-next";
import { useAppStore } from "@/stores/appStore";
import { api } from "@/api";
import type { TodoCycleType, TodoItemView } from "@/types";
import TodoModal from "@/components/TodoModal.vue";
import { formatCountdown, WEEKDAY_NAMES_ZH } from "@/utils/todo";

const store = useAppStore();

const modalOpen = ref(false);
const modalDefaultCycle = ref<TodoCycleType>("DAILY");
const editingItem = ref<TodoItemView | null>(null);
const showResetConfig = ref(false);

const dailyResetInput = ref(store.settings.data.dailyResetTime);
const weeklyWeekdayInput = ref(store.settings.data.weeklyResetWeekday);
const weeklyTimeInput = ref(store.settings.data.weeklyResetTime);

watch(
  () => store.settings.data,
  (d) => {
    dailyResetInput.value = d.dailyResetTime;
    weeklyWeekdayInput.value = d.weeklyResetWeekday;
    weeklyTimeInput.value = d.weeklyResetTime;
  },
  { deep: true }
);

const timeOptions = computed(() => {
  const list: string[] = [];
  for (let h = 0; h < 24; h++) {
    list.push(`${String(h).padStart(2, "0")}:00`);
    list.push(`${String(h).padStart(2, "0")}:30`);
  }
  return list;
});

const dailyItems = computed(() => store.todoOverview?.dailyItems ?? []);
const weeklyItems = computed(() => store.todoOverview?.weeklyItems ?? []);

const dailyDoneCount = computed(() => dailyItems.value.filter((i) => i.isCompleted).length);
const weeklyDoneCount = computed(() => weeklyItems.value.filter((i) => i.isCompleted).length);

const dailyPercent = computed(() =>
  dailyItems.value.length > 0
    ? Math.round((dailyDoneCount.value / dailyItems.value.length) * 100)
    : 0
);
const weeklyPercent = computed(() =>
  weeklyItems.value.length > 0
    ? Math.round((weeklyDoneCount.value / weeklyItems.value.length) * 100)
    : 0
);

const dailyCountdown = computed(() => {
  const nextAt = store.todoOverview?.nextDailyResetAt;
  if (!nextAt) return "--:--:--";
  return formatCountdown(nextAt - store.nowTickMs);
});

const weeklyCountdown = computed(() => {
  const nextAt = store.todoOverview?.nextWeeklyResetAt;
  if (!nextAt) return "--:--:--";
  return formatCountdown(nextAt - store.nowTickMs);
});

const weeklyResetDesc = computed(() => {
  const wd = WEEKDAY_NAMES_ZH[store.todoOverview?.weeklyResetWeekday ?? 2] ?? "周二";
  const t = store.todoOverview?.weeklyResetTime ?? "16:00";
  return `每${wd} ${t}`;
});

// 跨过重置时刻时自动刷新清单实现无感清空
let lastRefreshTrigger = 0;
watch(
  () => store.nowTickMs,
  (now) => {
    const ov = store.todoOverview;
    if (!ov) return;
    if (
      (now >= ov.nextDailyResetAt || now >= ov.nextWeeklyResetAt) &&
      now - lastRefreshTrigger > 3000
    ) {
      lastRefreshTrigger = now;
      void store.refreshTodoOverview();
    }
  }
);

function openCreate(cycle: TodoCycleType) {
  editingItem.value = null;
  modalDefaultCycle.value = cycle;
  modalOpen.value = true;
}

function openEdit(item: TodoItemView) {
  editingItem.value = item;
  modalDefaultCycle.value = item.cycleType;
  modalOpen.value = true;
}

async function handleToggle(item: TodoItemView) {
  try {
    await api.toggleTodoItem(item.id, item.cycleType, !item.isCompleted);
    await store.refreshTodoOverview();
  } catch (err) {
    store.pushToast(`更新状态失败：${String(err)}`, "error");
  }
}

async function handleDelete(item: TodoItemView) {
  if (!window.confirm(`确定要删除待办项「${item.title}」吗？`)) return;
  try {
    await api.deleteTodoItem(item.id);
    store.pushToast("待办项已删除", "success");
    await store.refreshTodoOverview();
  } catch (err) {
    store.pushToast(`删除失败：${String(err)}`, "error");
  }
}

async function handleManualReset(cycle: TodoCycleType) {
  const label = cycle === "DAILY" ? "每日任务" : "每周任务";
  if (!window.confirm(`确定要手动清空全部「${label}」的勾选状态吗？`)) return;
  try {
    await api.resetTodoCycle(cycle);
    store.pushToast(`已重置全部${label}`, "info");
    await store.refreshTodoOverview();
  } catch (err) {
    store.pushToast(`重置失败：${String(err)}`, "error");
  }
}

async function moveItem(list: TodoItemView[], index: number, delta: number) {
  const targetIdx = index + delta;
  if (targetIdx < 0 || targetIdx >= list.length) return;
  const ids = list.map((x) => x.id);
  const [moved] = ids.splice(index, 1);
  ids.splice(targetIdx, 0, moved);
  try {
    await api.reorderTodoItems(ids);
    await store.refreshTodoOverview();
  } catch (err) {
    store.pushToast(`调整排序失败：${String(err)}`, "error");
  }
}

async function saveResetSchedule() {
  const next = JSON.parse(JSON.stringify(store.settings)) as typeof store.settings;
  next.data.dailyResetTime = dailyResetInput.value;
  next.data.weeklyResetWeekday = Number(weeklyWeekdayInput.value);
  next.data.weeklyResetTime = weeklyTimeInput.value;
  await store.saveSettings(next);
  showResetConfig.value = false;
}
</script>

<template>
  <div class="flex h-full flex-col gap-4 overflow-hidden">
    <!-- 顶部总览与重置时间快捷设置栏 -->
    <div class="glass-card px-4 py-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex flex-wrap items-center gap-4 text-xs">
          <div class="flex items-center gap-1.5">
            <Sun class="h-4 w-4 text-amber-500" />
            <span class="text-slate-500 dark:text-slate-400">日常进度</span>
            <span class="font-mono text-sm font-bold text-slate-800 dark:text-slate-100">
              {{ dailyDoneCount }} / {{ dailyItems.length }}
            </span>
          </div>
          <span class="h-3.5 w-px bg-slate-200 dark:bg-slate-700" />
          <div class="flex items-center gap-1.5">
            <CalendarClock class="h-4 w-4 text-crystal-500" />
            <span class="text-slate-500 dark:text-slate-400">周常进度</span>
            <span class="font-mono text-sm font-bold text-slate-800 dark:text-slate-100">
              {{ weeklyDoneCount }} / {{ weeklyItems.length }}
            </span>
          </div>
        </div>

        <button
          type="button"
          class="btn-secondary py-1 text-xs"
          @click="showResetConfig = !showResetConfig"
        >
          <SlidersHorizontal class="h-3.5 w-3.5" />
          <span>自定义重置时间</span>
        </button>
      </div>

      <!-- 折叠的重置时间配置条 -->
      <div
        v-if="showResetConfig"
        class="mt-3 flex flex-wrap items-center justify-between gap-3 border-t border-slate-200/70 pt-3 text-xs dark:border-slate-700/60"
      >
        <div class="flex flex-wrap items-center gap-4">
          <div class="flex items-center gap-2">
            <span class="font-medium text-slate-600 dark:text-slate-300">每日重置</span>
            <select v-model="dailyResetInput" class="input-base w-24 py-1 font-mono text-xs">
              <option v-for="t in timeOptions" :key="t" :value="t">{{ t }}</option>
            </select>
          </div>

          <div class="flex items-center gap-2">
            <span class="font-medium text-slate-600 dark:text-slate-300">每周重置</span>
            <select v-model.number="weeklyWeekdayInput" class="input-base w-20 py-1 text-xs">
              <option v-for="d in 7" :key="d" :value="d">{{ WEEKDAY_NAMES_ZH[d] }}</option>
            </select>
            <select v-model="weeklyTimeInput" class="input-base w-24 py-1 font-mono text-xs">
              <option v-for="t in timeOptions" :key="t" :value="t">{{ t }}</option>
            </select>
          </div>
        </div>

        <div class="flex items-center gap-2">
          <button type="button" class="btn-secondary py-1 text-xs" @click="showResetConfig = false">
            取消
          </button>
          <button type="button" class="btn-primary py-1 text-xs" @click="saveResetSchedule">
            保存重置时间
          </button>
        </div>
      </div>
    </div>

    <!-- 主体：每日任务 & 每周任务双栏卡片 -->
    <div class="grid flex-1 grid-cols-1 gap-4 overflow-hidden md:grid-cols-2">
      <!-- 左栏：每日任务 -->
      <section class="glass-card flex flex-col overflow-hidden p-4">
        <div class="mb-3 flex items-start justify-between gap-2">
          <div>
            <div class="flex items-center gap-2">
              <Sun class="h-4 w-4 text-amber-500" />
              <h2 class="text-sm font-bold text-slate-900 dark:text-slate-100">每日任务</h2>
              <span class="rounded-full bg-amber-500/15 px-2 py-0.5 font-mono text-[11px] font-semibold text-amber-700 dark:text-amber-300">
                {{ dailyDoneCount }}/{{ dailyItems.length }}
              </span>
            </div>
            <p class="mt-1 font-mono text-[11px] text-slate-500 dark:text-slate-400">
              距重置 {{ dailyCountdown }}（每日 {{ store.todoOverview?.dailyResetTime ?? "23:00" }}）
            </p>
          </div>

          <div class="flex items-center gap-1.5">
            <button
              type="button"
              class="rounded-lg p-1.5 text-slate-500 transition hover:bg-slate-100 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-800"
              title="手动重置每日任务"
              @click="handleManualReset('DAILY')"
            >
              <RotateCcw class="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              class="btn-primary px-2.5 py-1.5 text-xs"
              @click="openCreate('DAILY')"
            >
              <Plus class="h-3.5 w-3.5" />
              <span>添加</span>
            </button>
          </div>
        </div>

        <!-- 进度条 -->
        <div class="mb-3 h-1.5 w-full overflow-hidden rounded-full bg-slate-200/80 dark:bg-slate-700/70">
          <div
            class="h-full rounded-full bg-gradient-to-r from-amber-400 to-orange-500 transition-all duration-300"
            :style="{ width: `${dailyPercent}%` }"
          />
        </div>

        <!-- 任务列表 -->
        <div class="flex-1 space-y-2 overflow-y-auto pr-1">
          <div
            v-if="dailyItems.length === 0"
            class="flex h-36 items-center justify-center text-xs text-slate-400"
          >
            暂无每日待办，点击右上角添加
          </div>

          <div
            v-for="(item, idx) in dailyItems"
            :key="item.id"
            class="group flex items-center justify-between gap-2 rounded-xl border px-3 py-2.5 transition"
            :class="
              item.isCompleted
                ? 'border-emerald-300/60 bg-emerald-50/55 dark:border-emerald-800/50 dark:bg-emerald-950/25'
                : 'border-slate-200/75 bg-white/75 hover:border-amber-400/70 dark:border-slate-700/60 dark:bg-slate-800/55'
            "
          >
            <button
              type="button"
              class="flex min-w-0 flex-1 items-start gap-2.5 text-left"
              @click="handleToggle(item)"
            >
              <span
                class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border-2 transition"
                :class="
                  item.isCompleted
                    ? 'border-emerald-500 bg-emerald-500 text-white'
                    : 'border-slate-300 dark:border-slate-600'
                "
              >
                <Check v-if="item.isCompleted" class="h-3 w-3 stroke-[3]" />
              </span>
              <span class="min-w-0 flex-1">
                <span
                  class="block truncate text-sm font-semibold transition"
                  :class="
                    item.isCompleted
                      ? 'text-slate-400 line-through dark:text-slate-500'
                      : 'text-slate-800 dark:text-slate-100'
                  "
                >
                  {{ item.title }}
                </span>
                <span
                  v-if="item.note"
                  class="mt-0.5 block truncate text-[11px] text-slate-500 dark:text-slate-400"
                >
                  {{ item.note }}
                </span>
              </span>
            </button>

            <div class="flex shrink-0 items-center gap-0.5 opacity-0 transition group-hover:opacity-100">
              <button
                type="button"
                class="rounded p-1 text-slate-400 hover:bg-slate-200/70 hover:text-slate-700 disabled:opacity-30 dark:hover:bg-slate-700"
                :disabled="idx === 0"
                title="上移"
                @click="moveItem(dailyItems, idx, -1)"
              >
                <ArrowUp class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="rounded p-1 text-slate-400 hover:bg-slate-200/70 hover:text-slate-700 disabled:opacity-30 dark:hover:bg-slate-700"
                :disabled="idx === dailyItems.length - 1"
                title="下移"
                @click="moveItem(dailyItems, idx, 1)"
              >
                <ArrowDown class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="rounded p-1 text-slate-400 hover:bg-slate-200/70 hover:text-crystal-600 dark:hover:bg-slate-700"
                title="编辑"
                @click="openEdit(item)"
              >
                <Pencil class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="rounded p-1 text-slate-400 hover:bg-rose-100 hover:text-rose-600 dark:hover:bg-rose-950/50"
                title="删除"
                @click="handleDelete(item)"
              >
                <Trash2 class="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        </div>
      </section>

      <!-- 右栏：每周任务 -->
      <section class="glass-card flex flex-col overflow-hidden p-4">
        <div class="mb-3 flex items-start justify-between gap-2">
          <div>
            <div class="flex items-center gap-2">
              <CalendarClock class="h-4 w-4 text-crystal-500" />
              <h2 class="text-sm font-bold text-slate-900 dark:text-slate-100">每周任务</h2>
              <span class="rounded-full bg-crystal-500/15 px-2 py-0.5 font-mono text-[11px] font-semibold text-crystal-700 dark:text-crystal-300">
                {{ weeklyDoneCount }}/{{ weeklyItems.length }}
              </span>
            </div>
            <p class="mt-1 font-mono text-[11px] text-slate-500 dark:text-slate-400">
              距重置 {{ weeklyCountdown }}（{{ weeklyResetDesc }}）
            </p>
          </div>

          <div class="flex items-center gap-1.5">
            <button
              type="button"
              class="rounded-lg p-1.5 text-slate-500 transition hover:bg-slate-100 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-800"
              title="手动重置每周任务"
              @click="handleManualReset('WEEKLY')"
            >
              <RotateCcw class="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              class="btn-primary px-2.5 py-1.5 text-xs"
              @click="openCreate('WEEKLY')"
            >
              <Plus class="h-3.5 w-3.5" />
              <span>添加</span>
            </button>
          </div>
        </div>

        <!-- 进度条 -->
        <div class="mb-3 h-1.5 w-full overflow-hidden rounded-full bg-slate-200/80 dark:bg-slate-700/70">
          <div
            class="h-full rounded-full bg-gradient-to-r from-crystal-500 to-indigo-500 transition-all duration-300"
            :style="{ width: `${weeklyPercent}%` }"
          />
        </div>

        <!-- 任务列表 -->
        <div class="flex-1 space-y-2 overflow-y-auto pr-1">
          <div
            v-if="weeklyItems.length === 0"
            class="flex h-36 items-center justify-center text-xs text-slate-400"
          >
            暂无每周待办，点击右上角添加
          </div>

          <div
            v-for="(item, idx) in weeklyItems"
            :key="item.id"
            class="group flex items-center justify-between gap-2 rounded-xl border px-3 py-2.5 transition"
            :class="
              item.isCompleted
                ? 'border-emerald-300/60 bg-emerald-50/55 dark:border-emerald-800/50 dark:bg-emerald-950/25'
                : 'border-slate-200/75 bg-white/75 hover:border-crystal-400/70 dark:border-slate-700/60 dark:bg-slate-800/55'
            "
          >
            <button
              type="button"
              class="flex min-w-0 flex-1 items-start gap-2.5 text-left"
              @click="handleToggle(item)"
            >
              <span
                class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border-2 transition"
                :class="
                  item.isCompleted
                    ? 'border-emerald-500 bg-emerald-500 text-white'
                    : 'border-slate-300 dark:border-slate-600'
                "
              >
                <Check v-if="item.isCompleted" class="h-3 w-3 stroke-[3]" />
              </span>
              <span class="min-w-0 flex-1">
                <span
                  class="block truncate text-sm font-semibold transition"
                  :class="
                    item.isCompleted
                      ? 'text-slate-400 line-through dark:text-slate-500'
                      : 'text-slate-800 dark:text-slate-100'
                  "
                >
                  {{ item.title }}
                </span>
                <span
                  v-if="item.note"
                  class="mt-0.5 block truncate text-[11px] text-slate-500 dark:text-slate-400"
                >
                  {{ item.note }}
                </span>
              </span>
            </button>

            <div class="flex shrink-0 items-center gap-0.5 opacity-0 transition group-hover:opacity-100">
              <button
                type="button"
                class="rounded p-1 text-slate-400 hover:bg-slate-200/70 hover:text-slate-700 disabled:opacity-30 dark:hover:bg-slate-700"
                :disabled="idx === 0"
                title="上移"
                @click="moveItem(weeklyItems, idx, -1)"
              >
                <ArrowUp class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="rounded p-1 text-slate-400 hover:bg-slate-200/70 hover:text-slate-700 disabled:opacity-30 dark:hover:bg-slate-700"
                :disabled="idx === weeklyItems.length - 1"
                title="下移"
                @click="moveItem(weeklyItems, idx, 1)"
              >
                <ArrowDown class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="rounded p-1 text-slate-400 hover:bg-slate-200/70 hover:text-crystal-600 dark:hover:bg-slate-700"
                title="编辑"
                @click="openEdit(item)"
              >
                <Pencil class="h-3.5 w-3.5" />
              </button>
              <button
                type="button"
                class="rounded p-1 text-slate-400 hover:bg-rose-100 hover:text-rose-600 dark:hover:bg-rose-950/50"
                title="删除"
                @click="handleDelete(item)"
              >
                <Trash2 class="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        </div>
      </section>
    </div>

    <TodoModal
      :open="modalOpen"
      :default-cycle="modalDefaultCycle"
      :editing-item="editingItem"
      @close="modalOpen = false"
    />
  </div>
</template>
