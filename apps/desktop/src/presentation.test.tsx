/// <reference types="vite/client" />
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { readFileSync } from "node:fs";
import type { ReactElement } from "react";
import type {
  Bootstrap,
  CardDef,
  MinionView,
  PlayerView,
  SavedDeckView,
  Snapshot,
} from "./types";

// Controlled hook scheduling exercises App handlers without DOM/native IPC.
const h = vi.hoisted(() => ({
  values: [] as any[],
  refs: [] as any[],
  effects: [] as any[],
  pending: [] as (() => void)[],
  callbacks: [] as { deps: unknown[]; value: any }[],
  callback: 0,
  state: 0,
  ref: 0,
  effect: 0,
  dirty: false,
}));
vi.mock("react", async (original) => ({
  ...(await original<typeof import("react")>()),
  useState(initial: any) {
    const i = h.state++;
    if (!(i in h.values))
      h.values[i] = typeof initial === "function" ? initial() : initial;
    return [
      h.values[i],
      (next: any) => {
        const value = typeof next === "function" ? next(h.values[i]) : next;
        if (!Object.is(value, h.values[i])) {
          h.values[i] = value;
          h.dirty = true;
        }
      },
    ];
  },
  useRef(initial: any) {
    const i = h.ref++;
    return (h.refs[i] ??= { current: initial });
  },
  useMemo(factory: () => any) {
    return factory();
  },
  useCallback(callback: any, deps: unknown[]) {
    const i = h.callback++;
    const previous = h.callbacks[i];
    if (
      !previous ||
      deps.some((value, index) => !Object.is(value, previous.deps[index]))
    )
      h.callbacks[i] = { deps, value: callback };
    return h.callbacks[i].value;
  },
  useEffect(callback: () => void | (() => void), deps: unknown[]) {
    const i = h.effect++;
    const previous = h.effects[i];
    if (
      !previous ||
      deps.some((value, index) => !Object.is(value, previous.deps[index]))
    ) {
      h.pending.push(() => {
        previous?.cleanup?.();
        h.effects[i] = { deps, setup: callback, cleanup: callback() };
      });
    }
  },
}));
vi.mock("./bridge", () => ({
  bridge: {
    bootstrap: vi.fn(() => new Promise(() => {})),
    snapshot: vi.fn(async () => null),
    pollTimer: vi.fn(async () => null),
    duelView: vi.fn(),
    battleControl: vi.fn(),
    submit: vi.fn(),
    listDecks: vi.fn(),
    save: vi.fn(),
    load: vi.fn(),
    exportReplay: vi.fn(),
    openReplay: vi.fn(),
    start: vi.fn(),
    setPaused: vi.fn(),
  },
}));
vi.mock("./DeckLibraryPanel", () => ({
  DeckLibraryPanel: function DeckLibraryPanel() {
    return null;
  },
}));
vi.mock("./DeckBuilder", () => ({
  DeckBuilder: function DeckBuilder() {
    return null;
  },
}));
import v46Cards from "../../../content/cards/classic-4944-classes-v46.json";
import v47Cards from "../../../content/cards/classic-4944-classes-v47.json";
import { App } from "./App";
import { Tactics } from "./DuelView";
import { BattleModels, initialSettings } from "./BattleModels";
import { PublicEvidencePanel } from "./PublicEvidencePanel";
import { DeckLibraryPanel } from "./DeckLibraryPanel";
import { bridge } from "./bridge";

type Node = ReactElement<Record<string, any>>;
function nodes(value: any): Node[] {
  if (Array.isArray(value)) return value.flatMap(nodes);
  if (!value || typeof value !== "object" || !("props" in value)) return [];
  return [value, ...nodes(value.props.children)];
}
function text(value: any): string {
  if (Array.isArray(value)) return value.map(text).join("");
  if (value && typeof value === "object" && "props" in value)
    return text(value.props.children);
  return typeof value === "string" || typeof value === "number"
    ? String(value)
    : "";
}
let tree: ReturnType<typeof App>;
function render() {
  for (let pass = 0; pass < 20; pass++) {
    h.state = h.ref = h.effect = h.callback = 0;
    h.dirty = false;
    tree = App();
    h.pending.splice(0).forEach((effect) => effect());
    if (!h.dirty) return tree;
  }
  throw new Error("App state did not settle");
}
function find(predicate: (node: Node) => boolean): Node {
  const found = nodes(tree).find(predicate);
  if (!found) throw new Error("Expected rendered App element");
  return found;
}
const card = {
  id: "DS1_185",
  revision: "synthetic",
  name: "$合$成卡",
  class: "Hunter",
  kind: "Spell",
  cost: 1,
  attack: 0,
  health: 0,
  durability: 0,
  collectible: true,
  keywords: [],
  effects: [],
} as CardDef;
const saved: SavedDeckView = {
  id: "saved-current",
  name: "Synthetic",
  release_id: "classic-4944-classes-v48",
  class: "Mage",
  cards: [],
};
function bootstrap(): Bootstrap {
  const rules = (hero: "Mage" | "Warrior") => ({
    class: hero,
    required_size: 30,
    choices: [{ card_id: card.id, max_copies: 2 }],
  });
  return {
    app_version: "test",
    preset_decks: [],
    saved_decks: [saved],
    releases: [
      {
        id: saved.release_id,
        name: "Synthetic current",
        historical_patch: "test",
        date: "test",
        status: "test",
        description: "test",
        cards: [card],
        presets: [{ rules: rules("Mage"), cards: [] }],
      },
      {
        id: "synthetic-legacy",
        name: "Synthetic legacy",
        historical_patch: "test",
        date: "test",
        status: "test",
        description: "test",
        cards: [card],
        presets: [{ rules: rules("Warrior"), cards: [] }],
      },
    ],
  };
}
function snapshot(
  phase: Snapshot["observation"]["phase"] = "Mulligan",
  game = "synthetic-game",
): Snapshot {
  const player = (hero: "Mage" | "Warrior"): PlayerView => ({
    class: hero,
    health: 30,
    armor: 0,
    mana: 1,
    max_mana: 1,
    hand_count: 1,
    deck_count: 20,
    board: [],
    weapon: null,
    power_used: false,
    frozen: false,
    hero_attacks_used: 0,
    fatigue: 0,
    spell_damage: 0,
  });
  return {
    game_id: game,
    timer: { paused: false, remaining_ms: 1000, limit_ms: 1000 },
    computer_pending: false,
    log: [],
    observation: {
      revision: "1",
      viewer: "One",
      release: {
        release_id: saved.release_id,
        content_digest: "synthetic",
        ruleset_id: "synthetic",
        rng_version: "synthetic",
      },
      phase,
      active_player: "One",
      turn: 1,
      players: [player("Mage"), player("Warrior")],
      hand: [{ handle: 7, card_id: card.id, name: card.name, cost: 1 }],
      minions_died_this_turn: 0,
      outcome: null,
      legal_actions: [
        { action_id: 0, action: { type: "Mulligan", cards: [] } },
        { action_id: 1, action: { type: "Mulligan", cards: [7] } },
      ],
    },
  };
}
beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  vi.stubGlobal("window", {
    setInterval,
    clearInterval,
    dispatchEvent: vi.fn(),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  });
  h.values = [bootstrap(), snapshot()];
  h.refs = [];
  h.effects = [];
  h.pending = [];
  h.callbacks = [];
  render();
});
afterEach(() => {
  h.effects.forEach((effect) => effect?.cleanup?.());
  vi.useRealTimers();
  vi.unstubAllGlobals();
});
const handCard = () => find((node) => node.props["data-handle"] === 7);

