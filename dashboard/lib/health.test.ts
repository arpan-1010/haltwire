/// <reference types="bun" />
import { describe, expect, test } from "bun:test";
import { healthWarnings } from "./health";

describe("healthWarnings", () => {
  test("is quiet when both report recently", () => {
    expect(healthWarnings({ watcher_age_seconds: 1, guardian_age_seconds: 2 })).toEqual([]);
  });

  test("warns when the watcher is stale", () => {
    const warnings = healthWarnings({ watcher_age_seconds: 60, guardian_age_seconds: 1 });
    expect(warnings).toHaveLength(1);
    expect(warnings[0]).toContain("Watcher");
  });

  test("treats a missing heartbeat as stale", () => {
    expect(healthWarnings({ watcher_age_seconds: null, guardian_age_seconds: null })).toHaveLength(2);
  });
});