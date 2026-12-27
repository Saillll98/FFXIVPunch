<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { CalendarDays, ChevronLeft, ChevronRight, Clock3 } from "lucide-vue-next";
import { pad2 } from "@/utils/time";

const props = defineProps<{
  modelValue: string; // "YYYY-MM-DDTHH:mm"
}>();

const emit = defineEmits<{
  (e: "update:modelValue", value: string): void;
}>();

type PopoverKind = "none" | "date" | "time";

const triggerRef = ref<HTMLElement | null>(null);
const popoverRef = ref<HTMLElement | null>(null);
const activePopover = ref<PopoverKind>("none");
const popoverStyle = ref<Record<string, string>>({});

// 内部拆解状态
const year = ref(new Date().getFullYear());
const month = ref(new Date().getMonth() + 1);
const day = ref(new Date().getDate());
const hour = ref(20);
const minute = ref(0);

// 键盘编辑用文本缓冲
const hourText = ref("20");
const minuteText = ref("00");

// 日历面板当前浏览的年月
const viewYear = ref(year.value);
const viewMonth = ref(month.value);

function parseModelValue(val: string) {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})$/.exec((val || "").trim());
  if (!m) return;
  year.value = Number(m[1]);
  month.value = Number(m[2]);
  day.value = Number(m[3]);
  hour.value = Math.min(23, Math.max(0, Number(m[4])));
  minute.value = Math.min(59, Math.max(0, Number(m[5])));
  hourText.value = pad2(hour.value);
  minuteText.value = pad2(minute.value);
}

watch(
  () => props.modelValue,
  (val) => parseModelValue(val),
  { immediate: true }
);

function emitCurrent() {
  const formatted = `${year.value}-${pad2(month.value)}-${pad2(day.value)}T${pad2(
    hour.value
  )}:${pad2(minute.value)}`;
  hourText.value = pad2(hour.value);
  minuteText.value = pad2(minute.value);
  emit("update:modelValue", formatted);
}

const dateDisplay = computed(() => `${year.value}-${pad2(month.value)}-${pad2(day.value)}`);

const WEEK_HEADERS = ["一", "二", "三", "四", "五", "六", "日"];
const HOURS = Array.from({ length: 24 }, (_, i) => i);
const MINUTE_STEPS = [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55];

const calendarDays = computed(() => {
  const first = new Date(viewYear.value, viewMonth.value - 1, 1);
  const leading = (first.getDay() + 6) % 7;
  const totalDays = new Date(viewYear.value, viewMonth.value, 0).getDate();
  const cells: Array<{ empty: boolean; day?: number }> = [];
  for (let i = 0; i < leading; i++) cells.push({ empty: true });
  for (let d = 1; d <= totalDays; d++) cells.push({ empty: false, day: d });
  return cells;
});

async function positionPopover(kind: PopoverKind) {
  await nextTick();
  const trigger = triggerRef.value;
  if (!trigger) return;
  const rect = trigger.getBoundingClientRect();
  const estHeight = kind === "time" ? 340 : 300;
  const estWidth = kind === "time" ? 316 : 272;

  const spaceBelow = window.innerHeight - rect.bottom;
  const openUpward = spaceBelow < estHeight && rect.top > spaceBelow;

  const top = openUpward
    ? Math.max(12, rect.top - estHeight - 6)
    : Math.min(window.innerHeight - estHeight - 12, rect.bottom + 6);
  const left =
    kind === "time"
      ? Math.max(12, Math.min(window.innerWidth - estWidth - 12, rect.right - estWidth))
      : Math.max(12, Math.min(window.innerWidth - estWidth - 12, rect.left));

  popoverStyle.value = {
    top: `${Math.round(top)}px`,
    left: `${Math.round(left)}px`,
    width: `${estWidth}px`,
  };
}

function togglePopover(kind: PopoverKind) {
  if (activePopover.value === kind) {
    activePopover.value = "none";
    return;
  }
  if (kind === "date") {
    viewYear.value = year.value;
    viewMonth.value = month.value;
  }
  activePopover.value = kind;
  void positionPopover(kind);
}

function shiftViewMonth(delta: number) {
  const d = new Date(viewYear.value, viewMonth.value - 1 + delta, 1);
  viewYear.value = d.getFullYear();
  viewMonth.value = d.getMonth() + 1;
}