// These are controlled React hook/IPC fixtures, not native GUI or engine-rule evidence.
function v46Bootstrap() {
  const boot = bootstrap();
  boot.releases[0].cards = v46Cards as CardDef[];
  return boot;
}

test.each(["Mage", "Warlock", "Priest"] as const)(
  "v46 App uses Jaraxxus identity and public maximum rather than starting %s class",
  (original) => {
    const boot = v46Bootstrap();
    const next = snapshot("Playing");
    next.observation.players.forEach((p) => {
      p.class = original;
      p.hero_card_id = "EX1_323h";
      p.hero_max_health = 15;
      p.hero_race = "Demon";
      p.health = 10;
      p.hero_power_card_id = "EX1_tk33";
      p.weapon = { card_id: "EX1_323w", attack: 3, durability: 8 };
    });
    next.observation.legal_actions = [];
    h.values[0] = boot;
    h.values[1] = next;
    render();
    for (const p of ["One", "Two"]) {
      const hero = find((n) => n.props["data-player"] === p);
      expect(text(hero)).toContain("加拉克苏斯大王");
      expect(text(hero)).toContain("恶魔 · 起始职业：");
      expect(hero.props["aria-label"]).toContain("生命 10/15");
      expect(hero.props.disabled).toBe(true);
    }
    const powers = nodes(tree).filter(
      (n) =>
        n.type === "button" &&
        String(n.props.className).split(" ").includes("power"),
    );
    expect(powers.map(text)).toEqual(["地狱火！2", "地狱火！2"]);
    expect(powers.every((p) => p.props.disabled)).toBe(true);
    expect(
      nodes(tree)
        .filter((n) => n.props.className === "weapon-readout")
        .map(text),
    ).toEqual(["武器 ⚔ 3 / ◈ 8", "武器 ⚔ 3 / ◈ 8"]);
    expect(bridge.submit).not.toHaveBeenCalled();
    // A later power replacement changes only the skill display, not identity/max HP.
    next.observation.players[0].hero_power_card_id = "EX1_625t2";
    render();
    expect(
      find((n) => n.props["data-player"] === "One").props["aria-label"],
    ).toContain("加拉克苏斯大王，生命 10/15");
    expect(
      nodes(tree).some(
        (n) => n.props.className === "power-name" && text(n) === "心灵碎裂",
      ),
    ).toBe(true);
  },
);

test("v46 original DTO keeps class hero, 30 HP fallback and original Life Tap even when Inferno exists", () => {
  const next = snapshot("Playing");
  next.observation.players[0].class = "Warlock";
  next.observation.legal_actions = [];
  h.values[0] = v46Bootstrap();
  h.values[1] = next;
  render();
  expect(
    find((n) => n.props["data-player"] === "One").props["aria-label"],
  ).toContain("古尔丹，生命 30/30");
  expect(
    nodes(tree).some(
      (n) => n.props.className === "power-name" && text(n) === "生命分流",
    ),
  ).toBe(true);
});

test("v46 Pact hero target submits the exact legal Action and never adds another Demon hero target", async () => {
  const next = snapshot("Playing");
  const pact = (v46Cards as CardDef[]).find((c) => c.id === "NEW1_003")!;
  next.observation.hand = [
    { handle: 7, card_id: pact.id, name: pact.name, cost: 0 },
  ];
  next.observation.players.forEach((p) => {
    p.hero_card_id = "EX1_323h";
    p.hero_race = "Demon";
    p.hero_max_health = 15;
    p.health = 15;
  });
  const action = {
    type: "PlayCard",
    card: 7,
    target: { Hero: "Two" },
    position: null,
  } as const;
  next.observation.legal_actions = [{ action_id: 19, action }];
  h.values[0] = v46Bootstrap();
  h.values[1] = next;
  render();
  handCard().props.onClick();
  render();
  expect(find((n) => n.props["data-player"] === "One").props.disabled).toBe(
    true,
  );
  expect(find((n) => n.props["data-player"] === "Two").props.disabled).toBe(
    false,
  );
  expect(bridge.submit).not.toHaveBeenCalled();
  vi.mocked(bridge.submit).mockResolvedValueOnce({
    accepted_revision: "2",
    snapshot: {
      ...next,
      observation: { ...next.observation, revision: "2", legal_actions: [] },
    },
  });
  find((n) => n.props["data-player"] === "Two").props.onClick();
  for (let i = 0; i < 8; i++) await Promise.resolve();
  render();
  expect(bridge.submit).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ action }),
  );
});

test("v46 Inferno submits only an offered no-target Action; full-board/missing action stays disabled", async () => {
  const next = snapshot("Playing");
  Object.assign(next.observation.players[0], {
    hero_card_id: "EX1_323h",
    hero_max_health: 15,
    hero_race: "Demon",
    hero_power_card_id: "EX1_tk33",
    power_used: true,
  });
  const action = { type: "UseHeroPower", target: null } as const;
  next.observation.legal_actions = [{ action_id: 21, action }];
  h.values[0] = v46Bootstrap();
  h.values[1] = next;
  render();
  const power = () =>
    nodes(tree)
      .filter(
        (n) =>
          n.type === "button" &&
          String(n.props.className).split(" ").includes("power"),
      )
      .at(-1)!;
  expect(power().props.disabled).toBe(false);
  vi.mocked(bridge.submit).mockResolvedValueOnce({
    accepted_revision: "2",
    snapshot: {
      ...next,
      observation: { ...next.observation, revision: "2", legal_actions: [] },
    },
  });
  power().props.onClick();
  for (let i = 0; i < 8; i++) await Promise.resolve();
  render();
  expect(bridge.submit).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ action }),
  );
  expect(power().props.disabled).toBe(true);
});

test("v46 corruption/expiry are public display only, while opponent hand/deck remain counts", () => {
  const next = snapshot("Playing");
  const minion: MinionView = {
    handle: 88,
    card_id: "CS2_065",
    name: "虚空行者",
    attack: 1,
    health: 3,
    max_health: 3,
    play_order: 1,
    poisonous: false,
    spell_damage: 0,
    taunt: true,
    windfury: false,
    stealth: false,
    elusive: false,
    divine_shield: false,
    frozen: false,
    silenced: false,
    attacks_used: 0,
    summoning_sick: true,
    summoned_this_turn: true,
    can_attack: false,
    corruption_casters: ["One"],
    expires_this_turn: true,
  };
  next.observation.players[1].board = [minion];
  next.observation.players[1].hand_count = 4;
  next.observation.players[1].deck_count = 20;
  next.observation.legal_actions = [];
  next.log = [
    {
      sequence: "1",
      actor: "Two",
      events: [
        { Drawn: { player: "Two", hand_after: 4, deck_after: 20 } },
        { Created: { player: "Two" } },
      ],
    },
  ];
  h.values[0] = v46Bootstrap();
  h.values[1] = next;
  render();
  expect(find((n) => n.props.className === "chip status").props.title).toBe(
    "腐蚀：己方下回合开始消灭 · 本回合结束消灭",
  );
  expect(
    find((n) => n.props["data-player"] === "Two").props["aria-label"],
  ).toContain("牌库 20，手牌 4");
  expect(text(tree)).not.toMatch(/游荡小鬼|烈焰小鬼|seed|rng_state|牌库顺序/);
  expect(find((n) => n.props["data-handle"] === 88).props.disabled).toBe(true);
  expect(bridge.submit).not.toHaveBeenCalled();
  delete minion.corruption_casters;
  delete minion.expires_this_turn;
  render();
  expect(nodes(tree).some((n) => n.props.className === "chip status")).toBe(
    false,
  );
});

