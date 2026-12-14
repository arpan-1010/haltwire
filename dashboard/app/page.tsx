"use client";

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { getJson, type Alert, type Stats } from "../lib/api";
import { groupIncidents } from "../lib/incidents";

const FILTERS = ["all", "critical", "warning"] as const;

export default function Home() {
  const [filter, setFilter] = useState<(typeof FILTERS)[number]>("all");

  const stats = useQuery({
    queryKey: ["stats"],
    queryFn: () => getJson<Stats>("/api/stats"),
    refetchInterval: 2000,
  });
  const alerts = useQuery({
    queryKey: ["alerts", filter],
    queryFn: () =>
      getJson<Alert[]>(filter === "all" ? "/api/alerts" : `/api/alerts?severity=${filter}`),
    refetchInterval: 2000,
    placeholderData: keepPreviousData,
  });

  const incidents = groupIncidents(alerts.data ?? []);
  const cards = [
    ["Last block", stats.data?.last_block],
    ["Transactions", stats.data?.transactions],
    ["Critical alerts", stats.data?.critical],
    ["Warnings", stats.data?.warning],
    ["Avg delay (s)", stats.data?.avg_delay_seconds?.toFixed(1)],
  ] as const;

  return (
    <main>
      <h1>Haltwire</h1>
      {(stats.isError || alerts.isError) && (
        <p role="alert">API unreachable. Data shown may be out of date.</p>
      )}
      <section className="stats">
        {cards.map(([label, value]) => (
          <div className="card" key={label}>
            <span className="muted">{label}</span>
            <strong>{value ?? "-"}</strong>
          </div>
        ))}
      </section>

      <div className="filters">
        {FILTERS.map((f) => (
          <button key={f} aria-pressed={filter === f} onClick={() => setFilter(f)}>
            {f}
          </button>
        ))}
      </div>

      {alerts.isSuccess && incidents.length === 0 && <p className="muted">No incidents.</p>}
      <ol>
        {incidents.map((i) => (
          <li className={`card ${i.severity}`} key={i.key}>
            <b>{i.severity.toUpperCase()}</b>: {i.rules.join(", ")}
            <div className="muted">
              Block {i.block} at {new Date(i.time * 1000).toLocaleTimeString()}
            </div>
            <div>Contract <code>{i.target}</code></div>
            <div>Transaction <code>{i.txHash}</code></div>
          </li>
        ))}
      </ol>
    </main>
  );
}