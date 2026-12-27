import { describe, expect, test } from "vitest";
import {
  EMPTY_FILTER,
  filterCards as applyFilters,
  activeFilterCount,
  eligibleDeckChoices,
  type DeckFilterState,
} from "./deckFilter";
import type { CardDef, HeroClass, DeckRules } from "./types";
const filterCards = (
  cards: CardDef[],
  counts: Map<string, number>,
  filter: DeckFilterState,
  heroClass: HeroClass = "Mage",
) => applyFilters(cards, counts, filter, heroClass);

const card = (
  id: string,
  name: string,
  cost: number,
  extra: Partial<CardDef> = {},
): CardDef =>
  ({
    id,
    revision: "test",
    name,
    class: "Neutral",
    kind: "Minion",
    cost,
    attack: cost,
    health: cost,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [],
    ...extra,
  }) as CardDef;

const cards = [
  card("CS2_029", "火球术", 4, { class: "Mage", kind: "Spell", keywords: [] }),
  card("CS2_024", "寒冰箭", 2, { class: "Mage", kind: "Spell" }),
  card("EX1_279", "炎爆术", 10, {
    class: "Mage",
    kind: "Spell",
    rarity: "Legendary",
  }),
  card("CS2_182", "冰风雪人", 4, { attack: 4, health: 5 }),
  card("CS2_122", "团队领袖", 3, { keywords: ["Taunt"] }),
  card("TEST_ZERO", "零费随从", 0),
  card("TEST_SEVEN", "七费随从", 7),
];

