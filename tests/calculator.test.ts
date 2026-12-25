import { describe, expect, it } from "vitest";
import {
  computeMonthOverview,
  computeRaidOverview,
  mergeIntervals,
  mergedDurationMs,
  splitSessionByCutoff,
  workdayOfTimestamp,
} from "@/utils/calculator";
import type { CalendarRaidRecord, PunchSession, RaidDuty, RaidSession } from "@/types";

function localMs(y: number, m: number, d: number, hh: number, mm: number, ss = 0): number {
  return new Date(y, m - 1, d, hh, mm, ss, 0).getTime();
}

function makeSession(
  id: string,
  startTime: number,
  endTime: number | null,
  source: PunchSession["source"] = "AUTO"
): PunchSession {
  return {
    id,
    startTime,
    endTime,
    lastSeenAt: endTime ?? startTime,
    source,
    status: endTime === null ? "RUNNING" : "COMPLETED",
    processName: source === "AUTO" ? "ffxiv_dx11.exe" : null,
    note: "",
    createdAt: startTime,
    updatedAt: endTime ?? startTime,
  };
}

describe("FFXIVPunch 逻辑日与工时计算引擎", () => {
  it("凌晨 04:00 分界：03:30 应归属前一天，04:00 应归属当天", () => {
    expect(workdayOfTimestamp(localMs(2026, 12, 19, 3, 30), 240)).toBe("2026-12-18");
    expect(workdayOfTimestamp(localMs(2026, 12, 19, 4, 0), 240)).toBe("2026-12-19");
  });

  it("跨分界线会话应动态拆分为两条记录并保留原始会话 ID（Q6）", () => {
    const session = makeSession(
      "cross-1",
      localMs(2026, 12, 18, 23, 0),
      localMs(2026, 12, 19, 5, 30)
    );
    const parts = splitSessionByCutoff(session, 240, localMs(2026, 12, 19, 12, 0));

    expect(parts).toHaveLength(2);
    expect(parts[0].isSplit).toBe(true);
    expect(parts[0].workday).toBe("2026-12-18");
    expect(parts[0].durationMs).toBe(5 * 3600_000);
    expect(parts[0].originalSessionId).toBe("cross-1");

    expect(parts[1].isSplit).toBe(true);
    expect(parts[1].workday).toBe("2026-12-19");
    expect(parts[1].durationMs).toBe(90 * 60_000);
    expect(parts[1].originalSessionId).toBe("cross-1");
  });

  it("跨月分界线会话拆分后应准确归属各自月份", () => {
    const session = makeSession(
      "cross-month",
      localMs(2026, 11, 30, 22, 0),
      localMs(2026, 12, 1, 6, 0)
    );
    const now = localMs(2026, 12, 10, 12, 0);

    const nov = computeMonthOverview([session], 2026, 11, "04:00", "active_days", now);
    const dec = computeMonthOverview([session], 2026, 12, "04:00", "active_days", now);

    expect(nov.records).toHaveLength(1);
    expect(nov.stats.totalDurationMs).toBe(6 * 3600_000);
    expect(dec.records).toHaveLength(1);
    expect(dec.stats.totalDurationMs).toBe(2 * 3600_000);
  });

  it("重叠区间合并去重算法应避免手动补卡重叠导致时长翻倍", () => {
    const merged = mergeIntervals([
      [100, 400],
      [250, 600],
      [700, 900],
      [750, 800],
    ]);
    expect(merged).toEqual([
      [100, 600],
      [700, 900],
    ]);
    expect(mergedDurationMs(merged)).toBe(700);
  });

  it("月均双口径（Q2）、单日最长不含今日（Q3）与本月总工时（Q4）校验", () => {
    // 当前时间：12月5日 15:00 -> 已结束逻辑日为 1~4 日（共 4 天）
    const now = localMs(2026, 12, 5, 15, 0);
    const sessions = [
      // 12-01: 2h
      makeSession("s1", localMs(2026, 12, 1, 20, 0), localMs(2026, 12, 1, 22, 0)),
      // 12-03: 4h
      makeSession("s2", localMs(2026, 12, 3, 20, 0), localMs(2026, 12, 4, 0, 0)),
      // 12-05 (今天): 6h -> 计入本月总工时，但不计入月均工时与单日最长工时
      makeSession("s3", localMs(2026, 12, 5, 8, 0), localMs(2026, 12, 5, 14, 0)),
    ];

    // 默认模式：active_days（已结束有登录天数 = 2 天 -> 月均 6h / 2 = 3h）
    const activeOverview = computeMonthOverview(
      sessions,
      2026,
      12,
      "04:00",
      "active_days",
      now
    );
    expect(activeOverview.stats.totalDurationMs).toBe(12 * 3600_000);
    expect(activeOverview.stats.avgDenominatorDays).toBe(2);
    expect(activeOverview.stats.avgDurationMs).toBe(3 * 3600_000);
    expect(activeOverview.stats.longestDayDurationMs).toBe(4 * 3600_000);
    expect(activeOverview.stats.longestDayWorkday).toBe("2026-12-03");

    // 切换模式：all_ended_days（已结束全部天数 = 4 天 -> 月均 6h / 4 = 1.5h）
    const allOverview = computeMonthOverview(
      sessions,
      2026,
      12,
      "04:00",
      "all_ended_days",
      now
    );
    expect(allOverview.stats.avgDenominatorDays).toBe(4);
    expect(allOverview.stats.avgDurationMs).toBe(90 * 60_000);
    expect(allOverview.stats.longestDayDurationMs).toBe(4 * 3600_000);
  });

  it("当月 1 号尚无已结束自然日时，月均与单日最长均返回 null", () => {
    const now = localMs(2026, 12, 1, 18, 0);
    const sessions = [
      makeSession("s1", localMs(2026, 12, 1, 10, 0), localMs(2026, 12, 1, 13, 0)),
    ];
    const overview = computeMonthOverview(sessions, 2026, 12, "04:00", "active_days", now);
    expect(overview.stats.totalDurationMs).toBe(3 * 3600_000);
    expect(overview.stats.avgDurationMs).toBeNull();
    expect(overview.stats.longestDayDurationMs).toBeNull();
  });

  it("开荒记录应独立于游戏总工时统计，且按状态排序并提取跨月列表", () => {
    const now = localMs(2026, 12, 10, 12, 0);
    const gameSessions = [
      makeSession("g1", localMs(2026, 12, 5, 20, 0), localMs(2026, 12, 5, 23, 0)),
    ];
    const calendarRaid: CalendarRaidRecord[] = [
      {
        sessionId: "rs1",
        dutyId: "d1",
        dutyName: "绝伊甸",
        dutyCategory: "ULTIMATE",
        entryMode: "DURATION",
        workday: "2026-12-05",
        startTime: null,
        endTime: null,
        durationMs: 2 * 3600_000,
        note: "P3渡劫",
      },
    ];

    const monthOv = computeMonthOverview(
      gameSessions,
      2026,
      12,
      "04:00",
      "active_days",
      now,
      calendarRaid
    );
    expect(monthOv.stats.totalDurationMs).toBe(3 * 3600_000);
    const day5 = monthOv.dailySummaries.find((d) => d.workday === "2026-12-05");
    expect(day5?.totalDurationMs).toBe(3 * 3600_000);
    expect(day5?.raidTotalDurationMs).toBe(2 * 3600_000);
    expect(day5?.raidSessionCount).toBe(1);

    const duties: RaidDuty[] = [
      {
        id: "d-cleared",
        name: "绝欧米茄",
        category: "ULTIMATE",
        status: "CLEARED",
        createdAt: 1,
        updatedAt: 20,
      },
      {
        id: "d-prog",
        name: "绝伊甸",
        category: "ULTIMATE",
        status: "PROG",
        createdAt: 2,
        updatedAt: 10,
      },
    ];
    const raidSessions: RaidSession[] = [
      {
        id: "r1",
        dutyId: "d-prog",
        entryMode: "DURATION",
        workday: "2026-11-28",
        startTime: null,
        endTime: null,
        durationMs: 2 * 3600_000,
        note: "P1",
        createdAt: 1,
        updatedAt: 1,
      },
      {
        id: "r2",
        dutyId: "d-prog",
        entryMode: "DURATION",
        workday: "2026-12-05",
        startTime: null,
        endTime: null,
        durationMs: 4 * 3600_000,
        note: "P3",
        createdAt: 2,
        updatedAt: 2,
      },
    ];

    const raidOv = computeRaidOverview(duties, raidSessions);
    expect(raidOv.duties[0].duty.id).toBe("d-prog");
    expect(raidOv.duties[0].totalDurationMs).toBe(6 * 3600_000);
    expect(raidOv.duties[0].avgDurationMs).toBe(3 * 3600_000);
    expect(raidOv.duties[0].firstWorkday).toBe("2026-11-28");
    expect(raidOv.duties[0].lastWorkday).toBe("2026-12-05");
    expect(raidOv.availableMonths).toEqual(["2026-12", "2026-11"]);
  });
});
