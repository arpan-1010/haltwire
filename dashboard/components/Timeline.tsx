"use client";

import { useState } from "react";
import type { Outcomes } from "../lib/actions";
import type { Incident } from "../lib/incidents";
import { layoutTimeline, RANGES } from "../lib/timeline";

const WIDTH = 1060;
const LEFT = 110;
const RIGHT = 20;
const ROW = 26;
const BAND_PAD = 14;
const TOP = 4;
const TICKS = 5; // intervals, so TICKS + 1 vertical lines

const short = (address: string) => `${address.slice(0, 6)}...${address.slice(-4)}`;
const clock = (t: number) => new Date(t * 1000).toLocaleString();
const tickLabel = (t: number, span: number) => {
  const d = new Date(t * 1000);
  const time = d.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    second: span <= 3600 ? "2-digit" : undefined,
  });
  return span > 86400 ? `${d.toLocaleDateString([], { month: "short", day: "numeric" })} ${time}` : time;
};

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
  const span = Math.max(end - start, 1);

  // Each contract gets a horizontal band; bands with stacked dots are taller.
  const bandTop: number[] = [];
  const bandH = rows.map((r) => r * ROW + BAND_PAD);
  let y = TOP;
  bandH.forEach((h, n) => {
    bandTop[n] = y;
    y += h;
  });
  const gridBottom = y;
  const height = gridBottom + 30;

  const gridLeft = LEFT;
  const gridRight = WIDTH - RIGHT;
  const plotLeft = LEFT + 8;
  const plot = WIDTH - LEFT - RIGHT - 16;
  const rowY = (lane: number, row: number) => bandTop[lane] + BAND_PAD / 2 + row * ROW + ROW / 2;
  const tickX = (i: number) => plotLeft + (i / TICKS) * plot;

  return (
    <section className="card timeline" aria-label="Timeline">
      <div className="card-head">
        <div>
          <h2>Timeline</h2>
          <p className="sub">Counted back from the newest incident. Close incidents are stacked.</p>
        </div>
        <div className="seg" role="group" aria-label="Range">
          {RANGES.map(([label, seconds]) => (
            <button key={label} aria-pressed={range === seconds} onClick={() => setRange(seconds)}>
              {label === "all" ? "All time" : label}
            </button>
          ))}
        </div>
      </div>
      <div className="card-body">
        <svg viewBox={`0 0 ${WIDTH} ${height}`} role="img" aria-label="Timeline of incidents by contract">
          {/* row bands */}
          {lanes.map((target, n) => (
            <rect
              key={target}
              x={gridLeft}
              y={bandTop[n]}
              width={gridRight - gridLeft}
              height={bandH[n]}
              className={n % 2 === 1 ? "band odd" : "band"}
            />
          ))}

          {/* horizontal separators */}
          {lanes.map((target, n) =>
            n > 0 ? (
              <line key={`h-${target}`} x1={gridLeft} x2={gridRight} y1={bandTop[n]} y2={bandTop[n]} className="grid-line" />
            ) : null,
          )}

          {/* vertical gridlines with time labels */}
          {Array.from({ length: TICKS + 1 }, (_, i) => {
            const x = tickX(i);
            const t = start + (i / TICKS) * span;
            const anchor = i === 0 ? "start" : i === TICKS ? "end" : "middle";
            const label = i === 0 ? clock(start) : i === TICKS ? clock(end) : tickLabel(t, span);
            return (
              <g key={i}>
                <line x1={x} x2={x} y1={TOP} y2={gridBottom} className="grid-line v" />
                <text x={anchor === "end" ? gridRight : x} y={gridBottom + 18} textAnchor={anchor} className="tick-label">
                  {label}
                </text>
              </g>
            );
          })}

          {/* frame and row labels */}
          <rect x={gridLeft} y={TOP} width={gridRight - gridLeft} height={gridBottom - TOP} className="grid-frame" />
          {lanes.map((target, n) => (
            <text key={`l-${target}`} x={LEFT - 10} y={bandTop[n] + bandH[n] / 2 + 4} textAnchor="end" className="lane-label">
              {short(target)}
            </text>
          ))}

          {/* incidents */}
          {dots.map((d) => {
            const cx = plotLeft + d.x * plot;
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
        </svg>
        <div className="legend">
          <span>
            <svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="5" fill="var(--critical)" /></svg> Critical
          </span>
          <span>
            <svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="4" fill="#fff" stroke="var(--warning)" strokeWidth="2" /></svg> Warning
          </span>
          <span>
            <svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="var(--brand)" strokeWidth="1.75" /></svg> Guardian paused
          </span>
          <span>
            <svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="6" fill="none" stroke="var(--critical)" strokeWidth="1.75" strokeDasharray="3 2" /></svg> Pause failed
          </span>
        </div>
      </div>
    </section>
  );
}