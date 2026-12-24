"use client";

import { useState } from "react";
import type { Outcomes } from "../lib/actions";
import type { Incident } from "../lib/incidents";
import { layoutTimeline, RANGES } from "../lib/timeline";

const WIDTH = 860;
const LEFT = 90;
const RIGHT = 16;
const LANE = 34;
const TOP = 12;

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

  const { dots, lanes, start, end } = layoutTimeline(incidents, range);
  const height = TOP + lanes.length * LANE + 28;
  const plot = WIDTH - LEFT - RIGHT - 16;
  const laneY = (n: number) => TOP + n * LANE + LANE / 2;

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
        Dashed ring: pause failed.
      </p>
      <svg viewBox={`0 0 ${WIDTH} ${height}`} role="img" aria-label="Timeline of incidents by contract">
        {lanes.map((target, n) => (
          <g key={target}>
            <line x1={LEFT} x2={WIDTH - RIGHT} y1={laneY(n)} y2={laneY(n)} className="lane" />
            <text x={LEFT - 8} y={laneY(n) + 4} textAnchor="end" className="lane-label">
              {short(target)}
            </text>
          </g>
        ))}
        {dots.map((d) => {
          const cx = LEFT + 8 + d.x * plot;
          const cy = laneY(d.lane);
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
        <text x={LEFT} y={height - 8} className="lane-label">
          {clock(start)}
        </text>
        <text x={WIDTH - RIGHT} y={height - 8} textAnchor="end" className="lane-label">
          {clock(end)}
        </text>
      </svg>
    </section>
  );
}