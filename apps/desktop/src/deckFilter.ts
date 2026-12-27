import type { CardDef, DeckRules, HeroClass } from "./types";
import { displayCardText } from "./cardText";
export type Rarity = NonNullable<CardDef["rarity"]>;

export type CardKindFilter =
  "All" | "Minion" | "Spell" | "Weapon" | "HeroPower";
export type SortKey = "cost" | "name" | "attack" | "health";
export type ClassFilter = "OwnAndNeutral" | "Own" | "Neutral";
export interface DeckFilterState {
  classFilter: ClassFilter;
  query: string;
  cost: number | null;
  kind: CardKindFilter;
  rarity: "All" | Rarity;
  keyword: string;
  onlySelected: boolean;
  sort: SortKey;
}
export const EMPTY_FILTER: DeckFilterState = {
  classFilter: "OwnAndNeutral",
  query: "",
  cost: null,
  kind: "All",
  rarity: "All",
  keyword: "All",
  onlySelected: false,
  sort: "cost",
};
export const KEYWORD_LABELS: Record<string, string> = {
  Taunt: "嘲讽",
  Charge: "冲锋",
  DivineShield: "圣盾",
  Stealth: "潜行",
  Windfury: "风怒",
  Elusive: "无法被指定",
  Poisonous: "剧毒",
};
/** Cost chips: 0..6 exact, 7 means "7 or more"; null means all. */
export function matchesCost(card: CardDef, cost: number | null): boolean {
  if (cost === null) return true;
  return cost === 7 ? card.cost >= 7 : card.cost === cost;
}
export function matchesQuery(card: CardDef, query: string): boolean {
  const tokens = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!tokens.length) return true;
  const haystack = [
    displayCardText(card.name),
    card.id,
    ...(card.keywords ?? []).map(
      (keyword) => KEYWORD_LABELS[keyword] ?? keyword,
    ),
  ]
    .join(" ")
    .toLowerCase();
  return tokens.every((token) => haystack.includes(token));
}
export function matchesKeyword(card: CardDef, keyword: string): boolean {
  if (keyword === "All") return true;
  return (card.keywords ?? []).includes(keyword as CardDef["keywords"][number]);
}
/** Intersect the authoritative choices; never infer implementation from card metadata. */
export function eligibleDeckChoices(
  cards: CardDef[],
  rules: DeckRules,
  heroClass: HeroClass,
) {
  const byId = new Map(cards.map((card) => [card.id, card]));
  return rules.choices.flatMap((choice) => {
    const card = byId.get(choice.card_id);
    return card &&
      card.collectible &&
      (card.kind === "Minion" ||
        card.kind === "Spell" ||
        card.kind === "Weapon") &&
      (card.class === heroClass || card.class === "Neutral")
      ? [{ ...choice, card }]
      : [];
  });
}
export function filterCards(
  cards: CardDef[],
  counts: Map<string, number>,
  filter: DeckFilterState,
  heroClass: HeroClass,
): CardDef[] {
  return cards
    .filter(
      (card) =>
        card.collectible &&
        (card.kind === "Minion" ||
          card.kind === "Spell" ||
          card.kind === "Weapon") &&
        (card.class === heroClass || card.class === "Neutral") &&
        (filter.classFilter !== "Own" || card.class === heroClass) &&
        (filter.classFilter !== "Neutral" || card.class === "Neutral") &&
        matchesQuery(card, filter.query) &&
        matchesCost(card, filter.cost) &&
        (filter.kind === "All" || card.kind === filter.kind) &&
        (filter.rarity === "All" || card.rarity === filter.rarity) &&
        matchesKeyword(card, filter.keyword) &&
        (!filter.onlySelected || (counts.get(card.id) ?? 0) > 0),
    )
    .sort((a, b) => {
      switch (filter.sort) {
        case "name":
          return (
            displayCardText(a.name).localeCompare(
              displayCardText(b.name),
              "zh-Hans-CN",
            ) || a.id.localeCompare(b.id)
          );
        case "attack":
          return (
            b.attack - a.attack || a.cost - b.cost || a.id.localeCompare(b.id)
          );
        case "health":
          return (
            b.health - a.health || a.cost - b.cost || a.id.localeCompare(b.id)
          );
        default:
          return a.cost - b.cost || a.id.localeCompare(b.id);
      }
    });
}
export function activeFilterCount(filter: DeckFilterState): number {
  return (
    (filter.classFilter !== "OwnAndNeutral" ? 1 : 0) +
    (filter.query.trim() ? 1 : 0) +
    (filter.cost !== null ? 1 : 0) +
    (filter.kind !== "All" ? 1 : 0) +
    (filter.rarity !== "All" ? 1 : 0) +
    (filter.keyword !== "All" ? 1 : 0) +
    (filter.onlySelected ? 1 : 0)
  );
}
