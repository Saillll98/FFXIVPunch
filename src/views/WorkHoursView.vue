<script setup lang="ts">
import { computed, ref } from "vue";
import { ChevronDown, ChevronRight, Inbox } from "lucide-vue-next";
import { useAppStore } from "@/stores/appStore";
import {
  formatDurationShort,
  formatWorkdayClock,
  formatWorkdayWithWeekday,
} from "@/utils/time";

const store = useAppStore();

const showEmptyDays = ref(false);
const expandedWorkday = ref<string | null>(null);

const summaries = computed(() => {
  const all = [...(store.monthOverview?.dailySummaries ?? [])].reverse();
  if (showEmptyDays.value) return all;
  return all.filter((d) => d.sessionCount > 0);
});

const maxDayDurationMs = computed(() => {
  const list = store.monthOverview?.dailySummaries ?? [];
  return Math.max(3600_000, ...list.map((d) => d.totalDurationMs));
});

const recordsByWorkday = computed(() => {
  const map = new Map<string, NonNullable<typeof store.monthOverview>["records"]>();
  for (const r of store.monthOverview?.records ?? []) {
    const arr = map.get(r.workday) ?? [];
    arr.push(r);
    map.set(r.workday, arr);
  }
  return map;
});

function toggleExpand(workday: string, count: number) {
  if (count === 0) return;
  expandedWorkday.value = expandedWorkday.value === workday ? null : workday;
}
</script>