function pickDate(d: number) {
  year.value = viewYear.value;
  month.value = viewMonth.value;
  day.value = d;
  emitCurrent();
  activePopover.value = "none";
}

function setQuickDate(offsetDays: number) {
  const d = new Date();
  d.setDate(d.getDate() + offsetDays);
  year.value = d.getFullYear();
  month.value = d.getMonth() + 1;
  day.value = d.getDate();
  viewYear.value = year.value;
  viewMonth.value = month.value;
  emitCurrent();
  activePopover.value = "none";
}

function setNow() {
  const d = new Date();
  year.value = d.getFullYear();
  month.value = d.getMonth() + 1;
  day.value = d.getDate();
  hour.value = d.getHours();
  minute.value = d.getMinutes();
  emitCurrent();
}

function pickHour(h: number) {
  hour.value = h;
  emitCurrent();
}

function pickMinute(m: number) {
  minute.value = m;
  emitCurrent();
}

function stepHour(delta: number) {
  hour.value = (hour.value + delta + 24) % 24;
  emitCurrent();
}

function stepMinute(delta: number) {
  const total = hour.value * 60 + minute.value + delta;
  const wrapped = ((total % 1440) + 1440) % 1440;
  hour.value = Math.floor(wrapped / 60);
  minute.value = wrapped % 60;
  emitCurrent();
}

function onHourWheel(e: WheelEvent) {
  e.preventDefault();
  // 向上滚 -1（或更直觉：上滚减小/增大？时钟从 13 上滚希望回到 12、11 -> deltaY < 0 时 -1！）
  stepHour(e.deltaY < 0 ? -1 : 1);
}

function onMinuteWheel(e: WheelEvent) {
  e.preventDefault();
  const step = e.shiftKey ? 5 : 1;
  stepMinute(e.deltaY < 0 ? -step : step);
}

function commitHourInput() {
  const num = Number(hourText.value.replace(/\D/g, ""));
  if (!Number.isNaN(num)) {
    hour.value = Math.min(23, Math.max(0, num));
  }
  emitCurrent();
}

function commitMinuteInput() {
  const num = Number(minuteText.value.replace(/\D/g, ""));
  if (!Number.isNaN(num)) {
    minute.value = Math.min(59, Math.max(0, num));
  }
  emitCurrent();
}

function onHourKeydown(e: KeyboardEvent) {
  if (e.key === "ArrowUp") {
    e.preventDefault();
    stepHour(-1);
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    stepHour(1);
  } else if (e.key === "Enter") {
    commitHourInput();
  }
}

function onMinuteKeydown(e: KeyboardEvent) {
  if (e.key === "ArrowUp") {
    e.preventDefault();
    stepMinute(-1);
  } else if (e.key === "ArrowDown") {
    e.preventDefault();
    stepMinute(1);
  } else if (e.key === "Enter") {
    commitMinuteInput();
  }
}

function onGlobalMouseDown(e: MouseEvent) {
  if (activePopover.value === "none") return;
  const target = e.target as Node | null;
  if (
    target &&
    (triggerRef.value?.contains(target) || popoverRef.value?.contains(target))
  ) {
    return;
  }
  activePopover.value = "none";
}

function onGlobalKeydown(e: KeyboardEvent) {
  if (e.key === "Escape" && activePopover.value !== "none") {
    activePopover.value = "none";
  }
}

