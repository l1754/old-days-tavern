import { eligibleDeckChoices } from "./deckFilter";
import { styleOf, styles } from "./playPreferences";
import type { Bootstrap, HeroClass, SavedDeckView } from "./types";
export type Pool = Bootstrap["releases"][number];
export type Draft = { hero: HeroClass; cards: string[]; name: string };
export const heroNames: Record<HeroClass, string> = {
  Neutral: "中立",
  Druid: "德鲁伊",
  Hunter: "猎人",
  Mage: "法师",
  Paladin: "圣骑士",
  Priest: "牧师",
  Rogue: "潜行者",
  Shaman: "萨满祭司",
  Warlock: "术士",
  Warrior: "战士",
};
export function legal(pool: Pool, hero: HeroClass) {
  const rules = pool.presets.find((p) => p.rules.class === hero)!.rules;
  return eligibleDeckChoices(pool.cards, rules, hero);
}
const clean = (s: string) => s.normalize("NFKC").replace(/[\s·•，,。]/g, "");
function amount(prefix: string, suffix: string) {
  const raw =
    prefix.match(/(\d+|一|两|二)(?:张|[xX×*])$/)?.[1] ??
    suffix.match(/^(?:[xX×*])?(\d+)/)?.[1];
  return raw === undefined
    ? undefined
    : raw === "一"
      ? 1
      : /两|二/.test(raw)
        ? 2
        : Number(raw);
}
export function compose(
  pool: Pool,
  decks: SavedDeckView[],
  current: Draft,
  input: string,
  list = false,
) {
  const lines = input.split(/\r?\n/).map(clean).filter(Boolean);
  const text = lines.join(" ");
  const catalog = pool.cards
    .filter((c) => c.collectible)
    .sort((a, b) => b.name.length - a.name.length);
  const missed: string[] = [];
  const hits = lines.flatMap((line) => {
    let rest = line;
    const found = [];
    while (rest) {
      let at = Infinity,
        match;
      for (const c of catalog) {
        const i = rest.indexOf(clean(c.name));
        if (i >= 0 && i < at) {
          at = i;
          match = c;
        }
      }
      if (!match) break;
      if (list) {
        const left = rest.slice(0, at),
          right = rest.slice(at + clean(match.name).length);
        if (
          !/^(?:[-#*]*)(?:\d+[xX×*]?)?(?:\(\d+\))?$/.test(left) ||
          !/^([xX×*]?\d+)?$/.test(right)
        )
          break;
      }
      const before = rest.slice(0, at);
      rest = rest.slice(at + clean(match.name).length);
      found.push({ card: match, n: amount(before, rest), before });
    }
    if (!found.length && list) missed.push(line.slice(0, 32));
    return found;
  });
  const edit =
    !list && /换|删|去掉|移除|不要|加入|加上|带上|补满|再加|减掉/.test(text);
  const named = list
    ? undefined
    : pool.presets.find((p) => text.includes(heroNames[p.rules.class]))?.rules
        .class;
  const inferred = hits
    .map((h) => h.card.class)
    .find((c): c is HeroClass => c !== "Neutral" && c !== "Dream");
  const presets = decks.filter(
    (d) => d.id.startsWith("builtin-") && d.release_id === pool.id,
  );
  const style = styles.find((t) => text.includes(t));
  const template =
    (!list &&
      presets
        .filter((d) => !named || d.class === named)
        .sort((a, b) => b.name.length - a.name.length)
        .find((d) => text.includes(d.name))) ||
    (!list &&
      style &&
      presets.find(
        (d) => d.class === (named ?? current.hero) && styleOf(d) === style,
      ));
  const hero = template
    ? template.class
    : (named ??
      (edit && current.cards.length
        ? current.hero
        : (inferred ?? current.hero)));
  const choices = legal(pool, hero);
  const limit = pool.presets.find((p) => p.rules.class === hero)!.rules
    .required_size;
  const allowed = new Map(choices.map((c) => [c.card.id, c.max_copies]));
  const cards = template
    ? []
    : edit && hero === current.hero
      ? [...current.cards]
      : [];
  const add = (id: string, n: number) => {
    const max = allowed.get(id) ?? 0;
    if (
      n < 1 ||
      n + cards.filter((c) => c === id).length > max ||
      cards.length + n > limit
    )
      return false;
    for (let i = 0; i < n; i++) cards.push(id);
    return true;
  };
  if (template)
    for (const id of template.cards) if (!add(id, 1)) missed.push(id);
  let removed = 0;
  const banned = new Set<string>();
  for (const [i, { card, n, before }] of hits.entries()) {
    const swap =
      edit && /换成|换为|替换成|改成|换掉/.test(hits[i + 1]?.before ?? "");
    if (edit && (swap || /删|去掉|移除|不要|减掉/.test(before))) {
      const count = cards.filter((id) => id === card.id).length;
      removed = n ?? count;
      if (!removed || removed > count) return;
      for (let j = 0; j < removed; j++) cards.splice(cards.indexOf(card.id), 1);
      banned.add(card.id);
    } else {
      if (!add(card.id, n ?? (removed || 1))) {
        if (edit) return;
        missed.push(card.name);
      }
      removed = 0;
    }
  }
  if (edit && /换成|换为|改成/.test(text) && hits.length < 2) return;
  const fill =
    !list &&
    (/补满|补齐/.test(text) ||
      (!hits.length &&
        !template &&
        named &&
        !style &&
        /组一|来一|创建/.test(text)));
  if (fill) {
    const seed =
      presets.find((d) => d.class === hero)?.cards ??
      pool.presets.find((p) => p.rules.class === hero)!.cards;
    for (const id of [
      ...seed,
      ...choices.flatMap((c) => Array<string>(c.max_copies).fill(c.card.id)),
    ]) {
      if (!banned.has(id)) add(id, 1);
      if (cards.length === limit) break;
    }
  }
  if (!template && !hits.length && !fill) return;
  if (!cards.length && !edit) return;
  return {
    draft: {
      hero,
      cards,
      name: template
        ? template.name + " 副本"
        : edit && hero === current.hero
          ? current.name
          : heroNames[hero] + "组牌",
    },
    missed,
  };
}
