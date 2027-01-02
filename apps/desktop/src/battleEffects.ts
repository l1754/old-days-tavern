import { readEvent, targetKey } from "./logText";
import type { Cue } from "./battleSound";
import type { EventBatch, PlayerId } from "./types";
import { displayCardText } from "./cardText";

type Point = { x: number; y: number };
type Spot = Point & { el: HTMLElement; card?: string; owner?: string };
type Scene = Map<string, Spot>;
export type Frame = { gameId?: string; log?: EventBatch[]; viewer?: PlayerId };
type EventCue = Exclude<Cue, "Tick" | "Click" | "Select" | "Cancel" | "Saved">;
// Both sound and motion use this public event timeline (milliseconds).
const spacing: Record<EventCue, number> = {
  Attacked: 140,
  Played: 165,
  HeroPower: 165,
  TurnStarted: 210,
  Drawn: 170,
  Damaged: 42,
  Healed: 42,
  Died: 42,
  Summoned: 42,
  WeaponEquipped: 42,
  WeaponUpgraded: 42,
  WeaponBroken: 42,
  ArmorGained: 42,
  ShieldLost: 42,
  SecretPlayed: 42,
  SecretDestroyed: 42,
  Silenced: 42,
  Thawed: 42,
  Transformed: 42,
  ControlChanged: 42,
  Returned: 42,
  Created: 42,
  CreationFailed: 42,
  CopiedSpell: 42,
  DamagePrevented: 42,
  TauntGained: 42,
  ChargeGained: 42,
  AttackRedirected: 42,
  MulliganDone: 42,
  HeroReplaced: 42,
  SecretRevealed: 42,
  Burned: 42,
  Discarded: 42,
  Frozen: 42,
  Finished: 42,
};
type Effect = { cue: EventCue; fields: Record<string, unknown>; delay: number };

export function matchResult(outcome: unknown, viewer?: PlayerId) {
  const winner = (outcome as { Winner?: PlayerId } | null)?.Winner;
  return winner ? (winner === viewer ? "won" : "lost") : "draw";
}

export function newEffects(old: Frame | undefined, next: Frame): Effect[] {
  if (
    !old ||
    !next.gameId ||
    old.gameId !== next.gameId ||
    old.viewer !== next.viewer
  )
    return [];
  const last = old.log?.at(-1)?.sequence ?? "0";
  if (!/^\d+$/.test(last)) return [];
  const result: Effect[] = [];
  let elapsed = 0,
    sequence = BigInt(last);
  for (const batch of next.log ?? []) {
    if (!/^\d+$/.test(batch.sequence) || BigInt(batch.sequence) <= sequence)
      continue;
    sequence = BigInt(batch.sequence);
    for (const event of batch.events) {
      const parsed = readEvent(event);
      if (!parsed) continue;
      const { name, fields } = parsed;
      if (!Object.prototype.hasOwnProperty.call(spacing, name)) continue;
      const cue = name as EventCue;
      // The post-action snapshot no longer has a weapon on its final swing.
      const brokenOnSwing =
        cue === "Attacked" &&
        batch.events.some((item) => {
          const other = readEvent(item);
          return (
            other?.name === "WeaponBroken" &&
            other.fields.player === fields.player
          );
        });
      result.push({
        cue,
        fields: brokenOnSwing ? { ...fields, brokenOnSwing } : fields,
        delay: elapsed,
      });
      elapsed += spacing[cue];
    }
  }
  // Bound large catch-up batches instead of presenting stale moves for seconds.
  const recent = result.slice(-32);
  const start = recent[0]?.delay ?? 0;
  const scale = Math.min(1, 1050 / Math.max(1, elapsed - start));
  return recent.map((item) => ({
    ...item,
    delay: (item.delay - start) * scale,
  }));
}

function capture(table: HTMLElement): Scene {
  const scene: Scene = new Map();
  table
    .querySelectorAll<HTMLElement>(".opponent-hand .card-back")
    .forEach((el, i) => {
      const box = el.getBoundingClientRect();
      scene.set("back:" + i, {
        el,
        x: box.left + box.width / 2,
        y: box.top + box.height / 2,
      });
    });
  for (const el of table.querySelectorAll<HTMLElement>(
    ".hero[data-player],.minion[data-handle],.hand-card[data-handle]",
  )) {
    const d = el.dataset;
    const key = d.player
      ? "hero:" + d.player
      : (el.classList.contains("minion") ? "minion:" : "hand:") + d.handle;
    const box = el.getBoundingClientRect();
    scene.set(key, {
      el,
      x: box.left + box.width / 2,
      y: box.top + box.height / 2,
      card: d.fxCard,
      owner: d.fxOwner,
    });
  }
  return scene;
}

