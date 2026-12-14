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