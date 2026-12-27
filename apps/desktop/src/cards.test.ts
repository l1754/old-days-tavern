import classicV42Cards from "../../../content/cards/classic-4944-classes-v42.json";
import naxxCards from "../../../content/cards/naxx-6284-classes-v2.json";
import { expect, test } from "vitest";
import { choiceLabel, description, referenceLabel } from "./cards";
import type { CardDef } from "./types";
test("6284 keeps localized expansion rules and the owner-only bow trigger", () => {
  const expansion = naxxCards.filter(
    (c) => c.collectible && c.id.startsWith("FP1_"),
  );
  expect(expansion).toHaveLength(30);
  for (const card of expansion) {
    const text = description(card as CardDef);
    expect(text).toMatch(/[\u4e00-\u9fff]/);
    expect(text).not.toMatch(/[<>$]/);
  }
  expect(
    description(naxxCards.find((c) => c.id === "EX1_536") as CardDef),
  ).toContain("你的奥秘");
});
import classicCards from "../../../content/cards/classic-4944-classes-v2.json";
import resurrectCards from "../../../content/cards/tgt-9786-resurrect-v1.json";
import gvgCards from "../../../content/cards/gvg-7234-slice-v2.json";
import classicV3Cards from "../../../content/cards/classic-4944-classes-v3.json";
import classicV4Cards from "../../../content/cards/classic-4944-classes-v4.json";
import classicV5Cards from "../../../content/cards/classic-4944-classes-v5.json";
import classicV6Cards from "../../../content/cards/classic-4944-classes-v6.json";
import classicV7Cards from "../../../content/cards/classic-4944-classes-v7.json";
import classicV8Cards from "../../../content/cards/classic-4944-classes-v8.json";
import classicV9Cards from "../../../content/cards/classic-4944-classes-v9.json";
import classicV10Cards from "../../../content/cards/classic-4944-classes-v10.json";
import classicV11Cards from "../../../content/cards/classic-4944-classes-v11.json";
import classicV12Cards from "../../../content/cards/classic-4944-classes-v12.json";
import classicV13Cards from "../../../content/cards/classic-4944-classes-v13.json";
import classicV14Cards from "../../../content/cards/classic-4944-classes-v14.json";
import classicV15Cards from "../../../content/cards/classic-4944-classes-v15.json";
import classicV16Cards from "../../../content/cards/classic-4944-classes-v16.json";
import classicV17Cards from "../../../content/cards/classic-4944-classes-v17.json";

import classicV18Cards from "../../../content/cards/classic-4944-classes-v18.json";
import classicV19Cards from "../../../content/cards/classic-4944-classes-v19.json";
import classicV20Cards from "../../../content/cards/classic-4944-classes-v20.json";
import classicV21Cards from "../../../content/cards/classic-4944-classes-v21.json";
import classicV22Cards from "../../../content/cards/classic-4944-classes-v22.json";
import classicV23Cards from "../../../content/cards/classic-4944-classes-v23.json";
import classicV24Cards from "../../../content/cards/classic-4944-classes-v24.json";

import classicV25Cards from "../../../content/cards/classic-4944-classes-v25.json";
import classicV26Cards from "../../../content/cards/classic-4944-classes-v26.json";
import classicV27Cards from "../../../content/cards/classic-4944-classes-v27.json";
import classicV28Cards from "../../../content/cards/classic-4944-classes-v28.json";

import classicV29Cards from "../../../content/cards/classic-4944-classes-v29.json";
import classicV30Cards from "../../../content/cards/classic-4944-classes-v30.json";
import classicV31Cards from "../../../content/cards/classic-4944-classes-v31.json";
import classicV33Cards from "../../../content/cards/classic-4944-classes-v33.json";
import classicV34Cards from "../../../content/cards/classic-4944-classes-v34.json";
import classicV35Cards from "../../../content/cards/classic-4944-classes-v35.json";
import classicV36Cards from "../../../content/cards/classic-4944-classes-v36.json";
import classicV37Cards from "../../../content/cards/classic-4944-classes-v37.json";
import classicV38Cards from "../../../content/cards/classic-4944-classes-v38.json";
import classicV39Cards from "../../../content/cards/classic-4944-classes-v39.json";
import classicV40Cards from "../../../content/cards/classic-4944-classes-v40.json";

import classicV41Cards from "../../../content/cards/classic-4944-classes-v41.json";
test("v41 archived Snake and Freezing text preserves v40", () => {
  expect(classicV41Cards).toHaveLength(317);
  expect(classicV41Cards.slice(0, classicV40Cards.length)).toEqual(
    classicV40Cards,
  );
  expect(
    description(classicV41Cards.find((c) => c.id === "EX1_554") as CardDef),
  ).toBe("奥秘：当你的随从受到攻击时，召唤3条1/1的蛇。");
  expect(
    description(classicV41Cards.find((c) => c.id === "EX1_611") as CardDef),
  ).toBe(
    "奥秘：当一个敌方随从进攻时，将其移回其拥有者的手中，并使其法力值消耗增加（2）点。",
  );
  expect(classicV41Cards.find((c) => c.id === "EX1_554t")?.collectible).toBe(
    false,
  );
});

test("v40 Hunter secrets render exact archived mechanics without modifying v39", () => {
  expect(classicV40Cards).toHaveLength(314);
  expect(classicV40Cards.slice(0, classicV39Cards.length)).toEqual(
    classicV39Cards,
  );
  for (const [id, text] of [
    ["EX1_609", "奥秘：当对手打出随从牌时，对其造成 4 点伤害"],
    ["EX1_610", "奥秘：当你的英雄受到攻击时，对所有敌人造成 2 点伤害"],
  ]) {
    const card = classicV40Cards.find((c) => c.id === id) as CardDef;
    expect(card.collectible).toBe(true);
    expect(description(card)).toBe(text);
  }
});

test("Classic v38 archived status and weapon text preserve v37", () => {
  expect(classicV38Cards).toHaveLength(311);
  expect(classicV38Cards.slice(0, classicV37Cards.length)).toEqual(
    classicV37Cards,
  );
  for (const [id, text] of [
    ["CS2_084", "使一个随从的生命值变为1。"],
    ["EX1_549", "在本回合中，使一只野兽获得+2攻击力并具有免疫。"],
    ["DS1_188", "你的英雄在攻击时具有免疫。"],
  ]) {
    const card = classicV38Cards.find((c) => c.id === id) as CardDef;
    expect(card.collectible).toBe(true);
    expect(description(card)).toBe(text);
  }
});

test("Classic v37 original Beast text and frozen v36 cards", () => {
  expect(classicV37Cards).toHaveLength(308);
  expect(classicV37Cards.slice(0, classicV36Cards.length)).toEqual(
    classicV36Cards,
  );
  for (const [id, text] of [
    ["EX1_531", "每当一个友方野兽死亡时，便获得+2/+1。"],
    ["CS2_237", "每当你召唤一个野兽，抽一张牌。"],
    ["DS1_178", "你的野兽获得冲锋。"],
  ]) {
    const card = classicV37Cards.find((c) => c.id === id) as CardDef;
    expect(card.collectible).toBe(true);
    expect(description(card)).toBe(text);
  }
  const buzzard = classicV37Cards.find((c) => c.id === "CS2_237") as CardDef;
  expect([buzzard.cost, buzzard.attack, buzzard.health]).toEqual([2, 2, 1]);
});

test("Classic v36 Hunter text and preserved predecessor", () => {
  expect(classicV36Cards).toHaveLength(305);
  expect(classicV36Cards.slice(0, classicV35Cards.length)).toEqual(
    classicV35Cards,
  );
  for (const [id, text] of [
    ["EX1_539", "造成3点伤害，如果你有任何野兽在场上，则改为造成5点伤害。"],
    ["DS1_070", "战吼：使一个友方野兽获得+2/+2并获得嘲讽。"],
    ["EX1_537", "对一个随从造成5点伤害，并对其相邻的随从造成2点伤害。"],
  ]) {
    const card = classicV36Cards.find((c) => c.id === id) as CardDef;
    expect(card.collectible).toBe(true);
    expect(description(card)).toBe(text);
  }
});

test("Classic v35 Hunter shows archive abilities and keeps companions noncollectible", () => {
  expect(classicV35Cards).toHaveLength(302);
  for (const [id, text] of [
    ["DS1_175", "你的其他野兽获得+1攻击力。"],
    ["NEW1_031", "随机召唤一个野兽伙伴。"],
    ["NEW1_033", "其他友方随从获得+1攻击力。"],
    ["EX1_538", "战场上每有一个敌方随从，便召唤一个1/1并具有冲锋的猎犬。"],
  ]) {
    const card = classicV35Cards.find((c) => c.id === id) as CardDef;
    expect(description(card)).toBe(text);
  }
  for (const id of ["NEW1_032", "NEW1_033", "NEW1_034", "EX1_538t"]) {
    expect(classicV35Cards.find((c) => c.id === id)).toMatchObject({
      class: "Hunter",
      collectible: false,
      race: "Beast",
    });
  }
  expect(classicV35Cards.slice(0, classicV34Cards.length)).toEqual(
    classicV34Cards,
  );
});

