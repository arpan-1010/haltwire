/// <reference types="bun" />
import { describe, expect, test } from "bun:test";
import { actionText, latestByIncident } from "./actions";
import type { GuardianAction } from "./api";

const action = (tx: string, outcome: string, target = "t"): GuardianAction => ({
  at: 1,
  target,
  tx_hash: tx,
  rules: "x",
  outcome,
  pause_tx: null,
  block_time: 1,
});

describe("latestByIncident", () => {
  test("is empty without actions", () => {
    expect(latestByIncident([])).toEqual({});
  });

  test("keeps the newest action, which comes first", () => {
    const result = latestByIncident([action("a", "paused"), action("a", "failed")]);
    expect(result["a:t"].outcome).toBe("paused");
  });

  test("keeps separate incidents apart", () => {
    const result = latestByIncident([action("a", "paused"), action("b", "failed"), action("a", "paused", "u")]);
    expect(Object.keys(result).sort()).toEqual(["a:t", "a:u", "b:t"]);
  });
});

describe("actionText", () => {
  test("describes each outcome", () => {
    expect(actionText(action("a", "paused"))).toContain("paused");
    expect(actionText(action("a", "failed"))).toContain("failed");
    expect(actionText(action("a", "other"))).toContain("other");
  });
});