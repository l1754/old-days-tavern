/// <reference types="vite/client" />
import { expect, test } from "vitest";
import { displayCardText } from "./cardText";
import modelTexts from "./modelTexts.json";
import archive7234 from "./text7234.json";
import {
  choiceLabel,
  description,
  modelDescription,
  referenceLabel,
} from "./cards";
import type { CardDef, EventBatch } from "./types";
import { groupText, renderBatch } from "./logText";

const futureCard = (extra: Partial<CardDef> = {}): CardDef =>
  ({
    id: "FUTURE_DISPLAY",
    revision: "test",
    name: "$未来$卡$$",
    class: "Neutral",
    kind: "Minion",
    cost: 3,
    attack: 2,
    health: 3,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [],
    ...extra,
  }) as CardDef;

test("display removes every dollar marker and preserves all other characters", () => {
  for (const [raw, expected] of [
    ["", ""],
    ["$$", ""],
    ["$3，$法术$ +2/$5\n$", "3，法术 +2/5\n"],
    ["造成3点伤害。", "造成3点伤害。"],
  ]) {
    expect(displayCardText(raw)).toBe(expected);
    expect(displayCardText(displayCardText(raw))).toBe(expected);
  }
});

test("every card catalogue renders marker-free without changing definitions", () => {
  const catalogues = import.meta.glob<CardDef[]>(
    "../../../content/cards/*.json",
    {
      eager: true,
      import: "default",
    },
  );
  expect(Object.keys(catalogues).length).toBeGreaterThan(0);
  for (const [name, cards] of Object.entries(catalogues)) {
    const before = JSON.stringify(cards);
    const map = new Map(cards.map((card) => [card.id, card]));
    for (const card of cards) {
      expect(
        description(card, (id) => referenceLabel(map, id)),
        `${name}:${card.id}`,
      ).not.toContain("$");
      expect(referenceLabel(map, card.id), `${name}:${card.id}`).not.toContain(
        "$",
      );
    }
    expect(JSON.stringify(cards)).toBe(before);
  }
});

test("all dollar-bearing early return descriptions use the common display wrapper", () => {
  for (const [id, expected] of [
    ["EX1_539", "造成3点伤害，如果你有任何野兽在场上，则改为造成5点伤害。"],
    ["EX1_537", "对一个随从造成5点伤害，并对其相邻的随从造成2点伤害。"],
    ["DS1_183", "对两个随机敌方随从造成3点伤害。"],
    ["DS1_185", "造成2点伤害。"],
  ])
    expect(description(futureCard({ id }))).toBe(expected);
});

test("future generated description and token names are sanitized without input mutation", () => {
  const card = futureCard({
    effects: [{ op: "SummonToken", card: "TOKEN", count: 2 }],
    deathrattle: [{ op: "SummonToken", card: "TOKEN", count: 1 }],
  });
  const before = JSON.stringify(card);
  Object.freeze(card.effects[0]);
  Object.freeze(card.effects);
  Object.freeze(card);
  const text = description(card, () => "$未$来$$随从");
  expect(text).toContain("未来随从");
  expect(text).not.toContain("$");
  expect(JSON.stringify(card)).toBe(before);
  expect(card.name).toBe("$未来$卡$$");
});

test("log card names and unknown ids are display-only sanitized", () => {
  const card = futureCard();
  const event: EventBatch = {
    sequence: "1",
    actor: "One",
    events: [
      { Played: { player: "One", card: card.id } },
      {
        Drawn: {
          player: "One",
          card: "$UNKNOWN$$",
          hand_after: 2,
          deck_after: 20,
        },
      },
    ],
  };
  const before = JSON.stringify(event);
  const text = renderBatch(event, new Map([[card.id, card]]), "One")
    .map(groupText)
    .join("\n");
  expect(text).toContain("未来卡");
  expect(text).toContain("UNKNOWN");
  expect(text).not.toContain("$");
  expect(JSON.stringify(event)).toBe(before);
  expect(card.name).toBe("$未来$卡$$");
});

test("reference names and unknown future choice labels use the same display policy", () => {
  const card = futureCard({ kind: "Weapon", durability: 4 });
  expect(referenceLabel(new Map([[card.id, card]]), card.id)).toBe(
    "未来卡（2/4）",
  );
  expect(referenceLabel(new Map(), "missing")).toBe("未知卡牌");
  expect(choiceLabel("$未来$分支$$3")).toBe("未来分支3");
  expect(choiceLabel("EX1_154a")).toBe("造成3点伤害");
});

test("模型使用对局版本的水元素牌文", () => {
  const text = (revision: string) =>
    modelDescription(futureCard({ id: "CS2_033", revision }));
  expect(text("4944-r1")).toContain("受到水元素伤害");
  expect(text("6284-r1")).toContain("受到水元素伤害");
  expect(text("7234-r1")).toContain("受到该随从伤害");
});

test("三个完整版本的模型牌文保留当期归档及效果数值", () => {
  const pools = import.meta.glob<CardDef[]>(
    [
      "../../../content/cards/classic-4944-classes-v48.json",
      "../../../content/cards/naxx-6284-classes-v2.json",
      "../../../content/cards/gvg-7234-classes-v1.json",
    ],
    { eager: true, import: "default" },
  );
  expect(Object.keys(pools)).toHaveLength(3);
  for (const [file, cards] of Object.entries(pools)) {
    const patch = file.split("-").at(-3)!;
    const texts: Record<string, string> = {
      ...archive7234,
      ...(patch === "4944" || patch === "6284" ? modelTexts[patch] : {}),
    };
    let compared = 0;
    for (const c of cards) {
      expect(c.revision.startsWith(patch + "-")).toBe(true);
      const raw = texts[c.id]?.trim();
      if (!raw) continue;
      expect(modelDescription(c), file + ":" + c.id).toBe(
        raw.replace(/\s+/g, " "),
      );
      compared++;
    }
    expect(compared).toBeGreaterThan(0);
  }
});