test("Classic v34 Hunter displays three real spells/beasts and hides Hyena from decks", () => {
  expect(classicV34Cards).toHaveLength(295);
  for (const [id, expected] of [
    ["DS1_183", "对两个随机敌方随从造成3点伤害。"],
    ["EX1_617", "随机消灭一个敌方随从。"],
    ["EX1_534", "亡语：召唤两个2/2的土狼。"],
  ]) {
    const card = classicV34Cards.find((c) => c.id === id) as CardDef;
    expect(card).toMatchObject({ class: "Hunter", collectible: true });
    expect(description(card)).toBe(expected);
    expect(classicV33Cards.some((old) => old.id === id)).toBe(false);
  }
  expect(classicV34Cards.find((c) => c.id === "EX1_534t")).toMatchObject({
    class: "Hunter",
    collectible: false,
    race: "Beast",
    rarity: "Rare",
    attack: 2,
    health: 2,
  });
});

test("Classic v33 Hunter displays archived Arcane Shot and King Krush", () => {
  expect(classicV33Cards).toHaveLength(291);
  const shot = classicV33Cards.find((c) => c.id === "DS1_185") as CardDef;
  const krush = classicV33Cards.find((c) => c.id === "EX1_543") as CardDef;
  expect(shot).toMatchObject({ class: "Hunter", cost: 1, rarity: "Free" });
  expect(description(shot)).toBe("造成2点伤害。");
  expect(krush).toMatchObject({
    class: "Hunter",
    cost: 9,
    attack: 8,
    health: 8,
    race: "Beast",
    rarity: "Legendary",
  });
  expect(description(krush)).toContain("冲锋");
  expect(
    classicV31Cards.some((c) => c.id === shot.id || c.id === krush.id),
  ).toBe(false);
});

test("Classic v31 labels Cenarius exact options and distinct Taunt Treant", () => {
  expect(classicV31Cards).toHaveLength(289);
  const mother = classicV31Cards.find((c) => c.id === "EX1_573") as CardDef;
  expect(description(mother)).toContain("其他随从");
  expect(mother.choices?.map((c) => c.id)).toEqual(["EX1_573a", "EX1_573b"]);
  expect(choiceLabel("EX1_573a")).toContain("+2/+2");
  expect(choiceLabel("EX1_573b")).toContain("嘲讽");
  expect(classicV31Cards.find((c) => c.id === "EX1_573t")).toMatchObject({
    keywords: ["Taunt"],
    collectible: false,
    attack: 2,
    health: 2,
  });
  for (const id of ["EX1_573a", "EX1_573b"])
    expect(classicV31Cards.some((c) => c.id === id)).toBe(false);
});

test("Classic v30 distinguishes Soul and Force Treants in labels", () => {
  expect(classicV30Cards).toHaveLength(287);
  const soul = classicV30Cards.find((c) => c.id === "EX1_158") as CardDef;
  const force = classicV30Cards.find((c) => c.id === "EX1_571") as CardDef;
  expect(description(soul)).toContain("亡语");
  expect(description(force)).toContain("回合结束");
  expect(classicV30Cards.find((c) => c.id === "EX1_158t")).toMatchObject({
    keywords: [],
    collectible: false,
    attack: 2,
    health: 2,
  });
  const charged = classicV30Cards.find((c) => c.id === "EX1_tk9") as CardDef;
  expect(charged).toMatchObject({
    keywords: ["Charge"],
    collectible: false,
    attack: 2,
    health: 2,
  });
  expect(description(charged)).toContain("回合结束");
});

test("Classic v29 shows exact druid forms without deckable branches", () => {
  expect(classicV29Cards).toHaveLength(283);
  const claw = classicV29Cards.find((c) => c.id === "EX1_165") as CardDef;
  const ancient = classicV29Cards.find((c) => c.id === "EX1_178") as CardDef;
  expect(claw.choices?.map((b) => b.id)).toEqual(["EX1_165a", "EX1_165b"]);
  expect(ancient.choices?.map((b) => b.id)).toEqual(["EX1_178a", "EX1_178b"]);
  expect(classicV29Cards.find((c) => c.id === "EX1_165t1")).toMatchObject({
    attack: 4,
    health: 4,
    keywords: ["Charge"],
    collectible: false,
  });
  expect(classicV29Cards.find((c) => c.id === "EX1_165t2")).toMatchObject({
    attack: 4,
    health: 6,
    keywords: ["Taunt"],
    collectible: false,
  });
  expect(ancient.choices?.[0].effects).toEqual([
    { op: "ChooseOneSelfBuff", attack: 0, health: 5, taunt: true },
  ]);
  expect(ancient.choices?.[1].effects).toEqual([
    { op: "ChooseOneSelfBuff", attack: 5, health: 0, taunt: false },
  ]);
  expect(description(claw)).toContain("冲锋");
  expect(description(ancient)).toContain("+5攻击力");
  expect(choiceLabel("EX1_165b")).toContain("嘲讽");
  expect(choiceLabel("EX1_178a")).toContain("扎根");
  expect(choiceLabel("EX1_178b")).toContain("拔根");
  for (const id of ["EX1_165a", "EX1_165b", "EX1_178a", "EX1_178b"])
    expect(classicV29Cards.some((c) => c.id === id)).toBe(false);
});

test("Classic v28 shows all three archived choices and excludes branch cards", () => {
  expect(classicV28Cards).toHaveLength(279);
  const power = classicV28Cards.find((c) => c.id === "EX1_160") as CardDef;
  const mark = classicV28Cards.find((c) => c.id === "EX1_155") as CardDef;
  const lore = classicV28Cards.find((c) => c.id === "NEW1_008") as CardDef;
  const panther = classicV28Cards.find((c) => c.id === "EX1_160t") as CardDef;
  expect(classicV27Cards.some((c) => c.id === power.id)).toBe(false);
  expect(power.choices?.map((b) => b.id)).toEqual(["EX1_160a", "EX1_160b"]);
  expect(power.choices?.[0].effects).toEqual([
    { op: "SummonToken", card: "EX1_160t", count: 1 },
  ]);
  expect(power.choices?.[1].effects).toEqual([
    { op: "BuffFriendlyMinions", attack: 1, health: 1 },
  ]);
  expect(mark.choices?.map((b) => b.targeting?.kind)).toEqual([
    "Minion",
    "Minion",
  ]);
  expect(lore.choices?.map((b) => b.targeting?.kind)).toEqual([
    undefined,
    "Character",
  ]);
  expect(panther).toMatchObject({
    class: "Druid",
    cost: 2,
    attack: 3,
    health: 2,
    race: "Beast",
    collectible: false,
  });
  expect(description(power)).toContain("抉择：使你的随从获得+1/+1");
  expect(description(mark)).toContain("+4生命值并具有嘲讽");
  expect(description(lore)).toContain("抽两张牌");
  expect(choiceLabel("EX1_160a")).toContain("3/2");
  expect(choiceLabel("EX1_160b")).toContain("+1/+1");
  expect(choiceLabel("EX1_155a")).toContain("+4攻击力");
  expect(choiceLabel("EX1_155b")).toContain("嘲讽");
  expect(choiceLabel("NEW1_008a")).toBe("抽两张牌");
  expect(choiceLabel("NEW1_008b")).toContain("角色");
  for (const id of [
    "EX1_160a",
    "EX1_160b",
    "EX1_155a",
    "EX1_155b",
    "NEW1_008a",
    "NEW1_008b",
  ])
    expect(classicV28Cards.some((c) => c.id === id)).toBe(false);
});

test("Classic v26 Choose One cards carry public branches and archived wording", () => {
  expect(classicV26Cards).toHaveLength(273);
  const wrath = classicV26Cards.find((c) => c.id === "EX1_154") as CardDef;
  expect(classicV25Cards.some((c) => c.id === wrath.id)).toBe(false);
  expect(wrath).toMatchObject({
    name: "愤怒",
    class: "Druid",
    kind: "Spell",
    cost: 2,
    rarity: "Common",
    collectible: true,
    effects: [],
    // Both archived branches need a minion; the parent card needs no target.
    choices: [
      {
        id: "EX1_154a",
        targeting: { kind: "Minion", requirement: "Required" },
        effects: [{ op: "Damage", amount: 3, target: "Chosen" }],
      },
      {
        id: "EX1_154b",
        targeting: { kind: "Minion", requirement: "Required" },
        effects: [
          { op: "Damage", amount: 1, target: "Chosen" },
          { op: "Draw", count: 1 },
        ],
      },
    ],
  });
  expect(wrath.targeting).toBeUndefined();
  expect(description(wrath)).toBe(
    "抉择：对一个随从造成3点伤害；或者造成1点伤害并抽一张牌。",
  );
  const nourish = classicV26Cards.find((c) => c.id === "EX1_164") as CardDef;
  expect(nourish).toMatchObject({
    name: "滋养",
    class: "Druid",
    kind: "Spell",
    cost: 5,
    rarity: "Rare",
    collectible: true,
    effects: [],
    choices: [
      { id: "EX1_164a", effects: [{ op: "GainTwoManaCrystals" }] },
      { id: "EX1_164b", effects: [{ op: "Draw", count: 3 }] },
    ],
  });
  expect(description(nourish)).toBe("抉择：获得两个法力水晶；或者抽三张牌。");
  // Branch ids are internal options, never deck-building entries.
  for (const branch of ["EX1_154a", "EX1_154b", "EX1_164a", "EX1_164b"]) {
    expect(classicV26Cards.some((c) => c.id === branch)).toBe(false);
  }
});