const marked = () =>
  nodes(tree).some((node) => node.props.className === "replace-tag");

test("same handle across phase change cannot retain tag or replacing class", () => {
  handCard().props.onClick();
  render();
  expect(marked()).toBe(true);
  const next = snapshot("Playing");
  next.observation.hand[0] = {
    ...next.observation.hand[0],
    card_id: "FUTURE_REUSED_HANDLE",
    name: "$另一张卡",
  };
  h.values[1] = next;
  render();
  expect(marked()).toBe(false);
  expect(handCard().props.className).not.toContain("replacing");
  // Re-entering a later phase with the same numeric handle does not restore selection.
  h.values[1] = snapshot("Mulligan");
  render();
  expect(marked()).toBe(false);
});

test("revision-only refresh preserves choices, new game clears them", () => {
  handCard().props.onClick();
  render();
  const next = snapshot();
  next.observation.revision = "2";
  h.values[1] = next;
  render();
  expect(marked()).toBe(true);
  h.values[1] = snapshot("Mulligan", "synthetic-new-game");
  render();
  expect(marked()).toBe(false);
});

test("failed submission while still Mulligan preserves choices for retry", async () => {
  vi.mocked(bridge.submit).mockRejectedValueOnce(
    new Error("synthetic-failure"),
  );
  handCard().props.onClick();
  render();
  find(
    (node) => node.type === "button" && text(node).startsWith("确认换牌"),
  ).props.onClick();
  for (let i = 0; i < 8; i++) await Promise.resolve();
  render();
  expect(bridge.submit).toHaveBeenCalledOnce();
  expect(marked()).toBe(true);
  expect(handCard().props.disabled).toBe(false);
});

test("owned card names and tooltip previews are sanitized, inputs unchanged", () => {
  expect(text(handCard())).toContain("合成卡");
  expect(handCard().props.title).toBe("合成卡");
  expect(text(tree)).not.toContain("替换");
  handCard().props.onMouseEnter();
  vi.advanceTimersByTime(220);
  render();
  const preview = find((node) => node.props.className === "card-preview");
  expect(text(preview)).toContain("造成2点伤害。");
  expect(text(preview)).not.toContain("$");
  expect(card.name).toBe("$合$成卡");
});

test("library entry is independent of pool, mounts contract and preserves selected identity", () => {
  const legacy: SavedDeckView = {
    ...saved,
    id: "legacy-original",
    release_id: "synthetic-legacy",
    class: "Warrior",
  };
  find(
    (node) => node.type === "button" && text(node) === "卡组库",
  ).props.onClick();
  render();
  find((node) => node.type === DeckLibraryPanel).props.onSelectDeck(legacy);
  render();
  expect(nodes(tree).some((n) => n.props["aria-label"] === "游戏版本")).toBe(
    false,
  );
  expect(find((node) => node.props.id === "hero-class").props.value).toBe(
    "Warrior",
  );
  expect(find((node) => node.props.id === "deck-preset").props.value).toBe(
    legacy.id,
  );
});

test("library changes refresh the saved list and editor blocks draft loss", async () => {
  const imported = { ...saved, id: "synthetic-imported" };
  vi.mocked(bridge.listDecks).mockResolvedValueOnce([saved, imported]);
  find(
    (node) => node.type === "button" && text(node) === "卡组库",
  ).props.onClick();
  render();
  const panel = find((node) => node.type === DeckLibraryPanel);
  panel.props.onChanged();
  for (let i = 0; i < 4; i++) await Promise.resolve();
  panel.props.onClose();
  render();
  expect(bridge.listDecks).toHaveBeenCalledOnce();
  expect(
    nodes(find((node) => node.props.id === "deck-preset")).some(
      (node) => node.props.value === imported.id,
    ),
  ).toBe(true);
  find(
    (node) => node.type === "button" && text(node) === "新建卡组",
  ).props.onClick();
  render();
  expect(
    find((node) => node.type === "button" && text(node) === "卡组库").props
      .disabled,
  ).toBe(true);
});

test("empty hand reserves responsive card height in the shared CSS cascade", () => {
  const css = readFileSync(new URL("./battle-ui.css", import.meta.url), "utf8");
  expect(css).toContain("min-height: calc(var(--battle-card-height) + 4px)");
  expect(css).toContain("height: calc(var(--battle-card-height) + 4px)");
  for (const height of [112, 125, 140, 150])
    expect(css).toContain(`--battle-card-height: ${height}px`);
  // This is a CSS contract check, not DOM/native geometry evidence.
  h.values[1] = snapshot("Playing");
  h.values[1].observation.hand = [];
  render();
  expect(
    find((node) => node.props.className === "hand").props.style["--cards"],
  ).toBe(1);
});

test.each(["EX1_625t", "EX1_625t2"])(
  "App displays %s for both sides and submits only engine-provided targets",
  async (id) => {
    const power = {
      ...card,
      id,
      class: "Priest",
      kind: "HeroPower",
      cost: 2,
      name: id === "EX1_625t" ? "心灵尖刺" : "心灵碎裂",
    } as CardDef;
    const boot = bootstrap();
    boot.releases[0].cards.push(power);
    const next = snapshot("Playing");
    // A copied form works on Mage; no UI class restriction or refresh inference.
    next.observation.players.forEach((p) => {
      p.hero_power_card_id = id;
      p.power_used = true;
    });
    const action = { type: "UseHeroPower", target: { Hero: "Two" } } as const;
    next.observation.legal_actions = [{ action_id: 13, action }];
    h.values[0] = boot;
    h.values[1] = next;
    render();
    const powers = nodes(tree).filter(
      (n) =>
        n.type === "button" &&
        String(n.props.className).split(" ").includes("power"),
    );
    expect(powers).toHaveLength(2);
    for (const p of powers) {
      expect(text(p)).toBe(power.name + "2");
      expect(p.props.title).toContain(
        id === "EX1_625t" ? "造成2点伤害" : "造成3点伤害",
      );
      expect(p.props["aria-label"]).toContain(power.name);
    }
    expect(powers[0].props.disabled).toBe(true);
    expect(powers[1].props.disabled).toBe(false);
    vi.mocked(bridge.submit).mockResolvedValueOnce({
      accepted_revision: "2",
      snapshot: {
        ...next,
        observation: { ...next.observation, revision: "2", legal_actions: [] },
      },
    });
    powers[1].props.onClick();
    render();
    expect(bridge.submit).not.toHaveBeenCalled();
    find((n) => n.props["data-player"] === "Two").props.onClick();
    for (let i = 0; i < 8; i++) await Promise.resolve();
    render();
    expect(bridge.submit).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ action }),
    );
    expect(
      nodes(tree)
        .filter(
          (n) =>
            n.type === "button" &&
            String(n.props.className).split(" ").includes("power"),
        )
        .every((p) => p.props.disabled),
    ).toBe(true);
  },
);

