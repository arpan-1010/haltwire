"use client";

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { getJson, postJson, type AppConfig, type Scenario, type SimulationStep } from "../lib/api";

const SCENARIOS: [Scenario, string][] = [
  ["reentrancy", "Reentrancy"],
  ["operator", "Operator drain"],
  ["price", "Price manipulation"],
];

export default function SimulatePanel() {
  const queryClient = useQueryClient();
  const [wait, setWait] = useState(0);
  const config = useQuery({ queryKey: ["config"], queryFn: () => getJson<AppConfig>("/api/config") });
  const simulate = useMutation({
    mutationFn: (scenario: Scenario) => postJson<SimulationStep[]>("/api/simulate", { scenario }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["alerts"] });
      void queryClient.invalidateQueries({ queryKey: ["stats"] });
    },
    onError: (e) => {
      const seconds = /retry in (\d+)/i.exec(e.message);
      if (seconds && /rate limit|too many/i.test(e.message)) setWait(Number(seconds[1]));
    },
  });
  const { reset } = simulate;

  // Counts the wait down once a second, then clears the error so the buttons come back.
  useEffect(() => {
    if (wait <= 0) return;
    const timer = setTimeout(() => {
      setWait(wait - 1);
      if (wait === 1) reset();
    }, 1000);
    return () => clearTimeout(timer);
  }, [wait, reset]);

  if (!config.data?.demo) return null;

  const blocked = simulate.isPending || wait > 0;

  return (
    <section className="card">
      <div className="card-head">
        <div>
          <h2>Simulate attack</h2>
          <p className="sub">
            Fires a real attack on the local lab chain. The watcher, rules and guardian respond as they would in production.
          </p>
        </div>
        <span className="badge lab">Lab chain only</span>
      </div>
      <div className="card-body">
        <div className="sim-actions">
          {SCENARIOS.map(([id, label]) => (
            <button key={id} className="btn primary" disabled={blocked} onClick={() => simulate.mutate(id)}>
              {simulate.isPending && simulate.variables === id ? "Running..." : label}
            </button>
          ))}
        </div>
        {simulate.isError &&
          (wait > 0 ? (
            <p className="error-text" role="status">
              Too many requests. Try again in {wait} s.
            </p>
          ) : (
            <p className="error-text" role="alert">{simulate.error.message}</p>
          ))}
        {simulate.data && (
          <ul className="steps">
            {simulate.data.map((step) => (
              <li key={step.tx}>
                <span className={`step-state ${step.ok ? "ok" : "blocked"}`}>{step.ok ? "Succeeded" : "Blocked"}</span>
                <span>{step.name}</span>
                <code title={step.tx}>{`${step.tx.slice(0, 10)}…${step.tx.slice(-8)}`}</code>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}