export class BattleEffects {
  private frame?: Frame;
  private scene: Scene = new Map();
  private timers = new Set<number>();
  private animations = new Map<Animation, () => void>();
  private until = 0;
  reset() {
    this.timers.forEach((id) => window.clearTimeout(id));
    this.timers.clear();
    this.animations.forEach((clear, a) => {
      a.cancel();
      clear();
    });
    this.animations.clear();
    this.until = 0;
  }
  private animate(
    el: HTMLElement,
    keys: Keyframe[],
    ms: number,
    temporary = false,
    entranceDelay?: number,
    easing = "ease-out",
  ) {
    if (!el.animate) {
      if (temporary) el.remove();
      return;
    }
    const a = el.animate(keys, {
      duration: ms,
      easing,
      delay: entranceDelay ?? 0,
      fill: entranceDelay === undefined ? "none" : "backwards",
    });
    if (entranceDelay !== undefined) el.inert = true;
    const clear = () => {
      if (!this.animations.delete(a)) return;
      if (entranceDelay !== undefined) el.inert = false;
      if (temporary) el.remove();
    };
    this.animations.set(a, clear);
    a.oncancel = clear;
    a.onfinish = clear;
  }
  private label(
    point: Point,
    text: string,
    kind: string,
    keys: Keyframe[],
    ms: number,
  ) {
    const el = document.createElement("span");
    el.className = "battle-fx " + kind;
    el.setAttribute("aria-hidden", "true");
    el.textContent = text;
    el.style.left = point.x + "px";
    el.style.top = point.y + "px";
    document.body.append(el);
    this.animate(el, keys, ms, true);
  }
  update(
    frame: Frame,
    cards: ReadonlyMap<string, { name: string }>,
    motion: number,
    sound: (cue: Cue, fields: Record<string, unknown>) => void,
  ) {
    const table = document.querySelector<HTMLElement>(".table[data-game-id]");
    const prev = this.scene;
    const events = newEffects(this.frame, frame);
    if (
      this.frame?.gameId !== frame.gameId ||
      this.frame?.viewer !== frame.viewer
    )
      this.reset();
    this.frame = frame;
    this.scene = table ? capture(table) : new Map();
    if (!table || !events.length || document.hidden) return;
    const current = this.scene;
    const box = table.getBoundingClientRect();
    // DOMRect is measured in viewport pixels, but CSS translation on a card
    // is local to the scaled table. Body-level effects use viewport pixels.
    const zoom = table.offsetWidth ? box.width / table.offsetWidth : 1;
    const center = { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    const spot = (t: unknown) => {
      const key = targetKey(t);
      return key ? (current.get(key) ?? prev.get(key)) : undefined;
    };
    const added = [...current].filter(([k]) => !prev.has(k));
    const gone = [...prev].filter(([k]) => !current.has(k));
    const take = (
      list: typeof added,
      zone: string,
      id: unknown,
      owner?: unknown,
    ) => {
      const i = list.findIndex(
        ([k, s]) =>
          k.startsWith(zone + ":") &&
          s.card === id &&
          (!owner || s.owner === owner),
      );
      if (i !== -1) return list.splice(i, 1)[0][1];
    };
    const now = performance.now();
    if (this.until - now > 750 || this.timers.size > 40) this.reset();
    const base = Math.max(0, this.until - now);
    const tempo = motion === 0 ? 0.5 : Math.max(0.35, motion);
    const lastSoundAt = new Map<EventCue, number>();
    for (const { cue, fields: f, delay } of events) {
      const player = f.player ?? f.owner;
      const mine = player === frame.viewer;
      const id = typeof f.card === "string" ? f.card : undefined;
      const name = id ? displayCardText(cards.get(id)?.name ?? "") : "";
      const hero = current.get("hero:" + player);
      const body =
        cue === "Died"
          ? take(gone, "minion", id, player)
          : cue === "Drawn"
            ? mine
              ? take(added, "hand", id)
              : take(added, "back", undefined)
            : cue === "Played" || cue === "Summoned"
              ? take(added, "minion", id, player)
              : undefined;
      const from =
        cue === "Played" && mine ? take(gone, "hand", id) : undefined;
      const at = base + delay * tempo;
      // Register during React's layout effect. Backwards fill hides the new
      // slot before the first paint, even while earlier cues are playing.
      if (motion && cue === "Drawn" && body) {
        const slot = body.el.closest<HTMLElement>(".hand-slot") ?? body.el;
        this.animate(
          slot,
          [
            {
              translate:
                Math.min(260, (box.right - body.x) / zoom) +
                "px " +
                (mine ? "-95px" : "52px"),
              opacity: 0,
              transform:
                "perspective(650px) rotateY(68deg) rotateZ(13deg) scale(.66)",
            },
            {
              opacity: 1,
              translate:
                Math.min(90, ((box.right - body.x) / zoom) * 0.45) +
                "px " +
                (mine ? "-108px" : "48px"),
              transform:
                "perspective(650px) rotateY(18deg) rotateZ(-5deg) scale(1.09)",
              offset: 0.42,
            },
            {
              translate: "0 -2px",
              transform:
                "perspective(650px) rotateY(0deg) rotateZ(1deg) scale(.98)",
              offset: 0.87,
            },
            { translate: "0 0", opacity: 1, transform: "none" },
          ],
          420 * motion,
          false,
          at,
          "cubic-bezier(.22,.6,.35,1)",
        );
      }
      if (motion && body && (cue === "Played" || cue === "Summoned")) {
        const dx = from
          ? Math.max(-120, Math.min(120, (from.x - body.x) / zoom))
          : 0;
        this.animate(
          body.el,
          [
            {
              translate: dx + "px " + (mine ? 74 : -74) + "px",
              rotate: mine ? "-7deg" : "7deg",
              scale: 1.18,
              opacity: 0,
            },
            {
              translate: "0 0",
              rotate: "0deg",
              scale: 0.93,
              opacity: 1,
              offset: 0.48,
            },
            { scale: 1.045, offset: 0.72 },
            { scale: 1, opacity: 1 },
          ],
          330 * motion,
          false,
          at,
        );
      }
      const audible =
        cue === "Finished" ||
        at - (lastSoundAt.get(cue) ?? -Infinity) >=
          (cue === "Damaged" || cue === "Healed" || cue === "Died" ? 36 : 110);
      if (audible) lastSoundAt.set(cue, at);
      const timer = window.setTimeout(() => {
        this.timers.delete(timer);
        if (document.hidden) return;
        if (audible) sound(cue, f);
        if (!motion) return;
        const pop = (p: Point, text: string, kind: string) =>
          this.label(
            p,
            text,
            kind,
            [
              { opacity: 0, transform: "translateY(8px) scale(.65)" },
              {
                opacity: 1,
                transform: "translateY(-10px) scale(1.12)",
                offset: 0.21,
              },
              { opacity: 1, transform: "translateY(-22px)", offset: 0.65 },
              { opacity: 0, transform: "translateY(-46px) scale(.93)" },
            ],
            680 * motion,
          );
        switch (cue) {
          case "Attacked": {
            const a = spot(f.attacker),
              b = spot(f.defender);
            if (!a || !b) break;
            const dx = b.x - a.x,
              dy = b.y - a.y;
            const angle = (Math.atan2(dy, dx) * 180) / Math.PI;
            this.label(
              a,
              "",
              "fx-strike",
              [
                {
                  transform: "rotate(" + angle + "deg) scaleX(.3)",
                  opacity: 0,
                },
                {
                  transform:
                    "translate(" +
                    dx * 0.48 +
                    "px," +
                    dy * 0.48 +
                    "px) rotate(" +
                    angle +
                    "deg)",
                  opacity: 1,
                  offset: 0.46,
                },
                {
                  transform:
                    "translate(" +
                    dx +
                    "px," +
                    dy +
                    "px) rotate(" +
                    angle +
                    "deg) scaleX(.1)",
                  opacity: 0,
                },
              ],
              205 * motion,
            );
            const length = Math.max(1, Math.hypot(dx, dy));
            const travel = Math.min(108, length * 0.52);
            const shift = (distance: number) =>
              (dx / length) * distance +
              "px " +
              (dy / length) * distance +
              "px";
            this.animate(
              a.el,
              [
                { translate: "0 0" },
                { translate: shift(-12), scale: 1.04, offset: 0.18 },
                {
                  translate: shift(travel),
                  scale: 1.12,
                  filter: "brightness(1.28) drop-shadow(0 7px 6px #16090399)",
                  offset: 0.4,
                },
                { translate: shift(-4), scale: 0.98, offset: 0.84 },
                { translate: "0 0", scale: 1 },
              ],
              350 * motion,
              false,
              undefined,
              "linear",
            );
            break;
          }
          case "Damaged":
          case "Healed": {
            const p = spot(f.target);
            if (!p || typeof f.amount !== "number" || f.amount <= 0) break;
            const heal = cue === "Healed";
            this.label(
              p,
              "",
              heal ? "fx-halo" : "fx-sparks",
              [
                { opacity: 0, transform: "scale(.24)" },
                { opacity: 1, transform: "scale(.78)", offset: 0.2 },
                {
                  opacity: 0,
                  transform: heal ? "scale(1.48)" : "scale(1.3) rotate(9deg)",
                },
              ],
              (heal ? 520 : 300) * motion,
            );
            pop(p, (heal ? "+" : "−") + f.amount, heal ? "fx-heal" : "fx-hit");
            this.animate(
              p.el,
              heal
                ? [
                    {
                      filter: "brightness(1.65) drop-shadow(0 0 10px #62ffaa)",
                    },
                    { filter: "none" },
                  ]
                : [0, -5, 4, -3, 0].map((x) => ({
                    translate: x + "px 0",
                    filter: x ? "brightness(1.5) sepia(.5)" : "none",
                  })),
              260 * motion,
            );
            break;
          }
          case "Drawn":
            if (!mine && hero) pop(hero, "抽牌", "fx-small");
            break;
          case "Played":
          case "Summoned": {
            if (body) {
              this.label(
                body,
                "",
                "fx-dust",
                [
                  { transform: "scale(.42)", opacity: 0 },
                  { transform: "scale(.52)", opacity: 0, offset: 0.22 },
                  { transform: "scale(.83)", opacity: 0.95, offset: 0.42 },
                  { transform: "scale(1.45)", opacity: 0 },
                ],
                460 * motion,
              );
            }
            if (name && cue === "Played" && (!body || !mine))
              pop(
                { x: center.x, y: center.y + (mine ? 44 : -44) },
                (mine ? "打出 · " : "对手 · ") + name,
                "fx-small",
              );
            break;
          }
          case "HeroPower":
            if (hero) pop(hero, "英雄技能", "fx-small");
            break;
          case "Died":
            if (body) {
              this.label(
                body,
                "",
                "fx-embers",
                [
                  { opacity: 0, transform: "scale(.42)" },
                  {
                    opacity: 1,
                    transform: "translateY(-8px) scale(.8)",
                    offset: 0.24,
                  },
                  {
                    opacity: 0,
                    transform: "translateY(-50px) scale(1.35) rotate(16deg)",
                  },
                ],
                620 * motion,
              );
              // Keep the last damage number visible above the departing unit.
              pop(
                { x: body.x, y: body.y + 43 },
                name ? "✦ " + name : "退场",
                "fx-death",
              );
            }
            break;
          case "TurnStarted":
            this.label(
              center,
              mine ? "你的回合" : "对手回合",
              mine ? "fx-turn" : "fx-turn fx-rival",
              [
                {
                  transform: "translateY(-30px) rotate(-6deg) scale(.94)",
                  opacity: 0,
                },
                {
                  transform: "translateY(3px) rotate(3deg)",
                  opacity: 1,
                  offset: 0.18,
                },
                { transform: "rotate(-1.4deg)", opacity: 1, offset: 0.38 },
                { transform: "rotate(.45deg)", opacity: 1, offset: 0.56 },
                { transform: "scale(1)", opacity: 1, offset: 0.77 },
                { transform: "translateY(-13px) scale(.96)", opacity: 0 },
              ],
              980 * motion,
            );
            break;
        }
      }, at);
      this.timers.add(timer);
      this.until = now + at + 72 * tempo;
    }
  }
}
