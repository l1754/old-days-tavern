import { describe, it, expect } from "vitest";
import {
  actionTarget,
  newerSnapshot,
  playChoices,
  sameTarget,
  selectedActions,
} from "./actions";
import type { LegalAction } from "./types";

describe("engine-directed action selection", () => {
  const legal: LegalAction[] = [
    { action_id: 0, action: { type: "Concede" } },
    {
      action_id: 1,
      action: {
        type: "PlayCard",
        card: 7,
        target: { Hero: "Two" },
        position: 0,
      },
    },
    {
      action_id: 2,
      action: {
        type: "PlayCard",
        card: 7,
        target: { Hero: "Two" },
        position: 1,
      },
    },
    {
      action_id: 3,
      action: { type: "PlayCard", card: 9, target: null, position: null },
    },
    {
      action_id: 4,
      action: {
        type: "Attack",
        attacker: { Minion: 3 },
        defender: { Minion: 10 },
      },
    },
    { action_id: 5, action: { type: "UseHeroPower", target: { Hero: "Two" } } },
  ];
  it("keeps targets and placements supplied by the engine", () => {
    const options = selectedActions(legal, { kind: "card", handle: 7 });
    expect(options.map((a) => a.action_id)).toEqual([1, 2]);
    expect(options.map((a) => actionTarget(a.action))).toEqual([
      { Hero: "Two" },
      { Hero: "Two" },
    ]);
    expect(selectedActions(legal, { kind: "card", handle: 99 })).toEqual([]);
  });
  it("isolates attacks and hero powers", () => {
    expect(
      selectedActions(legal, { kind: "attack", attacker: { Minion: 3 } }).map(
        (a) => a.action_id,
      ),
    ).toEqual([4]);
    expect(
      selectedActions(legal, { kind: "power" }).map((a) => a.action_id),
    ).toEqual([5]);
    expect(sameTarget({ Hero: "One" }, { Hero: "Two" })).toBe(false);
    expect(sameTarget({ Minion: 3 }, { Hero: "One" })).toBe(false);
  });
  it("offers exactly one branch per Choose One card before any target", () => {
    const branchy: LegalAction[] = [
      {
        action_id: 10,
        action: {
          type: "PlayCard",
          card: 20,
          target: { Minion: 3 },
          position: null,
          choice: "EX1_154a",
        },
      },
      {
        action_id: 11,
        action: {
          type: "PlayCard",
          card: 20,
          target: { Minion: 3 },
          position: null,
          choice: "EX1_154b",
        },
      },
      {
        action_id: 12,
        action: {
          type: "PlayCard",
          card: 20,
          target: { Minion: 4 },
          position: null,
          choice: "EX1_154a",
        },
      },
      { action_id: 13, action: { type: "EndTurn" } },
    ];
    const options = selectedActions(branchy, { kind: "card", handle: 20 });
    expect(playChoices(options)).toEqual(["EX1_154a", "EX1_154b"]);
    expect(playChoices(selectedActions(branchy, { kind: "power" }))).toEqual(
      [],
    );
    // Branch-less actions are untouched by the branch gate.
    expect(playChoices(legal)).toEqual([]);
  });
  it("keeps v28 branch-specific targeting and minion placement engine-directed", () => {
    const legal: LegalAction[] = [
      {
        action_id: 21,
        action: {
          type: "PlayCard",
          card: 30,
          target: null,
          position: 0,
          choice: "NEW1_008a",
        },
      },
      {
        action_id: 22,
        action: {
          type: "PlayCard",
          card: 30,
          target: { Hero: "One" },
          position: 0,
          choice: "NEW1_008b",
        },
      },
      {
        action_id: 23,
        action: {
          type: "PlayCard",
          card: 30,
          target: { Minion: 7 },
          position: 1,
          choice: "NEW1_008b",
        },
      },
      {
        action_id: 24,
        action: {
          type: "PlayCard",
          card: 31,
          target: { Minion: 7 },
          position: null,
          choice: "EX1_155a",
        },
      },
      {
        action_id: 25,
        action: {
          type: "PlayCard",
          card: 31,
          target: { Minion: 8 },
          position: null,
          choice: "EX1_155b",
        },
      },
      {
        action_id: 26,
        action: {
          type: "PlayCard",
          card: 32,
          target: null,
          position: null,
          choice: "EX1_160b",
        },
      },
    ];
    const lore = selectedActions(legal, { kind: "card", handle: 30 });
    expect(playChoices(lore)).toEqual(["NEW1_008a", "NEW1_008b"]);
    expect(
      lore
        .filter(
          (a) =>
            a.action.type === "PlayCard" && a.action.choice === "NEW1_008b",
        )
        .map((a) => actionTarget(a.action)),
    ).toEqual([{ Hero: "One" }, { Minion: 7 }]);
    expect(
      selectedActions(legal, { kind: "card", handle: 31 }).map((a) =>
        actionTarget(a.action),
      ),
    ).toEqual([{ Minion: 7 }, { Minion: 8 }]);
    expect(
      playChoices(selectedActions(legal, { kind: "card", handle: 32 })),
    ).toEqual(["EX1_160b"]);
  });
  it("compares revisions without losing u64 precision", () => {
    const old = {
      game_id: "a",
      observation: { revision: "18446744073709551614" },
    };
    expect(
      newerSnapshot(old, {
        game_id: "a",
        observation: { revision: "18446744073709551615" },
      }),
    ).toBe(true);
    expect(
      newerSnapshot(old, {
        game_id: "a",
        observation: { revision: "18446744073709551613" },
      }),
    ).toBe(false);
  });
});
