<script setup lang="ts">
import { ref, watch } from "vue";
import { X, AlertTriangle, Swords } from "lucide-vue-next";
import type { RaidCategory, RaidDuty, RaidStatus } from "@/types";
import { api } from "@/api";
import { useAppStore } from "@/stores/appStore";

const props = defineProps<{
  open: boolean;
  editingDuty?: RaidDuty | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "saved", duty: RaidDuty): void;
}>();

const store = useAppStore();

const nameInput = ref("");
const categoryInput = ref<RaidCategory>("ULTIMATE");
const statusInput = ref<RaidStatus>("PROG");
const submitting = ref(false);
const errorMsg = ref("");

watch(
  () => [props.open, props.editingDuty] as const,
  ([isOpen, duty]) => {
    if (!isOpen) return;
    errorMsg.value = "";
    if (duty) {
      nameInput.value = duty.name;
      categoryInput.value = duty.category;
      statusInput.value = duty.status;
    } else {
      nameInput.value = "";
      categoryInput.value = "ULTIMATE";
      statusInput.value = "PROG";
    }
  },
  { immediate: true }
);

const categoryOptions: Array<{ key: RaidCategory; label: string; desc: string }> = [
  { key: "ULTIMATE", label: "绝本", desc: "高难绝境战" },
  { key: "SAVAGE", label: "零式", desc: "8人零式大型任务" },
  { key: "OTHER", label: "其他", desc: "异闻 / 灭 / 极神等" },
];

const statusOptions: Array<{ key: RaidStatus; label: string }> = [
  { key: "PROG", label: "开荒中" },
  { key: "CLEARED", label: "已过本" },
];

async function handleSubmit() {
  errorMsg.value = "";
  const trimmed = nameInput.value.trim();
  if (!trimmed) {
    errorMsg.value = "请输入副本名称";
    return;
  }

  submitting.value = true;
  try {
    const saved = props.editingDuty
      ? await api.updateRaidDuty(
          props.editingDuty.id,
          trimmed,
          categoryInput.value,
          statusInput.value
        )
      : await api.createRaidDuty(trimmed, categoryInput.value, statusInput.value);

    store.pushToast(props.editingDuty ? "副本信息已更新" : `已新增副本「${saved.name}」`, "success");
    await Promise.all([store.refreshRaidOverview(), store.refreshMonth()]);
    emit("saved", saved);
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
          <Swords class="h-4 w-4 text-violet-500" />
          <h3 class="text-base font-bold text-slate-900 dark:text-slate-100">
            {{ editingDuty ? "编辑副本信息" : "新增开荒副本" }}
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
            副本名称
          </label>
          <input
            v-model="nameInput"
            type="text"
            maxlength="48"
            required
            placeholder="例如：光暗未来绝境战、M5S~M8S 零式..."
            class="input-base"
          />
        </div>

        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            难度分类
          </label>
          <div class="grid grid-cols-3 gap-2">
            <button
              v-for="opt in categoryOptions"
              :key="opt.key"
              type="button"
              class="rounded-xl border px-3 py-2.5 text-center transition"
              :class="
                categoryInput === opt.key
                  ? 'border-crystal-500 bg-crystal-50/80 text-crystal-700 dark:bg-crystal-950/50 dark:text-crystal-300'
                  : 'border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800'
              "
              @click="categoryInput = opt.key"
            >
              <div class="text-xs font-bold">{{ opt.label }}</div>
              <div class="mt-0.5 text-[10px] opacity-75">{{ opt.desc }}</div>
            </button>
          </div>
        </div>

        <div>
          <label class="mb-1.5 block text-xs font-medium text-slate-600 dark:text-slate-300">
            当前状态
          </label>
          <div class="grid grid-cols-2 gap-2">
            <button
              v-for="st in statusOptions"
              :key="st.key"
              type="button"
              class="rounded-xl border px-3 py-2 text-xs font-semibold transition"
              :class="
                statusInput === st.key
                  ? st.key === 'PROG'
                    ? 'border-amber-500 bg-amber-50/80 text-amber-700 dark:bg-amber-950/40 dark:text-amber-300'
                    : 'border-emerald-500 bg-emerald-50/80 text-emerald-700 dark:bg-emerald-950/40 dark:text-emerald-300'
                  : 'border-slate-200 text-slate-600 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800'
              "
              @click="statusInput = st.key"
            >
              {{ st.label }}
            </button>
          </div>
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
