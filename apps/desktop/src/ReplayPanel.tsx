import { useEffect, useMemo, useRef, useState } from "react";
import { bridge } from "./bridge";
import { description, referenceLabel } from "./cards";
import { displayCardText } from "./cardText";
import { LogLines } from "./LogLines";
import { renderEvents } from "./logText";
import { Modal } from "./Modal";
import type { CardDef, ReplayFrame, PlayerId } from "./types";

export function ReplayPanel({
  initial,
  cards,
  onClose,
}: {
  initial: ReplayFrame;
  cards: Map<string, CardDef>;
  onClose: () => void;
}) {
  const [frame, setFrame] = useState(initial);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [playing, setPlaying] = useState(false);
  const [delay, setDelay] = useState(800);
  const [logOpen, setLogOpen] = useState(true);
  const locked = useRef(false);
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);
  useEffect(() => {
    if (!playing || busy) return;
    if (frame.position >= frame.total) {
      setPlaying(false);
      return;
    }
    const timer = setTimeout(() => {
      void seek(frame.position + 1);
    }, delay);
    return () => clearTimeout(timer);
  }, [playing, busy, frame, delay]);
  function go(position: number, viewer: PlayerId = frame.observation.viewer) {
    setPlaying(false);
    void seek(position, viewer);
  }
  async function seek(
    position: number,
    viewer: PlayerId = frame.observation.viewer,
  ) {
    if (locked.current) return;
    locked.current = true;
    setBusy(true);
    setError("");
    try {
      const next = await bridge.seekReplay(position, viewer);
      if (alive.current) setFrame(next);
    } catch (e) {
      if (alive.current) {
        setError(String(e));
        setPlaying(false);
      }
    } finally {
      locked.current = false;
      if (alive.current) setBusy(false);
    }
  }
  const view = frame.observation;
  /** A frame carries the events of the current step; the live renderer draws them. */
  const logGroups = useMemo(
    () => renderEvents(frame.events, cards, view.viewer),
    [frame.events, view.viewer, cards],
  );
  const textOf = (cardId: string) => {
    const def = cards.get(cardId);
    return def ? description(def, (id) => referenceLabel(cards, id)) : "";
  };
  return (
    <Modal label="全信息单机回放" onClose={onClose}>
      <section className="replay-panel">
        <header>
          <div>
            <h2>全信息单机回放</h2>
            <p>回放包含双方手牌。</p>
          </div>
          <button onClick={onClose}>返回牌桌</button>
        </header>
        {error && <p role="alert">{error}</p>}
        <div className="replay-controls">
          <button
            disabled={!playing && frame.position === frame.total}
            onClick={() => setPlaying(!playing)}
          >
            {playing ? "暂停回放" : "播放回放"}
          </button>
          <select
            aria-label="播放速度"
            value={delay}
            onChange={(e) => setDelay(Number(e.target.value))}
          >
            <option value={1600}>0.5×</option>
            <option value={800}>1×</option>
            <option value={400}>2×</option>
          </select>
          <button disabled={busy || frame.position === 0} onClick={() => go(0)}>
            回到开始
          </button>
          <button
            disabled={busy || frame.position === 0}
            onClick={() => go(frame.position - 1)}
          >
            上一步
          </button>
          <strong data-testid="replay-position">
            {frame.position} / {frame.total}
          </strong>
          <button
            disabled={busy || frame.position === frame.total}
            onClick={() => go(frame.position + 1)}
          >
            下一步
          </button>
          <button
            disabled={busy || frame.position === frame.total}
            onClick={() => go(frame.total)}
          >
            跳到结尾
          </button>
          <label>
            观察视角{" "}
            <select
              aria-label="回放视角"
              disabled={busy}
              value={view.viewer}
              onChange={(e) => go(frame.position, e.target.value as PlayerId)}
            >
              <option value="One">玩家一</option>
              <option value="Two">玩家二</option>
            </select>
          </label>
        </div>
        <p className="replay-status">
          第 {view.turn} 回合 ·{" "}
          {view.phase === "Mulligan"
            ? "换牌阶段"
            : view.phase === "Finished"
              ? "对局已结束"
              : view.active_player === "One"
                ? "玩家一行动"
                : "玩家二行动"}
          {busy ? " · 正在重演…" : ""}
        </p>
        <section className="replay-log">
          <div className="replay-log-heading">
            <h3>这一步的对局记录</h3>
            <button
              className="quiet"
              aria-expanded={logOpen}
              aria-controls="replay-log"
              onClick={() => setLogOpen((open) => !open)}
            >
              {logOpen ? "收起记录" : "展开记录"}
            </button>
          </div>
          <div id="replay-log" className="event-log" hidden={!logOpen}>
            {logGroups.length > 0 ? (
              <LogLines groups={logGroups} />
            ) : (
              <p className="log-note">这一步没有可显示的事件。</p>
            )}
          </div>
        </section>
        <div className="replay-boards">
          {view.players.map((p, index) => (
            <section key={index}>
              <h3>
                玩家{index === 0 ? "一" : "二"} ·{" "}
                {
                  {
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
                  }[p.class]
                }
              </h3>
              <p>
                ♥ {p.health}
                {p.frozen ? " · 冻结" : ""}
                {p.immune ? " · 免疫" : ""}　⛨ {p.armor}　法力 {p.mana}/
                {p.max_mana}　手牌 {p.hand_count}　牌库 {p.deck_count}
                {p.deck_count === 0 && `　下次疲劳 ${p.fatigue + 1}`}
                {p.spell_damage ? `　法术伤害 +${p.spell_damage}` : ""}
                {p.weapon
                  ? `　武器 ${p.weapon.attack}/${p.weapon.durability}`
                  : ""}
              </p>
              <div className="replay-minions">
                {p.board.length ? (
                  p.board.map((m) => {
                    const text = textOf(m.card_id);
                    return (
                      <article key={m.handle}>
                        <strong>{displayCardText(m.name)}</strong>
                        {text && <p className="replay-text">{text}</p>}
                        <span>
                          {m.frozen ? "冻结 · " : ""}
                          {m.divine_shield ? "圣盾 · " : ""}
                          {m.silenced ? "沉默 · " : ""}
                          {m.windfury ? `风怒 ${m.attacks_used}/2 · ` : ""}
                          {m.stealth ? "潜行 · " : ""}
                          {m.poisonous ? "伤害消灭随从 · " : ""}
                          {m.spell_damage
                            ? `法术伤害 +${m.spell_damage} · `
                            : ""}
                          {m.taunt ? "嘲讽 · " : ""}⚔ {m.attack}　♥ {m.health}
                        </span>
                      </article>
                    );
                  })
                ) : (
                  <span className="muted">战场为空</span>
                )}
              </div>
            </section>
          ))}
        </div>
        <section className="replay-hand">
          <h3>{view.viewer === "One" ? "玩家一" : "玩家二"}当时的手牌</h3>
          <div>
            {view.hand.map((c) => {
              const text = textOf(c.card_id);
              return (
                <article key={c.handle} title={text || undefined}>
                  <b>{c.cost}</b> {displayCardText(c.name)}
                  {text && <p className="replay-text">{text}</p>}
                </article>
              );
            })}
          </div>
        </section>
      </section>
    </Modal>
  );
}
