const WEEKDAYS_ZH = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

export function pad2(n: number): string {
  return String(Math.floor(Math.abs(n))).padStart(2, "0");
}

export function formatDurationShort(ms: number): string {
  const safe = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const seconds = safe % 60;
  if (hours > 0) {
    return `${hours}h ${minutes}m`;
  }
  if (minutes > 0) {
    return `${minutes}m ${seconds}s`;
  }
  return `${seconds}s`;
}

export function formatDurationHours(ms: number | null): string {
  if (ms === null) return "--";
  const hours = Math.max(0, ms) / 3_600_000;
  if (hours === 0) return "0.0h";
  return `${hours.toFixed(1)}h`;
}

export function formatHms(ms: number): string {
  const safe = Math.max(0, Math.floor(ms / 1000));
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const seconds = safe % 60;
  return `${pad2(hours)}:${pad2(minutes)}:${pad2(seconds)}`;
}

export function formatClock(tsMs: number, includeSeconds = true): string {
  const d = new Date(tsMs);
  const base = `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
  return includeSeconds ? `${base}:${pad2(d.getSeconds())}` : base;
}

export function formatDateTime(tsMs: number): string {
  const d = new Date(tsMs);
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(
    d.getHours()
  )}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
}

/** 格式化逻辑日内的时刻：若实际自然日已进入次日（凌晨熬夜场景），自动标注“次日 HH:mm:ss” */
export function formatWorkdayClock(
  tsMs: number | null,
  workday: string,
  includeSeconds = false
): string {
  if (tsMs === null) return "--";
  const d = new Date(tsMs);
  const actualDateStr = `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
  const clock = formatClock(tsMs, includeSeconds);
  if (actualDateStr > workday) {
    return `次日 ${clock}`;
  }
  return clock;
}

export function formatWorkdayWithWeekday(workday: string): string {
  const [y, m, d] = workday.split("-").map(Number);
  const date = new Date(y, m - 1, d);
  const wd = WEEKDAYS_ZH[date.getDay()] ?? "";
  return `${pad2(m)}-${pad2(d)} (${wd})`;
}

export function toDateTimeLocalValue(tsMs: number): string {
  const d = new Date(tsMs);
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}T${pad2(
    d.getHours()
  )}:${pad2(d.getMinutes())}`;
}

export function fromDateTimeLocalValue(value: string): number {
  return new Date(value).getTime();
}

export function formatWorkdayKey(date: Date): string {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}