test("temporary-control layers display public metadata only; omitted old field stays compatible", () => {
  const next = snapshot("Playing");
  const minion: MinionView = {
    handle: 88,
    card_id: "EX1_345t",
    name: "空无之影",
    attack: 0,
    health: 1,
    max_health: 1,
    play_order: 1,
    poisonous: false,
    spell_damage: 0,
    taunt: false,
    windfury: false,
    stealth: false,
    elusive: false,
    divine_shield: false,
    frozen: false,
    silenced: false,
    attacks_used: 0,
    summoning_sick: true,
    summoned_this_turn: true,
    can_attack: false,
    temporary_control: [
      { return_to: "Two", expires_turn: 7, sequence: 4 },
      { return_to: "One", expires_turn: 8, sequence: 5 },
    ],
  };
  next.observation.players[0].board = [minion];
  next.observation.legal_actions = [];
  h.values[1] = next;
  render();
  const status = find((n) => n.props.className === "chip status");
  expect(status.props.title).toContain("临时控制 #4：第7回合结束归还对方");
  expect(status.props.title).toContain("临时控制 #5：第8回合结束归还己方");
  expect(find((n) => n.props["data-handle"] === 88).props.disabled).toBe(true);
  delete minion.temporary_control;
  render();
  expect(nodes(tree).some((n) => n.props.className === "chip status")).toBe(
    false,
  );
  expect(bridge.submit).not.toHaveBeenCalled();
});

test.each([1, 4])(
  "health-set status does not infer a spell source at %i current health",
  (health) => {
    const next = snapshot("Playing");
    const minion: MinionView = {
      handle: 88,
      card_id: "CS2_101t",
      name: "白银之手新兵",
      attack: 1,
      health,
      max_health: health,
      set_max_health: 1,
      play_order: 1,
      poisonous: false,
      spell_damage: 0,
      taunt: false,
      windfury: false,
      stealth: false,
      elusive: false,
      divine_shield: false,
      frozen: false,
      silenced: false,
      attacks_used: 0,
      summoning_sick: true,
      summoned_this_turn: true,
      can_attack: false,
    };
    // Equality and Hunter's Mark project the same health-set state.
    // Later health buffs need not leave the minion at one current health.
    const normal: MinionView = {
      ...minion,
      handle: 89,
      health: 1,
      max_health: 1,
    };
    delete normal.set_max_health;
    next.observation.players[0].board = [minion, normal];
    next.observation.players[1].board = [{ ...minion, handle: 90 }];
    next.observation.legal_actions = [];
    h.values[1] = next;
    render();
    const statuses = nodes(tree).filter(
      (n) => n.props.className === "chip status",
    );
    expect(statuses.map((n) => n.props.title)).toEqual([
      "基础生命设为1",
      "基础生命设为1",
    ]);
    // Ordinary one-health minions and old views without the field get no tag.
    next.observation.players.forEach((p) =>
      p.board.forEach((m) => {
        delete m.set_max_health;
      }),
    );
    render();
    expect(nodes(tree).some((n) => n.props.className === "chip status")).toBe(
      false,
    );
    expect(bridge.submit).not.toHaveBeenCalled();
  },
);

const menuButton = () =>
  find((n) => n.type === "button" && text(n) === "对局菜单");
function openEvidence() {
  if (!menuButton().props["aria-expanded"]) {
    menuButton().props.onClick();
    render();
  }
  find(
    (n) => n.type === "button" && text(n) === "查看己方公开状态",
  ).props.onClick();
  render();
  return find((n) => n.type === PublicEvidencePanel);
}
async function flush() {
  for (let i = 0; i < 10; i++) await Promise.resolve();
  render();
}
function playing() {
  const s = snapshot("Playing");
  s.observation.legal_actions = [{ action_id: 0, action: { type: "EndTurn" } }];
  h.values[1] = s;
  render();
  return s;
}
test("turn info only shows the turn number even after deaths", () => {
  const s = playing();
  s.observation.turn = 5;
  s.observation.minions_died_this_turn = 2;
  render();
  expect(text(find((n) => n.props.className === "turn-info"))).toBe(
    "第 5 回合",
  );
});

