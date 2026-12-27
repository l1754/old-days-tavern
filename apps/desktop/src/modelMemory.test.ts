import { expect, test, vi } from "vitest";
const db = vi.hoisted(() => new Map<string, unknown>());
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (
    _cmd: string,
    { slot, write, value }: { slot: string; write: boolean; value: unknown },
  ) => {
    if (write) db.set(slot, structuredClone(value));
    return db.get(slot);
  },
}));
test("relaunch restores separate keys, subscription route and cap without resuming cloud play", async () => {
  const { remember } = await import("./modelMemory");
  const { initialSettings } = await import("./BattleModels");
  const saved = initialSettings();
  saved.mode = "duel";
  saved.limit = 0;
  saved.two.key = "test-battle";
  saved.one = { provider: 0, model: "demo", key: "", base: "chatgpt:demo" };
  await remember("deck", { ...saved.two, key: "test-deck" });
  await remember("battle", saved);
  vi.resetModules();
  const { restoreModels, remembered } = await import("./modelMemory");
  expect(remembered("deck")).toBeUndefined();
  await restoreModels();
  expect(remembered("deck")?.key).toBe("test-deck");
  expect((await import("./BattleModels")).initialSettings()).toEqual({
    ...saved,
    mode: "classic",
  });
});
