import { describe, expect, test, vi } from "vitest";
import {
  deckProblem,
  groupDecks,
  cleanupGroups,
  isAbsoluteBackupPath,
  selectableDeck,
} from "./deckLibrary";
import type { DeckLibraryEntry } from "./types";
const { invoke } = vi.hoisted(() => ({
  invoke: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
import { bridge } from "./bridge";
const entry = (extra: Partial<DeckLibraryEntry> = {}): DeckLibraryEntry => ({
  deck: {
    id: "old",
    name: "$用户卡组",
    release_id: "historic-pool",
    class: "Mage",
    cards: ["CARD"],
  },
  usable: true,
  problem: null,
  ...extra,
});
describe("deck library safety and IPC", () => {
  test("groups exact multisets and only cleans within a release, keeping the selected ID", () => {
    const a = entry();
    a.deck.cards = ["X", "Y", "X"];
    const b = entry({
      deck: { ...a.deck, id: "b", name: "B", cards: ["X", "X", "Y"] },
    });
    const c = entry({ deck: { ...a.deck, id: "c", release_id: "new" } });
    const d = entry({ deck: { ...a.deck, id: "d", cards: ["X", "Y", "Y"] } });
    const e = entry({ deck: { ...a.deck, id: "e", class: "Rogue" } });
    const f = entry({ deck: { ...a.deck, id: "f" }, usable: false });
    const groups = groupDecks([a, b, c, d, e, f], "new", "b");
    expect(groups).toHaveLength(5);
    expect(groups[0][0]).toBe(b);
    expect(cleanupGroups(groups)).toEqual([[b.deck, a.deck]]);
    expect(a.deck.cards).toEqual(["X", "Y", "X"]);
    expect(groupDecks([a, c], "new")).toEqual([[a], [c]]);
  });
  test("select retains original release, id, cards and verbatim user name", () => {
    const original = entry();
    expect(selectableDeck(original)).toEqual(original.deck);
    expect(deckProblem(original)).toBeNull();
  });
  test("unsupported pool and unknown classes remain records but cannot be selected", () => {
    const unknown = entry({ deck: { ...entry().deck, class: "FutureClass" } });
    const oldPool = entry({ usable: false, problem: "历史卡池尚不可用" });
    const neutral = entry({ deck: { ...entry().deck, class: "Neutral" } });
    for (const record of [unknown, oldPool, neutral]) {
      expect(selectableDeck(record)).toBeNull();
      expect(deckProblem(record)).toBeTruthy();
    }
    expect(deckProblem(oldPool)).toBe("历史卡池尚不可用");
    expect(unknown.deck.release_id).toBe("historic-pool");
    for (const unknownClass of ["toString", "__proto__", "constructor"]) {
      expect(
        selectableDeck(
          entry({ deck: { ...entry().deck, class: unknownClass } }),
        ),
      ).toBeNull();
    }
  });
  test("restore requires absolute local paths, not codes, URLs or relative paths", () => {
    for (const path of [
      "C:\\backups\\decks.json",
      "D:/backup/decks.txt",
      "\\\\server\\share\\decks.json",
      "/tmp/synthetic/decks.json",
    ])
      expect(isAbsoluteBackupPath(path)).toBe(true);
    for (const path of [
      "decks.json",
      "C:decks.json",
      "https://example.com/decks.json",
      "AAECA...",
      "",
    ])
      expect(isAbsoluteBackupPath(path)).toBe(false);
  });
  test("export passes explicit ids for one record and null for the entire library", async () => {
    invoke.mockClear();
    await bridge.exportDecks(["saved-id"]);
    expect(invoke).toHaveBeenLastCalledWith("export_decks", {
      ids: ["saved-id"],
    });
    await bridge.exportDecks(null);
    expect(invoke).toHaveBeenLastCalledWith("export_decks", { ids: null });
  });
  test("library, restore and open use only the agreed commands", async () => {
    invoke.mockClear();
    await bridge.deckLibraryInfo();
    expect(invoke).toHaveBeenLastCalledWith("deck_library_info");
    await bridge.importDecks("C:/synthetic/decks.json");
    expect(invoke).toHaveBeenLastCalledWith("import_decks", {
      path: "C:/synthetic/decks.json",
    });
    await bridge.openDeckLibraryDirectory();
    expect(invoke).toHaveBeenLastCalledWith("open_deck_library_directory");
  });
});