test("normal menu has precise button semantics, no hidden closed actions or pseudo text", () => {
  expect(menuButton().props.type).toBe("button");
  expect(menuButton().props["aria-expanded"]).toBe(false);
  expect(
    nodes(tree).some((n) => n.type === "details" || n.type === "summary"),
  ).toBe(false);
  expect(nodes(tree).some((n) => text(n) === "保存对局")).toBe(false);
  menuButton().props.onClick();
  render();
  const group = find((n) => n.props.id === menuButton().props["aria-controls"]);
  expect(group.props.role).toBe("group");
  expect(group.props["aria-label"]).toBe("对局菜单操作");
  for (const name of [
    "保存对局",
    "读取存档",
    "恢复上一份",
    "导出回放",
    "观看回放",
  ])
    expect(find((n) => n.type === "button" && text(n) === name)).toBeDefined();
  const css = readFileSync(new URL("./battle-ui.css", import.meta.url), "utf8");
  expect(css).toContain('.battle-menu-toggle[aria-expanded="true"]');
  expect(css).not.toMatch(
    /battle-menu[^{}]*summary|battle-menu[^{}]*::after|webkit-details-marker/,
  );
});
test("menu Escape closes and returns focus, native Enter/Space remain plain button clicks", () => {
  menuButton().props.onClick();
  render();
  const focus = vi.fn();
  menuButton().props.ref.current = { focus };
  find((n) => n.props.className === "battle-menu").props.onKeyDown({
    key: "Escape",
  });
  render();
  expect(menuButton().props["aria-expanded"]).toBe(false);
  expect(focus).toHaveBeenCalledOnce();
  expect(menuButton().props.onKeyDown).toBeUndefined();
  expect(nodes(tree).some((n) => n.props.id === "battle-menu-items")).toBe(
    false,
  );
});
test("opening, pinning and closing the public panel add no bridge calls and restore menu focus", () => {
  playing();
  const before = [
    vi.mocked(bridge.snapshot).mock.calls.length,
    vi.mocked(bridge.pollTimer).mock.calls.length,
  ];
  const focus = vi.fn();
  menuButton().props.ref.current = { focus };
  const panel = openEvidence();
  expect(menuButton().props["aria-expanded"]).toBe(false);
  panel.props.onPin();
  render();
  find((n) => n.type === PublicEvidencePanel).props.onClose();
  render();
  expect(focus).toHaveBeenCalledOnce();
  expect(bridge.submit).not.toHaveBeenCalled();
  expect([
    vi.mocked(bridge.snapshot).mock.calls.length,
    vi.mocked(bridge.pollTimer).mock.calls.length,
  ]).toEqual(before);
});
test("full own-hand ID occurrences and pressed state do not depend on playability", () => {
  const s = snapshot();
  s.observation.hand.push(
    { ...s.observation.hand[0], handle: 8 },
    { ...s.observation.hand[0], handle: 9, card_id: "OTHER_ID" },
  );
  h.values[1] = s;
  render();
  expect(handCard().props["aria-label"]).toContain("合成卡");
  expect(handCard().props["aria-label"]).toContain(
    'CardId="DS1_185"; occurrence=1',
  );
  expect(
    find((n) => n.props["data-handle"] === 8).props["aria-label"],
  ).toContain("occurrence=2");
  expect(
    find((n) => n.props["data-handle"] === 9).props["aria-label"],
  ).toContain("occurrence=1");
  expect(handCard().props["aria-pressed"]).toBe(false);
  handCard().props.onClick();
  render();
  expect(handCard().props["aria-pressed"]).toBe(true);
});
test("original submit Ack remains stable after a prior AI poll advances committed state", async () => {
  const before = playing();
  let resolve!: (v: any) => void;
  vi.mocked(bridge.submit).mockReturnValueOnce(
    new Promise((r) => {
      resolve = r;
    }),
  );
  const advanced = snapshot("Playing");
  advanced.observation.revision = "3";
  advanced.observation.legal_actions = [];
  vi.mocked(bridge.pollTimer).mockResolvedValueOnce(advanced);
  find((n) => n.type === "button" && text(n) === "结束回合").props.onClick();
  await vi.advanceTimersByTimeAsync(500);
  render();
  const after = snapshot("Playing");
  after.observation.revision = "2";
  after.observation.active_player = "Two";
  after.computer_pending = true;
  resolve({ accepted_revision: "2", snapshot: after });
  await flush();
  const panel = openEvidence();
  const docs = panel.props.view.documents;
  const receipt = JSON.parse(
    docs.find((d: any) => d.id.startsWith("receipt:")).text,
  );
  expect(receipt.before.observation).toEqual(before.observation);
  expect(receipt.expected_revision).toBe("1");
  expect(receipt.ack.snapshot.observation.revision).toBe("2");
  expect(receipt.ack.snapshot.computer_pending).toBe(true);
  expect(h.values[1].observation.revision).toBe("3");
  expect(bridge.submit).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({
      expected_revision: "1",
      action: { type: "EndTurn" },
    }),
  );
});
test("StrictMode cleanup/setup does not resurrect stale receipts or duplicate an action", async () => {
  playing();
  h.effects.forEach((e) => e?.cleanup?.());
  h.effects.forEach((e) => {
    if (e?.setup) e.cleanup = e.setup();
  });
  render();
  const after = snapshot("Playing");
  after.observation.revision = "2";
  vi.mocked(bridge.submit).mockResolvedValueOnce({
    accepted_revision: "2",
    snapshot: after,
  });
  find((n) => n.type === "button" && text(n) === "结束回合").props.onClick();
  await flush();
  const docs = openEvidence().props.view.documents;
  expect(docs.filter((d: any) => d.id.startsWith("receipt:"))).toHaveLength(1);
  expect(bridge.submit).toHaveBeenCalledOnce();
});
test("unavailable One diagnostics are explicit rather than silently green while play stays independent", () => {
  const s = playing() as any;
  s.observation.PRIVATE_KEY = "SENTINEL";
  h.values[1] = { ...s };
  render();
  const view = openEvidence().props.view;
  expect(JSON.parse(view.documents[0].text).kind).toBe("unavailable");
  expect(JSON.stringify(view)).not.toContain("SENTINEL");
  expect(
    find((n) => n.type === "button" && text(n) === "结束回合").props.disabled,
  ).toBe(false);
});
test.each([
  ["保存对局", "save"],
  ["读取存档", "load"],
  ["恢复上一份", "backup"],
  ["导出回放", "replay"],
  ["观看回放", "watch"],
] as const)(
  "original menu action %s keeps its handler and one call",
  async (name, kind) => {
    const s = playing();
    if (kind === "save")
      vi.mocked(bridge.save).mockResolvedValueOnce({
        path: "synthetic",
        revision: "1",
      });
    if (kind === "replay")
      vi.mocked(bridge.exportReplay).mockResolvedValueOnce({
        path: "synthetic",
        revision: "1",
      });
    if (kind === "load" || kind === "backup") {
      const loaded = { ...s, game_id: "loaded-game" };
      vi.mocked(bridge.load).mockResolvedValueOnce(loaded);
    }
    if (kind === "watch")
      vi.mocked(bridge.openReplay).mockResolvedValueOnce({
        position: 0,
        total: 1,
        observation: s.observation,
        log: [],
      } as any);
    menuButton().props.onClick();
    render();
    const button = find((n) => n.type === "button" && text(n) === name);
    expect(button.props.disabled).toBe(false);
    button.props.onClick();
    await flush();
    const method =
      kind === "save"
        ? bridge.save
        : kind === "replay"
          ? bridge.exportReplay
          : kind === "watch"
            ? bridge.openReplay
            : bridge.load;
    expect(method).toHaveBeenCalledOnce();
    if (kind === "load" || kind === "backup")
      expect(bridge.load).toHaveBeenCalledWith(kind === "backup");
    if (kind === "load" || kind === "backup") {
      const docs = openEvidence().props.view.documents;
      const initial = JSON.parse(
        docs.find((d: any) => d.id === "initial").text,
      );
      expect(initial.snapshot.game_id).toBe("loaded-game");
      expect(initial.source).toBe(
        kind === "backup" ? "backup-return" : "load-return",
      );
    }
  },
);
test("home hides the table and resumes the same game without restarting it", async () => {
  const s = playing();
  const paused = { ...s, timer: { ...s.timer, paused: true } };
  vi.mocked(bridge.setPaused)
    .mockResolvedValueOnce(paused)
    .mockResolvedValueOnce(s);
  find((n) => n.type === "button" && text(n) === "回到首页").props.onClick();
  await flush();
  expect(bridge.setPaused).toHaveBeenCalledWith(true);
  expect(nodes(tree).some((n) => n.props["aria-label"] === "对战牌桌")).toBe(
    false,
  );
  expect(nodes(tree).some((n) => n.type === "footer")).toBe(false);
  expect(text(tree)).not.toMatch(/离线对战|卡池共|小卡池测试版/);
  find((n) => n.type === "button" && text(n) === "继续对局").props.onClick();
  await flush();
  expect(bridge.setPaused).toHaveBeenLastCalledWith(false);
  expect(
    find((n) => n.props["aria-label"] === "对战牌桌").props["data-game-id"],
  ).toBe(s.game_id);
});
test("returning home preserves a manual pause", async () => {
  const s = playing();
  s.timer.paused = true;
  vi.mocked(bridge.setPaused).mockResolvedValueOnce(s);
  find((n) => n.props["aria-label"] === "点击计时暂停").props.onClick();
  await flush();
  for (const name of ["回到首页", "继续对局"]) {
    find((n) => n.type === "button" && text(n) === name).props.onClick();
    await flush();
  }
  expect(bridge.setPaused).toHaveBeenCalledExactlyOnceWith(true);
  expect(find((n) => n.props["aria-label"] === "对局已暂停")).toBeDefined();
});

test("pause remains normal UI input outside menu with original backend call", async () => {
  const s = playing();
  s.timer.paused = true;
  vi.mocked(bridge.setPaused).mockResolvedValueOnce(s);
  menuButton().props.onClick();
  render();
  find((n) => n.props["aria-label"] === "点击计时暂停").props.onClick();
  await flush();
  expect(bridge.setPaused).toHaveBeenCalledExactlyOnceWith(true);
  const timer = find((n) => n.props["aria-label"] === "点击计时继续");
  expect(text(timer)).toContain("已暂停");
  expect(text(timer)).toContain("1");
  vi.mocked(bridge.setPaused).mockResolvedValueOnce({
    ...s,
    timer: { ...s.timer, paused: false },
  });
  timer.props.onClick();
  await flush();
  expect(bridge.setPaused).toHaveBeenLastCalledWith(false);
  expect(find((n) => n.props["aria-label"] === "点击计时暂停")).toBeDefined();
});

