"use client";

import { useState } from "react";
import type { Outcomes } from "../lib/actions";
import type { Incident } from "../lib/incidents";
import { layoutTimeline, RANGES } from "../lib/timeline";

const WIDTH = 860;
const LEFT = 90;
const RIGHT = 16;
const ROW = 24;
const LANE_PAD = 10;
const TOP = 8;

const short = (address: string) => `${address.slice(0, 6)}...${address.slice(-4)}`;
const clock = (t: number) => new Date(t * 1000).toLocaleString();

export default function Timeline({
  incidents,
  outcomes = {},
}: {
  incidents: Incident[];
  outcomes?: Outcomes;
}) {
  const [range, setRange] = useState<number>(3600);
  if (incidents.length === 0) return null;

  const { dots, lanes, rows, start, end } = layoutTimeline(incidents, range);

  // Top edge of each lane, so lanes with stacked dots get more height.
  const laneTop: number[] = [];
  let y = TOP;
  rows.forEach((r, n) => {
    laneTop[n] = y;
    y += r * ROW + LANE_PAD;
  });
  const height = y + 20;
  const plot = WIDTH - LEFT - RIGHT - 16;
  const rowY = (lane: number, row: number) => laneTop[lane] + row * ROW + ROW / 2;

  return (
    <section className="timeline">
      <div className="filters" role="group" aria-label="Range">
        <span className="muted">Range</span>
        {RANGES.map(([label, seconds]) => (
          <button key={label} aria-pressed={range === seconds} onClick={() => setRange(seconds)}>
            {label}
          </button>
        ))}
      </div>
      <p className="muted">
        Counted back from the newest incident. Filled dot: critical. Hollow dot: warning. Ring: guardian paused.
        Dashed ring: pause failed. Incidents close together are stacked in rows.
      </p>
      <svg viewBox={`0 0 ${WIDTH} ${height}`} role="img" aria-label="Timeline of incidents by contract">
        {lanes.map((target, n) => (
          <g key={target}>
            <line x1={LEFT} x2={WIDTH - RIGHT} y1={rowY(n, 0)} y2={rowY(n, 0)} className="lane" />
            <text x={LEFT - 8} y={rowY(n, 0) + 4} textAnchor="end" className="lane-label">
              {short(target)}
            </text>
          </g>
        ))}
        {dots.map((d) => {
          const cx = LEFT + 8 + d.x * plot;
          const cy = rowY(d.lane, d.row);
          const r = d.severity === "critical" ? 7 : 5;
          const outcome = outcomes[d.key]?.outcome;
          return (
            <a key={d.key} href={`#incident-${d.key}`}>
              {(outcome === "paused" || outcome === "failed") && (
                <circle cx={cx} cy={cy} r={r + 4} className={`ring ${outcome}`} />
              )}
              <circle cx={cx} cy={cy} r={r} className={`dot sev-${d.severity}`}>
                <title>
                  {d.label}
                  {outcome ? `. Guardian: ${outcome}` : ""}
                </title>
              </circle>
            </a>
          );
        })}
        <text x={LEFT} y={height - 6} className="lane-label">
          {clock(start)}
        </text>
        <text x={WIDTH - RIGHT} y={height - 6} textAnchor="end" className="lane-label">
          {clock(end)}
        </text>
      </svg>
    </section>
  );
}