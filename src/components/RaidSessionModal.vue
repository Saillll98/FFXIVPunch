<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { X, AlertTriangle, Clock, Zap } from "lucide-vue-next";
import type { RaidDutyOverviewItem, RaidEntryMode, RaidSession } from "@/types";
import { api } from "@/api";
import { useAppStore } from "@/stores/appStore";
import DateTimePicker from "@/components/DateTimePicker.vue";
import { parseCutoffMinutes, workdayOfTimestamp } from "@/utils/calculator";
import {
  formatDurationShort,
  formatWorkdayKey,
  fromDateTimeLocalValue,
  pad2,
  toDateTimeLocalValue,
} from "@/utils/time";

const props = defineProps<{
  open: boolean;
  duties: RaidDutyOverviewItem[];
  defaultDutyId: string | null;
  editingSession?: RaidSession | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "saved"): void;
}>();

const store = useAppStore();

const dutyIdInput = ref("");
const entryMode = ref<RaidEntryMode>("RANGE");
const startInput = ref("");
const endInput = ref("");
const workdayInput = ref("");
const hoursInput = ref<number>(2);
const minutesInput = ref<number>(0);
const noteInput = ref("");
const submitting = ref(false);
const errorMsg = ref("");

const quickPresets = [
  { label: "1h", hours: 1, minutes: 0 },
  { label: "1CD (2h)", hours: 2, minutes: 0 },
  { label: "1.5CD (3h)", hours: 3, minutes: 0 },
  { label: "2CD (4h)", hours: 4, minutes: 0 },
];

function applyDefaultRangeForDuty(dutyId: string) {
  const today = new Date();
  const y = today.getFullYear();
  const m = today.getMonth();
  const d = today.getDate();

  const item = props.duties.find((x) => x.duty.id === dutyId);
  if (item?.lastRangeStartTime && item.lastRangeEndTime) {
    const prevS = new Date(item.lastRangeStartTime);
    const prevDuration = Math.max(30 * 60_000, item.lastRangeEndTime - item.lastRangeStartTime);
    const nextStart = new Date(y, m, d, prevS.getHours(), prevS.getMinutes(), 0).getTime();
    startInput.value = toDateTimeLocalValue(nextStart);
    endInput.value = toDateTimeLocalValue(nextStart + prevDuration);
  } else {
    const nextStart = new Date(y, m, d, 20, 30, 0).getTime();
    const nextEnd = new Date(y, m, d, 22, 30, 0).getTime();
    startInput.value = toDateTimeLocalValue(nextStart);
    endInput.value = toDateTimeLocalValue(nextEnd);
  }
}

watch(
  () => [props.open, props.editingSession, props.defaultDutyId] as const,
  ([isOpen, rec, defDuty]) => {
    if (!isOpen) return;
    errorMsg.value = "";

    const todayStr = store.liveStatus.currentWorkday || formatWorkdayKey(new Date());

    if (rec) {
      dutyIdInput.value = rec.dutyId;
      entryMode.value = rec.entryMode;
      workdayInput.value = rec.workday;
      noteInput.value = rec.note;

      if (rec.entryMode === "RANGE" && rec.startTime !== null && rec.endTime !== null) {
        startInput.value = toDateTimeLocalValue(rec.startTime);
        endInput.value = toDateTimeLocalValue(rec.endTime);
      } else {
        applyDefaultRangeForDuty(rec.dutyId);
      }

      const totalMin = Math.max(1, Math.round(rec.durationMs / 60_000));
      hoursInput.value = Math.floor(totalMin / 60);
      minutesInput.value = totalMin % 60;
    } else {
      const targetDuty = defDuty || props.duties[0]?.duty.id || "";
      dutyIdInput.value = targetDuty;
      entryMode.value = "RANGE";
      workdayInput.value = todayStr;
      hoursInput.value = 2;
      minutesInput.value = 0;
      noteInput.value = "";
      applyDefaultRangeForDuty(targetDuty);
    }
  },
  { immediate: true }
);

watch(dutyIdInput, (nextId) => {
  if (!props.editingSession && props.open && nextId) {
    applyDefaultRangeForDuty(nextId);
  }
});

const rangePreview = computed(() => {
  if (entryMode.value !== "RANGE") return null;
  const s = fromDateTimeLocalValue(startInput.value);
  const e = fromDateTimeLocalValue(endInput.value);
  if (Number.isNaN(s) || Number.isNaN(e) || e <= s) return null;
  const cutoffMin = parseCutoffMinutes(store.settings.data.dayCutoffTime);
  const wd = workdayOfTimestamp(s, cutoffMin);
  return {
    durationMs: e - s,
    durationText: formatDurationShort(e - s),
    workday: wd,
  };
});

