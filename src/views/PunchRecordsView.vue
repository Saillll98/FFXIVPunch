<script setup lang="ts">
import { computed, ref } from "vue";
import {
  Plus,
  Pencil,
  Trash2,
  SplitSquareHorizontal,
  Clock3,
  Inbox,
  Filter,
} from "lucide-vue-next";
import { useAppStore } from "@/stores/appStore";
import { api } from "@/api";
import type { SplitPunchRecord } from "@/types";
import SessionModal from "@/components/SessionModal.vue";
import {
  formatDurationShort,
  formatHms,
  formatWorkdayClock,
  formatWorkdayWithWeekday,
} from "@/utils/time";

const store = useAppStore();

const sourceFilter = ref<"ALL" | "AUTO" | "MANUAL" | "IMPORT">("ALL");
const modalOpen = ref(false);
const editingRecord = ref<SplitPunchRecord | null>(null);
const deletingId = ref<string | null>(null);

const filteredRecords = computed(() => {
  const list = store.monthOverview?.records ?? [];
  if (sourceFilter.value === "ALL") return list;
  return list.filter((r) => r.source === sourceFilter.value);
});

const groupedByWorkday = computed(() => {
  const groups = new Map<string, SplitPunchRecord[]>();
  for (const rec of filteredRecords.value) {
    const arr = groups.get(rec.workday) ?? [];
    arr.push(rec);
    groups.set(rec.workday, arr);
  }
  return Array.from(groups.entries()).map(([workday, items]) => ({
    workday,
    label: formatWorkdayWithWeekday(workday),
    items,
  }));
});

function openCreateModal() {
  editingRecord.value = null;
  modalOpen.value = true;
}

function openEditModal(rec: SplitPunchRecord) {
  editingRecord.value = rec;
  modalOpen.value = true;
}

async function handleDelete(rec: SplitPunchRecord) {
  const tip = rec.isSplit
    ? `该记录属于跨分界线连续会话，删除后将同时移除其另一半拆分片段，确定删除吗？`
    : `确定要删除这条打卡记录吗？`;
  if (!window.confirm(tip)) return;

  deletingId.value = rec.originalSessionId;
  try {
    await api.deleteSession(rec.originalSessionId);
    store.pushToast("打卡记录已删除", "success");
    await Promise.all([store.refreshMonth(), store.refreshLiveStatus()]);
  } catch (err) {
    store.pushToast(`删除失败：${String(err)}`, "error");
  } finally {
    deletingId.value = null;
  }
}

function sourceBadgeText(rec: SplitPunchRecord): string {
  if (rec.status === "RECOVERED") return "异常恢复";
  if (rec.source === "MANUAL") return "手动添加";
  if (rec.source === "IMPORT") return "外部导入";
  return "自动检测";
}

function sourceBadgeClass(rec: SplitPunchRecord): string {
  if (rec.status === "RECOVERED") {
    return "bg-amber-500/15 text-amber-700 dark:text-amber-300";
  }
  if (rec.source === "MANUAL") {
    return "bg-violet-500/15 text-violet-700 dark:text-violet-300";
  }
  if (rec.source === "IMPORT") {
    return "bg-teal-500/15 text-teal-700 dark:text-teal-300";
  }
  return "bg-crystal-500/15 text-crystal-700 dark:text-crystal-300";
}

function liveDurationText(rec: SplitPunchRecord): string {
  if (rec.endTime === null && rec.status === "RUNNING") {
    return formatHms(Math.max(0, store.nowTickMs - rec.startTime));
  }
  return formatDurationShort(rec.durationMs);
}
</script>

