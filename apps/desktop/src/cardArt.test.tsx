import { expect, test } from "vitest";
import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { DeckCardName, summarizeDeck } from "./DeckSummary";
import { CardWatermark, RaceBadge } from "./CardArt";
import { keywordChips, raceLabel, raceShortLabel } from "./cards";
import type { CardDef } from "./types";

function mark(kind: CardDef["kind"], race?: CardDef["race"]) {
  return CardWatermark({ kind, race }) as ReactElement<{
    viewBox: string;
    className?: string;
    children: unknown;
  }>;
}

test("every card kind and tribe gets a 24x24 watermark", () => {
  for (const [kind, race] of [
    ["Minion", undefined],
    ["Minion", "Beast"],
    ["Minion", "Murloc"],
    ["Minion", "Pirate"],
    ["Minion", "Dragon"],
    ["Minion", "Totem"],
    ["Minion", "Mech"],
    ["Minion", "Demon"],
    ["Spell", undefined],
    ["Weapon", undefined],
  ] as const) {
    const element = mark(kind, race);
    expect(element.type).toBe("svg");
    expect(element.props.viewBox).toBe("0 0 24 24");
    expect(element.props.children).toBeTruthy();
  }
});

test("seven tribes and untyped minions have distinct emblems", () => {
  const races = [
    undefined,
    "Mech",
    "Demon",
    "Totem",
    "Beast",
    "Murloc",
    "Pirate",
    "Dragon",
  ] as const;
  expect(
    new Set(
      races.map((race) =>
        renderToStaticMarkup(<CardWatermark kind="Minion" race={race} />),
      ),
    ).size,
  ).toBe(8);
});

test("deck rows take the full tribe from the selected version", () => {
  for (const race of [undefined, "Mech"] as const) {
    const card = { kind: "Minion", name: "麦田傀儡", race } as CardDef;
    const row = summarizeDeck(["a", "a"], new Map([["a", card]])).selected[0];
    expect(row.count).toBe(2);
    const text = renderToStaticMarkup(<DeckCardName {...row} />);
    if (race) expect(text).toContain("机械");
    else expect(text).toBe("麦田傀儡");
  }
});

test("race badge shows the short marker with a full label", () => {
  const badge = RaceBadge({ race: "Beast" }) as ReactElement<{
    className: string;
    title: string;
    children: string;
  }>;
  expect(badge.props.className).toBe("card-race");
  expect(badge.props.children).toBe("兽");
  expect(badge.props.title).toBe("种族：野兽");
});

test("race labels and keyword chips stay in Chinese", () => {
  expect(raceLabel("Dragon")).toBe("龙");
  expect(raceLabel("Totem")).toBe("图腾");
  expect(raceShortLabel("Totem")).toBe("图");
  expect(raceShortLabel("Pirate")).toBe("海");
  expect(raceLabel(undefined)).toBe("");
  const taunt = {
    keywords: ["Taunt", "DivineShield"],
    spell_damage: 1,
    deathrattle: [{ op: "DealDamageToAllMinions" }],
  } as unknown as CardDef;
  expect(keywordChips(taunt)).toEqual(["嘲讽", "圣盾", "法强+1", "亡语"]);
  expect(keywordChips(undefined)).toEqual([]);
});