test("Classic v27 character branches keep the archive wording and order", () => {
  expect(classicV27Cards).toHaveLength(275);
  const starfall = classicV27Cards.find((c) => c.id === "NEW1_007") as CardDef;
  expect(classicV26Cards.some((c) => c.id === starfall.id)).toBe(false);
  expect(starfall).toMatchObject({
    name: "星辰坠落",
    class: "Druid",
    kind: "Spell",
    cost: 5,
    rarity: "Rare",
    collectible: true,
    effects: [],
    // The archive numbers the sweep "a" even though the printed text lists the
    // five-damage clause first.
    choices: [
      {
        id: "NEW1_007a",
        effects: [{ op: "DamageMinions", amount: 2, scope: "Enemy" }],
      },
      {
        id: "NEW1_007b",
        targeting: { kind: "Minion", requirement: "Required" },
        effects: [{ op: "Damage", amount: 5, target: "Chosen" }],
      },
    ],
  });
  expect(starfall.targeting).toBeUndefined();
  expect(description(starfall)).toBe(
    "抉择：对一个随从造成5点伤害；或者对所有敌方随从造成2点伤害。",
  );
  const keeper = classicV27Cards.find((c) => c.id === "EX1_166") as CardDef;
  expect(classicV26Cards.some((c) => c.id === keeper.id)).toBe(false);
  expect(keeper).toMatchObject({
    name: "丛林守护者",
    class: "Druid",
    kind: "Minion",
    cost: 4,
    attack: 2,
    health: 4,
    rarity: "Rare",
    collectible: true,
    effects: [],
    choices: [
      {
        id: "EX1_166a",
        targeting: { kind: "Character", requirement: "Required" },
        effects: [{ op: "Damage", amount: 2, target: "Chosen" }],
      },
      {
        id: "EX1_166b",
        targeting: { kind: "Minion", requirement: "Required" },
        effects: [{ op: "Silence" }],
      },
    ],
  });
  expect(description(keeper)).toBe("抉择：造成2点伤害；或者沉默一个随从。");
  // Branch ids are internal options, never deck-building entries.
  for (const branch of ["NEW1_007a", "NEW1_007b", "EX1_166a", "EX1_166b"]) {
    expect(classicV27Cards.some((c) => c.id === branch)).toBe(false);
  }
});

test("Choose One branch labels follow the archive and fall back to the id", () => {
  expect(choiceLabel("EX1_154a")).toBe("造成3点伤害");
  expect(choiceLabel("EX1_154b")).toBe("造成1点伤害并抽一张牌");
  expect(choiceLabel("EX1_164a")).toBe("获得两个法力水晶");
  expect(choiceLabel("EX1_164b")).toBe("抽三张牌");
  expect(choiceLabel("NEW1_007a")).toBe("对所有敌方随从造成2点伤害");
  expect(choiceLabel("NEW1_007b")).toBe("对一个随从造成5点伤害");
  expect(choiceLabel("EX1_166a")).toBe("造成2点伤害");
  expect(choiceLabel("EX1_166b")).toBe("沉默一个随从");
  expect(choiceLabel("EX1_999x")).toBe("EX1_999x");
});

test("Classic v25 and v31 Swipe display pure 4/1 without altering v24", () => {
  const card = classicV25Cards.find((c) => c.id === "CS2_012") as CardDef;
  expect(classicV24Cards.some((c) => c.id === card.id)).toBe(false);
  expect(classicV25Cards).toHaveLength(271);
  expect(card).toMatchObject({
    name: "横扫",
    class: "Druid",
    kind: "Spell",
    cost: 4,
    rarity: "Common",
    effects: [{ op: "SwipeEnemyCharacters", primary: 4, others: 1 }],
    targeting: { kind: "Character", requirement: "Required" },
  });
  const expected = "对一个敌人造成4点伤害，并对所有其他敌人造成1点伤害。";
  expect(description(card)).toBe(expected);
  const v31Card = classicV31Cards.find((c) => c.id === card.id) as CardDef;
  expect(v31Card).toMatchObject({
    effects: [{ op: "SwipeEnemyCharacters", primary: 4, others: 1 }],
  });
  expect(description(v31Card)).toBe(expected);
  expect(description(card)).not.toContain("$");
  expect(description(v31Card)).not.toContain("$");
});

test("Classic v24 Savagery displays archived wording without rewriting v23", () => {
  const card = classicV24Cards.find((c) => c.id === "EX1_578") as CardDef;
  expect(classicV23Cards.some((c) => c.id === card.id)).toBe(false);
  expect(classicV24Cards).toHaveLength(270);
  expect(card).toMatchObject({
    name: "野蛮之击",
    class: "Druid",
    kind: "Spell",
    cost: 1,
    rarity: "Rare",
    effects: [{ op: "DamageEqualToHeroAttack" }],
    targeting: { kind: "Minion", requirement: "Required" },
  });
  expect(description(card)).toBe("对一个随从造成等同于你的英雄攻击力的伤害。");
});

test("Classic v23 Druid cards show archived text without rewriting v22", () => {
  const old = new Map(
    classicV22Cards.map((card) => [card.id, card as CardDef]),
  );
  const cards = new Map(
    classicV23Cards.map((card) => [card.id, card as CardDef]),
  );
  expect(cards.size).toBe(269);
  expect(old.has("CS2_232") || old.has("EX1_173")).toBe(false);
  const protector = cards.get("CS2_232") as CardDef;
  expect(protector).toMatchObject({
    name: "埃隆巴克保护者",
    class: "Druid",
    kind: "Minion",
    cost: 8,
    attack: 8,
    health: 8,
    rarity: "Common",
    keywords: ["Taunt"],
    collectible: true,
  });
  expect(description(protector)).toBe("嘲讽");
  const starfire = cards.get("EX1_173") as CardDef;
  expect(starfire).toMatchObject({
    name: "星火术",
    class: "Druid",
    kind: "Spell",
    cost: 6,
    rarity: "Common",
    effects: [
      { op: "Damage", amount: 5, target: "Chosen" },
      { op: "Draw", count: 1 },
    ],
    targeting: { kind: "Character", requirement: "Required" },
  });
  expect(description(starfire)).toBe("造成5点伤害，抽一张牌。");
});

test("Classic v83 archive-backed dreams and power chords render and stay unbuildable", () => {
  const cards = new Map(
    classicV18Cards.map((card) => [card.id, card as CardDef]),
  );
  expect(cards.size).toBe(257);
  const ysera = cards.get("EX1_572") as CardDef;
  expect(ysera).toMatchObject({
    name: "伊瑟拉",
    cost: 9,
    attack: 4,
    health: 12,
    race: "Dragon",
    rarity: "Legendary",
    collectible: true,
    end_of_turn: [
      {
        op: "CreateRandomDreamCard",
        cards: ["DREAM_01", "DREAM_02", "DREAM_03", "DREAM_04", "DREAM_05"],
      },
    ],
  });
  expect(description(ysera)).toBe("传说 · 在你的回合结束时，获得一张梦境牌。");
  const chief = cards.get("PRO_001") as CardDef;
  expect(chief).toMatchObject({
    name: "精英牛头人酋长",
    cost: 5,
    attack: 5,
    health: 5,
    rarity: "Legendary",
    collectible: true,
    effects: [
      {
        op: "GiveBothPlayersRandomPowerChord",
        cards: ["PRO_001a", "PRO_001b", "PRO_001c"],
      },
    ],
  });
  expect(description(chief)).toBe(
    "传说 · 战吼：让两位玩家都具有摇滚的能力！（双方各获得一张强力和弦牌）",
  );
  const derived = [
    ["DREAM_01", "欢笑的姐妹", 3, 3, 5, "无法成为法术或英雄技能的目标。"],
    [
      "DREAM_02",
      "伊瑟拉苏醒",
      2,
      0,
      0,
      "对除了伊瑟拉之外的所有角色造成5点伤害。",
    ],
    ["DREAM_03", "翡翠幼龙", 4, 7, 6, "朴实无华，值得信赖。"],
    ["DREAM_04", "梦境", 0, 0, 0, "使一个随从移回其拥有者的手牌。"],
    [
      "DREAM_05",
      "噩梦",
      0,
      0,
      0,
      "使一个随从获得+5/+5，在你的下一个回合开始时，消灭该随从。",
    ],
    ["PRO_001a", "我是鱼人", 4, 0, 0, "召唤三只、四只或者五只1/1的鱼人。"],
    ["PRO_001b", "潜行者的伎俩", 4, 0, 0, "造成4点伤害。抽一张牌。"],
    ["PRO_001c", "部落的力量", 4, 0, 0, "随机召唤一名部落勇士。"],
    ["PRO_001at", "鱼人", 1, 1, 1, "朴实无华，值得信赖。"],
  ] as const;
  for (const [id, name, cost, attack, health, text] of derived) {
    const card = cards.get(id) as CardDef;
    expect(card).toMatchObject({
      name,
      cost,
      attack,
      health,
      collectible: false,
    });
    expect(card.rarity).toBeUndefined();
    expect(card.race).toBe(
      id === "DREAM_03" ? "Dragon" : id === "PRO_001at" ? "Murloc" : undefined,
    );
    expect(description(card)).toBe(text);
  }
  expect(cards.get("DREAM_02")?.effects).toEqual([
    { op: "DamageAllCharactersExceptCard", amount: 5, except: "EX1_572" },
  ]);
  expect(cards.get("DREAM_04")?.targeting).toEqual({
    kind: "Minion",
    requirement: "Required",
  });
  expect(cards.get("DREAM_05")?.targeting).toEqual({
    kind: "Minion",
    requirement: "Required",
  });
  expect(cards.get("PRO_001b")?.targeting).toEqual({
    kind: "Character",
    requirement: "Required",
  });
  expect(cards.get("PRO_001c")?.effects).toEqual([
    {
      op: "SummonRandomHordeChampion",
      cards: ["CS2_121", "EX1_021", "EX1_023", "EX1_110", "EX1_390", "CS2_179"],
    },
  ]);
  expect([...cards.values()].filter((card) => card.collectible)).toHaveLength(
    206,
  );
});

