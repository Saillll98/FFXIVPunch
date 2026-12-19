import type {
  DailySummary,
  MonthOverview,
  MonthlyAvgMode,
  PunchSession,
  SplitPunchRecord,
} from "@/types";
import { pad2 } from "@/utils/time";

export function parseCutoffMinutes(cutoffTime: string): number {
  const parts = cutoffTime.split(":");
  if (parts.length === 2) {
    const h = Number(parts[0]);
    const m = Number(parts[1]);
    if (Number.isInteger(h) && Number.isInteger(m) && h >= 0 && h < 24 && m >= 0 && m < 60) {
      return h * 60 + m;
    }
  }
  return 240;
}

export function workdayBoundsMs(workday: string, cutoffMinutes: number): [number, number] {
  const [y, m, d] = workday.split("-").map(Number);
  const h = Math.floor(cutoffMinutes / 60);
  const min = cutoffMinutes % 60;
  const start = new Date(y, m - 1, d, h, min, 0, 0).getTime();
  const end = new Date(y, m - 1, d + 1, h, min, 0, 0).getTime();
  return [start, end];
}

export function workdayOfTimestamp(tsMs: number, cutoffMinutes: number): string {
  const shifted = new Date(tsMs - cutoffMinutes * 60_000);
  return `${shifted.getFullYear()}-${pad2(shifted.getMonth() + 1)}-${pad2(shifted.getDate())}`;
}

export function daysInMonth(year: number, month: number): number {
  return new Date(year, month, 0).getDate();
}

export function mergeIntervals(intervals: Array<[number, number]>): Array<[number, number]> {
  const valid = intervals.filter(([s, e]) => e > s).sort((a, b) => a[0] - b[0]);
  if (valid.length === 0) return [];
  const merged: Array<[number, number]> = [[valid[0][0], valid[0][1]]];
  for (let i = 1; i < valid.length; i++) {
    const [start, end] = valid[i];
    const last = merged[merged.length - 1];
    if (start <= last[1]) {
      if (end > last[1]) last[1] = end;
    } else {
      merged.push([start, end]);
    }
  }
  return merged;
}

export function mergedDurationMs(intervals: Array<[number, number]>): number {
  return mergeIntervals(intervals).reduce((acc, [s, e]) => acc + Math.max(0, e - s), 0);
}

export function splitSessionByCutoff(
  session: PunchSession,
  cutoffMinutes: number,
  nowMs: number
): SplitPunchRecord[] {
  const isRunning = session.status === "RUNNING" && session.endTime === null;
  const effectiveEnd = Math.max(session.startTime, session.endTime ?? nowMs);

  const rawParts: Array<{
    workday: string;
    start: number;
    end: number;
    running: boolean;
  }> = [];

  let cursor = session.startTime;
  if (effectiveEnd === session.startTime) {
    rawParts.push({
      workday: workdayOfTimestamp(cursor, cutoffMinutes),
      start: cursor,
      end: cursor,
      running: isRunning,
    });
  } else {
    while (cursor < effectiveEnd) {
      const wd = workdayOfTimestamp(cursor, cutoffMinutes);
      const [, dayEnd] = workdayBoundsMs(wd, cutoffMinutes);
      const segEnd = Math.min(effectiveEnd, dayEnd);
      rawParts.push({
        workday: wd,
        start: cursor,
        end: segEnd,
        running: isRunning && segEnd === effectiveEnd,
      });
      if (segEnd <= cursor) break;
      cursor = segEnd;
    }
  }

  const totalParts = rawParts.length;
  const isSplit = totalParts > 1;

  return rawParts.map((part, idx) => {
    const partIndex = idx + 1;
    return {
      segmentId: isSplit ? `${session.id}#${partIndex}` : session.id,
      originalSessionId: session.id,
      workday: part.workday,
      startTime: part.start,
      endTime: part.running ? null : part.end,
      durationMs: Math.max(0, part.end - part.start),
      source: session.source,
      status: part.running
        ? "RUNNING"
        : session.status === "RUNNING"
          ? "COMPLETED"
          : session.status,
      processName: session.processName,
      note: session.note,
      isSplit,
      splitPartIndex: partIndex,
      splitPartTotal: totalParts,
      originalStartTime: session.startTime,
      originalEndTime: session.endTime,
    };
  });
}

