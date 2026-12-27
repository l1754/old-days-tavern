import { customProvider } from "./ModelSettings";
import { it, expect } from "vitest";
import { compose, type Pool, type Draft } from "./deckChat";
import { providers } from "./DeckAssistant";
const cards = ["寒冰箭", "火球术", "暴风雪", "烈焰风暴"].map((name) => ({
  id: name,
  name,
  class: "Mage",
  kind: "Spell",
  collectible: true,
}));
const pool = {
  id: "classic",
  cards,
  presets: [
    {
      rules: {
        class: "Mage",
        required_size: 4,
        choices: cards.map((c, i) => ({
          card_id: c.id,
          max_copies: i === 3 ? 1 : 2,
        })),
      },
      cards: [],
    },
  ],
} as unknown as Pool;
const current: Draft = { hero: "Mage", cards: [], name: "法师" };
it("maps a named preset, then replaces cards in a separate draft", () => {
  const decks = [
    {
      id: "builtin-ice",
      release_id: pool.id,
      class: "Mage" as const,
      cards: ["寒冰箭", "寒冰箭", "火球术", "火球术"],
      name: "冰法",
    },
  ];
  const d = compose(pool, decks, current, "帮我组一套冰法")!;
  expect(d.draft.cards).toEqual(decks[0].cards);
  const next = compose(pool, decks, d.draft, "把一张火球术换成暴风雪");
  expect(next?.draft.cards).toEqual(["寒冰箭", "寒冰箭", "火球术", "暴风雪"]);
  expect(decks[0].cards[2]).toBe("火球术");
  expect(compose(pool, decks, current, "机械法")).toBeUndefined();
});
it("validates model and pasted lines against the pool, size and copy limits", () => {
  const d = compose(
    pool,
    [],
    current,
    "寒冰箭 x2\n烈焰风暴 x2\n2 × 火球术\n暴风雪 x1\n不存在 x1\n伪寒冰箭 x1",
    true,
  )!;
  expect(d.draft.cards).toEqual(["寒冰箭", "寒冰箭", "火球术", "火球术"]);
  expect(d.missed).toHaveLength(4);
  expect(compose(pool, [], current, "火球术 x99999999", true)).toBeUndefined();
});
it("offers nine HTTPS providers and local configuration", () => {
  expect(
    new Set(providers.filter((p) => p[1].startsWith("https:")).map((p) => p[0]))
      .size,
  ).toBe(9);
  expect(providers[customProvider][1]).toBe("http://127.0.0.1:11434/v1");
});
