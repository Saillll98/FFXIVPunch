<script setup lang="ts">
import { ref } from "vue";
import { X, FileUp, AlertCircle } from "lucide-vue-next";
import type { ImportPreview } from "@/types";

defineProps<{
  open: boolean;
  fileName: string;
  preview: ImportPreview | null;
  importing: boolean;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "confirm", mode: "merge" | "overwrite"): void;
}>();

const importMode = ref<"merge" | "overwrite">("merge");
</script>

<template>
  <div
    v-if="open && preview"
    class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-4 backdrop-blur-sm"
    @click.self="emit('close')"
  >
    <div class="w-full max-w-md rounded-2xl border border-slate-200 bg-white p-5 shadow-2xl dark:border-slate-700 dark:bg-slate-900">
      <div class="mb-3 flex items-center justify-between">
        <div class="flex items-center gap-2">
          <FileUp class="h-5 w-5 text-crystal-500" />
          <h3 class="text-base font-bold">确认数据导入</h3>
        </div>
        <button
          type="button"
          class="rounded-lg p-1 text-slate-500 hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <p class="mb-3 truncate text-xs text-slate-500 dark:text-slate-400">
        文件：{{ fileName }}（{{ preview.format.toUpperCase() }}）
      </p>

      <div class="mb-4 grid grid-cols-2 gap-2.5 text-xs">
        <div class="rounded-xl bg-slate-100 p-3 dark:bg-slate-800">
          <div class="text-slate-500 dark:text-slate-400">可导入有效记录</div>
          <div class="mt-1 font-mono text-lg font-bold text-crystal-600 dark:text-crystal-400">
            {{ preview.validRows }}
          </div>
        </div>
        <div class="rounded-xl bg-slate-100 p-3 dark:bg-slate-800">
          <div class="text-slate-500 dark:text-slate-400">新增 / 重复</div>
          <div class="mt-1 font-mono text-lg font-bold">
            <span class="text-emerald-600 dark:text-emerald-400">{{ preview.newRows }}</span>
            <span class="mx-1 text-slate-400">/</span>
            <span class="text-amber-600 dark:text-amber-400">{{ preview.duplicateRows }}</span>
          </div>
        </div>
      </div>

      <div
        v-if="preview.invalidRows > 0"
        class="mb-4 rounded-xl border border-rose-200 bg-rose-50 p-3 text-xs text-rose-700 dark:border-rose-800 dark:bg-rose-950/40 dark:text-rose-300"
      >
        <div class="mb-1 flex items-center gap-1 font-semibold">
          <AlertCircle class="h-3.5 w-3.5" />
          <span>发现 {{ preview.invalidRows }} 条格式异常记录（将被跳过）</span>
        </div>
        <ul class="max-h-24 list-disc space-y-0.5 overflow-y-auto pl-4">
          <li v-for="(err, idx) in preview.errors" :key="idx">{{ err }}</li>
        </ul>
      </div>

      <div class="mb-5 space-y-2">
        <label
          class="flex cursor-pointer items-start gap-2.5 rounded-xl border p-3 text-xs transition"
          :class="
            importMode === 'merge'
              ? 'border-crystal-500 bg-crystal-50/70 dark:bg-crystal-950/30'
              : 'border-slate-200 dark:border-slate-700'
          "
        >
          <input v-model="importMode" type="radio" value="merge" class="mt-0.5 accent-crystal-600" />
          <div>
            <div class="font-semibold text-slate-800 dark:text-slate-100">合并导入（推荐）</div>
            <div class="text-slate-500 dark:text-slate-400">保留现有记录，仅追加不重复的新记录</div>
          </div>
        </label>

        <label
          class="flex cursor-pointer items-start gap-2.5 rounded-xl border p-3 text-xs transition"
          :class="
            importMode === 'overwrite'
              ? 'border-rose-500 bg-rose-50/70 dark:bg-rose-950/30'
              : 'border-slate-200 dark:border-slate-700'
          "
        >
          <input
            v-model="importMode"
            type="radio"
            value="overwrite"
            class="mt-0.5 accent-rose-600"
          />
          <div>
            <div class="font-semibold text-slate-800 dark:text-slate-100">覆盖导入</div>
            <div class="text-slate-500 dark:text-slate-400">
              先自动备份现有数据库，再用导入文件替换全部历史记录
            </div>
          </div>
        </label>
      </div>

      <div class="flex justify-end gap-2">
        <button type="button" class="btn-secondary" @click="emit('close')">取消</button>
        <button
          type="button"
          class="btn-primary"
          :disabled="importing || preview.validRows === 0"
          @click="emit('confirm', importMode)"
        >
          {{ importing ? "导入中..." : "开始导入" }}
        </button>
      </div>
    </div>
  </div>
</template>