describe("deck filters", () => {
  test("class filters intersect own/neutral and every existing condition", () => {
    const pool = [
      ...cards,
      card("WARRIOR", "战士", 4, { class: "Warrior" }),
      card("TOKEN", "衍生", 4, { collectible: false }),
    ];
    expect(
      filterCards(pool, new Map(), { ...EMPTY_FILTER, classFilter: "Own" }).map(
        (c) => c.id,
      ),
    ).toEqual(["CS2_024", "CS2_029", "EX1_279"]);
    expect(
      filterCards(pool, new Map(), {
        ...EMPTY_FILTER,
        classFilter: "Neutral",
      }).every((c) => c.class === "Neutral"),
    ).toBe(true);
    expect(
      filterCards(pool, new Map(), { ...EMPTY_FILTER }).some((c) =>
        ["WARRIOR", "TOKEN"].includes(c.id),
      ),
    ).toBe(false);
    const counts = new Map([["CS2_029", 2]]);
    const exact = {
      ...EMPTY_FILTER,
      classFilter: "Own" as const,
      query: "火球",
      cost: 4,
      kind: "Spell" as const,
      rarity: "Rare" as const,
      keyword: "Taunt",
      onlySelected: true,
      sort: "health" as const,
    };
    const own = card("CS2_029", "火球术", 4, {
      class: "Mage",
      kind: "Spell",
      rarity: "Rare",
      keywords: ["Taunt"],
    });
    expect(
      filterCards([own, ...pool.filter((c) => c.id !== own.id)], counts, exact),
    ).toEqual([own]);
    for (const patch of [
      { query: "不匹配" },
      { cost: 1 },
      { kind: "Weapon" as const },
      { rarity: "Epic" as const },
      { keyword: "Charge" },
      { classFilter: "Neutral" as const },
    ]) {
      expect(filterCards([own], counts, { ...exact, ...patch })).toEqual([]);
    }
    expect(filterCards([own], new Map(), exact)).toEqual([]);
    expect(counts.get("CS2_029")).toBe(2);
    expect(activeFilterCount(exact)).toBe(7);
    expect(activeFilterCount({ ...EMPTY_FILTER })).toBe(0);
    expect(
      filterCards(pool, counts, { ...EMPTY_FILTER }, "Warrior").map(
        (c) => c.id,
      ),
    ).toContain("WARRIOR");
    expect(
      filterCards(pool, counts, { ...EMPTY_FILTER }, "Warrior").some(
        (c) => c.class === "Mage",
      ),
    ).toBe(false);
  });
  test("authoritative choices exclude off-class, tokens, unknown and unimplemented cards without mutating limits", () => {
    const pool = [
      ...cards,
      card("OFF", "异职业", 1, { class: "Warrior" }),
      card("TOKEN", "衍生", 1, { collectible: false }),
      card("UNIMPLEMENTED", "未实现", 1),
    ];
    const rules: DeckRules = {
      class: "Mage",
      required_size: 30,
      choices: [
        { card_id: "CS2_029", max_copies: 2 },
        { card_id: "CS2_182", max_copies: 1 },
        { card_id: "OFF", max_copies: 2 },
        { card_id: "TOKEN", max_copies: 2 },
        { card_id: "MISSING", max_copies: 2 },
      ],
    };
    const before = JSON.stringify(rules);
    const choices = eligibleDeckChoices(pool, rules, "Mage");
    expect(choices.map((c) => [c.card.id, c.max_copies])).toEqual([
      ["CS2_029", 2],
      ["CS2_182", 1],
    ]);
    for (const classFilter of ["OwnAndNeutral", "Own", "Neutral"] as const) {
      expect(
        filterCards(
          choices.map((c) => c.card),
          new Map(),
          { ...EMPTY_FILTER, classFilter },
        ).some((c) =>
          ["OFF", "TOKEN", "MISSING", "UNIMPLEMENTED"].includes(c.id),
        ),
      ).toBe(false);
    }
    expect(JSON.stringify(rules)).toBe(before);
    expect(
      eligibleDeckChoices(pool, { ...rules, choices: [] }, "Mage"),
    ).toEqual([]);
  });
  test("multi-token query matches name or id", () => {
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, query: "火球" }).map(
        (c) => c.id,
      ),
    ).toEqual(["CS2_029"]);
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, query: "cs2 182" }).map(
        (c) => c.id,
      ),
    ).toEqual(["CS2_182"]);
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, query: "冰 箭" }),
    ).toHaveLength(1);
  });

  test("null cost includes all cards; 0..6 select exactly one cost", () => {
    expect(EMPTY_FILTER.cost).toBeNull();
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, cost: null }),
    ).toHaveLength(cards.length);
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, cost: 0 }).map(
        (c) => c.id,
      ),
    ).toEqual(["TEST_ZERO"]);
    const eachCost = Array.from({ length: 7 }, (_, cost) =>
      card(`COST_${cost}`, `费用${cost}`, cost),
    );
    for (let cost = 0; cost <= 6; cost++) {
      expect(
        filterCards(eachCost, new Map(), { ...EMPTY_FILTER, cost }).map(
          (c) => c.id,
        ),
      ).toEqual([`COST_${cost}`]);
    }
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, cost: 4 }).map(
        (c) => c.id,
      ),
    ).toEqual(["CS2_029", "CS2_182"]);
  });

  test("cost 7 includes both 7 and higher costs", () => {
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, cost: 7 }).map(
        (c) => c.id,
      ),
    ).toEqual(["TEST_SEVEN", "EX1_279"]);
  });

  test("kind, rarity and keyword filters compose", () => {
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, kind: "Spell" }).every(
        (c) => c.kind === "Spell",
      ),
    ).toBe(true);
    expect(
      filterCards(cards, new Map(), {
        ...EMPTY_FILTER,
        rarity: "Legendary",
      }).map((c) => c.id),
    ).toEqual(["EX1_279"]);
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, keyword: "Taunt" }).map(
        (c) => c.id,
      ),
    ).toEqual(["CS2_122"]);
    expect(
      filterCards(cards, new Map(), {
        ...EMPTY_FILTER,
        kind: "Spell",
        cost: 4,
      }).map((c) => c.id),
    ).toEqual(["CS2_029"]);
  });

  test("only-selected uses deck counts and sorting is deterministic", () => {
    const counts = new Map([["CS2_182", 2]]);
    expect(
      filterCards(cards, counts, { ...EMPTY_FILTER, onlySelected: true }).map(
        (c) => c.id,
      ),
    ).toEqual(["CS2_182"]);
    expect(
      filterCards(cards, new Map(), { ...EMPTY_FILTER, sort: "attack" })[0].id,
    ).toBe("EX1_279");
    expect(
      filterCards(cards, new Map(), {
        ...EMPTY_FILTER,
        sort: "name",
      })[0].name.localeCompare("冰风雪人", "zh-Hans-CN") <= 0,
    ).toBe(true);
  });

  test("active filter count ignores defaults", () => {
    expect(activeFilterCount(EMPTY_FILTER)).toBe(0);
    expect(
      activeFilterCount({ ...EMPTY_FILTER, cost: null, sort: "name" }),
    ).toBe(0);
    expect(activeFilterCount({ ...EMPTY_FILTER, cost: 0 })).toBe(1);
    expect(activeFilterCount({ ...EMPTY_FILTER, cost: 7 })).toBe(1);
    expect(
      activeFilterCount({
        ...EMPTY_FILTER,
        query: "火球",
        cost: 4,
        kind: "Spell",
      }),
    ).toBe(3);
  });
});