<template>
  <div class="flex h-full flex-col gap-4">
    <!-- 工具栏 -->
    <div class="glass-card flex flex-wrap items-center justify-between gap-3 px-4 py-3">
      <div class="text-sm text-slate-600 dark:text-slate-300">
        本月出勤
        <span class="font-mono font-bold text-crystal-600 dark:text-crystal-400">
          {{ store.monthOverview?.stats.activeDaysCount ?? 0 }}
        </span>
        天 · 每日打卡分界线
        <span class="font-mono font-semibold">{{ store.settings.data.dayCutoffTime }}</span>
      </div>

      <label class="flex cursor-pointer items-center gap-2 text-xs font-medium text-slate-600 dark:text-slate-300">
        <input
          v-model="showEmptyDays"
          type="checkbox"
          class="h-4 w-4 rounded border-slate-300 accent-crystal-600"
        />
        <span>显示无打卡记录的日期</span>
      </label>
    </div>

    <!-- 表格 -->
    <div class="glass-card flex-1 overflow-hidden">
      <div class="h-full overflow-y-auto">
        <div
          v-if="summaries.length === 0"
          class="flex h-64 flex-col items-center justify-center gap-3 text-slate-400 dark:text-slate-500"
        >
          <Inbox class="h-12 w-12 opacity-60" />
          <p class="text-sm">本月暂无工时汇总记录</p>
        </div>

        <table v-else class="w-full border-collapse text-left text-sm">
          <thead class="sticky top-0 z-10 border-b border-slate-200/80 bg-slate-50/90 text-xs font-semibold text-slate-500 backdrop-blur dark:border-slate-700/80 dark:bg-slate-800/90 dark:text-slate-400">
            <tr>
              <th class="px-4 py-3">打卡日期</th>
              <th class="px-4 py-3">最早登录</th>
              <th class="px-4 py-3">最晚下线</th>
              <th class="px-4 py-3">当日登录时长</th>
              <th class="px-4 py-3 text-right">打卡次数</th>
            </tr>
          </thead>

          <tbody class="divide-y divide-slate-200/60 dark:divide-slate-700/50">
            <template v-for="day in summaries" :key="day.workday">
              <tr
                class="transition"
                :class="[
                  day.sessionCount > 0
                    ? 'cursor-pointer hover:bg-crystal-50/40 dark:hover:bg-slate-800/50'
                    : 'opacity-55',
                ]"
                @click="toggleExpand(day.workday, day.sessionCount)"
              >
                <td class="whitespace-nowrap px-4 py-3 font-medium">
                  <div class="flex items-center gap-2">
                    <component
                      :is="expandedWorkday === day.workday ? ChevronDown : ChevronRight"
                      v-if="day.sessionCount > 0"
                      class="h-3.5 w-3.5 text-slate-400"
                    />
                    <span v-else class="inline-block w-3.5" />
                    <span>{{ formatWorkdayWithWeekday(day.workday) }}</span>
                    <span
                      v-if="day.workday === store.monthOverview?.currentWorkday"
                      class="rounded-full bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-600 dark:text-emerald-400"
                    >
                      今日
                    </span>
                  </div>
                </td>

                <td class="whitespace-nowrap px-4 py-3 font-mono text-xs">
                  <template v-if="day.earliestLogin !== null">
                    <span>{{ formatWorkdayClock(day.earliestLogin, day.workday, true) }}</span>
                    <span
                      v-if="day.earliestIsContinuation"
                      class="ml-1 rounded bg-amber-500/15 px-1.5 py-0.5 font-sans text-[10px] text-amber-700 dark:text-amber-300"
                    >
                      延续
                    </span>
                  </template>
                  <span v-else class="text-slate-400">--</span>
                </td>

                <td class="whitespace-nowrap px-4 py-3 font-mono text-xs">
                  <span
                    v-if="day.isRunning"
                    class="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 font-sans text-xs font-semibold text-emerald-600 dark:text-emerald-400"
                  >
                    <span class="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-500" />
                    进行中
                  </span>
                  <span v-else>{{ formatWorkdayClock(day.latestLogout, day.workday, true) }}</span>
                </td>

                <td class="px-4 py-3">
                  <div class="flex items-center gap-3">
                    <span
                      class="w-20 font-mono text-sm font-bold"
                      :class="
                        day.totalDurationMs > 0
                          ? 'text-crystal-600 dark:text-crystal-400'
                          : 'text-slate-400'
                      "
                    >
                      {{ day.totalDurationMs > 0 ? formatDurationShort(day.totalDurationMs) : "--" }}
                    </span>
                    <div
                      v-if="day.totalDurationMs > 0"
                      class="hidden h-2 w-32 overflow-hidden rounded-full bg-slate-200/80 sm:block dark:bg-slate-700/70"
                    >
                      <div
                        class="h-full rounded-full bg-gradient-to-r from-crystal-500 to-indigo-500"
                        :style="{
                          width: `${Math.min(
                            100,
                            Math.round((day.totalDurationMs / maxDayDurationMs) * 100)
                          )}%`,
                        }"
                      />
                    </div>
                  </div>
                </td>

                <td class="whitespace-nowrap px-4 py-3 text-right font-mono text-xs text-slate-500 dark:text-slate-400">
                  {{ day.sessionCount }} 次
                </td>
              </tr>

              <!-- 展开当日打卡明细 -->
              <tr
                v-if="expandedWorkday === day.workday"
                class="bg-slate-50/70 dark:bg-slate-800/40"
              >
                <td colspan="5" class="px-8 py-3">
                  <div class="space-y-1.5 text-xs">
                    <div
                      v-for="item in recordsByWorkday.get(day.workday) ?? []"
                      :key="item.segmentId"
                      class="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-white/80 px-3 py-2 dark:bg-slate-900/70"
                    >
                      <div class="flex items-center gap-2 font-mono">
                        <span>{{ formatWorkdayClock(item.startTime, item.workday, true) }}</span>
                        <span class="text-slate-400">→</span>
                        <span>
                          {{
                            item.endTime === null
                              ? "进行中"
                              : formatWorkdayClock(item.endTime, item.workday, true)
                          }}
                        </span>
                        <span v-if="item.note" class="font-sans text-slate-500">
                          · {{ item.note }}
                        </span>
                      </div>
                      <span class="font-mono font-semibold text-crystal-600 dark:text-crystal-400">
                        {{ formatDurationShort(item.durationMs) }}
                      </span>
                    </div>
                  </div>
                </td>
              </tr>
            </template>
          </tbody>
        </table>
      </div>
    </div>
  </div>
</template>
