import type { AppLocale } from "../types/sweep";

export function formatBytes(bytes: number, locale: AppLocale = "en"): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return locale === "tr" ? "0 B" : "0 B";
  }
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  const decimals = idx === 0 ? 0 : value >= 100 ? 0 : 1;
  const formatted = new Intl.NumberFormat(locale === "tr" ? "tr-TR" : "en-US", {
    minimumFractionDigits: 0,
    maximumFractionDigits: decimals,
  }).format(value);
  return `${formatted} ${units[idx]}`;
}

export function formatPercent(part: number, total: number, locale: AppLocale = "en"): string {
  if (total <= 0) {
    return "0%";
  }
  const ratio = Math.min(100, Math.max(0, (part / total) * 100));
  return `${new Intl.NumberFormat(locale === "tr" ? "tr-TR" : "en-US", {
    maximumFractionDigits: 1,
  }).format(ratio)}%`;
}

export function formatRelativeDays(days: number, locale: AppLocale = "en"): string {
  if (days === 0) {
    return locale === "tr" ? "Bugün" : "Today";
  }
  return locale === "tr" ? `${days}g önce` : `${days}d ago`;
}

export function formatDateTime(iso: string, locale: AppLocale = "en"): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) {
    return iso;
  }
  return new Intl.DateTimeFormat(locale === "tr" ? "tr-TR" : "en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(date);
}