function integrationFrame(revision: string): Snapshot {
  const frame = snapshot("Playing");
  frame.observation.revision = revision;
  frame.observation.legal_actions = [
    { action_id: 0, action: { type: "EndTurn" } },
  ];
  return frame;
}

test("invalid diagnostic still submits, receives authority and unlocks after finally without private leakage", async () => {
  const invalid = playing() as any;
  invalid.observation.PRIVATE_FAILURE_SENTINEL_KEY =
    "PRIVATE_FAILURE_SENTINEL_VALUE";
  h.values[1] = { ...invalid };
  render();
  let resolve!: (value: any) => void;
  vi.mocked(bridge.submit).mockReturnValueOnce(
    new Promise((r) => {
      resolve = r;
    }),
  );
  find((n) => n.type === "button" && text(n) === "结束回合").props.onClick();
  render();
  expect(bridge.submit).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({
      expected_revision: "1",
      action: { type: "EndTurn" },
    }),
  );
  expect(
    find((n) => n.type === "button" && text(n) === "结束回合").props.disabled,
  ).toBe(true);
  const after = integrationFrame("2");
  resolve({ accepted_revision: "2", snapshot: after });
  await flush();
  expect(h.values[1]).toBe(after);
  expect(
    find((n) => n.type === "button" && text(n) === "结束回合").props.disabled,
  ).toBe(false);
  const panel = openEvidence();
  expect(panel.props.view.lastAttempt).toBe("SCHEMA_MISMATCH");
  expect(
    panel.props.view.documents.filter((d: any) => d.id.startsWith("receipt:")),
  ).toHaveLength(0);
  expect(JSON.stringify(panel.props.view)).not.toContain(
    "PRIVATE_FAILURE_SENTINEL",
  );
  expect(text(tree)).not.toContain("PRIVATE_FAILURE_SENTINEL");
  panel.props.onClose();
  render();
  const next = integrationFrame("3");
  vi.mocked(bridge.submit).mockResolvedValueOnce({
    accepted_revision: "3",
    snapshot: next,
  });
  find((n) => n.type === "button" && text(n) === "结束回合").props.onClick();
  await flush();
  expect(bridge.submit).toHaveBeenCalledTimes(2);
  expect(vi.mocked(bridge.submit).mock.calls[1][0]).toEqual(
    expect.objectContaining({
      expected_revision: "2",
      action: { type: "EndTurn" },
    }),
  );
  expect(h.values[1]).toBe(next);
  expect(
    find((n) => n.type === "button" && text(n) === "结束回合").props.disabled,
  ).toBe(false);
});

test("in-flight Ack across StrictMode cleanup/setup never enters the replacement evidence epoch", async () => {
  playing();
  let resolve!: (value: any) => void;
  vi.mocked(bridge.submit).mockReturnValueOnce(
    new Promise((r) => {
      resolve = r;
    }),
  );
  find((n) => n.type === "button" && text(n) === "结束回合").props.onClick();
  render();
  expect(bridge.submit).toHaveBeenCalledOnce();
  expect(
    find((n) => n.type === "button" && text(n) === "结束回合").props.disabled,
  ).toBe(true);
  h.effects.forEach((effect) => effect?.cleanup?.());
  h.effects.forEach((effect) => {
    if (effect?.setup) effect.cleanup = effect.setup();
  });
  render();
  const after = integrationFrame("2");
  resolve({ accepted_revision: "2", snapshot: after });
  await flush();
  // The original alive/same-game receive is active again after setup; do not alter it.
  expect(h.values[1]).toBe(after);
  expect(
    find((n) => n.type === "button" && text(n) === "结束回合").props.disabled,
  ).toBe(false);
  const panel = openEvidence();
  expect(
    panel.props.view.documents.filter((d: any) => d.id.startsWith("receipt:")),
  ).toHaveLength(0);
  expect(panel.props.view.lastAttempt).toBe("idle");
  expect(
    JSON.parse(
      panel.props.view.documents.find((d: any) => d.id === "current").text,
    ).snapshot.observation.revision,
  ).toBe("2");
  panel.props.onClose();
  render();
  const next = integrationFrame("3");
  vi.mocked(bridge.submit).mockResolvedValueOnce({
    accepted_revision: "3",
    snapshot: next,
  });
  find((n) => n.type === "button" && text(n) === "结束回合").props.onClick();
  await flush();
  const fresh = openEvidence().props.view.documents.filter((d: any) =>
    d.id.startsWith("receipt:"),
  );
  expect(fresh).toHaveLength(1);
  expect(JSON.parse(fresh[0].text).expected_revision).toBe("2");
  expect(JSON.parse(fresh[0].text).ack.snapshot.observation.revision).toBe("3");
  expect(bridge.submit).toHaveBeenCalledTimes(2);
});

function shamanBootstrap() {
  const boot = bootstrap();
  boot.releases[0].cards = v47Cards as CardDef[];
  return boot;
}
function shamanMinion(overrides: Partial<MinionView> = {}): MinionView {
  return {
    handle: 88,
    card_id: "EX1_258",
    name: "无羁元素",
    attack: 2,
    health: 4,
    max_health: 4,
    play_order: 1,
    poisonous: false,
    spell_damage: 0,
    taunt: false,
    windfury: true,
    stealth: false,
    elusive: false,
    divine_shield: false,
    frozen: false,
    silenced: false,
    attacks_used: 1,
    summoning_sick: false,
    summoned_this_turn: false,
    can_attack: true,
    ...overrides,
  };
}
function shamanFrame() {
  const next = snapshot("Playing");
  next.observation.players[0].class = "Shaman";
  next.observation.release.ruleset_id = "classic-slice-rules-v109";
  next.observation.legal_actions = [];
  return next;
}

test("v48 App keeps current default and supports v47/v46/v45 history", () => {
  const boot = shamanBootstrap();
  for (const id of [
    "classic-4944-classes-v47",
    "classic-4944-classes-v46",
    "classic-4944-classes-v45",
  ])
    boot.releases.push({ ...boot.releases[0], id });
  h.values[0] = boot;
  h.values[1] = null;
  render();
  expect(
    find((n) => n.props["aria-current"] === "true").props["data-version"],
  ).toBe("classic-4944-classes-v48");
  for (const id of [
    "classic-4944-classes-v46",
    "classic-4944-classes-v45",
    "classic-4944-classes-v47",
  ]) {
    expect(nodes(tree).some((n) => n.props["data-version"] === id)).toBe(false);
    find((n) => n.type === "button" && text(n) === "卡组库").props.onClick();
    render();
    find((n) => n.type === DeckLibraryPanel).props.onSelectDeck({
      ...saved,
      id,
      release_id: id,
    });
    render();
    expect(find((n) => n.props.id === "deck-preset").props.value).toBe(id);
    expect(find((n) => n.props.className === "legacy-edition")).toBeTruthy();
    find(
      (n) => n.props["data-version"] === "classic-4944-classes-v48",
    ).props.onClick();
    render();
  }
});

