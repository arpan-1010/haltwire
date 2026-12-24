export type Severity = "critical" | "warning";

export type Alert = {
  block_number: number;
  tx_hash: string;
  target: string;
  rule: string;
  severity: Severity;
  block_time: number;
  detected_at: number;
};

export type Stats = {
  last_block: number | null;
  transactions: number;
  critical: number;
  warning: number;
  avg_delay_seconds: number | null;
};

export async function getJson<T>(path: string): Promise<T> {
  const response = await fetch(path);
  if (!response.ok) throw new Error(`${path} returned ${response.status}`);
  return (await response.json()) as T;
}

export type Explanation = { source: "llm" | "template"; text: string; model: string | null };
export type AppConfig = { demo: boolean; llm: boolean };
export type Scenario = "reentrancy" | "operator" | "price";
export type SimulationStep = { name: string; tx: string; ok: boolean };

export async function postJson<T>(path: string, body: unknown): Promise<T> {
  const response = await fetch(path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!response.ok) throw new Error((await response.text()) || `${path} returned ${response.status}`);
  return (await response.json()) as T;
}

export type Health = { watcher_age_seconds: number | null; guardian_age_seconds: number | null };

export type GuardianAction = {
  at: number;
  target: string;
  tx_hash: string;
  rules: string;
  outcome: string;
  pause_tx: string | null;
  block_time: number;
};