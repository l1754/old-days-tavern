import { expect, test } from "vitest";
import cards from "../../../content/cards/classic-4944-classes-v47.json";
import release from "../../../content/releases/classic-4944-classes-v47.json";
import prior from "../../../content/cards/classic-4944-classes-v46.json";
import archive from "../../../content/sources/4944.zhCN.cards.json";
import english from "../../../content/sources/4944.enUS.cards.json";
import { description, keywordChips, raceLabel, raceShortLabel } from "./cards";
import { eligibleDeckChoices, EMPTY_FILTER, filterCards } from "./deckFilter";
import type { CardDef } from "./types";

const definitions = cards as CardDef[];
const byId = new Map(definitions.map((c) => [c.id, c]));
const shaman = archive.filter(
  (c) => c.playerClass === "SHAMAN" && c.collectible && c.type !== "HERO",
);
const added = archive.filter(
  (c) =>
    shaman.some((s) => s.id === c.id) || ["hexfrog", "EX1_tk11"].includes(c.id),
);
const clean = (value: string | undefined) =>
  (value ?? "").replace(/<[^>]*>/g, "").replace(/[$#]/g, "");

test("v47 binds 432 definitions, 357 collectibles and all 25 Shaman cards plus two tokens", () => {
  expect(cards).toHaveLength(432);
  expect(new Set(cards.map((c) => c.id)).size).toBe(432);
  expect(cards.filter((c) => c.collectible)).toHaveLength(357);
  expect(shaman).toHaveLength(25);
  expect(added).toHaveLength(27);
  expect(
    definitions
      .filter((c) => c.class === "Shaman" && c.collectible)
      .map((c) => c.id)
      .sort(),
  ).toEqual(shaman.map((c) => c.id).sort());
  expect(release.release_id).toBe("classic-4944-classes-v47");
  expect(release.ruleset_id).toBe("classic-slice-rules-v109");
  expect(release.rng_version).toBe("splitmix64-v1");
  expect(release.card_ids).toEqual(cards.map((c) => c.id));
});

test("v47 inherited definitions differ only by four authorized Totem races", () => {
  expect(cards.slice(0, prior.length)).toEqual(
    prior.map((c) =>
      ["CS2_050", "CS2_051", "CS2_052", "NEW1_009"].includes(c.id)
        ? { ...c, race: "Totem" }
        : c,
    ),
  );
  expect(raceLabel("Totem")).toBe("图腾");
  expect(raceShortLabel("Totem")).toBe("图");
});

test.each(added.map((raw) => [raw.id, raw] as const))(
  "%s uses exact source text, numbers and rarity rather than modern wording",
  (id, raw) => {
    const card = byId.get(id)!;
    const en = english.find((c) => c.id === id)!;
    expect(card.name).toBe(raw.name);
    expect(description(card)).toBe(clean(raw.text));
    expect(description(card)).not.toMatch(/未知|未实现|待实现|占位|\$|#/);
    for (const field of ["cost", "attack", "health", "durability"] as const)
      expect(card[field]).toBe(raw[field] ?? 0);
    for (const field of [
      "cost",
      "attack",
      "health",
      "durability",
      "type",
      "race",
      "rarity",
      "collectible",
      "playerClass",
    ] as const)
      expect(en[field], id + ":" + field).toEqual(raw[field]);
    expect(card.rarity?.toUpperCase()).toBe(raw.rarity);
    expect(card.race?.toUpperCase()).toBe(raw.race);
    expect(card.collectible).toBe(raw.collectible ?? false);
  },
);

test("Shaman deck filtering exposes all 25 and never noncollectible tokens or other class cards", () => {
  const own = filterCards(
    definitions,
    new Map(),
    { ...EMPTY_FILTER, classFilter: "Own" },
    "Shaman",
  );
  expect(own).toHaveLength(25);
  const rules = {
    class: "Shaman" as const,
    required_size: 30,
    choices: definitions.map((c) => ({
      card_id: c.id,
      max_copies: c.rarity === "Legendary" ? 1 : 2,
    })),
  };
  const eligible = eligibleDeckChoices(definitions, rules, "Shaman").map(
    (choice) => choice.card,
  );
  expect(eligible.filter((c) => c.class === "Shaman")).toHaveLength(25);
  expect(
    eligible.every(
      (c) => c.collectible && ["Shaman", "Neutral"].includes(c.class),
    ),
  ).toBe(true);
  expect(eligible.map((c) => c.id)).not.toContain("hexfrog");
  expect(eligible.map((c) => c.id)).not.toContain("EX1_tk11");
  expect(byId.get("hexfrog")?.race).toBe("Beast");
  expect(byId.get("EX1_tk11")?.race).toBeUndefined();
});

const ops: CardDef["effects"] = [
  { op: "DamageEnemyCharacterAndFreeze", amount: 1 },
  { op: "AncestralSpirit" },
  { op: "GrantWindfury", friendly_only: false },
  { op: "HealFullAndTaunt" },
  { op: "BuffFriendlyCharacterThisTurn", attack: 3 },
  { op: "BuffFriendlyMinionsThisTurn", attack: 3 },
  { op: "DrawWithCostReduction", amount: 3 },
  { op: "BuffFriendlyTotemsHealth", health: 2 },
  { op: "SilenceThenDamage", amount: 1 },
  { op: "DamageRandomRangeEnemyMinions", min: 2, max: 3 },
];
test("TS accepts the ten exact new ops and overload metadata without implementing settlement", () => {
  for (const op of ops)
    expect(cards.flatMap((c) => c.effects)).toContainEqual(op);
  expect(byId.get("EX1_258")?.overload_play_stats).toBe(1);
  expect(byId.get("EX1_567")?.overload).toBe(2);
  expect(keywordChips(byId.get("EX1_567"))).toContain("风怒");
  expect(byId.get("EX1_575")?.end_of_turn).toEqual([{ op: "Draw", count: 1 }]);
});
