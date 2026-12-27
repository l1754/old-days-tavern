import { useEffect, useRef, useState } from "react";
import type { PointerEvent as ReactPointer } from "react";
import type { Selection, Target, LegalAction, Action } from "./types";
import { actionTarget, playChoices, sameTarget } from "./actions";

export type Drop = {
  target: Target | null;
  position: number | null;
  onTable: boolean;
};
type Decision =
  | { kind: "submit"; action: Action }
  | { kind: "pick"; target: Target | null }
  | { kind: "cancel" };

// A gesture can narrow legal options. It never creates an action.
export function resolveDrop(options: LegalAction[], drop: Drop): Decision {
  const cancel = { kind: "cancel" } as const;
  if (!drop.onTable || !options.length) return cancel;
  if (playChoices(options).length) return { kind: "pick", target: null };
  const needsTarget = options.some((o) => actionTarget(o.action) !== null);
  const needsSlot = options.some(
    (o) => o.action.type === "PlayCard" && o.action.position !== null,
  );
  if (needsTarget) {
    const matches = options.filter(
      (o) => drop.target && sameTarget(actionTarget(o.action), drop.target),
    );
    if (matches.length === 1)
      return { kind: "submit", action: matches[0].action };
    if (matches.length > 1) return { kind: "pick", target: drop.target };
    if (needsSlot && drop.position !== null && !drop.target)
      return { kind: "pick", target: null };
    return cancel;
  }
  const matches = needsSlot
    ? options.filter(
        (o) =>
          o.action.type === "PlayCard" &&
          drop.position !== null &&
          o.action.position === drop.position,
      )
    : options;
  return matches.length === 1
    ? { kind: "submit", action: matches[0].action }
    : cancel;
}
function hit(x: number, y: number): Drop {
  const el = document.elementFromPoint(x, y);
  const board = el?.closest(".board-row.mine");
  const hero = el?.closest<HTMLElement>(".hero")?.dataset.player;
  const handle = el?.closest<HTMLElement>(".minion")?.dataset.handle;
  const target: Target | null =
    hero === "One" || hero === "Two"
      ? { Hero: hero }
      : handle
        ? { Minion: Number(handle) }
        : null;
  const position = board
    ? [...board.querySelectorAll(".minion")].filter((m) => {
        const r = m.getBoundingClientRect();
        return x > r.x + r.width / 2;
      }).length
    : null;
  return {
    target,
    position,
    onTable:
      !!el?.closest(".table") &&
      !el.closest(
        ".hand,.pause-overlay,.turn-actions,.turn-timer,.tracking-choice,.result-overlay",
      ),
  };
}
type Gesture = {
  x: number;
  y: number;
  fromX: number;
  fromY: number;
  position: number | null;
  valid: boolean;
};
export function useBattleDrag(
  key: string,
  callbacks: {
    begin: (selection: Selection) => void;
    options: (selection: Selection) => LegalAction[];
    finish: (decision: Decision) => void;
  },
) {
  const callbacksRef = useRef(callbacks);
  callbacksRef.current = callbacks;
  const stop = useRef<null | (() => void)>(null);
  const [gesture, set] = useState<Gesture | null>(null);
  useEffect(
    () => () => {
      stop.current?.();
    },
    [key],
  );
  function bind(selection: Selection, enabled: boolean) {
    if (!enabled) return {};
    return {
      onPointerDown: (e: ReactPointer<HTMLButtonElement>) => {
        if (!e.isPrimary || e.button !== 0 || stop.current) return;
        const {
          clientX: fromX,
          clientY: fromY,
          pointerId,
          currentTarget: source,
        } = e;
        let dragging = false;
        const controller = new AbortController();
        const opt = { signal: controller.signal, capture: true };
        function clear() {
          controller.abort();
          stop.current = null;
          if (source.hasPointerCapture(pointerId))
            source.releasePointerCapture(pointerId);
          set(null);
        }
        function cancel() {
          clear();
          if (dragging) callbacksRef.current.finish({ kind: "cancel" });
        }
        stop.current = cancel;
        window.addEventListener(
          "pointermove",
          (ev) => {
            if (ev.pointerId !== pointerId) return;
            const { clientX: x, clientY: y } = ev;
            if (!dragging) {
              if (Math.hypot(x - fromX, y - fromY) < 6) return;
              dragging = true;
              if (source.isConnected) source.setPointerCapture(pointerId);
              callbacksRef.current.begin(selection);
            }
            ev.preventDefault();
            const drop = hit(x, y);
            set({
              fromX,
              fromY,
              x,
              y,
              position: drop.position,
              valid:
                resolveDrop(callbacksRef.current.options(selection), drop)
                  .kind !== "cancel",
            });
          },
          opt,
        );
        window.addEventListener(
          "pointerup",
          (ev) => {
            if (ev.pointerId !== pointerId) return;
            clear();
            if (!dragging) return;
            // Suppress only the synthetic click that follows this release.
            const block = (click: MouseEvent) => {
              click.preventDefault();
              click.stopImmediatePropagation();
            };
            window.addEventListener("click", block, {
              capture: true,
              once: true,
            });
            window.setTimeout(
              () => window.removeEventListener("click", block, true),
              0,
            );
            callbacksRef.current.finish(
              resolveDrop(
                callbacksRef.current.options(selection),
                hit(ev.clientX, ev.clientY),
              ),
            );
          },
          opt,
        );
        window.addEventListener("pointercancel", cancel, opt);
        // A focus change between two cards also fires blur in the capture phase.
        window.addEventListener("blur", cancel, { signal: controller.signal });
        window.addEventListener("contextmenu", cancel, opt);
        window.addEventListener(
          "keydown",
          (ev) => {
            if (ev.key === "Escape") cancel();
          },
          opt,
        );
      },
    };
  }
  const line = gesture && (
    <svg className="aim-line" aria-hidden="true" data-valid={gesture.valid}>
      <line
        x1={gesture.fromX}
        y1={gesture.fromY}
        x2={gesture.x}
        y2={gesture.y}
      />
      <circle cx={gesture.x} cy={gesture.y} r="9" />
    </svg>
  );
  return { bind, line, gesture };
}
