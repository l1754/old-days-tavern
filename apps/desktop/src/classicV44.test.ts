import { expect, test } from "vitest";
import cards from "../../../content/cards/classic-4944-classes-v44.json";
import old from "../../../content/cards/classic-4944-classes-v43.json";
import archive from "../../../content/sources/4944.zhCN.cards.json";
import appSource from "./App.tsx?raw";
import nativeSource from "../src-tauri/src/lib.rs?raw";
import defaultsSource from "../src-tauri/src/deck_logic.rs?raw";
import { description } from "./cards";
import type { CardDef } from "./types";

test("v44 preserves v43 and implements the exact archived 25-card Paladin pool", () => {
  const corrections: Record<string, string> = {
    CS1_042: "Common",
    CS1_069: "Common",
    CS1h_001: "Free",
    CS2_017: "Free",
    CS2_022: "Free",
    CS2_023: "Free",
    CS2_024: "Common",
    CS2_025: "Free",
    CS2_026: "Common",
    CS2_028: "Rare",
    CS2_029: "Free",
    CS2_032: "Common",
    CS2_034: "Free",
    CS2_049: "Free",
    CS2_050: "Free",
    CS2_051: "Free",
    CS2_052: "Free",
    CS2_056: "Free",
    CS2_082: "Free",
    CS2_083b: "Free",
    CS2_101: "Free",
    CS2_101t: "Free",
    CS2_102: "Free",
    CS2_106: "Free",
    CS2_117: "Common",
    CS2_118: "Free",
    CS2_119: "Free",
    CS2_120: "Free",
    CS2_121: "Common",
    CS2_124: "Free",
    CS2_125: "Common",
    CS2_127: "Common",
    CS2_131: "Common",
    CS2_141: "Common",
    CS2_142: "Common",
    CS2_147: "Common",
    CS2_150: "Common",
    CS2_155: "Common",
    CS2_161: "Rare",
    CS2_162: "Common",
    CS2_168: "Free",
    CS2_169: "Common",
    CS2_171: "Free",
    CS2_172: "Free",
    CS2_173: "Common",
    CS2_179: "Free",
    CS2_182: "Common",
    CS2_186: "Common",
    CS2_187: "Common",
    CS2_189: "Common",
    CS2_197: "Common",
    CS2_200: "Free",
    CS2_201: "Common",
    CS2_203: "Common",
    CS2_213: "Free",
    CS2_231: "Common",
    DS1h_292: "Free",
    EX1_008: "Common",
    EX1_010: "Common",
    EX1_011: "Free",
    EX1_015: "Free",
    EX1_017: "Common",
    EX1_020: "Common",
    EX1_021: "Common",
    EX1_023: "Common",
    EX1_028: "Common",
    EX1_032: "Rare",
    EX1_033: "Common",
    EX1_048: "Common",
    EX1_170: "Rare",
    EX1_283: "Common",
    EX1_284: "Rare",
    EX1_400: "Common",
    EX1_405: "Common",
    EX1_582: "Common",
    EX1_583: "Common",
    EX1_593: "Free",
    EX1_598: "Rare",
    EX1_606: "Common",
    EX1_finkle: "Legendary",
    NEW1_009: "Free",
    NEW1_041: "Rare",
    tt_010a: "Epic",
  };
  expect(Object.keys(corrections)).toHaveLength(83);
  let corrected = 0;
  for (const [index, prior] of old.entries()) {
    const next = cards[index];
    const rarity = corrections[prior.id];
    if (rarity) {
      expect((prior as CardDef).rarity, prior.id).toBeUndefined();
      const source = archive.find((c) => c.id === prior.id)!;
      expect(rarity.toUpperCase(), prior.id).toBe(source.rarity);
      expect(next, prior.id).toEqual({ ...prior, rarity });
      corrected++;
    } else expect(next, prior.id).toEqual(prior);
  }
  expect(corrected).toBe(83);
  const expected = archive.filter(
    (c) => c.playerClass === "PALADIN" && c.collectible && c.type !== "HERO",
  );
  const implemented = cards.filter(
    (c) => c.class === "Paladin" && c.collectible,
  );
  expect(implemented.map((c) => c.id).sort()).toEqual(
    expected.map((c) => c.id).sort(),
  );
  expect(implemented).toHaveLength(25);
  for (const raw of expected) {
    const card = implemented.find((c) => c.id === raw.id)! as CardDef;
    expect(card.cost, raw.id).toBe(raw.cost);
    if (raw.text) {
      expect(description(card), raw.id).toBe(
        raw.text.replace(/<[^>]*>/g, "").replace(/[$#]/g, ""),
      );
      expect(
        card.effects.length +
          (card.keywords?.length ?? 0) +
          (card.secret ? 1 : 0) +
          (card.deathrattle?.length ?? 0) +
          (card.hero_attack_heal ?? 0) +
          (card.friendly_summon_stats ?? 0),
        raw.id,
      ).toBeGreaterThan(0);
    }
  }
});

test("current entry defaults advance while v44 remains explicit history", () => {
  expect(appSource).toContain('useState("classic-4944-classes-v48")');
  expect(defaultsSource).toContain(
    'SEEDED_RELEASE: &str = "classic-4944-classes-v48"',
  );
  expect(defaultsSource).toContain("id.unwrap_or(SEEDED_RELEASE)");
  expect(nativeSource).toContain(
    "deck_logic::requested_release(release_id.as_deref())",
  );
  expect(nativeSource).toContain('"classic-4944-classes-v43" =>');
  expect(nativeSource).toContain('"classic-4944-classes-v44" =>');
  expect(nativeSource).toContain("game_content::available_catalogs()");
});