test("Classic v84 four archived Druid spells are buildable and render their exact text", () => {
  const cards = new Map(
    classicV19Cards.map((card) => [card.id, card as CardDef]),
  );
  expect(cards.size).toBe(261);
  expect([...cards.values()].filter((card) => card.collectible)).toHaveLength(
    210,
  );
  const druid = [...cards.values()].filter(
    (card) => card.class === "Druid" && card.collectible,
  );
  expect(druid.map((card) => card.id).sort()).toEqual([
    "CS2_005",
    "CS2_007",
    "CS2_008",
    "EX1_169",
  ]);
  const claw = cards.get("CS2_005") as CardDef;
  expect(claw).toMatchObject({
    name: "爪击",
    cost: 1,
    rarity: "Free",
    kind: "Spell",
    collectible: true,
    effects: [
      { op: "GainHeroAttackThisTurn", amount: 2 },
      { op: "Armor", amount: 2 },
    ],
  });
  expect(description(claw)).toBe(
    "在本回合中，使你的英雄获得 +2 攻击力 · 获得 2 点护甲",
  );
  const touch = cards.get("CS2_007") as CardDef;
  expect(touch).toMatchObject({
    name: "治疗之触",
    cost: 3,
    rarity: "Free",
    collectible: true,
    targeting: { kind: "Character", requirement: "Required" },
    effects: [{ op: "Heal", amount: 8, target: "Chosen" }],
  });
  expect(description(touch)).toBe("恢复 8 点生命");
  const moon = cards.get("CS2_008") as CardDef;
  expect(moon).toMatchObject({
    name: "月火术",
    cost: 0,
    rarity: "Common",
    collectible: true,
    targeting: { kind: "Character", requirement: "Required" },
    effects: [{ op: "Damage", amount: 1, target: "Chosen" }],
  });
  expect(description(moon)).toBe("造成 1 点伤害");
  const innervate = cards.get("EX1_169") as CardDef;
  expect(innervate).toMatchObject({
    name: "激活",
    cost: 0,
    rarity: "Free",
    collectible: true,
    effects: [{ op: "TemporaryMana", amount: 2 }],
  });
  expect(description(innervate)).toBe("本回合获得 2 点法力");
  expect(cards.get("CS2_006")).toBeUndefined();
});

test("Classic v85 three archived Druid spells render with exact costs and effects", () => {
  const cards = new Map(
    classicV20Cards.map((card) => [card.id, card as CardDef]),
  );
  expect(cards.size).toBe(264);
  expect([...cards.values()].filter((card) => card.collectible)).toHaveLength(
    213,
  );
  const mark = cards.get("CS2_009") as CardDef;
  expect(mark).toMatchObject({
    name: "野性印记",
    cost: 2,
    rarity: "Free",
    collectible: true,
    targeting: { kind: "Minion", requirement: "Required" },
    effects: [{ op: "BuffChosenMinionAndTaunt", attack: 2, health: 2 }],
  });
  expect(description(mark)).toBe("使一个随从获得嘲讽和 +2/+2");
  const growth = cards.get("CS2_013") as CardDef;
  expect(growth).toMatchObject({
    name: "野性成长",
    cost: 2,
    rarity: "Free",
    collectible: true,
    effects: [{ op: "GainManaCrystal" }],
  });
  expect(description(growth)).toBe("获得一个空的法力水晶");
  const naturalize = cards.get("EX1_161") as CardDef;
  expect(naturalize).toMatchObject({
    name: "自然平衡",
    cost: 1,
    rarity: "Common",
    collectible: true,
    targeting: { kind: "Minion", requirement: "Required" },
    effects: [{ op: "DestroyChosenMinionOpponentDraws", count: 2 }],
  });
  expect(description(naturalize)).toBe("消灭一个随从 · 你的对手抽 2 张牌");
});

test("Classic v86 Bite and Savage Roar render with archive costs", () => {
  const cards = new Map(
    classicV21Cards.map((card) => [card.id, card as CardDef]),
  );
  expect(cards.size).toBe(266);
  expect([...cards.values()].filter((card) => card.collectible)).toHaveLength(
    215,
  );
  const bite = cards.get("EX1_570") as CardDef;
  expect(bite).toMatchObject({
    name: "撕咬",
    cost: 4,
    rarity: "Rare",
    collectible: true,
    effects: [
      { op: "GainHeroAttackThisTurn", amount: 4 },
      { op: "Armor", amount: 4 },
    ],
  });
  expect(description(bite)).toBe(
    "在本回合中，使你的英雄获得 +4 攻击力 · 获得 4 点护甲",
  );
  const roar = cards.get("CS2_011") as CardDef;
  expect(roar).toMatchObject({
    name: "野蛮咆哮",
    cost: 3,
    rarity: "Common",
    collectible: true,
    effects: [{ op: "BuffCharactersThisTurn", attack: 2 }],
  });
  expect(description(roar)).toBe("在本回合中，使你的所有角色获得 +2 攻击力");
  expect(
    [...cards.values()].filter(
      (card) => card.class === "Druid" && card.collectible,
    ),
  ).toHaveLength(9);
});

test("Classic v82 two collectible cards and five archived inventions render correctly", () => {
  const cards = new Map(
    classicV17Cards.map((card) => [card.id, card as CardDef]),
  );
  const faceless = cards.get("EX1_564") as CardDef;
  expect(faceless).toMatchObject({
    name: "无面操纵者",
    cost: 5,
    attack: 3,
    health: 3,
    rarity: "Epic",
    collectible: true,
    targeting: { kind: "Minion", requirement: "IfAvailable" },
    effects: [{ op: "CopyChosenMinion" }],
  });
  expect(description(faceless)).toBe("战吼：选择另一个随从，成为它的复制");
  const gelbin = cards.get("EX1_112") as CardDef;
  expect(gelbin).toMatchObject({
    name: "格尔宾·梅卡托克",
    cost: 6,
    attack: 6,
    health: 6,
    rarity: "Legendary",
    collectible: true,
    effects: [
      {
        op: "SummonRandomInvention",
        cards: ["Mekka1", "Mekka2", "Mekka3", "Mekka4"],
      },
    ],
  });
  expect(description(gelbin)).toBe("传说 · 战吼：随机召唤一件发明");
  const inventions = [
    ["Mekka1", "导航小鸡", 1, 0, 1, "在你的回合开始时，消灭该随从，并抽3张牌"],
    [
      "Mekka2",
      "修理机器人",
      1,
      0,
      3,
      "在你的回合结束时，随机为一个受伤的角色恢复6点生命值",
    ],
    [
      "Mekka3",
      "壮胆机器人3000型",
      1,
      0,
      4,
      "在你的回合结束时，随机使一个随从获得+1/+1",
    ],
    [
      "Mekka4",
      "变鸡器",
      1,
      0,
      3,
      "在你的回合开始时，随机使另一个随从变形成为小鸡",
    ],
    ["Mekka4t", "小鸡", 0, 1, 1, "朴实无华，值得信赖。"],
  ] as const;
  for (const [id, name, cost, attack, health, text] of inventions) {
    const card = cards.get(id) as CardDef;
    expect(card).toMatchObject({
      name,
      cost,
      attack,
      health,
      collectible: false,
    });
    expect(description(card, (token) => cards.get(token)?.name ?? token)).toBe(
      text,
    );
    expect(card.race).toBe(id === "Mekka4t" ? "Beast" : undefined);
  }
  expect(cards.get("Mekka1")?.start_of_turn).toEqual([
    { op: "DestroySelfAndDraw", count: 3 },
  ]);
  expect(cards.get("Mekka2")?.end_of_turn).toEqual([
    { op: "HealRandomDamagedCharacter", amount: 6 },
  ]);
  expect(cards.get("Mekka3")?.end_of_turn).toEqual([
    { op: "BuffRandomMinion", attack: 1, health: 1 },
  ]);
  expect(cards.get("Mekka4")?.start_of_turn).toEqual([
    { op: "TransformRandomOtherMinion", into: "Mekka4t" },
  ]);
});

