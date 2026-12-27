import { test, expect, vi, beforeEach, afterEach } from "vitest";
import {
  recentForm,
  summarizeResults,
  groupResults,
  saveOrigin,
  resumeOrigin,
  finishMatch,
  started,
  results,
  clearResults,
} from "./matchRecords";
import type { Snapshot } from "./types";
beforeEach(() => {
  const data = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (k: string) => data.get(k) ?? null,
    setItem: (k: string, v: string) => data.set(k, v),
    removeItem: (k: string) => data.delete(k),
  });
});
afterEach(() => {
  vi.unstubAllGlobals();
});
function play(id: string) {
  return {
    game_id: id,
    observation: {
      phase: "Playing",
      release: { release_id: "gvg" },
      revision: "5",
      players: [{ class: "Mage" }, { class: "Hunter" }],
      turn: 8,
      hand: ["private"],
    },
  } as unknown as Snapshot;
}
function end(
  game: Snapshot,
  origin: ReturnType<typeof resumeOrigin>,
  outcome: Snapshot["observation"]["outcome"],
) {
  finishMatch(
    {
      ...game,
      observation: { ...game.observation, phase: "Finished", outcome },
    },
    origin,
    "法师",
    "猎人",
  );
}
test("only first finished result counts across poll, primary and backup with fresh transport ids", () => {
  const first = play("a"),
    second = play("b");
  const a = started(first, "冰法", "纯 LLM", "地精大战侏儒");
  finishMatch(first, a, "法师", "猎人");
  end(second, a, "Draw");
  expect(results()).toHaveLength(0);
  saveOrigin(first, a, "5");
  saveOrigin(second, started(second, "机械法", "传统 AI", "地精大战侏儒"), "5");
  end(first, a, { Winner: "One" });
  end(first, a, { Winner: "One" });
  const restored = play("c");
  end(restored, resumeOrigin(restored, true, "gvg"), { Winner: "Two" });
  end(restored, resumeOrigin(restored, false, "gvg"), "Draw");
  expect(results().map((r) => [r.deck, r.result])).toEqual([
    ["机械法", "平局"],
    ["冰法", "胜利"],
  ]);
  expect(JSON.stringify(results())).not.toContain("private");
  clearResults();
  expect(results()).toEqual([]);
  expect(resumeOrigin(restored, true, "gvg")?.deck).toBe("冰法");
});
test("loading finished games does not count and old saves retain one identity", () => {
  const game = play("old");
  end(game, resumeOrigin(game, false, "经典"), { Winner: "Two" });
  const next = play("new");
  end(next, resumeOrigin(next, false, "经典"), "Draw");
  expect(results()).toHaveLength(1);
  expect(results()[0].result).toBe("失败");
  game.observation.phase = "Finished";
  expect(resumeOrigin(game, false, "经典")).toBeNull();
});

test("records split identical deck names by version and count draws without extending streaks", () => {
  const rows = ["胜利", "胜利", "平局", "胜利", "失败"].map((result, i) => ({
    id: String(i),
    deck: "冰法",
    hero: "法师",
    opponent: "猎人",
    version: i === 0 ? "经典" : "地精大战侏儒",
    turn: i + 8,
    time: 100 - i,
    mode: "传统 AI",
    result,
  }));
  expect(summarizeResults(rows)).toMatchObject({
    total: 5,
    rate: 0.6,
    net: 2,
    best: 2,
    average: 10,
    wins: 3,
    draws: 1,
    losses: 1,
  });
  expect(groupResults(rows, "deck").map((g) => g.total)).toEqual([1, 4]);
  expect(groupResults(rows, "opponent")).toHaveLength(1);
  expect(summarizeResults([])).toMatchObject({
    rate: null,
    average: null,
    net: 0,
    best: 0,
  });
});

test("recent changes compare two complete sets only", () => {
  const rows = Array.from({ length: 20 }, (_, i) => ({
    id: String(i),
    deck: "冰法",
    hero: "法师",
    opponent: "猎人",
    version: "经典",
    turn: 8,
    time: 100 - i,
    mode: "传统 AI",
    result: i < 7 ? "胜利" : "失败",
  }));
  expect(recentForm(rows.slice(0, 19)).change).toBeNull();
  expect(recentForm(rows).change).toBe(70);
  expect(recentForm(rows).last[0].id).toBe("9");
  expect(rows[0].id).toBe("0");
});
