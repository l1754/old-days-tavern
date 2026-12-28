import { preferences, toggleStar, styles, styleOf } from "./playPreferences";
import { CLASS_ICONS } from "./classIcons";
import { useCardTip, CardTip } from "./CardTip";
import { useMemo, useState } from "react";
import {
  DECK_CLASS_LABELS,
  deckProblem,
  groupDecks,
  selectableDeck,
} from "./deckLibrary";
import { DeckCardName, ManaCurve, summarizeDeck } from "./DeckSummary";
import type { Bootstrap, DeckLibraryEntry, SavedDeckView } from "./types";

export type BrowseProps = {
  releases?: Bootstrap["releases"];
  currentRelease?: string;
  selectedId?: string | null;
  onSelectDeck: (deck: SavedDeckView, mode?: "edit") => void;
};
const heroes = new Map<string, string>(Object.entries(DECK_CLASS_LABELS));
const label = (key: string) => heroes.get(key) ?? key;
const builtin = (id: string) => id.startsWith("builtin-");

export function DeckBrowser({
  entries,
  releases,
  selectedId,
  currentRelease,
  onSelectDeck,
  busy,
  onExport,
  onDelete,
}: BrowseProps & {
  entries: DeckLibraryEntry[];
  busy: boolean;
  onExport: (id: string) => void;
  onDelete: (id: string) => void;
}) {
  const [list, setList] = useState("");
  const [style, setStyle] = useState("");
  const [{ recent, stars }, setPrefs] = useState(preferences);
  const [starError, setStarError] = useState(false);
  const [query, setQuery] = useState("");
  const [pool, setPool] = useState(currentRelease ?? "");
  const [hero, setHero] = useState("");
  const [focus, setFocus] = useState(selectedId);
  const [confirm, setConfirm] = useState<DeckLibraryEntry["deck"] | null>(null);
  const catalogs = useMemo(() => {
    const used = new Set(entries.map((e) => e.deck.release_id));
    if (currentRelease) used.add(currentRelease);
    return new Map(
      releases
        ?.filter((r) => used.has(r.id))
        .map((r) => [
          r.id,
          { name: r.name, cards: new Map(r.cards.map((c) => [c.id, c])) },
        ]),
    );
  }, [entries, releases, currentRelease]);
  const sets = [
    ...new Set([
      ...(currentRelease ? [currentRelease] : []),
      ...entries.map((e) => e.deck.release_id),
    ]),
  ];
  const professions = [...new Set(entries.map((e) => e.deck.class))].sort(
    (a, b) => label(a).localeCompare(label(b), "zh-CN"),
  );
  const title = (id: string) => catalogs.get(id)?.name ?? id;
  const groups = useMemo(() => {
    const term = query.trim().toLowerCase();
    const matches = entries.filter(({ deck: d }) => {
      if (
        (list === "stars" && !stars.includes(d.id)) ||
        (list === "recent" && !recent.includes(d.id)) ||
        (style && styleOf(d) !== style) ||
        (pool && d.release_id !== pool) ||
        (hero && d.class !== hero)
      )
        return false;
      const catalog = catalogs.get(d.release_id);
      return (
        !term ||
        [
          d.name,
          label(d.class),
          catalog?.name,
          ...d.cards.map((id) => catalog?.cards.get(id)?.name ?? id),
        ].some((v) => v?.toLowerCase().includes(term))
      );
    });
    return groupDecks(matches, currentRelease, selectedId).sort(
      ([{ deck: a }], [{ deck: b }]) =>
        (list === "recent" ? recent.indexOf(a.id) - recent.indexOf(b.id) : 0) ||
        Number(stars.includes(b.id)) - Number(stars.includes(a.id)) ||
        Number(b.id === selectedId) - Number(a.id === selectedId) ||
        Number(b.release_id === currentRelease) -
          Number(a.release_id === currentRelease) ||
        Number(builtin(a.id)) - Number(builtin(b.id)) ||
        label(a.class).localeCompare(label(b.class), "zh-CN") ||
        a.name.localeCompare(b.name, "zh-CN"),
    );
  }, [
    entries,
    catalogs,
    currentRelease,
    selectedId,
    hero,
    pool,
    query,
    list,
    style,
    recent,
    stars,
  ]);
  const rows = groups.map((g) => g[0]);
  const active = rows.find((e) => e.deck.id === focus) ?? rows[0];
  const deck = active?.deck;
  const usable = active && selectableDeck(active);
  const catalog = deck && catalogs.get(deck.release_id);
  const { tip, setTip, inspect } = useCardTip();
  const summary =
    deck && catalog ? summarizeDeck(deck.cards, catalog.cards) : null;
  const reset = () => {
    setList("");
    setStyle("");
    setHero("");
    setPool(currentRelease ?? "");
    setQuery("");
    setFocus(selectedId);
    setConfirm(null);
  };
  return (
    <div className="library-browser" onChange={() => setConfirm(null)}>
      <div className="library-index">
        <div className="library-filters">
          <input
            type="search"
            aria-label="搜索卡组或卡牌"
            placeholder="搜索卡组、职业或卡牌"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <select
            aria-label="筛选卡池"
            value={pool}
            onChange={(e) => setPool(e.target.value)}
          >
            <option value="">全部卡池</option>
            {sets.map((id) => (
              <option key={id} value={id}>
                {title(id)}
              </option>
            ))}
          </select>
          <select
            aria-label="筛选职业"
            value={hero}
            onChange={(e) => setHero(e.target.value)}
          >
            <option value="">全部职业</option>
            {professions.map((cls) => (
              <option key={cls} value={cls}>
                {label(cls)}
              </option>
            ))}
          </select>
          <select
            aria-label="常用卡组"
            value={list}
            onChange={(e) => setList(e.target.value)}
          >
            <option value="">全部卡组</option>
            <option value="stars">我的收藏</option>
            <option value="recent">最近使用</option>
          </select>
          <select
            aria-label="筛选流派"
            value={style}
            onChange={(e) => setStyle(e.target.value)}
          >
            <option value="">全部流派</option>
            {styles.map((t) => (
              <option key={t}>{t}</option>
            ))}
          </select>
        </div>
        <div className="library-count">
          <span role="status">
            共 {rows.length} 组，可用 {rows.filter(selectableDeck).length} 组
          </span>
          {(hero ||
            pool !== (currentRelease ?? "") ||
            query ||
            list ||
            style) && <button onClick={reset}>重置</button>}
        </div>
        <ul
          className="deck-library-entries"
          aria-label="所有已保存卡组"
          key={JSON.stringify([pool, hero, query, list, style])}
        >
          {rows.map((entry) => {
            const d = entry.deck;
            const problem = deckProblem(entry);
            return (
              <li key={d.id} className={entry === active ? "is-preview" : ""}>
                <button
                  className="library-row"
                  aria-label={`预览卡组：${d.name}`}
                  aria-pressed={entry === active}
                  onClick={() => {
                    setFocus(d.id);
                    setConfirm(null);
                  }}
                >
                  <span className="library-class" data-hero={d.class}>
                    <span aria-hidden="true">
                      {CLASS_ICONS[d.class as keyof typeof CLASS_ICONS]}{" "}
                    </span>
                    {label(d.class)}
                  </span>
                  <span className="library-name">
                    <strong>
                      {stars.includes(d.id) ? "★ " : ""}
                      {d.name}
                    </strong>
                    <small>
                      {title(d.release_id).replace("（九职业完整卡池）", "")}
                      {styleOf(d) && " · " + styleOf(d)}
                    </small>
                    {problem && (
                      <small className="deck-library-problem">
                        不可用：{problem}
                      </small>
                    )}
                  </span>
                </button>
                <button
                  className="library-use"
                  aria-label={`选择卡组：${d.name}`}
                  disabled={busy || !!problem}
                  onClick={() => {
                    const value = selectableDeck(entry);
                    if (value) onSelectDeck(value);
                  }}
                >
                  {d.id === selectedId ? "当前" : "选用"}
                </button>
              </li>
            );
          })}
        </ul>
      </div>
      {deck ? (
        <section className="library-preview" aria-label="卡组预览">
          <div>
            <small>
              {label(deck.class)} · {title(deck.release_id)}
            </small>
            <h3>
              {deck.name}{" "}
              <button
                className="star-toggle"
                aria-label="收藏卡组"
                aria-pressed={stars.includes(deck.id)}
                onClick={() => {
                  const next = toggleStar(deck.id);
                  setStarError(!next);
                  if (next) setPrefs({ recent, stars: next });
                }}
              >
                {stars.includes(deck.id) ? "★" : "☆"}
              </button>
            </h3>
            {starError && <small role="alert">无法保存收藏</small>}
          </div>
          <div className="library-tools">
            <button
              disabled={busy || !usable}
              onClick={() => usable && onSelectDeck(usable, "edit")}
            >
              编辑
            </button>
            <details className="library-extra" key={deck.id}>
              <summary>更多</summary>
              <div>
                <button
                  disabled={busy}
                  aria-label={`导出卡组：${deck.name}`}
                  onClick={() => onExport(deck.id)}
                >
                  导出
                </button>
                <button
                  disabled={busy || !usable}
                  className="library-danger"
                  onClick={(e) => {
                    e.currentTarget.closest("details")!.open = false;
                    setConfirm(deck);
                  }}
                >
                  删除
                </button>
              </div>
            </details>
          </div>
          {confirm === deck && (
            <div className="library-confirm">
              确定删除「{deck.name}」？此操作无法撤销。
              <button disabled={busy} onClick={() => setConfirm(null)}>
                取消
              </button>
              <button
                disabled={busy}
                onClick={() => {
                  setConfirm(null);
                  onDelete(deck.id);
                }}
              >
                确认删除
              </button>
            </div>
          )}
          {summary && <ManaCurve selected={summary.selected} />}
          <div className="library-count">
            <b>卡牌明细</b>
            <span>{deck.cards.length} 张</span>
          </div>
          <ul
            onScroll={() => setTip(undefined)}
            key={deck.id}
            className="library-cards"
            aria-label="卡牌明细"
          >
            {(summary ?? summarizeDeck(deck.cards, new Map())).selected.map(
              (c) => (
                <li
                  key={c.id}
                  tabIndex={0}
                  aria-describedby={
                    tip?.id === c.id ? "picked-details" : undefined
                  }
                  onFocus={(e) => inspect(c.id, e.currentTarget)}
                  onBlur={() => setTip(undefined)}
                  onMouseEnter={(e) => inspect(c.id, e.currentTarget)}
                  onMouseLeave={() => setTip(undefined)}
                >
                  <b>{c.cost ?? "?"}</b>
                  <span>
                    <DeckCardName name={c.name} race={c.race} />
                  </span>
                  <small>×{c.count}</small>
                </li>
              ),
            )}
          </ul>
          {tip && catalog && deck.cards.includes(tip.id) && (
            <CardTip tip={tip} cards={catalog.cards} />
          )}
        </section>
      ) : (
        <div className="library-empty">
          {entries.length
            ? "没有符合条件的卡组"
            : "卡组库为空。先保存卡组，或在「管理与备份」中恢复备份。"}
        </div>
      )}
    </div>
  );
}