test("Classic v81 legends and archived transformation tokens have Chinese descriptions", () => {
  const cards = new Map(
    classicV16Cards.map((card) => [card.id, card as CardDef]),
  );
  const cho = cards.get("EX1_100") as CardDef;
  expect(cho).toMatchObject({
    name: "游学者周卓",
    cost: 2,
    attack: 0,
    health: 4,
    rarity: "Legendary",
    spell_cast_copy_to_opponent: 1,
  });
  expect(description(cho)).toBe(
    "传说 · 每当一个玩家施放一个法术，便将其复制置入另一个玩家的手牌",
  );
  const millhouse = cards.get("NEW1_029") as CardDef;
  expect(millhouse).toMatchObject({
    name: "米尔豪斯·法力风暴",
    cost: 2,
    attack: 4,
    health: 4,
    rarity: "Legendary",
    effects: [{ op: "OpponentSpellsCostZeroNextTurn" }],
  });
  expect(description(millhouse)).toBe(
    "传说 · 战吼：在下个回合中，敌方法术的法力值消耗为（0）点",
  );
  const tinkmaster = cards.get("EX1_083") as CardDef;
  expect(tinkmaster).toMatchObject({
    name: "工匠大师欧沃斯巴克",
    cost: 3,
    attack: 3,
    health: 3,
    rarity: "Legendary",
    effects: [
      {
        op: "TransformRandomOtherMinion",
        devilsaur: "EX1_tk29",
        squirrel: "EX1_tk28",
      },
    ],
  });
  expect(description(tinkmaster, (id) => cards.get(id)?.name ?? id)).toBe(
    "传说 · 战吼：随机使另一个随从变形成为魔暴龙或松鼠",
  );
  expect(cards.get("EX1_tk29")).toMatchObject({
    name: "魔暴龙",
    attack: 5,
    health: 5,
    race: "Beast",
    collectible: false,
  });
  expect(cards.get("EX1_tk28")).toMatchObject({
    name: "松鼠",
    attack: 1,
    health: 1,
    race: "Beast",
    collectible: false,
  });
});

test("Classic v80 four neutral minions retain 4944 stats, race and Chinese text", () => {
  const cards = new Map(
    classicV15Cards.map((card) => [card.id, card as CardDef]),
  );
  const expected = [
    [
      "NEW1_016",
      "船长的鹦鹉",
      "Beast",
      2,
      1,
      1,
      "Epic",
      "战吼：随机将一张海盗牌从你的牌库置入你的手牌",
    ],
    [
      "NEW1_017",
      "鱼人杀手蟹",
      "Beast",
      1,
      1,
      2,
      "Epic",
      "战吼：消灭一个鱼人，并获得+2/+2",
    ],
    [
      "EX1_062",
      "老瞎眼",
      "Murloc",
      4,
      2,
      4,
      "Legendary",
      "传说 · 冲锋 · 战场上每有一个其他鱼人，便获得+1攻击力",
    ],
    [
      "EX1_076",
      "小个子召唤师",
      undefined,
      2,
      2,
      2,
      "Rare",
      "在每个回合中，你使用的第一张随从牌的法力值消耗减少（1）点",
    ],
  ] as const;
  for (const [id, name, race, cost, attack, health, rarity, text] of expected) {
    const card = cards.get(id);
    expect(card).toMatchObject({ name, cost, attack, health, rarity });
    expect(card?.race).toBe(race);
    expect(description(card as CardDef)).toBe(text);
  }
  expect(cards.get("NEW1_016")?.effects).toEqual([
    { op: "DrawRandomPirateFromDeck" },
  ]);
  expect(cards.get("NEW1_017")).toMatchObject({
    targeting: { kind: "Minion", requirement: "IfAvailable" },
    effects: [{ op: "DestroyMurlocAndGainStats", attack: 2, health: 2 }],
  });
  expect(cards.get("EX1_062")?.murloc_other_attack_aura).toBe(1);
  expect(cards.get("EX1_076")?.first_minion_cost_discount).toBe(1);
});

test("Classic v79 five tribal minions preserve race and descriptions", () => {
  const cards = new Map(
    classicV14Cards.map((card) => [card.id, card as CardDef]),
  );
  const expected = [
    [
      "EX1_508",
      "暗鳞先知",
      "Murloc",
      1,
      1,
      1,
      "Common",
      "所有其他鱼人获得+1攻击力",
    ],
    [
      "EX1_509",
      "鱼人招潮者",
      "Murloc",
      1,
      1,
      2,
      "Rare",
      "每当有一个鱼人被召唤，便获得+1攻击力",
    ],
    ["EX1_507", "鱼人领军", "Murloc", 3, 3, 3, "Epic", "所有其他鱼人获得+2/+1"],
    [
      "EX1_103",
      "寒光先知",
      "Murloc",
      3,
      2,
      3,
      "Rare",
      "战吼：使所有其他鱼人获得+2生命值",
    ],
    [
      "NEW1_027",
      "南海船长",
      "Pirate",
      3,
      3,
      3,
      "Epic",
      "你的其他海盗获得+1/+1",
    ],
  ] as const;
  for (const [id, name, race, cost, attack, health, rarity, text] of expected) {
    const card = cards.get(id);
    expect(card).toMatchObject({ name, race, cost, attack, health, rarity });
    expect(description(card as CardDef)).toBe(text);
  }
  expect(cards.get("EX1_103")?.effects).toEqual([
    { op: "BuffOtherMurlocsHealth", amount: 2 },
  ]);
  expect(cards.get("EX1_509")?.murloc_summon_attack).toBe(1);
  expect(cards.get("NEW1_027")?.race_other_friendly_only).toBe(true);
  expect(cards.get("EX1_508")?.race_other_friendly_only ?? false).toBe(false);
});

test("Classic v78 five neutral cards use 4944 texts and targeting", () => {
  const cards = new Map(
    classicV13Cards.map((card) => [card.id, card as CardDef]),
  );
  const cult = cards.get("EX1_595") as CardDef;
  expect(cult).toMatchObject({
    cost: 4,
    attack: 4,
    health: 2,
    rarity: "Common",
    friendly_minion_death_draw: 1,
    effects: [],
  });
  expect(description(cult)).toBe("每当你的其他随从死亡时，抽一张牌。");
  expect(description(cult)).not.toContain("战吼");
  const alchemist = cards.get("EX1_059") as CardDef;
  expect(alchemist).toMatchObject({
    cost: 2,
    attack: 2,
    health: 2,
    rarity: "Rare",
    targeting: { kind: "Minion", requirement: "IfAvailable" },
  });
  expect(description(alchemist)).toBe("战吼：使一个随从的攻击力和生命值互换");
  const golem = cards.get("EX1_089") as CardDef;
  expect(golem).toMatchObject({
    cost: 3,
    attack: 4,
    health: 2,
    rarity: "Rare",
    keywords: ["Charge"],
  });
  expect(description(golem)).toBe("冲锋 · 战吼：使你的对手获得一个法力水晶");
  for (const [id, cost, attack, health] of [
    ["EX1_049", 2, 3, 2],
    ["EX1_057", 4, 5, 4],
  ] as const) {
    const card = cards.get(id) as CardDef;
    expect(card).toMatchObject({
      cost,
      attack,
      health,
      rarity: "Common",
      targeting: { kind: "Minion", requirement: "IfAvailable" },
      effects: [{ op: "ReturnOtherFriendlyMinionToHand" }],
    });
    expect(description(card)).toBe("战吼：使一个友方随从从战场上移回你的手牌");
  }
});

test("Classic v77 Alarm-o-Bot and Flesheating Ghoul use 4944 text", () => {
  const cards = new Map(
    classicV12Cards.map((card) => [card.id, card as CardDef]),
  );
  const label = (id: string) => description(cards.get(id) as CardDef);
  expect(label("EX1_006")).toContain(
    "随机将你的手牌中的一张随从牌与该随从交换",
  );
  expect(label("tt_004")).toContain("每当一个随从死亡");
});

test("Classic v76 Deathwing and King Mukla use 4944 text", () => {
  const cards = new Map(
    classicV11Cards.map((card) => [card.id, card as CardDef]),
  );
  const label = (id: string) => description(cards.get(id) as CardDef);
  expect(label("NEW1_030")).toContain("弃掉你的手牌");
  expect(label("NEW1_030")).toContain("消灭所有其他随从");
  expect(label("EX1_014")).toContain("获得2个香蕉");
});

test("Classic v75 Mad Bomber uses 4944 random-other-character text", () => {
  const cards = new Map(
    classicV10Cards.map((card) => [card.id, card as CardDef]),
  );
  const label = description(cards.get("EX1_082") as CardDef);
  expect(label).toContain("随机分配于其他角色身上");
  expect(label).toContain("3");
});

test("Classic v74 conditional control and adjacent spell damage use 4944 text", () => {
  const cards = new Map(
    classicV9Cards.map((card) => [card.id, card as CardDef]),
  );
  const label = (id: string) =>
    description(
      cards.get(id) as CardDef,
      (token) => cards.get(token)?.name ?? token,
    );
  expect(label("EX1_085")).toContain("4个或者更多随从");
  expect(label("EX1_085")).toContain("随机控制其中一个");
  expect(label("EX1_584")).toContain("使相邻的随从获得法术伤害+1");
});

test("Classic v73 Illidan and Spiteful Smith use 4944 Chinese text", () => {
  const cards = new Map(
    classicV8Cards.map((card) => [card.id, card as CardDef]),
  );
  const label = (id: string) =>
    description(
      cards.get(id) as CardDef,
      (token) => cards.get(token)?.name ?? token,
    );
  expect(label("EX1_614")).toBe(
    "传说 · 每当你使用一张牌，召唤一个埃辛诺斯之焰",
  );
  expect(label("CS2_221")).toBe("激怒：你的武器获得+2攻击力。");
});

test("Classic v72 public heal and Secret triggers use 4944 Chinese text", () => {
  const cards = new Map(
    classicV7Cards.map((card) => [card.id, card as CardDef]),
  );
  expect(description(cards.get("EX1_001") as CardDef)).toBe(
    "每当一个角色获得治疗时，便获得+2攻击力。",
  );
  expect(description(cards.get("EX1_080") as CardDef)).toBe(
    "每当有一张奥秘牌被使用时，便获得+1/+1。",
  );
});