onMounted(() => {
  window.addEventListener("mousedown", onGlobalMouseDown);
  window.addEventListener("keydown", onGlobalKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("mousedown", onGlobalMouseDown);
  window.removeEventListener("keydown", onGlobalKeydown);
});
</script>

<template>
  <div
    ref="triggerRef"
    class="flex items-center justify-between gap-2 rounded-lg border border-slate-300/90 bg-white/95 px-2.5 py-1.5 text-sm text-slate-800 transition focus-within:border-crystal-500 focus-within:ring-2 focus-within:ring-crystal-500/20 dark:border-slate-700 dark:bg-slate-800/95 dark:text-slate-100"
  >
    <!-- 左侧日期按钮 -->
    <button
      type="button"
      class="flex items-center gap-1.5 rounded-md px-2 py-1 font-mono text-sm font-medium transition hover:bg-slate-100 dark:hover:bg-slate-700/80"
      :class="activePopover === 'date' ? 'bg-crystal-50 text-crystal-700 dark:bg-crystal-950/60 dark:text-crystal-300' : ''"
      title="点击选择日期"
      @click="togglePopover('date')"
    >
      <CalendarDays class="h-4 w-4 text-crystal-500" />
      <span>{{ dateDisplay }}</span>
    </button>

    <span class="h-4 w-px bg-slate-200 dark:bg-slate-700" />

    <!-- 右侧时:分直接输入 + 滚轮 ±1 + 面板触发 -->
    <div class="flex items-center gap-1">
      <input
        v-model="hourText"
        type="text"
        inputmode="numeric"
        maxlength="2"
        class="w-9 rounded-md bg-slate-100/90 py-1 text-center font-mono text-sm font-semibold outline-none transition hover:bg-crystal-50 focus:bg-crystal-50 focus:ring-1 focus:ring-crystal-500 dark:bg-slate-700/80 dark:hover:bg-slate-700 dark:focus:bg-slate-700"
        title="直接输入小时，或滚轮精确 ±1 小时"
        @focus="($event.target as HTMLInputElement).select()"
        @blur="commitHourInput"
        @keydown="onHourKeydown"
        @wheel="onHourWheel"
      />
      <span class="font-mono text-sm font-bold text-slate-400">:</span>
      <input
        v-model="minuteText"
        type="text"
        inputmode="numeric"
        maxlength="2"
        class="w-9 rounded-md bg-slate-100/90 py-1 text-center font-mono text-sm font-semibold outline-none transition hover:bg-crystal-50 focus:bg-crystal-50 focus:ring-1 focus:ring-crystal-500 dark:bg-slate-700/80 dark:hover:bg-slate-700 dark:focus:bg-slate-700"
        title="直接输入分钟，滚轮精确 ±1 分钟（按住 Shift ±5 分钟）"
        @focus="($event.target as HTMLInputElement).select()"
        @blur="commitMinuteInput"
        @keydown="onMinuteKeydown"
        @wheel="onMinuteWheel"
      />

      <button
        type="button"
        class="ml-0.5 rounded-md p-1.5 text-slate-500 transition hover:bg-slate-100 hover:text-crystal-600 dark:text-slate-400 dark:hover:bg-slate-700 dark:hover:text-crystal-300"
        :class="activePopover === 'time' ? 'bg-crystal-50 text-crystal-600 dark:bg-crystal-950/60 dark:text-crystal-300' : ''"
        title="展开 24 小时快捷面板"
        @click="togglePopover('time')"
      >
        <Clock3 class="h-4 w-4" />
      </button>
    </div>

    <!-- 浮层面板（Teleport 防止被弹窗或滚动容器裁剪） -->
    <Teleport to="body">
      <div
        v-if="activePopover !== 'none'"
        ref="popoverRef"
        class="fixed z-[80] rounded-2xl border border-slate-200/90 bg-white p-3.5 shadow-2xl dark:border-slate-700 dark:bg-slate-900"
        :style="popoverStyle"
      >
        <!-- 日期选择面板 -->
        <template v-if="activePopover === 'date'">
          <div class="mb-2.5 flex items-center justify-between">
            <button
              type="button"
              class="rounded-lg p-1 text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
              @click="shiftViewMonth(-1)"
            >
              <ChevronLeft class="h-4 w-4" />
            </button>
            <span class="text-sm font-bold text-slate-800 dark:text-slate-100">
              {{ viewYear }}年 {{ pad2(viewMonth) }}月
            </span>
            <button
              type="button"
              class="rounded-lg p-1 text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
              @click="shiftViewMonth(1)"
            >
              <ChevronRight class="h-4 w-4" />
            </button>
          </div>

          <div class="mb-1.5 grid grid-cols-7 text-center text-[11px] font-semibold text-slate-400">
            <span v-for="w in WEEK_HEADERS" :key="w" class="py-1">{{ w }}</span>
          </div>

          <div class="grid grid-cols-7 gap-1">
            <template v-for="(cell, idx) in calendarDays" :key="idx">
              <div v-if="cell.empty" />
              <button
                v-else
                type="button"
                class="rounded-lg py-1.5 font-mono text-xs font-medium transition"
                :class="
                  viewYear === year && viewMonth === month && cell.day === day
                    ? 'bg-crystal-600 font-bold text-white shadow-sm'
                    : 'text-slate-700 hover:bg-slate-100 dark:text-slate-200 dark:hover:bg-slate-800'
                "
                @click="pickDate(cell.day!)"
              >
                {{ cell.day }}
              </button>
            </template>
          </div>

          <div class="mt-3 flex items-center justify-between border-t border-slate-200/70 pt-2.5 text-xs dark:border-slate-700/70">
            <div class="flex gap-1.5">
              <button
                type="button"
                class="rounded-md bg-slate-100 px-2.5 py-1 font-medium text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                @click="setQuickDate(-1)"
              >
                昨天
              </button>
              <button
                type="button"
                class="rounded-md bg-crystal-500/15 px-2.5 py-1 font-medium text-crystal-700 hover:bg-crystal-500/25 dark:text-crystal-300"
                @click="setQuickDate(0)"
              >
                今天
              </button>
            </div>
            <button
              type="button"
              class="text-slate-400 hover:text-slate-600 dark:hover:text-slate-200"
              @click="activePopover = 'none'"
            >
              关闭
            </button>
          </div>
        </template>

        <!-- 时间选择面板（全量 24 小时网格 + 5 分钟快捷网格 + ±1 精细微调） -->
        <template v-else-if="activePopover === 'time'">
          <div class="mb-2.5 flex items-center justify-between">
            <span class="text-xs font-bold text-slate-700 dark:text-slate-200">
              选择小时（00–23）
            </span>
            <button
              type="button"
              class="rounded-md bg-crystal-500/15 px-2 py-0.5 text-[11px] font-semibold text-crystal-700 transition hover:bg-crystal-500/25 dark:text-crystal-300"
              @click="setNow"
            >
              设为此刻
            </button>
          </div>

          <div class="grid grid-cols-6 gap-1">
            <button
              v-for="h in HOURS"
              :key="h"
              type="button"
              class="rounded-lg py-1.5 font-mono text-xs font-semibold transition"
              :class="
                hour === h
                  ? 'bg-crystal-600 text-white shadow-sm'
                  : 'bg-slate-100/80 text-slate-700 hover:bg-crystal-100 hover:text-crystal-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700'
              "
              @click="pickHour(h)"
            >
              {{ pad2(h) }}
            </button>
          </div>

          <div class="mb-2 mt-3 flex items-center justify-between">
            <span class="text-xs font-bold text-slate-700 dark:text-slate-200">
              选择分钟
            </span>
            <span class="font-mono text-xs font-bold text-crystal-600 dark:text-crystal-400">
              {{ pad2(hour) }}:{{ pad2(minute) }}
            </span>
          </div>

          <div class="grid grid-cols-6 gap-1">
            <button
              v-for="m in MINUTE_STEPS"
              :key="m"
              type="button"
              class="rounded-lg py-1.5 font-mono text-xs font-semibold transition"
              :class="
                minute === m
                  ? 'bg-crystal-600 text-white shadow-sm'
                  : 'bg-slate-100/80 text-slate-700 hover:bg-crystal-100 hover:text-crystal-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700'
              "
              @click="pickMinute(m)"
            >
              {{ pad2(m) }}
            </button>
          </div>

          <!-- 分钟 ±1 / ±5 精细微调栏 -->
          <div class="mt-3 flex items-center justify-between gap-1.5 border-t border-slate-200/70 pt-2.5 dark:border-slate-700/70">
            <div class="flex items-center gap-1">
              <button
                type="button"
                class="rounded-md bg-slate-100 px-2 py-1 font-mono text-[11px] font-semibold text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                @click="stepMinute(-5)"
              >
                -5m
              </button>
              <button
                type="button"
                class="rounded-md bg-slate-100 px-2 py-1 font-mono text-[11px] font-semibold text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                @click="stepMinute(-1)"
              >
                -1m
              </button>
              <button
                type="button"
                class="rounded-md bg-slate-100 px-2 py-1 font-mono text-[11px] font-semibold text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                @click="stepMinute(1)"
              >
                +1m
              </button>
              <button
                type="button"
                class="rounded-md bg-slate-100 px-2 py-1 font-mono text-[11px] font-semibold text-slate-600 hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-300 dark:hover:bg-slate-700"
                @click="stepMinute(5)"
              >
                +5m
              </button>
            </div>

            <button
              type="button"
              class="rounded-lg bg-crystal-600 px-3 py-1 text-xs font-semibold text-white hover:bg-crystal-700"
              @click="activePopover = 'none'"
            >
              完成
            </button>
          </div>
        </template>
      </div>
    </Teleport>
  </div>
</template>
