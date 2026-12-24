import type { GuardianAction } from "./api";

export type Outcomes = Record<string, GuardianAction>;

/** Latest guardian action per incident. The API returns newest first, so the first one seen wins. */
export function latestByIncident(actions: GuardianAction[]): Outcomes {
  const result: Outcomes = {};
  for (const action of actions) {
    const key = `${action.tx_hash}:${action.target}`;
    if (!(key in result)) result[key] = action;
  }
  return result;
}

export function actionText(action: GuardianAction): string {
  switch (action.outcome) {
    case "paused":
      return "Guardian paused the contract";
    case "failed":
      return "Guardian tried to pause and failed (it retries)";
    default:
      return `Guardian: ${action.outcome}`;
  }
}