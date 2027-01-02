import { useEffect, useState } from "react";
import { bridge } from "./bridge";
import type { PlayerId, Snapshot } from "./types";

type View = Awaited<ReturnType<typeof bridge.duelView>>;

// Keep the session snapshot separate for saves, polling and match history.
export function useDuelView(
  base: Snapshot | null,
  enabled: boolean,
  requests?: number,
) {
  const game = enabled ? base?.game_id : undefined;
  const revision = base?.observation.revision;
  const turn = base?.observation.turn;
  const [manual, setManual] = useState<{
    turn: number | undefined;
    seat: PlayerId;
  }>();
  const seat =
    manual && manual.turn === turn
      ? manual.seat
      : (base?.observation.active_player ?? "One");
  const [panel, setPanel] = useState(true);
  const [frame, setFrame] = useState<View>();
  const [failure, setFailure] = useState(false);
  useEffect(() => {
    setManual(undefined);
    setFrame(undefined);
    setFailure(false);
    setPanel(true);
  }, [game]);
  useEffect(() => {
    if (!game || (seat === "One" && !panel)) return;
    let active = true;
    let retry: ReturnType<typeof setTimeout>;
    async function update(id: string) {
      try {
        const result = await bridge.duelView(id, seat);
        if (!active) return;
        setFrame(result);
        setFailure(false);
      } catch {
        if (!active) return;
        setFailure(true);
        retry = setTimeout(() => void update(id), 1200);
      }
    }
    void update(game);
    return () => {
      active = false;
      clearTimeout(retry);
    };
  }, [game, revision, seat, panel, requests]);
  const current =
    game &&
    frame?.snapshot.game_id === game &&
    frame.snapshot.observation.viewer === seat
      ? frame
      : undefined;
  return {
    shown: seat === "Two" && current ? current.snapshot : base,
    notes: current?.notes,
    failure: enabled && failure,
    panel: enabled && panel,
    setPanel,
    flip: () => {
      setFailure(false);
      setFrame(undefined);
      setManual({ turn, seat: seat === "One" ? "Two" : "One" });
    },
  };
}

export function Tactics({
  notes,
  viewer,
}: {
  notes?: View["notes"];
  viewer: PlayerId;
}) {
  return (
    <div className="duel-notes">
      <strong>{viewer === "One" ? "一号位" : "二号位"} · 模型战术摘要</strong>
      {!notes?.length && <p>{notes ? "本席暂无战术摘要" : "正在读取…"}</p>}
      {notes?.map(({ turn, model, lines }, i) => (
        <article key={i}>
          <small>
            {turn === 0 ? "起手换牌" : `第 ${turn} 回合`} · {model}
          </small>
          {lines.map((line) => (
            <p key={line}>{line}</p>
          ))}
        </article>
      ))}
    </div>
  );
}
