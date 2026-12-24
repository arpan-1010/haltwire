/// <reference types="bun" />
import { describe, expect, test } from "bun:test";
import type { Incident } from "./incidents";
import { layoutTimeline, MAX_ROWS } from "./timeline";

const incident = (key: string, target: string, time: number): Incident => ({
  key,
  txHash: key,
  target,
  block: 1,
  time,
  severity: "warning",
  rules: ["x"],
});

describe("layoutTimeline", () => {
  test("is empty without incidents", () => {
    expect(layoutTimeline([], 3600).dots).toEqual([]);
  });

  test("places the newest incident at the right edge", () => {
    const { dots } = layoutTimeline([incident("a", "t", 100), incident("b", "t", 1000)], 0);
    expect(dots.find((d) => d.key === "a")?.x).toBe(0);
    expect(dots.find((d) => d.key === "b")?.x).toBe(1);
  });

  test("drops incidents older than the range, counted from the newest", () => {
    const { dots } = layoutTimeline([incident("old", "t", 0), incident("new", "t", 10000)], 3600);
    expect(dots.map((d) => d.key)).toEqual(["new"]);
  });

  test("uses one lane per contract", () => {
    const { lanes, dots } = layoutTimeline(
      [incident("a", "t1", 5), incident("b", "t2", 6), incident("c", "t1", 7)],
      0,
    );
    expect(lanes).toEqual(["t1", "t2"]);
    expect(dots.map((d) => d.lane)).toEqual([0, 1, 0]);
  });

  test("stacks dots that would overlap into separate rows", () => {
    const { dots, rows } = layoutTimeline(
      [incident("a", "t", 100), incident("b", "t", 100), incident("c", "t", 100)],
      0,
    );
    expect(dots.map((d) => d.row)).toEqual([0, 1, 2]);
    expect(rows).toEqual([3]);
  });

  test("keeps well-separated dots on one row", () => {
    const { dots, rows } = layoutTimeline([incident("a", "t", 0), incident("b", "t", 1000)], 0);
    expect(dots.map((d) => d.row)).toEqual([0, 0]);
    expect(rows).toEqual([1]);
  });

  test("stacks each lane independently", () => {
    const { rows } = layoutTimeline(
      [incident("a", "t1", 100), incident("b", "t1", 100), incident("c", "t2", 100)],
      0,
    );
    expect(rows).toEqual([2, 1]);
  });

  test("caps the number of rows", () => {
    const many = Array.from({ length: 9 }, (_, i) => incident(`k${i}`, "t", 100));
    const { dots, rows } = layoutTimeline(many, 0);
    expect(Math.max(...dots.map((d) => d.row))).toBe(MAX_ROWS - 1);
    expect(rows).toEqual([MAX_ROWS]);
  });
});