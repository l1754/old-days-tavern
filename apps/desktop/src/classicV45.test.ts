import { expect, test } from "vitest";
import cards from "../../../content/cards/classic-4944-classes-v45.json";
import prior from "../../../content/cards/classic-4944-classes-v44.json";
import archive from "../../../content/sources/4944.zhCN.cards.json";
import appSource from "./App.tsx?raw";
import nativeSource from "../src-tauri/src/lib.rs?raw";
import defaultsSource from "../src-tauri/src/deck_logic.rs?raw";
import { description, heroPowerCard } from "./cards";
import type { CardDef } from "./types";

const definitions = cards as CardDef[];
const byId = new Map(definitions.map((c) => [c.id, c]));
test("v45 keeps every v44 definition and renders all 25 Priest cards plus required tokens with exact 4944 text", () => {
  expect(cards.slice(0, prior.length)).toEqual(prior);
  const expected = archive.filter(
    (c) => c.playerClass === "PRIEST" && c.collectible && c.type !== "HERO",
  );
  expect(expected).toHaveLength(25);
  expect(
    cards
      .filter((c) => c.class === "Priest" && c.collectible)
      .map((c) => c.id)
      .sort(),
  ).toEqual(expected.map((c) => c.id).sort());
  const rendered = [
    ...expected,
    ...archive.filter((c) =>
      ["EX1_345t", "EX1_625t", "EX1_625t2"].includes(c.id),
    ),
  ];
  expect(rendered).toHaveLength(28);
  for (const raw of rendered) {
    const card = byId.get(raw.id)!;
    expect(card.name, raw.id).toBe(raw.name);
    expect(card.cost, raw.id).toBe(raw.cost);
    expect(description(card), raw.id).toBe(
      raw.text!.replace(/<[^>]*>/g, "").replace(/[$#]/g, ""),
    );
    expect(description(card), raw.id).not.toMatch(
      /未知|未实现|待实现|占位|\$|#/,
    );
  }
});

test("dynamic public power identity overrides class; omitted/null old DTOs use original power even when shadow tokens are first", () => {
  const reordered = new Map([...byId].sort(([a], [b]) => b.localeCompare(a)));
  expect(heroPowerCard(reordered, { class: "Priest" })?.id).toBe("CS1h_001");
  expect(
    heroPowerCard(reordered, { class: "Priest", hero_power_card_id: null })?.id,
  ).toBe("CS1h_001");
  for (const id of ["EX1_625t", "EX1_625t2"]) {
    for (const hero of ["Priest", "Mage"] as const) {
      const power = heroPowerCard(reordered, {
        class: hero,
        hero_power_card_id: id,
      })!;
      expect(power.id).toBe(id);
      expect(power.cost).toBe(2);
      expect(description(power)).toContain(
        id === "EX1_625t" ? "造成2点伤害" : "造成3点伤害",
      );
    }
  }
  expect(
    heroPowerCard(byId, { class: "Mage", hero_power_card_id: "UNKNOWN" }),
  ).toBeUndefined();
});

test("current default advances while v45/v44 native labels and all-class presets remain selectable", () => {
  expect(appSource).toContain('useState("classic-4944-classes-v48")');
  expect(defaultsSource).toContain(
    'SEEDED_RELEASE: &str = "classic-4944-classes-v48"',
  );
  expect(defaultsSource).toContain("id.unwrap_or(SEEDED_RELEASE)");
  expect(nativeSource).toContain(
    '"classic-4944-classes-v45" => "4944 · 牧师25/25"',
  );
  expect(nativeSource).toContain('| "classic-4944-classes-v45"');
  expect(nativeSource).toContain('"classic-4944-classes-v44" =>');
  expect(nativeSource).toContain("game_content::available_catalogs()");
});
