"use client";

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import IncidentCard from "../components/IncidentCard";
import SimulatePanel from "../components/SimulatePanel";
import Timeline from "../components/Timeline";
import { latestByIncident } from "../lib/actions";
import { getJson, type Alert, type GuardianAction, type Health, type Stats } from "../lib/api";
import { healthWarnings } from "../lib/health";
import { groupIncidents } from "../lib/incidents";

const FILTERS = ["all", "critical", "warning"] as const;

export default function Home() {
  const [filter, setFilter] = useState<(typeof FILTERS)[number]>("all");

  const stats = useQuery({
    queryKey: ["stats"],
    queryFn: () => getJson<Stats>("/api/stats"),
    refetchInterval: 2000,
  });
  const health = useQuery({
    queryKey: ["health"],
    queryFn: () => getJson<Health>("/api/health"),
    refetchInterval: 2000,
  });
  const alerts = useQuery({
    queryKey: ["alerts", filter],
    queryFn: () =>
      getJson<Alert[]>(filter === "all" ? "/api/alerts" : `/api/alerts?severity=${filter}`),
    refetchInterval: 2000,
    placeholderData: keepPreviousData,
  });
  const actions = useQuery({
    queryKey: ["actions"],
    queryFn: () => getJson<GuardianAction[]>("/api/actions"),
    refetchInterval: 2000,
  });

  const incidents = groupIncidents(alerts.data ?? []);
  const outcomes = latestByIncident(actions.data ?? []);
  const pauses = (actions.data ?? []).filter((a) => a.outcome === "paused").length;
  const cards = [
    ["Last block", stats.data?.last_block],
    ["Transactions", stats.data?.transactions],
    ["Critical alerts", stats.data?.critical],
    ["Warnings", stats.data?.warning],
    ["Guardian pauses", actions.data ? pauses : undefined],
    ["Avg delay (s)", stats.data?.avg_delay_seconds?.toFixed(1)],
  ] as const;

  return (
    <main>
      <h1>Haltwire</h1>
      {health.data && healthWarnings(health.data).map((w) => <p role="alert" key={w}>{w}</p>)}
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

      <SimulatePanel />

      <div className="filters" role="group" aria-label="Severity">
        <span className="muted">Severity</span>
        {FILTERS.map((f) => (
          <button key={f} aria-pressed={filter === f} onClick={() => setFilter(f)}>
            {f}
          </button>
        ))}
      </div>

      <Timeline incidents={incidents} outcomes={outcomes} />

      {alerts.isSuccess && incidents.length === 0 && <p className="muted">No incidents.</p>}
      <ol>
        {incidents.map((i) => (
          <IncidentCard key={i.key} incident={i} action={outcomes[i.key]} />
        ))}
      </ol>
    </main>
  );
}