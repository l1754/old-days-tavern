import { test, expect, vi } from "vitest";
import {
  BattleEffects,
  newEffects,
  matchResult,
  type Frame,
} from "./battleEffects";
import { barCount, eighth, tavernStep } from "./tavernScore";

test("tavern score loops on the downbeat with room to release each whistle note", () => {
  const steps = barCount * 6;
  expect(steps * eighth).toBeGreaterThan(45);
  for (let i = 0; i < steps; i++) {
    const event = tavernStep(i);
    expect(tavernStep(steps + i)).toEqual(event);
    expect(event.beat + event.length).toBeLessThanOrEqual(6);
    expect(event.strings).toHaveLength(5);
    if (event.note === -1) expect(tavernStep(i - 1).length).toBeGreaterThan(1);
    if (event.flute && event.note > 0)
      expect(event.length * eighth).toBeGreaterThan(0.13);
  }
});
const frame = (
  sequence: string,
  events: Record<string, unknown>[] = [{ Drawn: { player: "Two" } }],
): Frame => ({
  gameId: "a",
  viewer: "One",
  log: [{ sequence, actor: "One", events }],
});
test("loading, switching seats and polling do not replay history", () => {
  const a = frame("25");
  for (const prior of [
    undefined,
    a,
    frame("26"),
    { ...a, gameId: "b" },
    { ...a, viewer: "Two" as const },
  ])
    expect(newEffects(prior, a)).toEqual([]);
});
test("orders public events once across duplicate batches without assuming safe integers", () => {
  const a = frame("9007199254740992"),
    b = frame("9007199254740993", [
      { Attacked: {} },
      { Damaged: {} },
      { Other: {} },
    ]);
  const cues = newEffects(a, { ...b, log: [...a.log!, ...b.log!, ...b.log!] });
  expect(cues.map((c) => [c.cue, c.delay])).toEqual([
    ["Attacked", 0],
    ["Damaged", 140],
  ]);
});
test("limits catch-up and leaves a hidden draw anonymous", () => {
  const cues = newEffects(
    frame("1"),
    frame("2", Array(80).fill({ Drawn: { player: "Two" } })),
  );
  expect(cues).toHaveLength(32);
  expect(cues[0].fields).toEqual({ player: "Two" });
  expect(cues.at(-1)!.delay).toBeLessThan(1050);
});

test("draws reserve the slot before paint, stagger identical cards and release on reset", () => {
  const slots = [0, 1].map(() => ({
    inert: false,
    animate: vi.fn(() => ({ cancel: vi.fn() })),
  }));
  const hand = slots.map((slot, i) => ({
    dataset: { handle: String(i), fxCard: "A" },
    classList: { contains: () => false },
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 40, height: 60 }),
    closest: () => slot,
  }));
  const table = {
    querySelectorAll: (selector: string) =>
      selector.includes("hand-card") ? hand : [],
    getBoundingClientRect: () => ({
      left: 0,
      top: 0,
      width: 600,
      height: 400,
      right: 600,
    }),
  };
  const fx = new BattleEffects();
  const sound = vi.fn();
  vi.stubGlobal("document", { hidden: false, querySelector: () => table });
  vi.stubGlobal("window", {
    setTimeout: vi.fn(() => 1),
    clearTimeout: vi.fn(),
  });
  try {
    const cards = new Map();
    const draw = { Drawn: { player: "One", card: "A" } };
    const incoming = hand.splice(0);
    fx.update(frame("1"), cards, 1, sound);
    hand.push(...incoming);
    const next = frame("2", [{ TurnStarted: { player: "One" } }, draw, draw]);
    fx.update(next, cards, 1, sound);
    fx.update(next, cards, 1, sound);
    expect(sound).not.toHaveBeenCalled();
    slots.forEach((s, i) => {
      expect(s.inert).toBe(true);
      expect(s.animate).toHaveBeenCalledTimes(1);
      expect(s.animate).toHaveBeenCalledWith(
        expect.arrayContaining([expect.objectContaining({ opacity: 0 })]),
        expect.objectContaining({ fill: "backwards", delay: 210 + i * 170 }),
      );
    });
    fx.reset();
    expect(slots.some((s) => s.inert)).toBe(false);
    hand.length = 0;
    fx.update(frame("3", []), cards, 0, sound);
    hand.push(...incoming);
    fx.update(frame("4", [draw]), cards, 0, sound);
    expect(slots[0].animate).toHaveBeenCalledTimes(1);
    expect(slots[0].inert).toBe(false);
  } finally {
    fx.reset();
    vi.unstubAllGlobals();
  }
});

