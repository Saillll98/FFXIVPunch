import { describe, expect, it } from "vitest";
import { computeDailyCycle, computeWeeklyCycle, formatCountdown } from "@/utils/todo";

function localMs(y: number, m: number, d: number, hh: number, mm: number, ss = 0): number {
  return new Date(y, m - 1, d, hh, mm, ss, 0).getTime();
}

describe("日常/周常待办周期重置引擎", () => {
  it("每日 23:00 重置前后周期键应精准切换", () => {
    const before = localMs(2026, 12, 29, 22, 59, 59);
    const after = localMs(2026, 12, 29, 23, 0, 0);

    const c1 = computeDailyCycle(before, "23:00");
    const c2 = computeDailyCycle(after, "23:00");

    expect(c1.cycleKey).toBe("D:2026-12-28T23:00");
    expect(c1.nextResetAt).toBe(after);
    expect(c2.cycleKey).toBe("D:2026-12-29T23:00");
    expect(c2.nextResetAt).toBe(localMs(2026, 12, 30, 23, 0, 0));
  });

  it("每周二 16:00 重置前后周期键应精准切换", () => {
    // 2026-12-29 为周二
    const before = localMs(2026, 12, 29, 15, 59, 59);
    const after = localMs(2026, 12, 29, 16, 0, 0);

    const c1 = computeWeeklyCycle(before, 2, "16:00");
    const c2 = computeWeeklyCycle(after, 2, "16:00");

    expect(c1.cycleKey).toBe("W:2026-12-22T16:00");
    expect(c1.nextResetAt).toBe(after);
    expect(c2.cycleKey).toBe("W:2026-12-29T16:00");
    expect(c2.nextResetAt).toBe(localMs(2027, 1, 5, 16, 0, 0));
  });

  it("倒计时格式化支持天与时分秒显示", () => {
    expect(formatCountdown(3 * 3600_000 + 25 * 60_000 + 9_000)).toBe("03:25:09");
    expect(formatCountdown(2 * 86400_000 + 5 * 3600_000 + 4_000)).toBe("2天 05:00:04");
  });
});
