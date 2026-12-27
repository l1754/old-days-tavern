import type { DeckLibraryEntry, HeroClass, SavedDeckView } from "./types";

export const DECK_CLASS_LABELS: Record<
  Exclude<HeroClass, "Neutral">,
  string
> = {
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
export function selectableDeck(entry: DeckLibraryEntry): SavedDeckView | null {
  if (!entry.usable || !Object.hasOwn(DECK_CLASS_LABELS, entry.deck.class))
    return null;
  return { ...entry.deck, class: entry.deck.class as HeroClass };
}
/** Group for display only. The original deck order and release IDs stay intact. */
export function groupDecks<T extends DeckLibraryEntry>(
  entries: T[],
  currentRelease?: string,
  selectedId?: string | null,
) {
  const groups = new Map<string, T[]>();
  const score = (entry: DeckLibraryEntry) =>
    Number(entry.deck.id === selectedId) * 4 +
    Number(entry.deck.release_id === currentRelease) * 2 +
    Number(!entry.deck.id.startsWith("builtin-"));
  for (const entry of entries) {
    const d = entry.deck;
    const key =
      selectableDeck(entry) && d.cards.length
        ? JSON.stringify([d.release_id, d.class, [...d.cards].sort()])
        : JSON.stringify([d.id]);
    const group = groups.get(key);
    if (!group) groups.set(key, [entry]);
    else group.push(entry);
  }
  return [...groups.values()].map((group) =>
    group.sort((a, b) => score(b) - score(a)),
  );
}
export function cleanupGroups(groups: DeckLibraryEntry[][]) {
  return groups.flatMap((group) => {
    const releases = new Map<string, DeckLibraryEntry["deck"][]>();
    for (const entry of group) {
      if (!selectableDeck(entry)) continue;
      const { deck } = entry;
      const peers = releases.get(deck.release_id);
      if (peers) peers.push(deck);
      else releases.set(deck.release_id, [deck]);
    }
    return [...releases.values()].filter((peers) => peers.length > 1);
  });
}
export function deckProblem(entry: DeckLibraryEntry): string | null {
  if (selectableDeck(entry)) return null;
  return (
    entry.problem ||
    (Object.hasOwn(DECK_CLASS_LABELS, entry.deck.class)
      ? "当前版本无法使用此卡组；记录仍保留，可导出备份。"
      : `不支持的职业：${entry.deck.class}；记录仍保留，可导出备份。`)
  );
}
/** Restore is a local backup file, never a deck code, URL, or relative path. */
export function isAbsoluteBackupPath(path: string): boolean {
  return (
    /^[A-Za-z]:[\\/]/.test(path) ||
    /^\\\\[^\\/]+[\\/][^\\/]+[\\/]/.test(path) ||
    path.startsWith("/")
  );
}