export function computeWorkdayDurationMs(
  sessions: PunchSession[],
  targetWorkday: string,
  cutoffMinutes: number,
  nowMs: number
): number {
  const [dayStart, dayEnd] = workdayBoundsMs(targetWorkday, cutoffMinutes);
  const intervals: Array<[number, number]> = [];
  for (const s of sessions) {
    const effEnd = Math.max(s.startTime, s.endTime ?? nowMs);
    const clipStart = Math.max(s.startTime, dayStart);
    const clipEnd = Math.min(effEnd, dayEnd);
    if (clipEnd > clipStart) {
      intervals.push([clipStart, clipEnd]);
    }
  }
  return mergedDurationMs(intervals);
}

export function computeMonthOverview(
  sessions: PunchSession[],
  year: number,
  month: number,
  cutoffTime: string,
  avgMode: MonthlyAvgMode,
  nowMs: number
): MonthOverview {
  const cutoffMinutes = parseCutoffMinutes(cutoffTime);
  const currentWorkday = workdayOfTimestamp(nowMs, cutoffMinutes);
  const totalDays = daysInMonth(year, month);
  const monthPrefix = `${year}-${pad2(month)}-`;

  const monthRecords: SplitPunchRecord[] = [];
  const daySegments = new Map<string, SplitPunchRecord[]>();

  for (const session of sessions) {
    const parts = splitSessionByCutoff(session, cutoffMinutes, nowMs);
    for (const part of parts) {
      if (part.workday.startsWith(monthPrefix)) {
        monthRecords.push(part);
        const bucket = daySegments.get(part.workday) ?? [];
        bucket.push(part);
        daySegments.set(part.workday, bucket);
      }
    }
  }

  monthRecords.sort((a, b) => b.startTime - a.startTime);

  const dailySummaries: DailySummary[] = [];
  let totalDurationMs = 0;
  let endedTotalDurationMs = 0;
  let endedDaysCount = 0;
  let endedActiveDaysCount = 0;
  let activeDaysCount = 0;
  let longestDayDurationMs: number | null = null;
  let longestDayWorkday: string | null = null;

  for (let d = 1; d <= totalDays; d++) {
    const wd = `${year}-${pad2(month)}-${pad2(d)}`;
    const isEnded = wd < currentWorkday;
    if (isEnded) endedDaysCount++;

    const segs = daySegments.get(wd);
    if (segs && segs.length > 0) {
      const intervals: Array<[number, number]> = [];
      let earliestLogin: number | null = null;
      let earliestIsContinuation = false;
      let latestLogout: number | null = null;
      let isRunning = false;

      for (const seg of segs) {
        const segEnd = Math.max(seg.startTime, seg.endTime ?? nowMs);
        intervals.push([seg.startTime, segEnd]);

        const isCont = seg.isSplit && seg.splitPartIndex > 1;
        if (earliestLogin === null || seg.startTime < earliestLogin) {
          earliestLogin = seg.startTime;
          earliestIsContinuation = isCont;
        }
        if (seg.endTime === null) {
          isRunning = true;
        }
        if (latestLogout === null || segEnd > latestLogout) {
          latestLogout = segEnd;
        }
      }

      const dayDuration = mergedDurationMs(intervals);
      totalDurationMs += dayDuration;
      if (dayDuration > 0) activeDaysCount++;

      if (isEnded) {
        endedTotalDurationMs += dayDuration;
        if (dayDuration > 0) {
          endedActiveDaysCount++;
          if (longestDayDurationMs === null || dayDuration > longestDayDurationMs) {
            longestDayDurationMs = dayDuration;
            longestDayWorkday = wd;
          }
        }
      }

      dailySummaries.push({
        workday: wd,
        earliestLogin,
        earliestIsContinuation,
        latestLogout: isRunning ? null : latestLogout,
        isRunning,
        totalDurationMs: dayDuration,
        sessionCount: segs.length,
        isEnded,
      });
    } else {
      dailySummaries.push({
        workday: wd,
        earliestLogin: null,
        earliestIsContinuation: false,
        latestLogout: null,
        isRunning: false,
        totalDurationMs: 0,
        sessionCount: 0,
        isEnded,
      });
    }
  }

  const avgDenominatorDays =
    avgMode === "active_days" ? endedActiveDaysCount : endedDaysCount;
  const avgDurationMs =
    avgDenominatorDays > 0 ? Math.floor(endedTotalDurationMs / avgDenominatorDays) : null;

  return {
    year,
    month,
    currentWorkday,
    cutoffTime,
    stats: {
      totalDurationMs,
      endedTotalDurationMs,
      avgDurationMs,
      avgDenominatorDays,
      avgMode,
      longestDayDurationMs,
      longestDayWorkday,
      activeDaysCount,
      totalRecordsCount: monthRecords.length,
    },
    records: monthRecords,
    dailySummaries,
  };
}