test("v47 displays both public overload counts, granted Windfury, stacked spirits and reduction without granting actions", () => {
  const next = shamanFrame();
  for (const player of next.observation.players) {
    player.mana = 3;
    player.max_mana = 7;
    player.overload_locked = 2;
    player.overload_pending = 3;
  }
  next.observation.players[0].board = [
    shamanMinion({
      granted_windfury: true,
      ancestral_spirits: 2,
      cost_reduction: 3,
    }),
  ];
  next.observation.hand[0].cost = 0;
  next.observation.hand[0].cost_reduction = 3;
  h.values[0] = shamanBootstrap();
  h.values[1] = next;
  render();
  expect(
    nodes(tree)
      .filter((n) => n.props.className === "overload-readout")
      .map((n) => n.props["aria-label"]),
  ).toEqual(["对方过载：锁定 2，待过载 3", "己方过载：锁定 2，待过载 3"]);
  expect(
    nodes(tree).filter((n) => n.props.className === "mana-gem locked"),
  ).toHaveLength(4);
  expect(text(tree)).toContain("已授予风怒");
  expect(find((n) => n.props.className === "chip status").props.title).toBe(
    "先祖之魂 ×2 · 实例减费 3 · 已攻击 1/2",
  );
  expect(text(handCard())).toContain("实例减费 3");
  expect(handCard().props.disabled).toBe(true);
  expect(find((n) => n.props["data-handle"] === 88).props.disabled).toBe(true);
  expect(bridge.submit).not.toHaveBeenCalled();
  for (const player of next.observation.players) {
    delete player.overload_pending;
    delete player.overload_locked;
  }
  delete next.observation.hand[0].cost_reduction;
  next.observation.players[0].board = [
    shamanMinion({ windfury: false, attacks_used: 0 }),
  ];
  render();
  expect(text(tree)).not.toMatch(/先祖之魂 ×|实例减费|已授予风怒/);
  const overload = () =>
    nodes(tree)
      .filter((n) => n.props.className === "overload-readout")
      .map((n) => text(n));
  expect(overload()).toEqual([]);
  next.observation.players[0].overload_pending = 2;
  next.observation.players[1].overload_locked = 1;
  render();
  expect(overload()).toEqual(["锁定过载 1", "待过载 2"]);
  next.observation.players[0].overload_pending = 0;
  next.observation.players[1].overload_locked = 0;
  render();
  expect(overload()).toEqual([]);
  expect(
    nodes(tree)
      .filter((n) => n.props.className === "hero-mana")
      .map((n) => n.props.title)
      .join(""),
  ).not.toContain("过载");
});

test("v47 Doomhammer second attack submits the exact offered Action, keeps in-flight lock and stops after Ack removes it", async () => {
  const next = shamanFrame();
  next.observation.players[0].weapon = {
    card_id: "EX1_567",
    attack: 2,
    durability: 7,
    play_order: 47,
  };
  next.observation.players[0].hero_attacks_used = 1;
  const action = {
    type: "Attack",
    attacker: { Hero: "One" },
    defender: { Hero: "Two" },
  } as const;
  next.observation.legal_actions = [{ action_id: 42, action }];
  h.values[0] = shamanBootstrap();
  h.values[1] = next;
  render();
  expect(find((n) => n.props["data-player"] === "One").props.disabled).toBe(
    false,
  );
  find((n) => n.props["data-player"] === "One").props.onClick();
  render();
  expect(find((n) => n.props["data-player"] === "Two").props.disabled).toBe(
    false,
  );
  let resolve!: (value: any) => void;
  vi.mocked(bridge.submit).mockReturnValueOnce(
    new Promise((r) => {
      resolve = r;
    }),
  );
  find((n) => n.props["data-player"] === "Two").props.onClick();
  render();
  expect(bridge.submit).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ expected_revision: "1", action }),
  );
  expect(find((n) => n.props["data-player"] === "One").props.disabled).toBe(
    true,
  );
  const after = structuredClone(next);
  after.observation.revision = "2";
  after.observation.players[0].hero_attacks_used = 2;
  after.observation.legal_actions = [];
  resolve({ accepted_revision: "2", snapshot: after });
  await flush();
  expect(find((n) => n.props["data-player"] === "One").props.disabled).toBe(
    true,
  );
  expect(bridge.submit).toHaveBeenCalledOnce();
  const docs = openEvidence().props.view.documents;
  const receipt = JSON.parse(
    docs.find((d: any) => d.id.startsWith("receipt:")).text,
  );
  expect(receipt.ack.snapshot.observation.players[0].hero_attacks_used).toBe(2);
});

test.each(["CS2_039", "CS2_038"])(
  "v47 %s targeting uses only offered minion and records authoritative enchantment Ack",
  async (id) => {
    const next = shamanFrame();
    const def = (v47Cards as CardDef[]).find((c) => c.id === id)!;
    next.observation.hand = [
      { handle: 7, card_id: id, name: def.name, cost: 0, cost_reduction: 3 },
    ];
    next.observation.players[0].board = [
      shamanMinion({ handle: 88 }),
      shamanMinion({ handle: 89 }),
    ];
    const action = {
      type: "PlayCard",
      card: 7,
      target: { Minion: 88 },
      position: null,
    } as const;
    next.observation.legal_actions = [{ action_id: 43, action }];
    h.values[0] = shamanBootstrap();
    h.values[1] = next;
    render();
    handCard().props.onClick();
    render();
    expect(find((n) => n.props["data-handle"] === 89).props.disabled).toBe(
      true,
    );
    const after = structuredClone(next);
    after.observation.revision = "2";
    after.observation.hand = [];
    after.observation.legal_actions = [];
    after.observation.players[0].board[0].granted_windfury = id === "CS2_039";
    after.observation.players[0].board[0].ancestral_spirits =
      id === "CS2_038" ? 2 : 0;
    vi.mocked(bridge.submit).mockResolvedValueOnce({
      accepted_revision: "2",
      snapshot: after,
    });
    find((n) => n.props["data-handle"] === 88).props.onClick();
    await flush();
    expect(bridge.submit).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ action }),
    );
    expect(h.values[1]).toBe(after);
    const docs = openEvidence().props.view.documents;
    const receipt = JSON.parse(
      docs.find((d: any) => d.id.startsWith("receipt:")).text,
    );
    expect(receipt.before.observation.hand[0].cost_reduction).toBe(3);
    expect(receipt.ack.snapshot.observation.players[0].board[0]).toEqual(
      after.observation.players[0].board[0],
    );
  },
);

test("v47 granted minion Windfury second attack is allowed only by legal_actions", async () => {
  const next = shamanFrame();
  next.observation.players[0].board = [
    shamanMinion({ granted_windfury: true, attacks_used: 1 }),
  ];
  const action = {
    type: "Attack",
    attacker: { Minion: 88 },
    defender: { Hero: "Two" },
  } as const;
  next.observation.legal_actions = [{ action_id: 44, action }];
  h.values[0] = shamanBootstrap();
  h.values[1] = next;
  render();
  find((n) => n.props["data-handle"] === 88).props.onClick();
  render();
  const after = structuredClone(next);
  after.observation.revision = "2";
  after.observation.legal_actions = [];
  after.observation.players[0].board[0].attacks_used = 2;
  vi.mocked(bridge.submit).mockResolvedValueOnce({
    accepted_revision: "2",
    snapshot: after,
  });
  find((n) => n.props["data-player"] === "Two").props.onClick();
  await flush();
  expect(bridge.submit).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ action }),
  );
  expect(find((n) => n.props["data-handle"] === 88).props.disabled).toBe(true);
});