test("Classic v71 Blood Knight keeps archived all-minion Shield wording", () => {
  const knight = classicV6Cards.find((card) => card.id === "EX1_590");
  expect(knight).toBeDefined();
  expect(description(knight as CardDef)).toBe(
    "战吼：所有随从失去圣盾。每有一个随从失去圣盾，便获得+3/+3。",
  );
});

test("Classic v70 minion cost auras retain archived Chinese wording", () => {
  const cards = new Map(
    classicV5Cards.map((card) => [card.id, card as CardDef]),
  );
  expect(description(cards.get("EX1_616") as CardDef)).toBe(
    "召唤所有随从的法力值消耗增加（1）点。",
  );
  expect(description(cards.get("CS2_227") as CardDef)).toBe(
    "你的随从牌的法力值消耗增加（3）点。",
  );
});

test("Classic v69 start-of-turn cards show archived trigger wording", () => {
  const cards = new Map(
    classicV4Cards.map((card) => [card.id, card as CardDef]),
  );
  const label = (id: string) => description(cards.get(id) as CardDef);
  expect(label("EX1_102")).toBe("在你的回合开始时，对一个随机敌人造成2点伤害");
  expect(label("EX1_557")).toBe(
    "传说 · 在你的回合开始时，你有50%的几率额外抽一张牌",
  );
  expect(label("NEW1_021")).toBe("在你的回合开始时，消灭所有随从");
});

test("Classic v68 neutral batch keeps archived wording", () => {
  const cards = new Map(
    classicV3Cards.map((card) => [card.id, card as CardDef]),
  );
  const tokenName = (id: string) => cards.get(id)?.name ?? id;
  const label = (id: string) =>
    description(cards.get(id) as CardDef, tokenName);
  expect(label("NEW1_020")).toBe("每当你施放一个法术，对所有随从造成1点伤害");
  expect(label("NEW1_026")).toBe("每当你施放一个法术，召唤一个紫罗兰学徒");
  expect(label("EX1_055")).toBe(
    "在本回合中，每当你施放一个法术，便获得+2攻击力",
  );
  expect(label("EX1_298")).toBe(
    "传说 · 无法攻击 · 在你的回合结束时，对一个随机敌人造成8点伤害",
  );
});

test("GvG Shredder retains its archived random-two-cost deathrattle", () => {
  const shredder = gvgCards.find((card) => card.id === "GVG_096");
  expect(shredder).toBeDefined();
  expect(description(shredder as CardDef)).toBe("亡语：随机召唤一个 2 费随从");
});

test("Ice Barrier describes delayed secret armor", () => {
  const card: CardDef = {
    id: "EX1_289",
    revision: "4944-r1",
    name: "寒冰护体",
    class: "Mage",
    kind: "Spell",
    cost: 3,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [],
    secret: { trigger: "HeroAttackedArmor", amount: 8 },
  };
  expect(description(card)).toBe("奥秘：当你的英雄受到攻击时，获得 8 点护甲");
});

test("Antonidas names fixed Fireball generation separately from drawing", () => {
  const card: CardDef = {
    id: "EX1_559",
    revision: "4944-r1",
    name: "大法师安东尼达斯",
    class: "Mage",
    kind: "Minion",
    cost: 7,
    attack: 5,
    health: 7,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [],
    spell_cast_add_card: "CS2_029",
  };
  expect(description(card)).toBe(
    "每当你施放一个法术，将一张火球术置入你的手牌",
  );
});

test("Commanding Shout describes temporary floor and one draw", () => {
  const card: CardDef = {
    id: "NEW1_036",
    revision: "4944-r1",
    name: "命令怒吼",
    class: "Warrior",
    kind: "Spell",
    cost: 2,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "CommandingShout" }],
  };
  expect(description(card)).toBe(
    "本回合你的随从生命值无法降到1点以下。抽一张牌。",
  );
});

test("classic spell text describes conditional destruction and spell summons", () => {
  const spell: CardDef = {
    id: "CS2_108",
    revision: "4944-r1",
    name: "斩杀",
    class: "Warrior",
    kind: "Spell",
    cost: 1,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "DestroyDamagedEnemyMinion" }],
  };
  expect(description(spell)).toBe("消灭一个受伤的敌方随从");
  expect(
    description(
      {
        ...spell,
        effects: [{ op: "SummonToken", card: "CS2_mirror", count: 2 }],
      },
      () => "镜像",
    ),
  ).toBe("召唤 2 个镜像");
});

test("equipping battlecry renders referenced weapon stats without internal identifiers", () => {
  const weapon: CardDef = {
    id: "EX1_398t",
    revision: "4944-r1",
    name: "战斧",
    class: "Warrior",
    kind: "Weapon",
    cost: 1,
    attack: 2,
    health: 0,
    durability: 2,
    collectible: false,
    keywords: [],
    effects: [],
  };
  const body: CardDef = {
    ...weapon,
    id: "EX1_398",
    name: "阿拉希武器匠",
    kind: "Minion",
    cost: 4,
    attack: 3,
    health: 3,
    durability: 0,
    collectible: true,
    effects: [{ op: "EquipWeapon", card: weapon.id }],
  };
  const cards = new Map([
    [weapon.id, weapon],
    [body.id, body],
  ]);
  expect(description(body, (id) => referenceLabel(cards, id))).toBe(
    "战吼：装备战斧（2/2）",
  );
  expect(description(body)).toBe("战吼：装备一把武器");
  expect(
    description({ ...body, effects: [], keywords: ["FreezeOnDamage"] }),
  ).toBe("冻结任何受到该随从伤害的角色");
  expect(
    description({
      ...body,
      kind: "Spell",
      effects: [{ op: "DamageRandomEnemyMinions", amount: 2, count: 2 }],
    }),
  ).toBe("对 2 个随机敌方随从各造成 2 点伤害");
  expect(
    description({
      ...body,
      kind: "Spell",
      effects: [{ op: "DrawForDamagedFriendlyCharacters" }],
    }),
  ).toBe("每有一个受伤的友方角色，便抽一张牌");
  expect(description({ ...body, effects: [], spell_cost_discount: 1 })).toBe(
    "你的法术的法力值消耗减少 1 点",
  );
});

test("renders both minion damage triggers", () => {
  const body: CardDef = {
    id: "EX1_402",
    revision: "4944-r1",
    name: "铸甲师",
    class: "Warrior",
    kind: "Minion",
    cost: 2,
    attack: 1,
    health: 4,
    durability: 0,
    collectible: true,
    effects: [],
    keywords: [],
  };
  expect(description({ ...body, friendly_minion_damage_armor: 1 })).toBe(
    "每当一个友方随从受到伤害，获得 1 点护甲值",
  );
  expect(description({ ...body, self_damage_attack: 3 })).toBe(
    "每当该随从受到伤害，获得 +3 攻击力",
  );
  expect(description({ ...body, self_damage_draw: 1 })).toBe(
    "每当该随从受到伤害，抽 1 张牌",
  );
  expect(description({ ...body, minion_damage_attack: 1 })).toBe(
    "每当一个随从受到伤害，获得 +1 攻击力",
  );
});

test("describes conditional damage without hiding its threshold or armor basis", () => {
  const spell: CardDef = {
    id: "EX1_410",
    revision: "4944-r1",
    name: "盾牌猛击",
    class: "Warrior",
    kind: "Spell",
    cost: 1,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "DamageEqualToArmor" }],
  };
  expect(description(spell)).toBe("对一个随从造成等同于你的护甲值的伤害");
  expect(
    description({
      ...spell,
      effects: [
        {
          op: "DamageByHeroHealth",
          threshold: 12,
          amount: 4,
          low_health_amount: 6,
        },
      ],
    }),
  ).toBe("造成 4 点伤害；如果你的生命值不高于 12 点，则改为 6 点");
});

test("describes Slam as a single survival-conditional effect", () => {
  const card: CardDef = {
    id: "EX1_391",
    revision: "4944-r1",
    name: "猛击",
    class: "Warrior",
    kind: "Spell",
    cost: 2,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "DamageAndDrawIfSurvives", amount: 2 }],
  };
  expect(description(card)).toBe(
    "对一个随从造成 2 点伤害；如果它依然存活，则抽一张牌",
  );
});

test("describes attack enchantment followed by damage for spell and battlecry", () => {
  const card: CardDef = {
    id: "EX1_607",
    revision: "4944-r1",
    name: "怒火中烧",
    class: "Warrior",
    kind: "Spell",
    cost: 0,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "GainAttackAndDamage", attack: 2, damage: 1 }],
  };
  expect(description(card)).toBe(
    "使一个随从获得 +2 攻击力，并对其造成 1 点伤害",
  );
  expect(description({ ...card, kind: "Minion" })).toBe(
    "战吼：使一个随从获得 +2 攻击力，并对其造成 1 点伤害",
  );
});

test("describes enrage independently of permanent attack and charge", () => {
  const card: CardDef = {
    id: "EX1_414",
    revision: "4944-r1",
    name: "Grommash",
    class: "Warrior",
    kind: "Minion",
    cost: 8,
    attack: 4,
    health: 9,
    durability: 0,
    collectible: true,
    rarity: "Legendary",
    keywords: ["Charge"],
    effects: [],
    damaged_attack: 6,
  };
  expect(description(card)).toContain("冲锋");
  expect(description(card)).toContain("激怒：+6 攻击力");
  expect(description({ ...card, damaged_attack: 0 })).not.toContain("激怒");
});

