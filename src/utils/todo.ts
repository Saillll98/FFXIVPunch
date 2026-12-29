import { parseCutoffMinutes } from "@/utils/calculator";
import { pad2 } from "@/utils/time";

export function computeDailyCycle(
  nowMs: number,
  resetTimeStr: string
): { cycleKey: string; nextResetAt: number } {
  const resetMin = parseCutoffMinutes(resetTimeStr);
  const h = Math.floor(resetMin / 60);
  const m = resetMin % 60;
  const now = new Date(nowMs);
  const todayReset = new Date(now.getFullYear(), now.getMonth(), now.getDate(), h, m, 0, 0);

  let cycleStartDate: Date;
  let nextReset: Date;
  if (nowMs >= todayReset.getTime()) {
    cycleStartDate = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    nextReset = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, h, m, 0, 0);
  } else {
    cycleStartDate = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
    nextReset = todayReset;
  }

  const key = `D:${cycleStartDate.getFullYear()}-${pad2(cycleStartDate.getMonth() + 1)}-${pad2(
    cycleStartDate.getDate()
  )}T${pad2(h)}:${pad2(m)}`;
  return { cycleKey: key, nextResetAt: nextReset.getTime() };
}

/** resetWeekday: 1=周一 .. 7=周日（FF14 默认周二=2，16:00） */
export function computeWeeklyCycle(
  nowMs: number,
  resetWeekday: number,
  resetTimeStr: string
): { cycleKey: string; nextResetAt: number } {
  const resetMin = parseCutoffMinutes(resetTimeStr);
  const h = Math.floor(resetMin / 60);
  const m = resetMin % 60;
  const targetWd = Math.min(7, Math.max(1, Math.floor(resetWeekday)));

  const now = new Date(nowMs);
  const jsDay = now.getDay(); // 0=周日, 1=周一..6=周六
  const currentWd = jsDay === 0 ? 7 : jsDay;
  const daysSince = (currentWd - targetWd + 7) % 7;

  const candidate = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() - daysSince,
    h,
    m,
    0,
    0
  );

  let cycleStartDate: Date;
  let nextReset: Date;
  if (nowMs >= candidate.getTime()) {
    cycleStartDate = new Date(candidate.getFullYear(), candidate.getMonth(), candidate.getDate());
    nextReset = new Date(
      candidate.getFullYear(),
      candidate.getMonth(),
      candidate.getDate() + 7,
      h,
      m,
      0,
      0
    );
  } else {
    cycleStartDate = new Date(
      candidate.getFullYear(),
      candidate.getMonth(),
      candidate.getDate() - 7
    );
    nextReset = candidate;
  }

  const key = `W:${cycleStartDate.getFullYear()}-${pad2(cycleStartDate.getMonth() + 1)}-${pad2(
    cycleStartDate.getDate()
  )}T${pad2(h)}:${pad2(m)}`;
  return { cycleKey: key, nextResetAt: nextReset.getTime() };
}

export function formatCountdown(remainingMs: number): string {
  const sec = Math.max(0, Math.floor(remainingMs / 1000));
  const days = Math.floor(sec / 86400);
  const hours = Math.floor((sec % 86400) / 3600);
  const minutes = Math.floor((sec % 3600) / 60);
  const seconds = sec % 60;
  const clock = `${pad2(hours)}:${pad2(minutes)}:${pad2(seconds)}`;
  return days > 0 ? `${days}天 ${clock}` : clock;
}

export const WEEKDAY_NAMES_ZH: Record<number, string> = {
  1: "周一",
  2: "周二",
  3: "周三",
  4: "周四",
  5: "周五",
  6: "周六",
  7: "周日",
};