<template>
  <div class="flex h-full flex-col gap-4">
    <!-- 顶部操作栏 -->
    <div class="glass-card flex flex-wrap items-center justify-between gap-3 px-4 py-3">
      <div class="flex flex-wrap items-center gap-3">
        <div class="flex items-center gap-1.5 text-sm font-medium text-slate-600 dark:text-slate-300">
          <Filter class="h-4 w-4 text-crystal-500" />
          <span>共 {{ filteredRecords.length }} 条记录</span>
        </div>

        <div class="flex items-center gap-1 rounded-lg bg-slate-100/90 p-0.5 text-xs dark:bg-slate-800/80">
          <button
            v-for="opt in [
              { key: 'ALL', label: '全部' },
              { key: 'AUTO', label: '自动检测' },
              { key: 'MANUAL', label: '手动添加' },
              { key: 'IMPORT', label: '外部导入' },
            ]"
            :key="opt.key"
            type="button"
            class="rounded-md px-2.5 py-1 font-medium transition"
            :class="
              sourceFilter === opt.key
                ? 'bg-white text-crystal-600 shadow-sm dark:bg-slate-700 dark:text-crystal-300'
                : 'text-slate-600 hover:text-slate-900 dark:text-slate-400 dark:hover:text-slate-200'
            "
            @click="sourceFilter = opt.key as typeof sourceFilter"
          >
            {{ opt.label }}
          </button>
        </div>
      </div>

      <button type="button" class="btn-primary" @click="openCreateModal">
        <Plus class="h-4 w-4" />
        <span>手动添加时段</span>
      </button>
    </div>

    <!-- 打卡记录列表 -->
    <div class="flex-1 overflow-y-auto pr-1">
      <div
        v-if="groupedByWorkday.length === 0"
        class="glass-card flex h-64 flex-col items-center justify-center gap-3 text-slate-400 dark:text-slate-500"
      >
        <Inbox class="h-12 w-12 opacity-60" />
        <p class="text-sm">本月暂无打卡记录，开启 FF14 后将自动记录，或点击右上角手动添加</p>
      </div>

      <div v-else class="space-y-4 pb-4">
        <section
          v-for="group in groupedByWorkday"
          :key="group.workday"
          class="glass-card overflow-hidden"
        >
          <div class="flex items-center justify-between border-b border-slate-200/70 bg-slate-50/70 px-4 py-2 dark:border-slate-700/60 dark:bg-slate-800/50">
            <div class="flex items-center gap-2">
              <span class="text-sm font-bold text-slate-800 dark:text-slate-100">
                {{ group.label }}
              </span>
              <span
                v-if="group.workday === store.monthOverview?.currentWorkday"
                class="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[11px] font-semibold text-emerald-600 dark:text-emerald-400"
              >
                今日
              </span>
            </div>
            <span class="text-xs text-slate-500 dark:text-slate-400">
              {{ group.items.length }} 次打卡
            </span>
          </div>

          <div class="divide-y divide-slate-200/60 dark:divide-slate-700/50">
            <div
              v-for="rec in group.items"
              :key="rec.segmentId"
              class="group flex flex-wrap items-center justify-between gap-3 px-4 py-3 transition hover:bg-crystal-50/40 dark:hover:bg-slate-800/40"
            >
              <!-- 左侧时间段与标签 -->
              <div class="flex flex-wrap items-center gap-3">
                <div class="flex items-center gap-2 font-mono text-sm font-semibold text-slate-800 dark:text-slate-100">
                  <Clock3 class="h-4 w-4 text-crystal-500" />
                  <span>{{ formatWorkdayClock(rec.startTime, rec.workday, true) }}</span>
                  <span class="text-slate-400">→</span>
                  <span
                    v-if="rec.endTime === null && rec.status === 'RUNNING'"
                    class="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 font-sans text-xs font-semibold text-emerald-600 dark:text-emerald-400"
                  >
                    <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-500" />
                    进行中
                  </span>
                  <span v-else>{{ formatWorkdayClock(rec.endTime, rec.workday, true) }}</span>
                </div>

                <span
                  class="rounded-md px-2 py-0.5 text-[11px] font-medium"
                  :class="sourceBadgeClass(rec)"
                >
                  {{ sourceBadgeText(rec) }}
                </span>

                <span
                  v-if="rec.isSplit"
                  class="inline-flex items-center gap-1 rounded-md bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300"
                  :title="`跨分界线拆分 (${rec.splitPartIndex}/${rec.splitPartTotal})`"
                >
                  <SplitSquareHorizontal class="h-3 w-3" />
                  跨日拆分 {{ rec.splitPartIndex }}/{{ rec.splitPartTotal }}
                </span>

                <span
                  v-if="rec.note"
                  class="max-w-[260px] truncate text-xs text-slate-500 dark:text-slate-400"
                  :title="rec.note"
                >
                  {{ rec.note }}
                </span>
              </div>

              <!-- 右侧时长与操作 -->
              <div class="flex items-center gap-3">
                <span class="font-mono text-sm font-bold text-crystal-600 dark:text-crystal-400">
                  {{ liveDurationText(rec) }}
                </span>

                <div class="flex items-center gap-1 opacity-75 transition group-hover:opacity-100">
                  <button
                    type="button"
                    class="rounded-lg p-1.5 text-slate-500 transition hover:bg-slate-200/70 hover:text-crystal-600 dark:text-slate-400 dark:hover:bg-slate-700"
                    title="编辑记录"
                    @click="openEditModal(rec)"
                  >
                    <Pencil class="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    class="rounded-lg p-1.5 text-slate-500 transition hover:bg-rose-100 hover:text-rose-600 dark:text-slate-400 dark:hover:bg-rose-950/60 dark:hover:text-rose-400"
                    :disabled="deletingId === rec.originalSessionId"
                    title="删除记录"
                    @click="handleDelete(rec)"
                  >
                    <Trash2 class="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            </div>
          </div>
        </section>
      </div>
    </div>

    <SessionModal
      :open="modalOpen"
      :editing-record="editingRecord"
      @close="modalOpen = false"
    />
  </div>
</template>
