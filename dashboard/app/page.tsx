"use client";

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import Image from "next/image";
import { useEffect, useState } from "react";
import IncidentCard from "../components/IncidentCard";
import SimulatePanel from "../components/SimulatePanel";
import StatusPill, { type Level } from "../components/StatusPill";
import Timeline from "../components/Timeline";
import { latestByIncident } from "../lib/actions";
import { getJson, type Alert, type GuardianAction, type Health, type Stats } from "../lib/api";
import { healthWarnings } from "../lib/health";
import { groupIncidents } from "../lib/incidents";
import Footer from "../components/Footer";

const FILTERS = ["all", "critical", "warning"] as const;
const FILTER_LABEL = { all: "All", critical: "Critical", warning: "Warning" } as const;
const SECTIONS = [
  ["overview", "Overview"],
  ["timeline", "Timeline"],
  ["incidents", "Incidents"],
] as const;

function service(health: Health | undefined, name: "Watcher" | "Guardian", age: number | null | undefined) {
  if (!health) return { level: "unknown" as Level, detail: "Checking" };
  const down = healthWarnings(health).some((w) => w.startsWith(name));
  if (down) return { level: "down" as Level, detail: "Not reporting" };
  return { level: "ok" as Level, detail: age != null ? `${age}s ago` : "Live" };
}

export default function Home() {
  const [filter, setFilter] = useState<(typeof FILTERS)[number]>("all");
  const [active, setActive] = useState<string>("overview");

  useEffect(() => {
    const els = SECTIONS.map(([id]) => document.getElementById(id)).filter((e): e is HTMLElement => !!e);
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) setActive(e.target.id);
      },
      { rootMargin: "-30% 0px -60% 0px" },
    );
    els.forEach((e) => io.observe(e));
    return () => io.disconnect();
  }, []);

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
  const warnings = health.data ? healthWarnings(health.data) : [];

  const watcher = service(health.data, "Watcher", health.data?.watcher_age_seconds);
  const guardian = service(health.data, "Guardian", health.data?.guardian_age_seconds);

  const cards: {
    label: string;
    value: string | number | null | undefined;
    hint: string;
    tone?: "critical" | "accent";
  }[] = [
    { label: "Last block", value: stats.data?.last_block, hint: "Newest block processed" },
    { label: "Transactions", value: stats.data?.transactions, hint: "Analysed so far" },
    {
      label: "Critical alerts",
      value: stats.data?.critical,
      hint: "Eligible for auto-pause",
      tone: Number(stats.data?.critical) > 0 ? "critical" : undefined,
    },
    { label: "Warnings", value: stats.data?.warning, hint: "For review, never paused" },
    { label: "Guardian pauses", value: actions.data ? pauses : undefined, hint: "Contracts paused", tone: "accent" },
    { label: "Avg delay (s)", value: stats.data?.avg_delay_seconds?.toFixed(1), hint: "Block to alert" },
  ];

  return (
    <>
      <header className="nav-wrap">
        <nav className="nav" aria-label="Primary">
          <div className="nav-links">
            {SECTIONS.map(([id, label]) => (
              <a
                key={id}
                className="nav-link"
                href={`#${id}`}
                aria-current={active === id ? "true" : undefined}
                onClick={() => setActive(id)}
              >
                {label}
              </a>
            ))}
          </div>
        </nav>
      </header>

      <main>
        <div className="topline">
          <a className="brand-lockup" href="#overview" aria-label="Haltwire home" onClick={() => setActive("overview")}>
            <Image src="/haltwire-mark.png" alt="" width={52} height={52} className="brand-logo" priority />
            <span className="brand-word">
              Halt<b>wire</b>
            </span>
          </a>
          <div className="topline-status">
            <StatusPill name="Watcher" {...watcher} />
            <StatusPill name="Guardian" {...guardian} />
          </div>
        </div>

        <div id="overview" className="block">
          <div className="page-title">
            <h1>Detect exploits and pause contracts automatically</h1>
            <p>
              Real-time monitoring of protected contracts, with automatic pausing when a critical attack is detected.
            </p>
          </div>

          {(warnings.length > 0 || stats.isError || alerts.isError) && (
            <div className="banners">
              {warnings.map((w) => (
                <p className="banner warn" role="alert" key={w}>{w}</p>
              ))}
              {(stats.isError || alerts.isError) && (
                <p className="banner error" role="alert">API unreachable. Data shown may be out of date.</p>
              )}
            </div>
          )}

          <section className="stats" aria-label="Summary">
            {cards.map((c) => (
              <div className={`card stat ${c.tone ?? ""}`} key={c.label}>
                <div className="label">{c.label}</div>
                <div className="value">{c.value ?? "-"}</div>
                <div className="hint">{c.hint}</div>
              </div>
            ))}
          </section>
        </div>

        <div id="timeline">
          <Timeline incidents={incidents} outcomes={outcomes} />
        </div>

        <SimulatePanel />

        <section id="incidents" aria-label="Incidents">
          <div className="card-head" style={{ padding: "0 0 12px", border: 0 }}>
            <div>
              <h2>Incidents</h2>
              <p className="sub">{incidents.length} shown, newest first</p>
            </div>
            <div className="seg" role="group" aria-label="Severity">
              {FILTERS.map((f) => (
                <button key={f} aria-pressed={filter === f} onClick={() => setFilter(f)}>
                  {FILTER_LABEL[f]}
                </button>
              ))}
            </div>
          </div>

          {alerts.isSuccess && incidents.length === 0 && (
            <div className="card empty">
              <b>No incidents</b>
              Nothing suspicious has been detected for the selected severity.
            </div>
          )}
          <ol className="incidents">
            {incidents.map((i) => (
              <IncidentCard key={i.key} incident={i} action={outcomes[i.key]} />
            ))}
          </ol>
        </section>
      </main>
        <Footer />
    </>
  );
}