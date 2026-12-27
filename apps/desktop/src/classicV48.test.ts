import { expect, test } from "vitest";
import cards from "../../../content/cards/classic-4944-classes-v48.json";
import prior from "../../../content/cards/classic-4944-classes-v47.json";
import archive from "../../../content/sources/4944.zhCN.cards.json";
import { description } from "./cards";
import { displayCardText } from "./cardText";
import { filterCards, EMPTY_FILTER } from "./deckFilter";
import type { CardDef } from "./types";
test("Classic has all nine classes and preserves prior definitions", () => {
  expect(cards.slice(0, prior.length)).toEqual(prior);
  expect(cards.filter((c) => c.collectible)).toHaveLength(383);
  const own = filterCards(
    cards as CardDef[],
    new Map(),
    { ...EMPTY_FILTER, classFilter: "Own" },
    "Rogue",
  );
  expect(own).toHaveLength(26);
  expect(own.some((c) => c.id === "EX1_131t")).toBe(false);
  for (const card of own) {
    const row = archive.find((r) => r.id === card.id)!;
    expect(row.playerClass).toBe("ROGUE");
    if (row.text)
      expect(description(card), card.id).toBe(
        displayCardText(row.text.replace(/<[^>]*>/g, "").replace(/[$#]/g, "")),
      );
  }
});
