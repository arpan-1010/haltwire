import type { Health } from "./api";

export const STALE_SECONDS = 20;

const isStale = (age: number | null) => age === null || age > STALE_SECONDS;

export function healthWarnings(h: Health): string[] {
  const warnings: string[] = [];
  if (isStale(h.watcher_age_seconds)) {
    warnings.push("Watcher is not reporting. Detection and automatic pausing are down.");
  }
  if (isStale(h.guardian_age_seconds)) {
    warnings.push("Guardian is not reporting. Alerts will not trigger automatic pauses.");
  }
  return warnings;
}