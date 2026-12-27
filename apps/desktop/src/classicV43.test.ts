import { expect, test } from "vitest";
import cards from "../../../content/cards/classic-4944-classes-v43.json";
import old from "../../../content/cards/classic-4944-classes-v42.json";
import { description } from "./cards";
import { renderBatch, groupText } from "./logText";
import type { CardDef } from "./types";
test("v43 literal Misdirection and frozen v42", () => {
  expect(cards).toHaveLength(320);
  // v43 only adds tribe metadata to nine archived dragons.
  const tribeFixed = new Set([
    "EX1_043",
    "EX1_116t",
    "EX1_284",
    "EX1_561",
    "EX1_562",
    "EX1_563",
    "NEW1_023",
    "NEW1_030",
    "ds1_whelptoken",
  ]);
  const withoutRace = (card: unknown) => {
    const clone = { ...(card as Record<string, unknown>) };
    delete clone.race;
    return clone;
  };
  expect(cards.slice(0, old.length).map(withoutRace)).toEqual(
    old.map(withoutRace),
  );
  for (const id of tribeFixed) {
    expect(cards.find((c) => c.id === id)?.race).toBe("Dragon");
    expect(old.find((c) => c.id === id)?.race).toBeUndefined();
  }
  const card = cards.find((c) => c.id === "EX1_533") as CardDef;
  expect(card.cost).toBe(2);
  expect(card.rarity).toBe("Rare");
  expect(description(card)).toBe(
    "奥秘：当一个角色攻击你的英雄时，改为该角色攻击另一个随机角色。",
  );
  expect(
    cards.filter((c) => c.class === "Hunter" && c.collectible),
  ).toHaveLength(25);
});
test("Redirect names remain in both perspectives without a live board", () => {
  const catalog = new Map(cards.map((c) => [c.id, c as unknown as CardDef]));
  for (const viewer of ["One", "Two"] as const) {
    const groups = renderBatch(
      {
        sequence: "1",
        actor: "One",
        events: [
          {
            AttackRedirected: {
              attacker: { Minion: 11 },
              original_defender: { Hero: "Two" },
              defender: { Minion: 12 },
              attacker_card: "CS2_120",
              defender_card: "CS2_200",
              attacker_owner: "One",
              defender_owner: "Two",
            },
          },
        ],
      },
      catalog,
      viewer,
    );
    const text = groups.map(groupText).join("\n");
    expect(text).toContain("淡水鳄");
    expect(text).toContain("石拳食人魔");
    expect(text).toContain("误导");
  }
});
test("Redirect is explicit detail, not a second attack or RNG leak", () => {
  const groups = renderBatch(
    {
      sequence: "1",
      actor: "One",
      events: [
        {
          AttackRedirected: {
            attacker: { Hero: "One" },
            original_defender: { Hero: "Two" },
            defender: { Minion: 1 },
          },
        },
      ],
    },
    new Map(),
    "One",
  );
  const text = groups.map(groupText).join("\n");
  expect(text).toContain("误导");
  expect(text).not.toContain("发起攻击");
  expect(text).not.toContain("rng");
});