test("describes Ice Lance as exclusive frozen-condition branches", () => {
  const card: CardDef = {
    id: "CS2_031",
    revision: "4944-r1",
    name: "冰枪术",
    class: "Mage",
    kind: "Spell",
    cost: 1,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "FreezeOrDamageIfFrozen", amount: 4 }],
  };
  expect(description(card)).toBe(
    "冻结一个角色；如果它已经被冻结，则改为造成 4 点伤害",
  );
});

test("describes untargeted Arcane Missiles without undefined text", () => {
  const card: CardDef = {
    id: "EX1_277",
    revision: "4944-r1",
    name: "奥术飞弹",
    class: "Mage",
    kind: "Spell",
    cost: 1,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    rarity: "Free",
    keywords: [],
    effects: [{ op: "DamageRandomMissiles", count: 3 }],
  };
  expect(description(card)).toBe("造成 3 点伤害，随机分配给敌方角色");
});

test("describes Cone of Cold primary and adjacent minions", () => {
  const card: CardDef = {
    id: "EX1_275",
    revision: "4944-r1",
    name: "冰锥术",
    class: "Mage",
    kind: "Spell",
    cost: 4,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    rarity: "Common",
    keywords: [],
    effects: [{ op: "DamageAndFreezeAdjacent", amount: 1 }],
  };
  expect(description(card)).toBe(
    "对一个随从及其相邻随从造成 1 点伤害，并冻结它们",
  );
});

test("describes Gorehowl attack cost independently of weapon durability", () => {
  const card: CardDef = {
    id: "EX1_411",
    revision: "4944-r1",
    name: "血吼",
    class: "Warrior",
    kind: "Weapon",
    cost: 7,
    attack: 7,
    health: 0,
    durability: 1,
    collectible: true,
    rarity: "Epic",
    keywords: [],
    effects: [],
    minion_attack_reduces_attack: true,
  };
  expect(description(card)).toBe("攻击随从时消耗1点攻击力而非耐久度");
  expect(
    description({ ...card, minion_attack_reduces_attack: false }),
  ).not.toContain("攻击随从");
});

test("Brawl describes random survival without asking for a target", () => {
  const card: CardDef = {
    id: "EX1_407",
    revision: "4944-r1",
    name: "绝命乱斗",
    class: "Warrior",
    kind: "Spell",
    cost: 5,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    rarity: "Epic",
    keywords: [],
    effects: [{ op: "DestroyAllMinionsExceptRandomOne" }],
  };
  expect(description(card)).toBe("随机保留一个随从，消灭其他所有随从");
});

test("historical Charge text grants permanent attack and Charge to a friendly body", () => {
  const card: CardDef = {
    id: "CS2_103",
    revision: "4944-r1",
    name: "冲锋",
    class: "Warrior",
    kind: "Spell",
    cost: 3,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    rarity: "Free",
    keywords: [],
    effects: [{ op: "GainAttackAndCharge", attack: 2 }],
    targeting: { kind: "Minion", requirement: "Required" },
  };
  expect(description(card)).toBe("使一个友方随从获得+2攻击力和冲锋");
});

test("Rampage describes the damaged-body stat increase", () => {
  const card: CardDef = {
    id: "CS2_104",
    revision: "4944-r1",
    name: "狂暴",
    class: "Warrior",
    kind: "Spell",
    cost: 2,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    rarity: "Common",
    keywords: [],
    effects: [{ op: "BuffDamagedMinion", attack: 3, health: 3 }],
    targeting: { kind: "Minion", requirement: "Required" },
  };
  expect(description(card)).toBe("使一个受伤的随从获得+3/+3");
});

test("Shattered Sun Cleric describes a friendly stat battlecry", () => {
  const card: CardDef = {
    id: "EX1_019",
    revision: "4944-r1",
    name: "破碎残阳祭司",
    class: "Neutral",
    kind: "Minion",
    cost: 3,
    attack: 3,
    health: 2,
    durability: 0,
    collectible: true,
    rarity: "Common",
    keywords: [],
    effects: [{ op: "BuffFriendlyMinion", attack: 1, health: 1 }],
    targeting: { kind: "Minion", requirement: "IfAvailable" },
  };
  expect(description(card)).toBe("战吼：使一个友方随从获得+1/+1");
});

test("Thalnos displays spell damage and death draw together", () => {
  const card: CardDef = {
    id: "EX1_012",
    revision: "4944-r1",
    name: "血法师萨尔诺斯",
    class: "Neutral",
    kind: "Minion",
    cost: 2,
    attack: 1,
    health: 1,
    durability: 0,
    collectible: true,
    rarity: "Legendary",
    keywords: [],
    spell_damage: 1,
    effects: [],
    deathrattle: [{ op: "Draw", count: 1 }],
  };
  expect(description(card)).toBe("传说 · 法术伤害 +1 · 亡语：抽 1 张牌");
});

test("Alexstrasza describes setting remaining health without damage or healing", () => {
  const card: CardDef = {
    id: "EX1_561",
    revision: "4944-r1",
    name: "阿莱克丝塔萨",
    class: "Neutral",
    kind: "Minion",
    cost: 9,
    attack: 8,
    health: 8,
    durability: 0,
    collectible: true,
    rarity: "Legendary",
    keywords: [],
    effects: [{ op: "SetHeroHealth", health: 15 }],
    targeting: { kind: "Hero", requirement: "IfAvailable" },
  };
  expect(description(card)).toBe("传说 · 战吼：使一个英雄的剩余生命值成为 15");
});

test("Big Game Hunter text states the inclusive attack threshold", () => {
  const card: CardDef = {
    id: "EX1_005",
    revision: "4944-r1",
    name: "王牌猎人",
    class: "Neutral",
    kind: "Minion",
    cost: 3,
    attack: 4,
    health: 2,
    durability: 0,
    collectible: true,
    rarity: "Epic",
    keywords: [],
    effects: [{ op: "DestroyMinionWithAttackAtLeast", attack: 7 }],
    targeting: { kind: "Minion", requirement: "IfAvailable" },
  };
  expect(description(card)).toBe("战吼：消灭一个攻击力大于或等于 7 的随从");
});

test("Black Knight text retains the enemy-only taunt restriction", () => {
  const card: CardDef = {
    id: "EX1_002",
    revision: "4944-r1",
    name: "黑骑士",
    class: "Neutral",
    kind: "Minion",
    cost: 6,
    attack: 4,
    health: 5,
    durability: 0,
    collectible: true,
    rarity: "Legendary",
    keywords: [],
    effects: [{ op: "DestroyEnemyTauntMinion" }],
    targeting: { kind: "Minion", requirement: "IfAvailable" },
  };
  expect(description(card)).toBe("传说 · 战吼：消灭一个具有嘲讽的敌方随从");
});

test("Raging Worgen describes conditional Windfury rather than native Windfury", () => {
  const card: CardDef = {
    id: "EX1_412",
    revision: "4944-r1",
    name: "暴怒的狼人",
    class: "Neutral",
    kind: "Minion",
    cost: 3,
    attack: 3,
    health: 3,
    durability: 0,
    collectible: true,
    rarity: "Common",
    keywords: [],
    effects: [],
    damaged_attack: 1,
    damaged_windfury: true,
  };
  expect(description(card)).toBe("激怒：+1 攻击力并具有风怒");
});

test("describes friendly group healing as an untargeted battlecry", () => {
  const c: CardDef = {
    id: "DS1_055",
    revision: "4944-r1",
    name: "暗鳞治愈者",
    class: "Neutral",
    kind: "Minion",
    cost: 5,
    attack: 4,
    health: 5,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "HealFriendlyCharacters", amount: 2 }],
  };
  expect(description(c)).toBe("战吼：为所有友方角色恢复 2 点生命");
});

test("describes spell-cast draw without an implicit target", () => {
  const c: CardDef = {
    id: "EX1_095",
    revision: "4944-r1",
    name: "加基森拍卖师",
    class: "Neutral",
    kind: "Minion",
    cost: 5,
    attack: 4,
    health: 4,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [],
    spell_cast_draw: 1,
  };
  expect(description(c)).toBe("每当你施放一个法术，抽 1 张牌");
});

test("describes source-bound self-damage as a battlecry", () => {
  const c: CardDef = {
    id: "CS2_181",
    revision: "4944-r1",
    name: "负伤剑圣",
    class: "Neutral",
    kind: "Minion",
    cost: 3,
    attack: 4,
    health: 7,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "DamageSelf", amount: 4 }],
  };
  expect(description(c)).toBe("战吼：对自身造成 4 点伤害");
});

test("summon battlecries render localized token names without internal ids", () => {
  for (const [id, token, name] of [
    ["CS2_196", "CS2_boar", "野猪"],
    ["EX1_025", "EX1_025t", "机械幼龙"],
    ["EX1_506", "EX1_506a", "鱼人斥候"],
    ["CS2_151", "CS2_152", "侍从"],
  ]) {
    const card: CardDef = {
      id,
      revision: "4944-r1",
      name: "战吼来源",
      class: "Neutral",
      kind: "Minion",
      cost: 3,
      attack: 2,
      health: 3,
      durability: 0,
      collectible: true,
      keywords: [],
      effects: [{ op: "SummonToken", card: token, count: 1 }],
    };
    const text = description(card, () => name);
    expect(text).toContain(name);
    expect(text).not.toContain(token);
    expect(text).not.toContain("undefined");
  }
});

