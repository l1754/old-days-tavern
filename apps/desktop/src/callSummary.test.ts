import { expect, test } from "vitest";
import { summarizeCalls } from "./BattleHistory";
test("cache rate uses only reported cache samples, including zero hits", () => {
  const row = { viewer: "One" as const, model: "test", turn: 1 };
  const stats = summarizeCalls([
    {
      ...row,
      elapsed_ms: 35,
      answer: { usage: { input: 100, output: 10, cached: 80 } },
    },
    { ...row, elapsed_ms: 15, answer: { usage: { input: 300, cached: 0 } } },
    {
      ...row,
      elapsed_ms: 10,
      retry_reason: "超时",
      answer: { usage: { input: 500, output: 20 } },
    },
    { ...row, failed: true, elapsed_ms: 40 },
  ]);
  expect(stats).toEqual({
    input: 900,
    output: 30,
    cacheBase: 400,
    cached: 80,
    elapsed: 100,
    retries: 1,
  });
  expect(summarizeCalls([row]).input).toBeNull();
});