test("v48 selecting a complete Shaman deck starts the exact chosen pool and 30 authored card IDs", async () => {
  const boot = shamanBootstrap();
  const own = (v47Cards as CardDef[]).filter(
    (c) => c.class === "Shaman" && c.collectible,
  );
  const deck = [
    ...own.map((c) => c.id),
    "CS2_045",
    "EX1_245",
    "EX1_238",
    "EX1_248",
    "EX1_258",
  ];
  expect(own).toHaveLength(25);
  expect(deck).toHaveLength(30);
  const source = JSON.parse(
    readFileSync(
      new URL("../../../content/sources/4944.zhCN.cards.json", import.meta.url),
      "utf8",
    ),
  ) as {
    id: string;
    playerClass?: string;
    collectible?: boolean;
    type: string;
  }[];
  expect([...new Set(deck)].sort()).toEqual(
    source
      .filter(
        (c) => c.playerClass === "SHAMAN" && c.collectible && c.type !== "HERO",
      )
      .map((c) => c.id)
      .sort(),
  );
  for (const card of own) {
    const count = deck.filter((id) => id === card.id).length;
    expect(count).toBeGreaterThanOrEqual(1);
    expect(count).toBeLessThanOrEqual(card.rarity === "Legendary" ? 1 : 2);
  }
  boot.releases[0].presets.push({
    rules: {
      class: "Shaman",
      required_size: 30,
      choices: own.map((c) => ({
        card_id: c.id,
        max_copies: c.rarity === "Legendary" ? 1 : 2,
      })),
    },
    cards: deck,
  });
  boot.saved_decks.push({
    id: "synthetic-v47-shaman",
    name: "萨满完整卡表",
    release_id: "classic-4944-classes-v48",
    class: "Shaman",
    cards: deck,
  });
  h.values[1] = null;
  h.values[0] = boot;
  render();
  find((n) => n.props.id === "hero-class").props.onChange({
    target: { value: "Shaman" },
  });
  render();
  expect(find((n) => n.props.id === "deck-preset").props.value).toBe(
    "synthetic-v47-shaman",
  );
  const started = shamanFrame();
  vi.mocked(bridge.start).mockResolvedValueOnce(started);
  const startButton = find((n) => n.props.className === "tavern-play");
  expect(startButton.props.disabled).toBe(false);
  startButton.props.onClick();
  await flush();
  expect(bridge.start).toHaveBeenCalledExactlyOnceWith(
    "Shaman",
    "classic-4944-classes-v48",
    deck,
    null,
    null,
    null,
  );
  h.values[1] = null;
  find((n) => n.props.id === "opponent-deck").props.onChange({
    target: { value: "synthetic-v47-shaman" },
  });
  render();
  vi.mocked(bridge.start).mockResolvedValueOnce(started);
  find((n) => n.props.className === "tavern-play").props.onClick();
  await flush();
  expect(bridge.start).toHaveBeenLastCalledWith(
    "Shaman",
    "classic-4944-classes-v48",
    deck,
    "Shaman",
    null,
    deck,
  );
});

test("duel sends both models only on start and disables manual play", async () => {
  h.values[1] = null;
  h.values[0] = bootstrap();
  render();
  find((n) => n.props.className === "tavern-mode").props.onClick();
  render();
  const config = initialSettings();
  config.mode = "duel";
  config.one.model = "A";
  config.two.model = "B";
  config.limit = 70;
  find((n) => n.type === BattleModels).props.save(config);
  render();
  expect(bridge.start).not.toHaveBeenCalled();
  const state = snapshot("Playing");
  state.observation.legal_actions = [
    { action_id: 1, action: { type: "EndTurn" } },
  ];
  vi.mocked(bridge.duelView).mockResolvedValue({ snapshot: state, notes: [] });
  vi.mocked(bridge.start).mockResolvedValueOnce(state);
  find((n) => n.props.className === "tavern-play").props.onClick();
  await flush();
  expect(vi.mocked(bridge.start).mock.calls.at(-1)?.[6]).toMatchObject({
    mode: "duel",
    limit: 70,
    one: { model: "A" },
    two: { model: "B" },
  });
  expect(text(tree)).toContain("一号位视角");
  expect(bridge.duelView).toHaveBeenCalledWith(state.game_id, "One");
  const panelButton = (label: string) =>
    find((n) => n.type === "button" && text(n) === label);
  expect(panelButton("AI 思考").props["aria-pressed"]).toBe(true);
  expect(find((n) => n.type === Tactics).props.viewer).toBe("One");
  panelButton("对局记录").props.onClick();
  render();
  expect(panelButton("对局记录").props["aria-pressed"]).toBe(true);
  expect(nodes(tree).some((n) => n.type === Tactics)).toBe(false);
  const other = structuredClone(state);
  other.observation.viewer = "Two";
  other.observation.hand[0].name = "二号位专属手牌";
  other.observation.legal_actions = [];
  const notes = [{ turn: 1, model: "B", lines: ["保留手牌"] }];
  vi.mocked(bridge.duelView).mockResolvedValue({ snapshot: other, notes });
  find((n) => n.props.title === "切换观战视角").props.onClick();
  render();
  await flush();
  expect(bridge.duelView).toHaveBeenCalledWith(state.game_id, "Two");
  expect(text(tree)).toContain("二号位专属手牌");
  expect(
    nodes(tree)
      .filter((n) => n.props.className === "hero")
      .map((n) => n.props["data-player"]),
  ).toEqual(["One", "Two"]);
  find((n) => n.type === "button" && text(n) === "AI 思考").props.onClick();
  render();
  await flush();
  expect(find((n) => n.type === Tactics).props).toMatchObject({
    viewer: "Two",
    notes,
  });
  panelButton("AI 思考").props.onClick();
  render();
  expect(panelButton("AI 思考").props["aria-pressed"]).toBe(true);
  vi.mocked(bridge.duelView).mockResolvedValue({ snapshot: state, notes: [] });
  state.observation.turn += 2;
  render();
  await flush();
  expect(find((n) => n.type === Tactics).props.viewer).toBe("One");
  expect(text(tree)).not.toContain("二号位专属手牌");
  state.observation.turn++;
  state.observation.active_player = "Two";
  other.observation.turn = state.observation.turn;
  other.observation.active_player = "Two";
  vi.mocked(bridge.duelView).mockResolvedValue({ snapshot: other, notes });
  render();
  await flush();
  expect(find((n) => n.type === Tactics).props.viewer).toBe("Two");
  expect(text(tree)).toContain("二号位专属手牌");
  expect(nodes(tree).some((n) => n.props.className === "end-turn")).toBe(false);
  find((n) => n.type === "button" && text(n) === "接管对局").props.onClick();
  await flush();
  expect(text(tree)).not.toContain("二号位专属手牌");
  expect(nodes(tree).some((n) => n.type === Tactics)).toBe(false);
  expect(bridge.submit).not.toHaveBeenCalled();
});
