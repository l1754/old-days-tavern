import { expect, test } from "vitest";
import cards from "../../../content/cards/classic-4944-classes-v46.json";
import release from "../../../content/releases/classic-4944-classes-v46.json";
import prior from "../../../content/cards/classic-4944-classes-v45.json";
import archive from "../../../content/sources/4944.zhCN.cards.json";
import english from "../../../content/sources/4944.enUS.cards.json";
import appSource from "./App.tsx?raw";
import nativeSource from "../src-tauri/src/lib.rs?raw";
import defaultsSource from "../src-tauri/src/deck_logic.rs?raw";
import {
  description,
  heroCard,
  heroPowerCard,
  raceLabel,
  raceShortLabel,
} from "./cards";
import { eligibleDeckChoices, EMPTY_FILTER, filterCards } from "./deckFilter";
import { actionTarget, selectedActions } from "./actions";
import { groupText, renderBatch } from "./logText";
import type { CardDef, LegalAction, WarlockPlayerEvent } from "./types";

const definitions = cards as CardDef[];
const byId = new Map(definitions.map((c) => [c.id, c]));
const warlock = archive.filter(
  (c) => c.playerClass === "WARLOCK" && c.collectible && c.type !== "HERO",
);
const derivatives = [
  "EX1_317t",
  "EX1_tk34",
  "EX1_tk33",
  "EX1_323w",
  "EX1_323h",
];
const added = archive.filter(
  (c) => warlock.some((w) => w.id === c.id) || derivatives.includes(c.id),
);
const clean = (text: string | undefined) =>
  (text ?? "").replace(/<[^>]*>/g, "").replace(/[$#]/g, "");

test("v46 identity binds 405 definitions, 332 of 383 collectibles, all 25 Warlock cards and five derivatives", () => {
  expect(cards).toHaveLength(405);
  expect(new Set(cards.map((c) => c.id)).size).toBe(405);
  expect(cards.filter((c) => c.collectible)).toHaveLength(332);
  expect(warlock).toHaveLength(25);
  expect(
    cards
      .filter((c) => c.class === "Warlock" && c.collectible)
      .map((c) => c.id)
      .sort(),
  ).toEqual(warlock.map((c) => c.id).sort());
  expect(added).toHaveLength(30);
  expect(
    archive.filter(
      (c) =>
        c.collectible &&
        ["CORE", "EXPERT1", "PROMO", "REWARD"].includes(c.set) &&
        ["MINION", "SPELL", "WEAPON"].includes(c.type),
    ),
  ).toHaveLength(383);
  expect(release.release_id).toBe("classic-4944-classes-v46");
  expect(release.ruleset_id).toBe("classic-slice-rules-v108");
  expect(release.rng_version).toBe("splitmix64-v1");
  expect(release.card_ids).toEqual(cards.map((c) => c.id));
});

test("the inherited 375 definitions change only the two authorized Demon races", () => {
  expect(cards.slice(0, prior.length)).toEqual(
    prior.map((c) =>
      ["EX1_598", "EX1_614"].includes(c.id) ? { ...c, race: "Demon" } : c,
    ),
  );
});

test.each(added.map((raw) => [raw.id, raw] as const))(
  "%s displays exact 4944 Chinese text without modern reinterpretation",
  (id, raw) => {
    const card = byId.get(id)!;
    expect(card.name).toBe(raw.name);
    expect(description(card)).toBe(clean(raw.text));
    expect(description(card)).not.toMatch(/未知|未实现|待实现|占位|\$|#/);
  },
);

test("new metadata is source-locked in both languages, including absent rarity and zero-cost Soulfire", () => {
  for (const raw of added) {
    const en = english.find((c) => c.id === raw.id)!;
    const card = byId.get(raw.id)!;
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
      expect(en[field], raw.id + ":" + field).toEqual(raw[field]);
    for (const field of ["cost", "attack", "health", "durability"] as const)
      expect(card[field], raw.id + ":" + field).toBe(raw[field] ?? 0);
    expect(card.collectible).toBe(raw.collectible ?? false);
    expect(card.rarity?.toUpperCase()).toBe(raw.rarity);
    expect(card.race?.toUpperCase()).toBe(raw.race);
  }
  expect(byId.get("EX1_308")?.cost).toBe(0);
  expect(description(byId.get("CS2_061")!)).toBe(
    "造成2点伤害，为你的英雄恢复2点生命值。",
  );
  expect(description(byId.get("CS2_061")!)).not.toContain("吸血");
  expect(byId.get("EX1_323w")?.rarity).toBeUndefined();
  expect(byId.get("EX1_tk33")?.rarity).toBeUndefined();
  expect(english.find((c) => c.id === "EX1_308")?.name).toBe("Soulfire");
  expect(english.find((c) => c.id === "CS2_061")?.text).toBe(
    "Deal $2 damage. Restore #2 Health to your hero.",
  );
});

const ops: CardDef["effects"] = [
  { op: "DamageAndHealActingHero", damage: 2, healing: 2 },
  { op: "SacrificialPact", healing: 5 },
  { op: "CorruptEnemyMinion" },
  { op: "PowerOverwhelming", attack: 4, health: 4 },
  { op: "DamageAndDrawIfKilled", amount: 1 },
  { op: "Demonfire", damage: 2, attack: 2, health: 2 },
  { op: "DiscardRandomHand", count: 1 },
  { op: "DamageAndDiscard", damage: 4, discard: 1 },
  { op: "DestroyMinionAndHealActingHero", healing: 3 },
  { op: "DamageAllCharacters", amount: 3, except_source: false },
  { op: "DestroyAllMinions" },
  { op: "DestroyManaCrystal", amount: 1 },
  { op: "ConsumeAdjacentMinions" },
  { op: "DrawDemonsOrCreateImps", count: 2, fallback: "EX1_317t" },
  {
    op: "DamageAndSummonDemonIfKilled",
    amount: 2,
    demons: ["EX1_306", "CS2_065", "EX1_319", "EX1_301", "CS2_059", "CS2_064"],
  },
  {
    op: "ReplaceHero",
    hero: "EX1_323h",
    hero_power: "EX1_tk33",
    weapon: "EX1_323w",
  },
  { op: "Shadowflame" },
];
test("TS accepts all 17 exact new ops and the portal/DemonCharacter fields without implementing rules", () => {
  expect(ops).toHaveLength(17);
  for (const op of ops)
    expect(cards.flatMap((c) => c.effects)).toContainEqual(op);
  expect(byId.get("EX1_315")?.friendly_minion_cost_discount).toBe(2);
  expect(byId.get("EX1_315")?.race).toBeUndefined();
  expect(byId.get("NEW1_003")?.targeting).toEqual({
    kind: "DemonCharacter",
    requirement: "Required",
  });
  expect(raceLabel("Demon")).toBe("恶魔");
  expect(raceShortLabel("Demon")).toBe("魔");
});

test("Hero is noncollectible and never a deck or minion candidate even with malformed collection metadata", () => {
  const hero = byId.get("EX1_323h")!;
  expect(hero.kind).toBe("Hero");
  expect(hero.collectible).toBe(false);
  expect(
    definitions.filter((c) => c.kind === "Minion").map((c) => c.id),
  ).not.toContain(hero.id);
  const forged = { ...hero, collectible: true };
  expect(filterCards([forged], new Map(), EMPTY_FILTER, "Warlock")).toEqual([]);
  expect(
    eligibleDeckChoices(
      [forged],
      {
        class: "Warlock",
        required_size: 30,
        choices: [{ card_id: hero.id, max_copies: 1 }],
      },
      "Warlock",
    ),
  ).toEqual([]);
  expect(
    filterCards(
      definitions,
      new Map(),
      { ...EMPTY_FILTER, classFilter: "Own" },
      "Warlock",
    ),
  ).toHaveLength(25);
});

test("public hero and power identity override original class; old DTO fallback is deterministic with Inferno first", () => {
  const reordered = new Map([...byId].sort(([a], [b]) => b.localeCompare(a)));
  expect(heroPowerCard(reordered, { class: "Warlock" })?.id).toBe("CS2_056");
  expect(
    heroPowerCard(reordered, { class: "Warlock", hero_power_card_id: null })
      ?.id,
  ).toBe("CS2_056");
  for (const original of ["Warlock", "Mage", "Priest"] as const) {
    expect(heroCard(byId, { hero_card_id: "EX1_323h" })?.name).toBe(
      "加拉克苏斯大王",
    );
    for (const power of ["EX1_tk33", "EX1_625t", "EX1_625t2"])
      expect(
        heroPowerCard(byId, { class: original, hero_power_card_id: power })?.id,
      ).toBe(power);
  }
  expect(heroCard(byId, {})).toBeUndefined();
  expect(heroCard(byId, { hero_card_id: "EX1_323" })).toBeUndefined();
  expect(
    heroPowerCard(byId, { class: "Warlock", hero_power_card_id: "UNKNOWN" }),
  ).toBeUndefined();
});

test("Demon hero targets are selected only from engine legal actions, never inferred from race", () => {
  const legal: LegalAction[] = [
    {
      action_id: 5,
      action: {
        type: "PlayCard",
        card: 9,
        target: { Hero: "Two" },
        position: null,
      },
    },
    {
      action_id: 6,
      action: {
        type: "PlayCard",
        card: 9,
        target: { Minion: 7 },
        position: null,
      },
    },
  ];
  const chosen = selectedActions(legal, { kind: "card", handle: 9 });
  expect(chosen).toEqual(legal);
  expect(chosen.map((c) => actionTarget(c.action))).toEqual([
    { Hero: "Two" },
    { Minion: 7 },
  ]);
  expect(
    chosen.some(
      (c) =>
        JSON.stringify(actionTarget(c.action)) ===
        JSON.stringify({ Hero: "One" }),
    ),
  ).toBe(false);
  expect(selectedActions([], { kind: "power" })).toEqual([]);
});

test("three new events render public identities; hidden draw/create stays anonymous and destroy is not damage", () => {
  const events: WarlockPlayerEvent[] = [
    { Discarded: { player: "Two", card: "EX1_308", hand_after: 3 } },
    {
      HeroReplaced: {
        player: "One",
        hero: "EX1_323h",
        hero_power: "EX1_tk33",
        health: 15,
        max_health: 15,
        race: "Demon",
      },
    },
    { HeroDestroyed: { player: "Two", hero: "EX1_323h" } },
  ];
  const text = renderBatch({ sequence: "1", actor: "One", events }, byId, "One")
    .map(groupText)
    .join("\n");
  expect(text).toContain("对手弃掉了 灵魂之火");
  expect(text).toContain("手牌 3 张");
  expect(text).toContain("加拉克苏斯大王（生命 15/15）");
  expect(text).toContain("地狱火！");
  expect(text).toContain("被消灭");
  expect(text).not.toMatch(/造成|恢复|受伤|死亡/);
  const hidden = renderBatch(
    {
      sequence: "2",
      actor: "Two",
      events: [
        { Drawn: { player: "Two", hand_after: 4, deck_after: 20 } },
        { Created: { player: "Two" } },
        { CreationFailed: { player: "Two" } },
      ],
    },
    byId,
    "One",
  )
    .map(groupText)
    .join("\n");
  expect(hidden).not.toMatch(/游荡小鬼|烈焰小鬼|EX1_|CS2_|seed|rng|RNG|恶魔/);
  expect(hidden).toContain("对手抽了一张牌");
});

test("current desktop/default/native presets advance while exact v46/v45 remain selectable", () => {
  expect(appSource).toContain('useState("classic-4944-classes-v48")');
  expect(defaultsSource).toContain(
    'SEEDED_RELEASE: &str = "classic-4944-classes-v48"',
  );
  expect(defaultsSource).toContain("id.unwrap_or(SEEDED_RELEASE)");
  for (const id of ["v45", "v46"]) {
    expect(nativeSource).toContain('| "classic-4944-classes-' + id + '"');
    expect(nativeSource).toContain('"classic-4944-classes-' + id + '" =>');
  }
  expect(nativeSource).toContain("game_content::available_catalogs()");
});
