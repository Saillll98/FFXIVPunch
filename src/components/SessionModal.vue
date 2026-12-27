<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { X, AlertTriangle, SplitSquareHorizontal } from "lucide-vue-next";
import type { SplitPunchRecord } from "@/types";
import { useAppStore } from "@/stores/appStore";
import { api } from "@/api";
import DateTimePicker from "@/components/DateTimePicker.vue";
import { parseCutoffMinutes, workdayOfTimestamp } from "@/utils/calculator";
import {
  formatDateTime,
  formatDurationShort,
  fromDateTimeLocalValue,
  toDateTimeLocalValue,
} from "@/utils/time";

const props = defineProps<{
  open: boolean;
  editingRecord?: SplitPunchRecord | null;
  defaultWorkday?: string | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "saved"): void;
}>();

const store = useAppStore();

const startInput = ref("");
const endInput = ref("");
const noteInput = ref("");
const submitting = ref(false);
const errorMsg = ref("");

watch(
  () => [props.open, props.editingRecord, props.defaultWorkday] as const,
  ([isOpen, rec, defDay]) => {
    if (!isOpen) return;
    errorMsg.value = "";

    if (rec) {
      // 编辑时始终加载原始完整会话起止时间，避免破坏跨分界线记录另一半
      startInput.value = toDateTimeLocalValue(rec.originalStartTime);
      endInput.value = toDateTimeLocalValue(rec.originalEndTime ?? Date.now());
      noteInput.value = rec.note;
    } else if (defDay) {
      const [y, m, d] = defDay.split("-").map(Number);
      const start = new Date(y, m - 1, d, 20, 0, 0).getTime();
      const end = Math.min(Date.now(), new Date(y, m - 1, d, 22, 0, 0).getTime());
      startInput.value = toDateTimeLocalValue(Math.min(start, end - 30 * 60_000));
      endInput.value = toDateTimeLocalValue(end);
      noteInput.value = "";
    } else {
      const end = Date.now();
      const start = end - 2 * 3600 * 1000;
      startInput.value = toDateTimeLocalValue(start);
      endInput.value = toDateTimeLocalValue(end);
      noteInput.value = "";
    }
  },
  { immediate: true }
);

const parsedStart = computed(() =>
  startInput.value ? fromDateTimeLocalValue(startInput.value) : NaN
);
const parsedEnd = computed(() =>
  endInput.value ? fromDateTimeLocalValue(endInput.value) : NaN
);

const previewInfo = computed(() => {
  if (Number.isNaN(parsedStart.value) || Number.isNaN(parsedEnd.value)) {
    return null;
  }
  const diff = parsedEnd.value - parsedStart.value;
  if (diff <= 0) return null;

  const cutoffMin = parseCutoffMinutes(store.settings.data.dayCutoffTime);
  const startWd = workdayOfTimestamp(parsedStart.value, cutoffMin);
  const endWd = workdayOfTimestamp(parsedEnd.value - 1, cutoffMin);
  return {
    durationText: formatDurationShort(diff),
    startWd,
    endWd,
    crossesCutoff: startWd !== endWd,
  };
});

async function handleSubmit() {
  errorMsg.value = "";
  const s = parsedStart.value;
  const e = parsedEnd.value;

  if (Number.isNaN(s) || Number.isNaN(e)) {
    errorMsg.value = "请选择有效的开始和结束时间";
    return;
  }
  if (e <= s) {
    errorMsg.value = "结束时间必须晚于开始时间";
    return;
  }
  if (e > Date.now() + 60_000) {
    errorMsg.value = "结束时间不能晚于当前时间";
    return;
  }

  submitting.value = true;
  try {
    const result = props.editingRecord
      ? await api.updateSession(props.editingRecord.originalSessionId, s, e, noteInput.value)
      : await api.createManualSession(s, e, noteInput.value);

    if (result.hasOverlap) {
      store.pushToast(
        `保存成功（检测到与已有 ${result.overlapCount} 条记录存在时段重叠，统计工时已自动合并去重）`,
        "warning"
      );
    } else {
      store.pushToast(props.editingRecord ? "打卡记录已更新" : "手动打卡时段已添加", "success");
    }

    await Promise.all([store.refreshMonth(), store.refreshLiveStatus()]);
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
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/50 p-4 backdrop-blur-sm"
    @click.self="emit('close')"
  >
    <div class="w-full max-w-md rounded-2xl border border-slate-200 bg-white p-5 shadow-2xl dark:border-slate-700 dark:bg-slate-900">
      <div class="mb-4 flex items-center justify-between">
        <h3 class="text-base font-bold text-slate-900 dark:text-slate-100">
          {{ editingRecord ? "编辑打卡记录" : "手动添加打卡时段" }}
        </h3>
        <button
          type="button"
          class="rounded-lg p-1 text-slate-500 transition hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <!-- 跨日拆分提示 -->
      <div
        v-if="editingRecord?.isSplit"
        class="mb-4 flex items-start gap-2 rounded-xl border border-amber-300/70 bg-amber-50/90 p-3 text-xs text-amber-800 dark:border-amber-600/50 dark:bg-amber-950/40 dark:text-amber-200"
      >
        <SplitSquareHorizontal class="mt-0.5 h-4 w-4 shrink-0" />
        <div>
          <p class="font-semibold">当前记录源自跨分界线连续会话</p>
          <p class="mt-0.5 opacity-90">
            原始时段：{{ formatDateTime(editingRecord.originalStartTime) }} ~
            {{
              editingRecord.originalEndTime
                ? formatDateTime(editingRecord.originalEndTime)
                : "进行中"
            }}。修改后将按分界时间（{{ store.settings.data.dayCutoffTime }}）重新自动拆分。
          </p>
        </div>
      </div>

      <form class="space-y-4" @submit.prevent="handleSubmit">
        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            登录时间（开始）
          </label>
          <DateTimePicker v-model="startInput" />
        </div>

        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            登出时间（结束）
          </label>
          <DateTimePicker v-model="endInput" />
          <p class="mt-1 text-[11px] text-slate-400 dark:text-slate-500">
            提示：点时钟可展开 24 小时全量网格直接点选，或在时/分框上滚轮精确 ±1 步进
          </p>
        </div>

        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            备注（可选）
          </label>
          <input
            v-model="noteInput"
            type="text"
            maxlength="80"
            placeholder="例如：零式清CD、绝本开荒、金碟活动..."
            class="input-base"
          />
        </div>

        <!-- 实时预估 -->
        <div
          v-if="previewInfo"
          class="rounded-xl bg-slate-100/90 px-3.5 py-2.5 text-xs text-slate-600 dark:bg-slate-800/80 dark:text-slate-300"
        >
          <div class="flex items-center justify-between">
            <span>预计计入时长</span>
            <span class="font-mono text-sm font-bold text-crystal-600 dark:text-crystal-400">
              {{ previewInfo.durationText }}
            </span>
          </div>
          <p v-if="previewInfo.crossesCutoff" class="mt-1 text-amber-600 dark:text-amber-400">
            跨越了每日分界点（{{ store.settings.data.dayCutoffTime }}），展示时将自动拆分为
            {{ previewInfo.startWd }} 与 {{ previewInfo.endWd }} 两条记录。
          </p>
          <p v-else class="mt-1 text-slate-500 dark:text-slate-400">
            归属打卡日：{{ previewInfo.startWd }}
          </p>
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
