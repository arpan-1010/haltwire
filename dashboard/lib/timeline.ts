import type { Incident } from "./incidents";

export const RANGES = [
  ["15 min", 900],
  ["1 hour", 3600],
  ["24 hours", 86400],
  ["all", 0],
] as const;

/** Dots closer than this (as a share of the axis) are put on separate rows. */
export const MIN_GAP = 0.02;
export const MAX_ROWS = 5;

export type Dot = {
  key: string;
  x: number;
  lane: number;
  row: number;
  severity: Incident["severity"];
  label: string;
};
export type Layout = {
  dots: Dot[];
  lanes: string[];
  /** Number of rows used in each lane, parallel to `lanes`. */
  rows: number[];
  start: number;
  end: number;
};

/** Ranges count back from the newest incident. x runs from 0 to 1. A range of 0 shows everything. */
export function layoutTimeline(incidents: Incident[], rangeSeconds: number): Layout {
  if (incidents.length === 0) return { dots: [], lanes: [], rows: [], start: 0, end: 0 };
  const end = Math.max(...incidents.map((i) => i.time));
  const first = Math.min(...incidents.map((i) => i.time));
  const start = rangeSeconds > 0 ? end - rangeSeconds : first;
  const visible = incidents.filter((i) => i.time >= start);
  const lanes = [...new Set(visible.map((i) => i.target))].sort();
  const span = Math.max(end - start, 1);
  const dots: Dot[] = visible.map((i) => ({
    key: i.key,
    x: (i.time - start) / span,
    lane: lanes.indexOf(i.target),
    row: 0,
    severity: i.severity,
    label: `${i.severity}: ${i.rules.join(", ")} at block ${i.block}`,
  }));

  // Greedy stacking: each dot takes the first row whose last dot is far enough to the left.
  const ends: number[][] = lanes.map(() => []);
  const order = dots.map((_, i) => i).sort((a, b) => dots[a].x - dots[b].x);
  for (const i of order) {
    const d = dots[i];
    const laneEnds = ends[d.lane];
    let row = laneEnds.findIndex((e) => d.x - e >= MIN_GAP);
    if (row < 0) row = laneEnds.length < MAX_ROWS ? laneEnds.length : MAX_ROWS - 1;
    laneEnds[row] = d.x;
    d.row = row;
  }
  const rows = ends.map((e) => Math.max(e.length, 1));
  return { dots, lanes, rows, start, end };
}