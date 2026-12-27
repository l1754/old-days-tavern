import { expect, test, vi } from "vitest";
import { resolveDrop } from "./battleDrag";
import {
  preferences,
  rememberMatch,
  styleOf,
  toggleStar,
} from "./playPreferences";
import pool from "../../../content/decks/cn-ladder.json";
import type { LegalAction, SavedDeckView } from "./types";

test("all historical presets are grouped without guessing personal strategies", () => {
  for (const decks of Object.values(pool))
    for (const deck of decks) {
      expect(
        styleOf({ ...deck, id: "builtin-" + deck.id }),
        deck.name,
      ).toBeTruthy();
      expect(styleOf(deck)).toBeUndefined();
    }
});
test("favorites and the most recent ten games retain ids, not deck contents", () => {
  let saved = "";
  vi.stubGlobal("localStorage", {
    getItem: () => saved,
    setItem: (_: string, v: string) => {
      saved = v;
    },
  });
  try {
    toggleStar("a");
    for (let i = 0; i < 14; i++)
      rememberMatch(
        {
          id: String(i),
          release_id: "era",
          cards: ["hidden"],
        } as SavedDeckView,
        "Random",
        "",
      );
    expect(preferences().recent).toEqual([
      "13",
      "12",
      "11",
      "10",
      "9",
      "8",
      "7",
      "6",
      "5",
      "4",
    ]);
    expect(preferences().stars).toEqual(["a"]);
    expect(saved).not.toContain("hidden");
    saved = "broken";
    expect(preferences()).toEqual({ stars: [], recent: [] });
  } finally {
    vi.unstubAllGlobals();
  }
});
test("dragging never guesses a target, placement, or branch", () => {
  const opts: LegalAction[] = [0, 1].map((position) => ({
    action_id: position,
    action: { type: "PlayCard", card: 1, target: { Hero: "Two" }, position },
  }));
  const drop = {
    onTable: true,
    position: null,
    target: { Hero: "Two" },
  } as const;
  expect(resolveDrop(opts, drop)).toEqual({
    kind: "pick",
    target: drop.target,
  });
  expect(resolveDrop(opts, { ...drop, onTable: false })).toEqual({
    kind: "cancel",
  });
  expect(resolveDrop(opts, { ...drop, target: { Hero: "One" } })).toEqual({
    kind: "cancel",
  });
  expect(resolveDrop([opts[0]], drop)).toEqual({
    kind: "submit",
    action: opts[0].action,
  });
  expect(
    resolveDrop(
      [
        {
          action_id: 3,
          action: {
            type: "PlayCard",
            card: 2,
            target: null,
            position: null,
            choice: "a",
          },
        },
      ],
      drop,
    ),
  ).toEqual({ kind: "pick", target: null });
});
