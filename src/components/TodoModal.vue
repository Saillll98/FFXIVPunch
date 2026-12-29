<script setup lang="ts">
import { ref, watch } from "vue";
import { X, AlertTriangle, ListChecks } from "lucide-vue-next";
import type { TodoCycleType, TodoItemView } from "@/types";
import { api } from "@/api";
import { useAppStore } from "@/stores/appStore";

const props = defineProps<{
  open: boolean;
  defaultCycle: TodoCycleType;
  editingItem?: TodoItemView | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "saved"): void;
}>();

const store = useAppStore();

const titleInput = ref("");
const cycleInput = ref<TodoCycleType>("DAILY");
const noteInput = ref("");
const submitting = ref(false);
const errorMsg = ref("");

watch(
  () => [props.open, props.editingItem, props.defaultCycle] as const,
  ([isOpen, item, defCycle]) => {
    if (!isOpen) return;
    errorMsg.value = "";
    if (item) {
      titleInput.value = item.title;
      cycleInput.value = item.cycleType;
      noteInput.value = item.note;
    } else {
      titleInput.value = "";
      cycleInput.value = defCycle;
      noteInput.value = "";
    }
  },
  { immediate: true }
);

async function handleSubmit() {
  errorMsg.value = "";
  const trimmed = titleInput.value.trim();
  if (!trimmed) {
    errorMsg.value = "请输入待办标题";
    return;
  }

  submitting.value = true;
  try {
    if (props.editingItem) {
      await api.updateTodoItem(props.editingItem.id, trimmed, cycleInput.value, noteInput.value);
      store.pushToast("待办项已更新", "success");
    } else {
      await api.createTodoItem(trimmed, cycleInput.value, noteInput.value);
      store.pushToast("已添加新的待办项", "success");
    }
    await store.refreshTodoOverview();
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
        <div class="flex items-center gap-2">
          <ListChecks class="h-4 w-4 text-crystal-500" />
          <h3 class="text-base font-bold text-slate-900 dark:text-slate-100">
            {{ editingItem ? "编辑待办项" : "新增上班待办项" }}
          </h3>
        </div>
        <button
          type="button"
          class="rounded-lg p-1 text-slate-500 transition hover:bg-slate-100 dark:hover:bg-slate-800"
          @click="emit('close')"
        >
          <X class="h-4 w-4" />
        </button>
      </div>

      <form class="space-y-4" @submit.prevent="handleSubmit">
        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            待办标题
          </label>
          <input
            v-model="titleInput"
            type="text"
            maxlength="60"
            required
            placeholder="例如：每日随机任务、神典石周上限 (450)..."
            class="input-base"
          />
        </div>

        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            重置周期
          </label>
          <div class="grid grid-cols-2 gap-2">
            <button
              type="button"
              class="rounded-xl border px-3 py-2 text-xs font-semibold transition"
              :class="
                cycleInput === 'DAILY'
                  ? 'border-amber-500 bg-amber-50/80 text-amber-700 dark:bg-amber-950/40 dark:text-amber-300'
                  : 'border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800'
              "
              @click="cycleInput = 'DAILY'"
            >
              每日任务（自动日重置）
            </button>
            <button
              type="button"
              class="rounded-xl border px-3 py-2 text-xs font-semibold transition"
              :class="
                cycleInput === 'WEEKLY'
                  ? 'border-crystal-500 bg-crystal-50/80 text-crystal-700 dark:bg-crystal-950/50 dark:text-crystal-300'
                  : 'border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800'
              "
              @click="cycleInput = 'WEEKLY'"
            >
              每周任务（自动周重置）
            </button>
          </div>
        </div>

        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            补充说明（可选）
          </label>
          <input
            v-model="noteInput"
            type="text"
            maxlength="120"
            placeholder="例如：金碟游乐场每日 3 次、周五 16:00 开启..."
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
