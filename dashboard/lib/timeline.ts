import type { Incident } from "./incidents";

export const RANGES = [
  ["15 min", 900],
  ["1 hour", 3600],
  ["24 hours", 86400],
  ["all", 0],
] as const;

export type Dot = { key: string; x: number; lane: number; severity: Incident["severity"]; label: string };
export type Layout = { dots: Dot[]; lanes: string[]; start: number; end: number };

/** Ranges count back from the newest incident. x runs from 0 to 1. A range of 0 shows everything. */
export function layoutTimeline(incidents: Incident[], rangeSeconds: number): Layout {
  if (incidents.length === 0) return { dots: [], lanes: [], start: 0, end: 0 };
  const end = Math.max(...incidents.map((i) => i.time));
  const first = Math.min(...incidents.map((i) => i.time));
  const start = rangeSeconds > 0 ? end - rangeSeconds : first;
  const visible = incidents.filter((i) => i.time >= start);
  const lanes = [...new Set(visible.map((i) => i.target))].sort();
  const span = Math.max(end - start, 1);
  const dots = visible.map((i) => ({
    key: i.key,
    x: (i.time - start) / span,
    lane: lanes.indexOf(i.target),
    severity: i.severity,
    label: `${i.severity}: ${i.rules.join(", ")} at block ${i.block}`,
  }));
  return { dots, lanes, start, end };
}
