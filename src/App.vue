<script setup lang="ts">
import { onMounted } from "vue";
import { ClipboardList, BarChart3, Calendar, Swords, ListChecks, Settings } from "lucide-vue-next";
import { useAppStore } from "@/stores/appStore";
import type { MainTab } from "@/types";
import HeaderBar from "@/components/HeaderBar.vue";
import PunchRecordsView from "@/views/PunchRecordsView.vue";
import WorkHoursView from "@/views/WorkHoursView.vue";
import CalendarView from "@/views/CalendarView.vue";
import RaidProgView from "@/views/RaidProgView.vue";
import TodoListView from "@/views/TodoListView.vue";
import SettingsView from "@/views/SettingsView.vue";

const store = useAppStore();

const tabs: Array<{ key: MainTab; label: string; icon: typeof ClipboardList }> = [
  { key: "records", label: "打卡记录", icon: ClipboardList },
  { key: "workhours", label: "工时记录", icon: BarChart3 },
  { key: "calendar", label: "日历", icon: Calendar },
  { key: "raid", label: "开荒记录", icon: Swords },
  { key: "todo", label: "待办清单", icon: ListChecks },
  { key: "settings", label: "设置", icon: Settings },
];

onMounted(() => {
  void store.initialize();
});
</script>

<template>
  <div class="relative flex h-screen w-screen flex-col overflow-hidden bg-gradient-to-br from-slate-100 via-sky-50/60 to-indigo-50/70 text-slate-800 dark:from-slate-950 dark:via-slate-900 dark:to-slate-950 dark:text-slate-100">
    <!-- 用户自定义背景图层 -->
    <div
      v-if="store.backgroundDataUrl"
      class="pointer-events-none fixed inset-0 z-0 bg-cover bg-center bg-no-repeat transition-all duration-300"
      :style="{
        backgroundImage: `url(${store.backgroundDataUrl})`,
        opacity: store.settings.personalization.backgroundOpacity,
        filter: `blur(${store.settings.personalization.backgroundBlurPx}px)`,
        transform: 'scale(1.04)',
      }"
    />

    <!-- 顶部栏 -->
    <HeaderBar />

    <!-- 中上部导航标签栏 -->
    <div class="relative z-10 flex justify-center px-5 pt-3">
      <div class="glass-panel inline-flex items-center gap-1 rounded-2xl p-1">
        <button
          v-for="tab in tabs"
          :key="tab.key"
          type="button"
          class="flex items-center gap-2 rounded-xl px-4 py-2 text-sm font-semibold transition"
          :class="
            store.activeTab === tab.key
              ? 'bg-crystal-600 text-white shadow-sm'
              : 'text-slate-600 hover:bg-slate-200/60 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800/70'
          "
          @click="store.activeTab = tab.key"
        >
          <component :is="tab.icon" class="h-4 w-4" />
          <span>{{ tab.label }}</span>
        </button>
      </div>
    </div>

    <!-- 主内容展示区 -->
    <main class="relative z-10 flex-1 overflow-hidden px-5 py-4">
      <PunchRecordsView v-if="store.activeTab === 'records'" />
      <WorkHoursView v-else-if="store.activeTab === 'workhours'" />
      <CalendarView v-else-if="store.activeTab === 'calendar'" />
      <RaidProgView v-else-if="store.activeTab === 'raid'" />
      <TodoListView v-else-if="store.activeTab === 'todo'" />
      <SettingsView v-else />
    </main>

    <!-- 全局轻提示 Toast -->
    <div class="pointer-events-none fixed bottom-5 right-5 z-50 flex flex-col gap-2">
      <div
        v-for="toast in store.toasts"
        :key="toast.id"
        class="pointer-events-auto max-w-sm rounded-xl border px-4 py-2.5 text-xs font-medium shadow-lg backdrop-blur-md"
        :class="{
          'border-emerald-300 bg-emerald-50/95 text-emerald-800 dark:border-emerald-700 dark:bg-emerald-950/90 dark:text-emerald-200':
            toast.type === 'success',
          'border-amber-300 bg-amber-50/95 text-amber-800 dark:border-amber-700 dark:bg-amber-950/90 dark:text-amber-200':
            toast.type === 'warning',
          'border-rose-300 bg-rose-50/95 text-rose-800 dark:border-rose-700 dark:bg-rose-950/90 dark:text-rose-200':
            toast.type === 'error',
          'border-crystal-300 bg-white/95 text-slate-800 dark:border-crystal-700 dark:bg-slate-900/90 dark:text-slate-100':
            toast.type === 'info',
        }"
      >
        {{ toast.message }}
      </div>
    </div>
  </div>
</template>