test("public protection, equipment and hand losses receive their own cues", () => {
  const names = [
    "WeaponEquipped",
    "WeaponUpgraded",
    "WeaponBroken",
    "ShieldLost",
    "Frozen",
    "ArmorGained",
    "Discarded",
    "Burned",
    "SecretRevealed",
  ];
  expect(
    newEffects(
      frame("1"),
      frame(
        "2",
        names.map((n) => ({ [n]: { player: "One" } })),
      ),
    ).map((e) => e.cue),
  ).toEqual(names);
});
test("new cues use public events without identifying the opponent's secret", () => {
  const names = [
    "SecretPlayed",
    "SecretDestroyed",
    "Silenced",
    "Thawed",
    "Transformed",
    "ControlChanged",
    "Returned",
    "Created",
    "CreationFailed",
    "CopiedSpell",
    "DamagePrevented",
    "TauntGained",
    "ChargeGained",
    "AttackRedirected",
    "MulliganDone",
    "HeroReplaced",
  ];
  const effects = newEffects(
    frame("1"),
    frame(
      "2",
      names.map((n) => ({ [n]: { player: "Two" } })),
    ),
  );
  expect(effects.map((e) => e.cue)).toEqual(names);
  expect(effects[0].fields).toEqual({ player: "Two" });
});
test("a result is relative to the viewer and is only cued once", () => {
  for (const outcome of [{ Winner: "One" }, { Winner: "Two" }, "Draw"]) {
    const end = frame("2", [{ Finished: { outcome } }]);
    expect(newEffects(frame("1"), end).map((e) => e.cue)).toEqual(["Finished"]);
    expect(newEffects(end, end)).toEqual([]);
    expect(matchResult(outcome, "Two")).toBe(
      typeof outcome === "string"
        ? "draw"
        : outcome.Winner === "Two"
          ? "won"
          : "lost",
    );
  }
});
test("summon, damage and result use ordinary event cues once with animations off", () => {
  const table = {
    querySelectorAll: () => [],
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 800, height: 500 }),
  };
  vi.useFakeTimers();
  vi.stubGlobal("document", { hidden: false, querySelector: () => table });
  vi.stubGlobal("window", { setTimeout, clearTimeout });
  try {
    const fx = new BattleEffects(),
      play = vi.fn();
    const cards = new Map([
      ["token", { name: "测试随从", race: "Mech", deathrattle: [{}] }],
    ]);
    const next = frame("2", [
      { Summoned: { card: "token", player: "One" } },
      { Damaged: { source: { Card: { card: "token" } }, amount: 2 } },
      { Summoned: { card: "token", player: "One" } },
      { Finished: { outcome: { Winner: "One" } } },
    ]);
    for (const f of [frame("1"), next, next]) fx.update(f, cards, 0, play);
    vi.runAllTimers();
    expect(play.mock.calls.map(([cue]) => cue)).toEqual([
      "Summoned",
      "Damaged",
      "Finished",
    ]);
    expect(play).toHaveBeenCalledWith("Finished", {
      outcome: { Winner: "One" },
    });
  } finally {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  }
});
test("nine powers have distinct phrases", async () => {
  const { powers } = await import("./battleSound");
  expect(new Set(Object.values(powers).map((p) => p.join(","))).size).toBe(9);
});
test("last swing keeps the weapon cue only for the same player and action", () => {
  const attack = { Attacked: { player: "One", attacker: { Hero: "One" } } };
  const broken = { WeaponBroken: { player: "One" } };
  const effects = newEffects(frame("1"), {
    ...frame("4"),
    log: [
      ...frame("2", [attack]).log!,
      ...frame("3", [attack, { WeaponBroken: { player: "Two" } }]).log!,
      ...frame("4", [attack, broken]).log!,
    ],
  });
  expect(
    effects
      .filter((e) => e.cue === "Attacked")
      .map((e) => e.fields.brokenOnSwing),
  ).toEqual([undefined, undefined, true]);
});
test("group damage, healing and deaths remain audible at normal speed", () => {
  vi.useFakeTimers();
  vi.stubGlobal("document", {
    hidden: false,
    querySelector: () => ({
      querySelectorAll: () => [],
      getBoundingClientRect: () => ({
        left: 0,
        top: 0,
        width: 800,
        height: 500,
      }),
    }),
  });
  vi.stubGlobal("window", { setTimeout, clearTimeout });
  try {
    const fx = new BattleEffects(),
      play = vi.fn();
    const names = ["Damaged", "Damaged", "Healed", "Healed", "Died", "Died"];
    fx.update(frame("1"), new Map(), 1, play);
    fx.update(
      frame(
        "2",
        names.map((name) => ({ [name]: {} })),
      ),
      new Map(),
      1,
      play,
    );
    vi.runAllTimers();
    expect(play.mock.calls.map(([cue]) => cue)).toEqual(names);
  } finally {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  }
});