const durationPreviewMs = computed(() => {
  const h = Math.max(0, Number(hoursInput.value) || 0);
  const m = Math.max(0, Number(minutesInput.value) || 0);
  return Math.round((h * 60 + m) * 60_000);
});

function selectPreset(hours: number, minutes: number) {
  hoursInput.value = hours;
  minutesInput.value = minutes;
}

function setDateToYesterday() {
  const d = new Date();
  d.setDate(d.getDate() - 1);
  workdayInput.value = `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

async function handleSubmit() {
  errorMsg.value = "";
  if (!dutyIdInput.value) {
    errorMsg.value = "请先选择一个副本";
    return;
  }

  let payload: {
    dutyId: string;
    entryMode: RaidEntryMode;
    workday: string;
    startTime: number | null;
    endTime: number | null;
    durationMs: number;
    note: string;
  };

  if (entryMode.value === "RANGE") {
    const s = fromDateTimeLocalValue(startInput.value);
    const e = fromDateTimeLocalValue(endInput.value);
    if (Number.isNaN(s) || Number.isNaN(e)) {
      errorMsg.value = "请选择有效的开始和结束时间";
      return;
    }
    if (e <= s) {
      errorMsg.value = "结束时间必须晚于开始时间";
      return;
    }
    if (e - s > 24 * 3600_000) {
      errorMsg.value = "单次打本时长不能超过 24 小时";
      return;
    }
    const cutoffMin = parseCutoffMinutes(store.settings.data.dayCutoffTime);
    payload = {
      dutyId: dutyIdInput.value,
      entryMode: "RANGE",
      workday: workdayOfTimestamp(s, cutoffMin),
      startTime: s,
      endTime: e,
      durationMs: e - s,
      note: noteInput.value,
    };
  } else {
    if (!workdayInput.value) {
      errorMsg.value = "请选择打本日期";
      return;
    }
    if (durationPreviewMs.value <= 0) {
      errorMsg.value = "打本时长必须大于 0";
      return;
    }
    if (durationPreviewMs.value > 24 * 3600_000) {
      errorMsg.value = "单次打本时长不能超过 24 小时";
      return;
    }
    payload = {
      dutyId: dutyIdInput.value,
      entryMode: "DURATION",
      workday: workdayInput.value,
      startTime: null,
      endTime: null,
      durationMs: durationPreviewMs.value,
      note: noteInput.value,
    };
  }

  submitting.value = true;
  try {
    if (props.editingSession) {
      await api.updateRaidSession({
        id: props.editingSession.id,
        ...payload,
      });
      store.pushToast("开荒记录已更新", "success");
    } else {
      await api.createRaidSession(payload);
      store.pushToast("已记录本次固定队打本时间", "success");
    }
    await Promise.all([store.refreshRaidOverview(), store.refreshMonth()]);
    emit("saved");
    emit("close");
  } catch (err) {
    errorMsg.value = String(err);
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/55 p-4 backdrop-blur-sm"
    @click.self="emit('close')"
  >
    <div class="w-full max-w-md rounded-2xl border border-slate-200 bg-white p-5 shadow-2xl dark:border-slate-700 dark:bg-slate-900">
      <div class="mb-4 flex items-center justify-between">
        <h3 class="text-base font-bold text-slate-900 dark:text-slate-100">
          {{ editingSession ? "编辑开荒记录" : "记录本次固定队打本" }}
        </h3>
        <button
          type="button"
          class="rounded-lg p-1 text-slate-500 transition hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <!-- 双模式切换 -->
      <div class="mb-4 grid grid-cols-2 gap-1.5 rounded-xl bg-slate-100 p-1 dark:bg-slate-800">
        <button
          type="button"
          class="flex items-center justify-center gap-1.5 rounded-lg py-2 text-xs font-semibold transition"
          :class="
            entryMode === 'RANGE'
              ? 'bg-white text-crystal-600 shadow-sm dark:bg-slate-700 dark:text-crystal-300'
              : 'text-slate-600 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-200'
          "
          @click="entryMode = 'RANGE'"
        >
          <Clock class="h-3.5 w-3.5" />
          <span>起止时间录入</span>
        </button>
        <button
          type="button"
          class="flex items-center justify-center gap-1.5 rounded-lg py-2 text-xs font-semibold transition"
          :class="
            entryMode === 'DURATION'
              ? 'bg-white text-violet-600 shadow-sm dark:bg-slate-700 dark:text-violet-300'
              : 'text-slate-600 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-200'
          "
          @click="entryMode = 'DURATION'"
        >
          <Zap class="h-3.5 w-3.5" />
          <span>按时长快捷录入</span>
        </button>
      </div>

      <form class="space-y-4" @submit.prevent="handleSubmit">
        <!-- 所属副本 -->
        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            所属副本
          </label>
          <select v-model="dutyIdInput" required class="input-base">
            <option v-for="item in duties" :key="item.duty.id" :value="item.duty.id">
              {{ item.duty.name }}
            </option>
          </select>
        </div>

        <!-- 模式一：起止时间 -->
        <template v-if="entryMode === 'RANGE'">
          <div>
            <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
              上班时间（开始）
            </label>
            <DateTimePicker v-model="startInput" />
          </div>

          <div>
            <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
              下班时间（结束）
            </label>
            <DateTimePicker v-model="endInput" />
            <p class="mt-1 text-[11px] text-slate-400 dark:text-slate-500">
              提示：点时钟可展开 24 小时全量网格直接点选，或在时/分框上滚轮精确 ±1 步进
            </p>
          </div>

          <div
            v-if="rangePreview"
            class="flex items-center justify-between rounded-xl bg-slate-100/90 px-3.5 py-2.5 text-xs dark:bg-slate-800/80"
          >
            <span class="text-slate-500 dark:text-slate-400">
              归属打卡日：{{ rangePreview.workday }}
            </span>
            <span class="font-mono text-sm font-bold text-crystal-600 dark:text-crystal-400">
              {{ rangePreview.durationText }}
            </span>
          </div>
        </template>

        <!-- 模式二：按时长快捷录入 -->
        <template v-else>
          <div>
            <div class="mb-1.5 flex items-center justify-between">
              <label class="text-xs font-medium text-slate-600 dark:text-slate-300">
                打本日期
              </label>
              <button
                type="button"
                class="text-[11px] font-medium text-crystal-600 hover:underline dark:text-crystal-400"
                @click="setDateToYesterday"
              >
                设为昨天
              </button>
            </div>
            <input v-model="workdayInput" type="date" required class="input-base font-mono" />
          </div>

          <div>
            <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
              快捷时长（1CD = 2 小时）
            </label>
            <div class="mb-2.5 grid grid-cols-4 gap-1.5">
              <button
                v-for="p in quickPresets"
                :key="p.label"
                type="button"
                class="rounded-lg border px-2 py-1.5 text-xs font-semibold transition"
                :class="
                  hoursInput === p.hours && minutesInput === p.minutes
                    ? 'border-violet-500 bg-violet-50 text-violet-700 dark:bg-violet-950/50 dark:text-violet-300'
                    : 'border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800'
                "
                @click="selectPreset(p.hours, p.minutes)"
              >
                {{ p.label }}
              </button>
            </div>

            <div class="grid grid-cols-2 gap-3">
              <div class="flex items-center gap-2">
                <input
                  v-model.number="hoursInput"
                  type="number"
                  min="0"
                  max="24"
                  class="input-base font-mono"
                />
                <span class="shrink-0 text-xs text-slate-500 dark:text-slate-400">小时</span>
              </div>
              <div class="flex items-center gap-2">
                <input
                  v-model.number="minutesInput"
                  type="number"
                  min="0"
                  max="59"
                  step="5"
                  class="input-base font-mono"
                />
                <span class="shrink-0 text-xs text-slate-500 dark:text-slate-400">分钟</span>
              </div>
            </div>
          </div>
        </template>

        <!-- 进度备注 -->
        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            进度备注（可选）
          </label>
          <input
            v-model="noteInput"
            type="text"
            maxlength="120"
            placeholder="例如：P3 稳定见 P4、狂暴 1.2%、首周过本！"
            class="input-base"
          />
        </div>

        <div
          v-if="errorMsg"
          class="flex items-center gap-1.5 rounded-lg bg-rose-50 px-3 py-2 text-xs text-rose-600 dark:bg-rose-950/50 dark:text-rose-300"
        >
          <AlertTriangle class="h-4 w-4 shrink-0" />
          <span>{{ errorMsg }}</span>
        </div>

        <div class="flex justify-end gap-2 pt-2">
          <button type="button" class="btn-secondary" @click="emit('close')">取消</button>
          <button type="submit" class="btn-primary" :disabled="submitting">
            {{ submitting ? "保存中..." : "确认保存" }}
          </button>
        </div>
      </form>
    </div>
  </div>
</template>
