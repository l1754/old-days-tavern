import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Modal } from "./Modal";
import { BattleEffects, matchResult, type Frame } from "./battleEffects";
import { BattleSound, theme } from "./battleSound";
import "./battle-media.css";
import { useTableTheme } from "./themes/ThemePicker";

const key = "old-days.media.v1";
function settings() {
  const defaults = {
    motion: window.matchMedia?.("(prefers-reduced-motion: reduce)").matches
      ? 0
      : 1,
    effects: 42,
    music: 19,
    room: 12,
  };
  try {
    const stored = JSON.parse(localStorage.getItem(key) ?? "null");
    if (
      [0, 0.25, 0.5, 1, 1.25].includes(stored?.motion) &&
      [stored.effects, stored.music].every(
        (v) => Number.isInteger(v) && v >= 0 && v <= 100,
      )
    )
      return {
        motion: Number(stored.motion),
        effects: Number(stored.effects),
        music: Number(stored.music),
        room:
          Number.isInteger(stored.room) &&
          stored.room >= 0 &&
          stored.room <= 100
            ? Number(stored.room)
            : stored.music || stored.effects
              ? defaults.room
              : 0,
      };
  } catch {
    /* Storage disabled: keep this session's preferences in memory. */
  }
  return defaults;
}

export function BattleMedia({
  gameId,
  log,
  viewer,
  paused,
  cards,
  seconds,
  players,
}: Frame & {
  seconds?: number | null;
  players?: ReadonlyArray<{ class: string; weapon?: unknown }>;
  paused: boolean;
  cards: ReadonlyMap<
    string,
    {
      name: string;
      kind?: string;
    }
  >;
}) {
  const themePicker = useTableTheme();
  const [prefs, setPrefs] = useState(settings);
  const [open, setOpen] = useState(false);
  const [listen, setListen] = useState(false);
  const [unavailable, setUnavailable] = useState(false);
  const audio = useRef<BattleSound | null>(null);
  const fx = useRef<BattleEffects | null>(null);
  const musicOn = (!!gameId && !paused) || listen;
  useEffect(() => {
    try {
      localStorage.setItem(key, JSON.stringify(prefs));
    } catch {
      /* optional */
    }
  }, [prefs]);
  useLayoutEffect(() => {
    const player = new BattleEffects();
    fx.current = player;
    return () => {
      player.reset();
      fx.current = null;
      audio.current?.dispose();
      audio.current = null;
    };
  }, []);
  useEffect(() => {
    function sync() {
      const hidden = document.hidden;
      if (hidden) fx.current?.reset();
      audio.current?.levels(
        hidden ? 0 : prefs.effects,
        !hidden && musicOn ? prefs.music : 0,
        !hidden && musicOn ? prefs.room : 0,
      );
    }
    function unlock() {
      if (!prefs.music && !prefs.effects && !prefs.room) return;
      try {
        if (!audio.current) {
          audio.current = new BattleSound();
          sync();
        }
        audio.current.resume();
      } catch {
        setUnavailable(true);
      }
    }
    function click(event: MouseEvent) {
      if (!(event.target instanceof Element)) return;
      const button = event.target.closest("button");
      if (!button || button.disabled || button.closest(".media-panel")) return;
      const label =
        button.getAttribute("aria-label") || button.textContent || "";
      audio.current?.play(
        button.matches(".hand-card,.minion,.library-row") || /^加入/.test(label)
          ? "Select"
          : /取消|关闭|移除/.test(label)
            ? "Cancel"
            : "Click",
      );
    }
    function saved() {
      audio.current?.play("Saved");
    }
    window.addEventListener("deck-saved", saved);
    document.addEventListener("click", click, true);
    sync();
    document.addEventListener("pointerdown", unlock, true);
    document.addEventListener("keydown", unlock, true);
    document.addEventListener("visibilitychange", sync);
    return () => {
      window.removeEventListener("deck-saved", saved);
      document.removeEventListener("click", click, true);
      document.removeEventListener("pointerdown", unlock, true);
      document.removeEventListener("keydown", unlock, true);
      document.removeEventListener("visibilitychange", sync);
    };
  }, [prefs, musicOn]);
  useLayoutEffect(() => {
    fx.current?.update(
      { gameId, log, viewer },
      cards,
      prefs.motion,
      (cue, f) => {
        const actor =
          f.player === "One"
            ? players?.[0]
            : f.player === "Two"
              ? players?.[1]
              : undefined;

        const card = typeof f.card === "string" ? cards.get(f.card) : undefined;
        audio.current?.play(cue, {
          hero: actor?.class,
          spell: card?.kind === "Spell" ? card.name : undefined,
          weapon:
            (!!actor?.weapon || f.brokenOnSwing === true) &&
            !!f.attacker &&
            typeof f.attacker === "object" &&
            "Hero" in f.attacker,
          amount: typeof f.amount === "number" ? f.amount : undefined,
          fatigue:
            f.source === "Fatigue" ||
            (!!f.source &&
              typeof f.source === "object" &&
              "Fatigue" in f.source),
          outcome: matchResult(f.outcome, viewer),
        });
      },
    );
  }, [gameId, log, viewer, cards, prefs.motion, players]);
  const lastSecond = useRef<number | null | undefined>(undefined);
  useEffect(() => {
    if (
      seconds != null &&
      seconds > 0 &&
      seconds <= 10 &&
      seconds !== lastSecond.current &&
      !paused &&
      !document.hidden
    )
      audio.current?.play("Tick");
    lastSecond.current = seconds;
  }, [seconds, paused]);
  useEffect(() => {
    document.documentElement.dataset.cardMotion = prefs.motion ? "on" : "off";
    return () => {
      delete document.documentElement.dataset.cardMotion;
    };
  }, [prefs.motion]);
  const close = () => {
    setListen(false);
    setOpen(false);
  };
  return (
    <>
      <button
        className="header-settings"
        onClick={() => setOpen(true)}
        aria-label="设置"
      >
        ⚙ 设置
      </button>
      {open && (
        <Modal label="设置" onClose={close}>
          <section className="replay-panel media-panel">
            <header>
              <h2>设置</h2>
              <button onClick={close}>完成</button>
            </header>
            {themePicker}
            <label>
              动作动画
              <select
                value={prefs.motion}
                onChange={(e) => {
                  fx.current?.reset();
                  setPrefs({ ...prefs, motion: Number(e.target.value) });
                }}
              >
                <option value="1.25">舒缓</option>
                <option value="1">正常</option>
                <option value="0.5">快速</option>
                <option value="0.25">极速</option>
                <option value="0">关闭</option>
              </select>
            </label>
            {(["effects", "music", "room"] as const).map((field) => {
              const title =
                field === "effects"
                  ? "对战音效"
                  : field === "music"
                    ? "背景音乐"
                    : "酒馆环境";
              return (
                <label key={field}>
                  {title}
                  <input
                    type="range"
                    min="0"
                    max="100"
                    aria-label={title}
                    value={prefs[field]}
                    onChange={(e) =>
                      setPrefs({ ...prefs, [field]: Number(e.target.value) })
                    }
                  />
                  <output>{prefs[field]}%</output>
                </label>
              );
            })}
            <div className="media-actions">
              <button
                disabled={!prefs.effects || unavailable}
                onClick={() => audio.current?.play("Healed")}
              >
                试听音效
              </button>
              {(!gameId || paused) && (
                <button
                  disabled={(!prefs.music && !prefs.room) || unavailable}
                  onClick={() => setListen(!listen)}
                >
                  {listen ? "停止试听" : "试听音乐与环境"}
                </button>
              )}
              <button
                onClick={() => {
                  setListen(false);
                  setPrefs({ ...prefs, effects: 0, music: 0, room: 0 });
                }}
              >
                全部静音
              </button>
            </div>
            <p>{unavailable ? "音频不可用" : `酒馆乐曲 · ${theme}`}</p>
          </section>
        </Modal>
      )}
    </>
  );
}
