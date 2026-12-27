import { expect, test } from "vitest";
import type { ReactElement } from "react";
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
    ["Spell", undefined],
    ["Weapon", undefined],
  ] as const) {
    const element = mark(kind, race);
    expect(element.type).toBe("svg");
    expect(element.props.viewBox).toBe("0 0 24 24");
    expect(element.props.children).toBeTruthy();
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
