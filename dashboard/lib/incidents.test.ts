/// <reference types="bun" />
import { describe, expect, test } from "bun:test";
import type { Alert } from "./api";
import { groupIncidents } from "./incidents";

const alert = (tx: string, rule: string, severity: Alert["severity"]): Alert => ({
  tx_hash: tx,
  rule,
  severity,
  target: "0xabc",
  block_number: 1,
  block_time: 0,
  detected_at: 0,
});

describe("groupIncidents", () => {
  test("merges alerts from one transaction", () => {
    const result = groupIncidents([alert("a", "x", "warning"), alert("a", "y", "critical")]);
    expect(result).toHaveLength(1);
    expect(result[0].rules).toEqual(["x", "y"]);
    expect(result[0].severity).toBe("critical");
  });

  test("keeps separate transactions apart", () => {
    const result = groupIncidents([alert("a", "x", "warning"), alert("b", "x", "warning")]);
    expect(result).toHaveLength(2);
  });
});