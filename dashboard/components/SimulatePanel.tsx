"use client";

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { getJson, postJson, type AppConfig, type Scenario, type SimulationStep } from "../lib/api";

const SCENARIOS: [Scenario, string][] = [
  ["reentrancy", "Reentrancy"],
  ["operator", "Operator drain"],
  ["price", "Price manipulation"],
];

export default function SimulatePanel() {
  const queryClient = useQueryClient();
  const config = useQuery({ queryKey: ["config"], queryFn: () => getJson<AppConfig>("/api/config") });
  const simulate = useMutation({
    mutationFn: (scenario: Scenario) => postJson<SimulationStep[]>("/api/simulate", { scenario }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["alerts"] });
      void queryClient.invalidateQueries({ queryKey: ["stats"] });
    },
  });

  if (!config.data?.demo) return null;

  return (
    <section className="card sim">
      <b>Simulate attack</b>
      <p className="muted">
        Fires a real attack on the local lab chain. The watcher, rules and guardian respond as they would in production.
      </p>
      <div className="filters">
        {SCENARIOS.map(([id, label]) => (
          <button key={id} disabled={simulate.isPending} onClick={() => simulate.mutate(id)}>
            {label}
          </button>
        ))}
      </div>
      {simulate.isError && <p role="alert">{simulate.error.message}</p>}
      {simulate.data && (
        <ul>
          {simulate.data.map((step) => (
            <li key={step.tx}>
              {step.name}: {step.ok ? "succeeded" : "failed (blocked)"} <code>{step.tx}</code>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}