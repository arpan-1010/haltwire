import type { Alert, Severity } from "./api";

export type Incident = {
  key: string;
  txHash: string;
  target: string;
  block: number;
  time: number;
  severity: Severity;
  rules: string[];
};

export function groupIncidents(alerts: Alert[]): Incident[] {
  const incidents = new Map<string, Incident>();
  for (const alert of alerts) {
    const key = `${alert.tx_hash}:${alert.target}`;
    const incident = incidents.get(key) ?? {
      key,
      txHash: alert.tx_hash,
      target: alert.target,
      block: alert.block_number,
      time: alert.block_time,
      severity: "warning" as Severity,
      rules: [],
    };
    incident.rules.push(alert.rule);
    if (alert.severity === "critical") incident.severity = "critical";
    incidents.set(key, incident);
  }
  return [...incidents.values()];
}