test("Frostwolf battlecry describes other friendly minions and permanent stats", () => {
  const card: CardDef = {
    id: "CS2_226",
    revision: "4944-r1",
    name: "霜狼督军",
    class: "Neutral",
    kind: "Minion",
    cost: 5,
    attack: 4,
    health: 4,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "BuffSelfForOtherFriendlyMinions" }],
  };
  expect(description(card)).toBe("战吼：每有一个其他友方随从，便获得+1/+1");
});

test("Raider battlecry describes current weapon attack without a target", () => {
  const card: CardDef = {
    id: "NEW1_018",
    revision: "4944-r1",
    name: "血帆袭击者",
    class: "Neutral",
    kind: "Minion",
    cost: 2,
    attack: 2,
    health: 3,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "GainAttackFromWeapon" }],
  };
  expect(description(card)).toBe("战吼：获得等同于你的武器当前攻击力的攻击力");
});

test("Deckhand renders conditional charge instead of unconditional charge", () => {
  const card: CardDef = {
    id: "CS2_146",
    revision: "4944-r1",
    name: "南海船工",
    class: "Neutral",
    kind: "Minion",
    cost: 1,
    attack: 2,
    health: 1,
    durability: 0,
    collectible: true,
    keywords: ["ChargeWhileWeapon"],
    effects: [],
  };
  expect(description(card)).toBe("当你装备武器时具有冲锋");
});

test("Corsair describes opposing durability without suggesting a target", () => {
  const card: CardDef = {
    id: "NEW1_025",
    revision: "4944-r1",
    name: "血帆海盗",
    class: "Neutral",
    kind: "Minion",
    cost: 1,
    attack: 1,
    health: 2,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "ReduceOpposingWeaponDurability" }],
  };
  expect(description(card)).toBe("战吼：使对手的武器失去1点耐久度");
});

test("Dread Corsair distinguishes weapon discount from death-count discount", () => {
  const card: CardDef = {
    id: "NEW1_022",
    revision: "4944-r1",
    name: "恐怖海盗",
    class: "Neutral",
    kind: "Minion",
    cost: 4,
    attack: 3,
    health: 3,
    durability: 0,
    collectible: true,
    keywords: ["Taunt"],
    cost_reduction: "WeaponAttack",
    effects: [],
  };
  expect(description(card)).toContain("嘲讽");
  expect(description(card)).toContain("你的武器每有1点攻击力，费用减1");
  expect(description(card)).not.toContain("死亡");
});

test("Questing describes every played card instead of a spell-only battlecry", () => {
  const card: CardDef = {
    id: "EX1_044",
    revision: "4944-r1",
    name: "任务达人",
    class: "Neutral",
    kind: "Minion",
    cost: 3,
    attack: 2,
    health: 2,
    durability: 0,
    collectible: true,
    keywords: [],
    card_play_stats: 1,
    effects: [],
  };
  expect(description(card)).toBe("每当你使用一张牌，便获得+1/+1");
});

test("Giants distinguish current hero missing health from both battlefield minions", () => {
  const base: CardDef = {
    id: "EX1_620",
    revision: "4944-r1",
    name: "熔核巨人",
    class: "Neutral",
    kind: "Minion",
    cost: 20,
    attack: 8,
    health: 8,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [],
  };
  expect(description({ ...base, cost_reduction: "HeroDamage" })).toBe(
    "你的英雄每损失1点生命值，费用减1",
  );
  expect(
    description({
      ...base,
      id: "EX1_586",
      cost: 10,
      cost_reduction: "MinionsOnBattlefield",
    }),
  ).toBe("战场上每有一个其他随从，费用减1");
});

test("Mountain Giant describes other cards in own hand without implying battlefield or zero cost", () => {
  const card: CardDef = {
    id: "EX1_105",
    revision: "4944-r1",
    name: "山岭巨人",
    class: "Neutral",
    kind: "Minion",
    cost: 12,
    attack: 8,
    health: 8,
    durability: 0,
    collectible: true,
    keywords: [],
    cost_reduction: "OtherCardsInHand",
    effects: [],
  };
  expect(description(card)).toBe("你每有一张其他手牌，费用减1");
});

test("Adjacent taunt battlecries explain pure taunt and the separate permanent stats", () => {
  const card: CardDef = {
    id: "EX1_058",
    revision: "4944-r1",
    name: "日怒保卫者",
    class: "Neutral",
    kind: "Minion",
    cost: 2,
    attack: 2,
    health: 3,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "GrantAdjacentTaunt", stats: 0 }],
  };
  expect(description(card)).toBe("战吼：使相邻的随从获得嘲讽");
  expect(
    description({
      ...card,
      id: "EX1_093",
      cost: 4,
      effects: [{ op: "GrantAdjacentTaunt", stats: 1 }],
    }),
  ).toBe("战吼：使相邻的随从获得+1/+1和嘲讽");
});

test("Coldlight explicitly gives both players cards", () => {
  const card: CardDef = {
    id: "EX1_050",
    revision: "4944-r1",
    name: "寒光智者",
    class: "Neutral",
    kind: "Minion",
    cost: 3,
    attack: 2,
    health: 2,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "DrawForBothPlayers", count: 2 }],
  };
  expect(description(card)).toBe("战吼：每个玩家抽 2 张牌");
});

test("Ancient Watcher describes the attack restriction instead of falling through to Charge", () => {
  const card: CardDef = {
    id: "EX1_045",
    revision: "4944-r1",
    name: "上古看守者",
    class: "Neutral",
    kind: "Minion",
    cost: 2,
    attack: 4,
    health: 5,
    durability: 0,
    collectible: true,
    keywords: ["CantAttack"],
    effects: [],
  };
  expect(description(card)).toBe("无法攻击");
});

test("Heroic Strike describes this-turn hero attack", () => {
  const card: CardDef = {
    id: "CS2_105",
    revision: "4944-r1",
    name: "英勇打击",
    class: "Warrior",
    kind: "Spell",
    cost: 2,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "GainHeroAttackThisTurn", amount: 4 }],
  };
  expect(description(card)).toBe("在本回合中，使你的英雄获得 +4 攻击力");
});

test("Upgrade describes both permanent weapon paths", () => {
  const card: CardDef = {
    id: "EX1_409",
    revision: "4944-r1",
    name: "升级！",
    class: "Warrior",
    kind: "Spell",
    cost: 1,
    attack: 0,
    health: 0,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [{ op: "UpgradeWeapon", card: "EX1_409t" }],
  };
  expect(description(card)).toBe(
    "如果你有武器，使其获得+1/+1；否则装备一把1/3的武器",
  );
});

test("Warsong describes the summon attack threshold and Charge", () => {
  const card: CardDef = {
    id: "EX1_084",
    revision: "4944-r1",
    name: "战歌指挥官",
    class: "Warrior",
    kind: "Minion",
    cost: 3,
    attack: 2,
    health: 3,
    durability: 0,
    collectible: true,
    keywords: [],
    effects: [],
    friendly_summon_charge_max_attack: 3,
  };
  expect(description(card)).toBe(
    "每当你召唤一个攻击力小于或等于 3 的随从，使其获得冲锋",
  );
});

test.each([
  ["EX1_274", "在你的回合结束时，如果你控制任何奥秘，该随从便获得+2/+2"],
  ["NEW1_040", "传说 · 在你的回合结束时，召唤一个2/2并具有嘲讽的豺狼人"],
  ["EX1_597", "在你的回合结束时，对该随从造成1点伤害，并召唤一个1/1的小鬼"],
  ["NEW1_038", "传说 · 在每个回合结束时，获得+1/+1"],
  ["EX1_004", "在你的回合结束时，使另一个随机友方随从获得+1生命值"],
  ["NEW1_037", "在你的回合结束时，使另一个随机友方随从获得+1攻击力"],
  ["EX1_249", "传说 · 在你的回合结束时，对所有其他角色造成2点伤害"],
  ["NEW1_009", "在你的回合结束时，为所有友方随从恢复1点生命值"],
])("4944 end-of-turn text for %s matches its own effect", (id, expected) => {
  const card = classicCards.find((entry) => entry.id === id);
  expect(card).toBeDefined();
  expect(description(card as unknown as CardDef)).toBe(expected);
});

test("Kel'Thuzad alone keeps the each-turn resurrection description", () => {
  const card = resurrectCards.find((entry) => entry.id === "FP1_013");
  expect(card).toBeDefined();
  expect(description(card as unknown as CardDef)).toBe(
    "传说 · 在每个回合结束时，召唤所有在本回合中死亡的友方随从",
  );
});

test("v42 literal Flare and ANY-secret Bow preserve v41", () => {
  expect(classicV42Cards).toHaveLength(319);
  expect(classicV42Cards.slice(0, classicV41Cards.length)).toEqual(
    classicV41Cards,
  );
  expect(
    description(classicV42Cards.find((c) => c.id === "EX1_544") as CardDef),
  ).toBe("所有随从失去潜行，摧毁所有敌方奥秘，抽一张牌。");
  expect(
    description(classicV42Cards.find((c) => c.id === "EX1_536") as CardDef),
  ).toBe("每当有一张奥秘牌被揭示时，便获得+1耐久度。");
});
