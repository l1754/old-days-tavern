import { CardTip, useCardTip } from "./CardTip";
import { DeckCardName, ManaCurve, summarizeDeck } from "./DeckSummary";
import { useEffect, useMemo, useRef, useState } from "react";
import { bridge } from "./bridge";
import { displayCardText } from "./cardText";
import { description, raceLabel, referenceLabel } from "./cards";
import {
  activeFilterCount,
  eligibleDeckChoices,
  type ClassFilter,
  EMPTY_FILTER,
  filterCards,
  KEYWORD_LABELS,
  type CardKindFilter,
  type DeckFilterState,
  type SortKey,
} from "./deckFilter";
import { Modal } from "./Modal";
import type {
  CardDef,
  DeckIssue,
  DeckRules,
  HeroClass,
  SavedDeckView,
} from "./types";

const CLASS_LABELS: Record<HeroClass, string> = {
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

export function DeckBuilder({
  releaseId,
  releaseName,
  heroClass,
  rules,
  cards,
  initial,
  initialName = "",
  mode,
  deckId,
  existingIds,
  onSaved,
  onClose,
}: {
  releaseId: string;
  releaseName: string;
  heroClass: HeroClass;
  rules: DeckRules;
  cards: CardDef[];
  initial: string[];
  initialName?: string;
  mode: "new" | "edit";
  deckId: string | null;
  existingIds: string[];
  onSaved: (decks: SavedDeckView[], saved: SavedDeckView) => void;
  onClose: () => void;
}) {
  const [deck, setDeck] = useState(initial);
  const [filterState, setFilterState] = useState<DeckFilterState>({
    ...EMPTY_FILTER,
  });
  const updateFilter = (patch: Partial<DeckFilterState>) =>
    setFilterState((current) => ({ ...current, ...patch }));
  const [issues, setIssues] = useState<DeckIssue[]>([]);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [deckName, setDeckName] = useState(initialName);
  const [savedNotice, setSavedNotice] = useState("");
  const { tip, setTip, inspect } = useCardTip();
  const locked = useRef(false);
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);
  const cardMap = useMemo(() => new Map(cards.map((c) => [c.id, c])), [cards]);
  const { counts, selected } = summarizeDeck(deck, cardMap);
  useEffect(() => {
    setFilterState({ ...EMPTY_FILTER });
  }, [heroClass, releaseId]);
  const choices = eligibleDeckChoices(cards, rules, heroClass).sort(
    (a, b) => a.card.cost - b.card.cost || a.card.id.localeCompare(b.card.id),
  );
  const maxCopies = new Map(
    choices.map((choice) => [choice.card.id, choice.max_copies]),
  );
  const visible = filterCards(
    choices.map((choice) => choice.card),
    counts,
    filterState,
    heroClass,
  );
  function close() {
    alive.current = false;
    onClose();
  }
  function change(id: string, add: boolean) {
    setIssues([]);
    setError("");
    if (add) setDeck([...deck, id]);
    else {
      const next = [...deck];
      const index = next.lastIndexOf(id);
      if (index >= 0) next.splice(index, 1);
      setDeck(next);
    }
  }
  function toggleCost(cost: number) {
    updateFilter({
      cost: filterState.cost === cost ? null : cost,
    });
  }

  async function saveToLibrary() {
    if (locked.current) return;
    if (!deckName.trim()) {
      setError("先给卡组起个名字。");
      return;
    }
    locked.current = true;
    setBusy(true);
    setError("");
    setSavedNotice("");
    try {
      const errors = await bridge.validateDeck(releaseId, heroClass, deck);
      if (!alive.current) return;
      setIssues(errors);
      if (errors.length) return;
      const name = deckName.trim();
      const list = deckId
        ? await bridge.updateDeck(deckId, name, releaseId, heroClass, deck)
        : await bridge.saveDeck(name, releaseId, heroClass, deck);
      if (!alive.current) return;
      const saved = deckId
        ? list.find((item) => item.id === deckId)
        : list.find((item) => !existingIds.includes(item.id));
      if (!saved) {
        setSavedNotice("已保存，但未能在列表中找到它，请重新打开卡组列表。");
        return;
      }
      onSaved(list, saved);
    } catch (e) {
      if (alive.current) setError(String(e));
    } finally {
      locked.current = false;
      if (alive.current) setBusy(false);
    }
  }
  function issueText(issue: DeckIssue) {
    switch (issue.type) {
      case "InvalidClass":
        return "请选择一个职业。";
      case "Size":
        return `牌组需要 ${issue.expected} 张，当前 ${issue.actual} 张。`;
      case "UnknownCard":
        return `找不到卡牌 ${issue.card}。`;
      case "UnavailableCard":
        return `${displayCardText(cardMap.get(issue.card)?.name ?? issue.card)} 不属于当前职业或卡池。`;
      case "TooManyCopies":
        return `${displayCardText(cardMap.get(issue.card)?.name ?? issue.card)} 最多 ${issue.limit} 张，当前 ${issue.count} 张。`;
    }
  }
  return (
    <Modal label="编辑开局牌组" onClose={close}>
      <section className="replay-panel deck-builder">
        <header>
          <div>
            <h2>{mode === "edit" ? "编辑卡组" : "新建卡组"}</h2>
            <p>
              {releaseName} · {CLASS_LABELS[heroClass]}
              {mode === "edit" ? " · 保存后覆盖当前卡组" : ""}
            </p>
          </div>
          <button onClick={close}>返回牌桌</button>
        </header>
        <div className="deck-workspace">
          <div className="deck-pool">
            <div className="deck-controls">
              <input
                aria-label="搜索卡牌"
                placeholder="搜索卡牌名称"
                value={filterState.query}
                onChange={(e) => updateFilter({ query: e.target.value })}
              />
            </div>
            <div className="deck-filters" aria-label="卡牌筛选">
              <select
                aria-label="职业筛选"
                value={filterState.classFilter}
                onChange={(event) =>
                  updateFilter({
                    classFilter: event.target.value as ClassFilter,
                  })
                }
              >
                <option value="OwnAndNeutral">本职业 + 中立</option>
                <option value="Own">仅本职业</option>
                <option value="Neutral">仅中立</option>
              </select>
              <div
                className="deck-filter-costs"
                role="group"
                aria-label="按费用筛选"
              >
                <button
                  type="button"
                  className={filterState.cost === null ? "chip active" : "chip"}
                  aria-pressed={filterState.cost === null}
                  onClick={() => updateFilter({ cost: null })}
                >
                  全部
                </button>
                {[0, 1, 2, 3, 4, 5, 6, 7].map((cost) => (
                  <button
                    key={cost}
                    type="button"
                    className={
                      filterState.cost === cost ? "chip active" : "chip"
                    }
                    aria-pressed={filterState.cost === cost}
                    onClick={() => toggleCost(cost)}
                  >
                    {cost === 7 ? "7+" : cost}
                  </button>
                ))}
              </div>
              <select
                aria-label="卡牌类型"
                value={filterState.kind}
                onChange={(e) =>
                  updateFilter({ kind: e.target.value as CardKindFilter })
                }
              >
                <option value="All">全部类型</option>
                <option value="Minion">随从</option>
                <option value="Spell">法术</option>
                <option value="Weapon">武器</option>
                <option value="HeroPower">英雄技能</option>
              </select>
              <select
                aria-label="稀有度"
                value={filterState.rarity}
                onChange={(e) =>
                  updateFilter({
                    rarity: e.target.value as DeckFilterState["rarity"],
                  })
                }
              >
                <option value="All">全部稀有度</option>
                <option value="Free">免费</option>
                <option value="Common">普通</option>
                <option value="Rare">稀有</option>
                <option value="Epic">史诗</option>
                <option value="Legendary">传说</option>
              </select>
              <select
                aria-label="关键词"
                value={filterState.keyword}
                onChange={(e) => updateFilter({ keyword: e.target.value })}
              >
                <option value="All">全部关键词</option>
                {Object.entries(KEYWORD_LABELS).map(([keyword, label]) => (
                  <option key={keyword} value={keyword}>
                    {label}
                  </option>
                ))}
              </select>
              <select
                aria-label="排序"
                value={filterState.sort}
                onChange={(e) =>
                  updateFilter({ sort: e.target.value as SortKey })
                }
              >
                <option value="cost">按费用</option>
                <option value="name">按名称</option>
                <option value="attack">按攻击力</option>
                <option value="health">按生命值</option>
              </select>
              <label className="deck-only-selected">
                <input
                  type="checkbox"
                  checked={filterState.onlySelected}
                  onChange={(e) =>
                    updateFilter({ onlySelected: e.target.checked })
                  }
                />
                只看已选
              </label>
              <button
                type="button"
                disabled={activeFilterCount(filterState) === 0}
                onClick={() => setFilterState({ ...EMPTY_FILTER })}
              >
                清除筛选
              </button>
              <small aria-live="polite">
                显示 {visible.length} / {choices.length} 张
              </small>
            </div>

            {error && <p role="alert">{error}</p>}
            {!!issues.length && (
              <ul className="deck-issues" role="alert">
                {issues.map((issue, i) => (
                  <li key={i}>{issueText(issue)}</li>
                ))}
              </ul>
            )}
            <div className="deck-card-list">
              {visible.map((card) => {
                const max_copies = maxCopies.get(card.id) ?? 0;
                const count = counts.get(card.id) ?? 0;
                return (
                  <article
                    className={`deck-card ${count ? "included" : ""}`}
                    key={card.id}
                    data-card-id={card.id}
                  >
                    <span className="deck-cost">{card.cost}</span>
                    <div>
                      <strong>{displayCardText(card.name)}</strong>
                      <p>
                        {displayCardText(
                          description(card, (id) =>
                            referenceLabel(cardMap, id),
                          ),
                        )}
                      </p>
                      <small>
                        {card.kind === "Minion"
                          ? `随从 · ${card.attack} / ${card.health}${card.race ? ` · ${raceLabel(card.race)}` : ""}`
                          : card.kind === "Weapon"
                            ? `武器 · ${card.attack} / ${card.durability}`
                            : "法术"}{" "}
                        · {card.class === "Neutral" ? "中立" : "职业"} · 最多{" "}
                        {max_copies} 张
                      </small>
                    </div>
                    <div className="deck-quantity">
                      <button
                        aria-label={`移除${displayCardText(card.name)}`}
                        disabled={busy || count === 0}
                        onClick={() => change(card.id, false)}
                      >
                        −
                      </button>
                      <output aria-label={`${displayCardText(card.name)}数量`}>
                        {count}
                      </output>
                      <button
                        aria-label={`加入${displayCardText(card.name)}`}
                        disabled={
                          busy ||
                          count >= max_copies ||
                          deck.length >= rules.required_size
                        }
                        onClick={() => change(card.id, true)}
                      >
                        ＋
                      </button>
                    </div>
                  </article>
                );
              })}
            </div>
          </div>
          <aside className="deck-summary" aria-label="卡组概览">
            <div className="deck-controls deck-name">
              <input
                aria-label="卡组名称"
                placeholder="卡组名称"
                maxLength={30}
                value={deckName}
                onChange={(e) => setDeckName(e.target.value)}
              />
              <strong aria-live="polite">
                已选 {deck.length} / {rules.required_size} 张
              </strong>
            </div>
            <h3>费用曲线</h3>
            <ManaCurve selected={selected} />
            <h3>
              已选卡牌{" "}
              <small>
                {selected.length} 种 · {deck.length} 张
              </small>
            </h3>
            <ul
              onScroll={() => setTip(undefined)}
              className="deck-picked"
              aria-label="已选卡牌"
            >
              {selected.length === 0 && (
                <li className="deck-empty">从卡池中加入卡牌</li>
              )}
              {selected.map(({ id, count, name, cost, race }) => (
                <li
                  key={id}
                  onMouseMove={(e) => {
                    if (tip?.id !== id) inspect(id, e.currentTarget);
                  }}
                  onMouseLeave={() => setTip(undefined)}
                  onFocus={(e) => inspect(id, e.currentTarget)}
                  onBlur={() => setTip(undefined)}
                >
                  <span className="deck-cost">{cost ?? "?"}</span>
                  <span
                    tabIndex={0}
                    aria-describedby={
                      tip?.id === id ? "picked-details" : undefined
                    }
                  >
                    <DeckCardName name={name} race={race} />
                  </span>
                  <b>×{count}</b>
                  <button
                    type="button"
                    disabled={busy}
                    aria-label={`从已选卡牌移除一张${name}`}
                    title={`移除一张${name}`}
                    onClick={() => {
                      if (count === 1) setTip(undefined);
                      change(id, false);
                    }}
                  >
                    −
                  </button>
                </li>
              ))}
            </ul>
            <div className="deck-save">
              <button
                disabled={busy}
                onClick={() => {
                  setDeck([]);
                  setIssues([]);
                }}
              >
                清空牌组
              </button>
              <button
                disabled={busy || !deckName.trim()}
                onClick={() => void saveToLibrary()}
              >
                {mode === "edit" ? "保存修改" : "保存到我的卡组"}
              </button>
              {savedNotice && <small role="status">{savedNotice}</small>}
            </div>
            {tip && counts.has(tip.id) && <CardTip tip={tip} cards={cardMap} />}
          </aside>
        </div>
      </section>
    </Modal>
  );
}
