import { expect, test } from "vitest";
import {
  EVIDENCE_LIMITS,
  PublicEvidenceStore,
  cardMachineLabel,
  handOccurrences,
  projectAction,
  projectAck,
  projectSnapshot,
  splitEvidence,
} from "./publicEvidence";
const fresh = (): any => ({
  game_id: "synthetic-game",
  observation: {
    minions_died_this_turn: 1,
    died_this_game: ["synthetic"],
    death_log: [
      {
        card: "synthetic",
        owner: "One",
        turn: 1,
      },
    ],
    revision: "1",
    viewer: "One",
    release: {
      release_id: "synthetic",
      content_digest: "synthetic",
      ruleset_id: "synthetic",
      rng_version: "synthetic",
    },
    phase: "Playing",
    active_player: "One",
    turn: 1,
    players: [
      {
        hero_power_card_id: "CS1h_001",
        commanding_shout: false,
        hero_attack_bonus: 1,
        fatigue: 1,
        spell_damage: 1,
        minions_played_this_turn: 1,
        class: "Priest",
        health: 1,
        armor: 1,
        mana: 1,
        max_mana: 1,
        hand_count: 1,
        deck_count: 1,
        board: [
          {
            cost_increase: 1,
            forest_deathrattles: 1,
            set_max_health: 1,
            marked_health_bonus: 1,
            marked_health_reduction: 1,
            play_order: 1,
            spell_damage: 1,
            handle: 1,
            attack: 1,
            health: 1,
            max_health: 1,
            marked_attack_bonus: 1,
            marked_attack_reduction: 1,
            attacks_used: 1,
            expires_this_turn: false,
            minimum_health_one: false,
            immune_this_turn: false,
            control_changed_this_turn: false,
            poisonous: false,
            taunt: false,
            windfury: false,
            granted_charge: false,
            granted_taunt: false,
            granted_divine_shield: false,
            stealth: false,
            elusive: false,
            divine_shield: false,
            frozen: false,
            silenced: false,
            summoning_sick: false,
            summoned_this_turn: false,
            can_attack: false,
            card_id: "synthetic",
            name: "synthetic",
            temporary_control: [
              {
                return_to: "One",
                expires_turn: 1,
                sequence: 1,
              },
            ],
            original_owner: "One",
            nightmare_casters: ["One"],
            wisdom_casters: ["One"],
            temporary_attack_bonus: 1,
            aura_attack_bonus: 1,
            aura_health_bonus: 1,
          },
        ],
        weapon: {
          card_id: "synthetic",
          attack: 1,
          durability: 1,
          attack_deficit: 1,
          upgrades: 1,
          play_order: 1,
        },
        power_used: false,
        next_secret_free: false,
        spells_free_this_turn: false,
        spells_free_next_turn: false,
        immune: false,
        frozen: false,
        hero_attacks_used: 1,
        secrets: [
          {
            play_order: 1,
            card_id: "synthetic",
          },
        ],
      },
      {
        hero_power_card_id: "synthetic",
        commanding_shout: false,
        hero_attack_bonus: 1,
        fatigue: 1,
        spell_damage: 1,
        minions_played_this_turn: 1,
        class: "Mage",
        health: 1,
        armor: 1,
        mana: 1,
        max_mana: 1,
        hand_count: 1,
        deck_count: 1,
        board: [
          {
            cost_increase: 1,
            forest_deathrattles: 1,
            set_max_health: 1,
            marked_health_bonus: 1,
            marked_health_reduction: 1,
            play_order: 1,
            spell_damage: 1,
            handle: 1,
            attack: 1,
            health: 1,
            max_health: 1,
            marked_attack_bonus: 1,
            marked_attack_reduction: 1,
            attacks_used: 1,
            expires_this_turn: false,
            minimum_health_one: false,
            immune_this_turn: false,
            control_changed_this_turn: false,
            poisonous: false,
            taunt: false,
            windfury: false,
            granted_charge: false,
            granted_taunt: false,
            granted_divine_shield: false,
            stealth: false,
            elusive: false,
            divine_shield: false,
            frozen: false,
            silenced: false,
            summoning_sick: false,
            summoned_this_turn: false,
            can_attack: false,
            card_id: "synthetic",
            name: "synthetic",
            temporary_control: [
              {
                return_to: "One",
                expires_turn: 1,
                sequence: 1,
              },
            ],
            original_owner: "One",
            nightmare_casters: ["One"],
            wisdom_casters: ["One"],
            temporary_attack_bonus: 1,
            aura_attack_bonus: 1,
            aura_health_bonus: 1,
          },
        ],
        weapon: {
          card_id: "synthetic",
          attack: 1,
          durability: 1,
          attack_deficit: 1,
          upgrades: 1,
          play_order: 1,
        },
        power_used: false,
        next_secret_free: false,
        spells_free_this_turn: false,
        spells_free_next_turn: false,
        immune: false,
        frozen: false,
        hero_attacks_used: 1,
        secrets: [
          {
            play_order: 1,
            card_id: null,
          },
        ],
      },
    ],
    hand: [
      {
        cost_increase: 1,
        handle: 7,
        card_id: "CS1_130",
        name: "synthetic",
        cost: 1,
      },
    ],
    tracking_candidates: [
      {
        cost_increase: 1,
        handle: 1,
        card_id: "synthetic",
        name: "synthetic",
        cost: 1,
      },
    ],
    legal_actions: [
      {
        action_id: 0,
        action: {
          type: "Mulligan",
          cards: [1],
        },
      },
      {
        action_id: 1,
        action: {
          type: "PlayCard",
          card: 1,
          target: {
            Hero: "One",
          },
          position: 1,
          choice: "synthetic",
        },
      },
      {
        action_id: 2,
        action: {
          type: "Attack",
          attacker: {
            Hero: "One",
          },
          defender: {
            Hero: "One",
          },
        },
      },
      {
        action_id: 3,
        action: {
          type: "UseHeroPower",
          target: {
            Hero: "One",
          },
        },
      },
      {
        action_id: 4,
        action: {
          type: "ChooseTracking",
          card: 1,
        },
      },
      {
        action_id: 5,
        action: {
          type: "EndTurn",
        },
      },
      {
        action_id: 6,
        action: {
          type: "Concede",
        },
      },
      {
        action_id: 7,
        action: {
          type: "TurnTimeout",
        },
      },
    ],
    outcome: null,
  },
  timer: {
    remaining_ms: 1,
    limit_ms: 1,
    paused: false,
  },
  computer_pending: false,
  log: [],
});
const receipt = (store: PublicEvidenceStore) =>
  store.view().documents.filter((d) => d.id.startsWith("receipt:"));
const current = (store: PublicEvidenceStore) =>
  JSON.parse(store.view().documents[0].text);
function next(raw: any, revision = "2") {
  const s = structuredClone(raw);
  s.observation.revision = revision;
  return s;
}
test("all public Rust fields, legal actions and own/Two public arrays survive exactly", () => {
  const raw = fresh();
  const result = projectSnapshot(raw);
  expect(result.ok).toBe(true);
  if (!result.ok) return;
  const { log, ...expected } = raw;
  void log;
  expect(result.value).toEqual(expected);
  expect(
    Object.keys(result.value.observation.players[0].board[0]),
  ).toHaveLength(41);
  expect(result.value.observation.players[0].weapon?.play_order).toBe(1);
  expect(result.value.observation.legal_actions.at(-1)?.action).toEqual({
    type: "TurnTimeout",
  });
});
// Synthetic public DTOs matching the v117 Rust observation/serde shapes.
const v117 = (): any => {
  const raw = fresh();
  for (const player of raw.observation.players) player.hero_max_health = 30;
  return raw;
};
function expectPublicWire(raw: any) {
  const { log, ...expected } = raw;
  void log;
  expect(projectSnapshot(raw)).toEqual({ ok: true, value: expected });
  expect(projectAck({ accepted_revision: "1", snapshot: raw })).toEqual({
    ok: true,
    value: { accepted_revision: "1", snapshot: expected },
  });
}
test("v117 ordinary max30 heroes survive One/Ack exactly", () => {
  expectPublicWire(v117());
});
test.each([0, 1])(
  "v117 replacement and both public Corruption arrays survive One/Ack on player %i",
  (i) => {
    const raw = v117();
    Object.assign(raw.observation.players[i], {
      hero_card_id: "EX1_323h",
      hero_max_health: 15,
      hero_race: "Demon",
      hero_power_card_id: "EX1_tk33",
      health: 7,
    });
    raw.observation.players[0].board[0].corruption_casters = ["Two", "One"];
    raw.observation.players[1].board[0].corruption_casters = [
      "One",
      "Two",
      "One",
    ];
    expectPublicWire(raw);
  },
);
test("v117 optional null heroes and empty Corruption arrays are preserved, not defaulted", () => {
  const raw = v117();
  for (const player of raw.observation.players) {
    player.hero_card_id = null;
    player.hero_max_health = null;
    player.hero_race = null;
    player.board[0].corruption_casters = [];
  }
  expectPublicWire(raw);
});
test("v117 decoder preserves legacy <=116 omissions in One/Ack", () => {
  expectPublicWire(fresh());
});
const invalidV117: [string, unknown][] = [
  ["hero_card_id", 323],
  ["hero_max_health", "15"],
  ["hero_max_health", -1],
  ["hero_max_health", 256],
  ["hero_race", "Undead"],
  ["corruption_casters", "One"],
  ["corruption_casters", ["Three"]],
  ["PRIVATE_KEY_SENTINEL", "SENTINEL"],
];
test.each(
  invalidV117.flatMap(([field, value]) =>
    [0, 1].map((i) => ({ i, field, value })),
  ),
)(
  "v117 invalid $field=$value on player $i fails closed",
  ({ i, field, value }) => {
    const raw = v117();
    const player = raw.observation.players[i];
    (field === "corruption_casters" ? player.board[0] : player)[field] = value;
    const rejected = { ok: false, code: "SCHEMA_MISMATCH" };
    expect(projectSnapshot(raw)).toEqual(rejected);
    expect(projectAck({ accepted_revision: "1", snapshot: raw })).toEqual(
      rejected,
    );
  },
);
test.each([undefined, null])(
  "enemy secret unknown placeholder %s is preserved",
  (value) => {
    const s = fresh();
    if (value === undefined) delete s.observation.players[1].secrets[0].card_id;
    else s.observation.players[1].secrets[0].card_id = value;
    const r = projectSnapshot(s);
    expect(r.ok).toBe(true);
    if (r.ok)
      expect(r.value.observation.players[1].secrets).toEqual(
        s.observation.players[1].secrets,
      );
  },
);
test.each([undefined, null, "OWN_SECRET"])(
  "own secret shape %s is preserved",
  (value) => {
    const s = fresh();
    if (value === undefined) delete s.observation.players[0].secrets[0].card_id;
    else s.observation.players[0].secrets[0].card_id = value;
    const r = projectSnapshot(s);
    expect(r.ok).toBe(true);
    if (r.ok)
      expect(r.value.observation.players[0].secrets).toEqual(
        s.observation.players[0].secrets,
      );
  },
);
const locations = [
  "",
  "observation",
  "observation.release",
  "timer",
  "observation.hand.0",
  "observation.tracking_candidates.0",
  "observation.players.0",
  "observation.players.1",
  "observation.players.0.board.0",
  "observation.players.1.board.0",
  "observation.players.0.weapon",
  "observation.players.1.weapon",
  "observation.players.0.secrets.0",
  "observation.players.1.secrets.0",
  "observation.players.0.board.0.temporary_control.0",
  "observation.death_log.0",
  ...Array.from({ length: 8 }, (_, i) => `observation.legal_actions.${i}`),
  ...Array.from(
    { length: 8 },
    (_, i) => `observation.legal_actions.${i}.action`,
  ),
  "observation.legal_actions.1.action.target",
  "observation.legal_actions.2.action.attacker",
  "observation.legal_actions.2.action.defender",
  "observation.legal_actions.3.action.target",
];
test.each(locations)(
  "unknown extra key at %s rejects whole evidence without key/value leakage",
  (path) => {
    const s = fresh();
    const target = path ? path.split(".").reduce((v, k) => v[k], s) : s;
    target.PRIVATE_KEY_SENTINEL = "PRIVATE_VALUE_SENTINEL";
    const r = projectSnapshot(s);
    expect(r).toEqual({ ok: false, code: "SCHEMA_MISMATCH" });
    expect(JSON.stringify(r)).not.toContain("SENTINEL");
    const store = new PublicEvidenceStore();
    store.observe(s);
    expect(store.view().documents[0].text).not.toContain("SENTINEL");
    expect(current(store).kind).toBe("unavailable");
  },
);
test.each(["hand", "deck", "seed", "rng_state"])(
  "Two hidden field %s is never rendered",
  (field) => {
    const s = fresh();
    s.observation.players[1][field] = "SENTINEL";
    expect(projectSnapshot(s).ok).toBe(false);
  },
);
test.each(["ENEMY_SECRET", ""])(
  "enemy secret actual identity/string %s fails closed",
  (identity) => {
    const s = fresh();
    s.observation.players[1].secrets[0].card_id = identity;
    expect(projectSnapshot(s).ok).toBe(false);
  },
);
test("Two viewer and Replay/config wrappers cannot become public evidence", () => {
  const s = fresh();
  s.observation.viewer = "Two";
  expect(projectSnapshot(s).ok).toBe(false);
  expect(projectSnapshot({ config: s, observations: [s] }).ok).toBe(false);
});
test("raw log is excluded without even traversing getters", () => {
  const s = fresh();
  let called = false;
  s.log = {
    get PRIVATE() {
      called = true;
      throw Error("SENTINEL");
    },
  };
  const r = projectSnapshot(s);
  expect(r.ok).toBe(true);
  expect(called).toBe(false);
  expect(JSON.stringify(r)).not.toContain("SENTINEL");
});
test("optional omission, nulls, zero/false and array order do not get defaulted", () => {
  const s = fresh();
  delete s.observation.players[0].hero_power_card_id;
  delete s.observation.died_this_game;
  delete s.observation.players[0].board[0].aura_attack_bonus;
  delete s.observation.legal_actions[1].action.choice;
  s.observation.players[0].weapon = null;
  s.observation.outcome = null;
  s.observation.legal_actions[1].action.target = null;
  s.observation.legal_actions[1].action.position = null;
  s.observation.hand.push({ ...s.observation.hand[0], handle: 8, cost: 0 });
  const r = projectSnapshot(s);
  expect(r.ok).toBe(true);
  if (r.ok) {
    const { log, ...expected } = s;
    void log;
    expect(r.value).toEqual(expected);
    expect(Object.hasOwn(r.value.observation, "died_this_game")).toBe(false);
  }
});
test.each([NaN, Infinity, Number.MAX_SAFE_INTEGER + 1, undefined])(
  "invalid numeric wire %s rejected, never rounded",
  (n) => {
    const s = fresh();
    s.observation.hand[0].cost = n;
    expect(projectSnapshot(s).ok).toBe(false);
  },
);
test.each([-1, 4294967296])("viewer handle %s is not u32", (n) => {
  const s = fresh();
  s.observation.hand[0].handle = n;
  expect(projectSnapshot(s).ok).toBe(false);
});
test("raw accessors/prototypes/symbol keys/holes never bypass the closed decoder", () => {
  const s = fresh();
  Object.defineProperty(s.observation, "turn", {
    enumerable: true,
    get() {
      throw Error("SENTINEL");
    },
  });
  expect(projectSnapshot(s).ok).toBe(false);
  const p = fresh();
  Object.setPrototypeOf(p.observation, { seed: 3 });
  expect(projectSnapshot(p).ok).toBe(false);
  const sy = fresh();
  sy.observation[Symbol("PRIVATE")] = 1;
  expect(projectSnapshot(sy).ok).toBe(false);
  const ar = fresh();
  delete ar.observation.hand[0];
  expect(projectSnapshot(ar).ok).toBe(false);
});
test("raw mutation cannot change an immutable projected copy", () => {
  const s = fresh();
  const r = projectSnapshot(s);
  expect(r.ok).toBe(true);
  if (r.ok) {
    s.observation.hand[0].cost = 999;
    expect(r.value.observation.hand[0].cost).toBe(1);
    expect(Object.isFrozen(r.value.observation.hand[0])).toBe(true);
  }
});
test("Ack rejects unknown top-level transport and nested extras", () => {
  const s = fresh();
  expect(
    projectAck({ accepted_revision: "1", snapshot: s, request_id: "SENTINEL" })
      .ok,
  ).toBe(false);
  expect(projectAction({ type: "EndTurn", seed: 1 }).ok).toBe(false);
});
test("oversize document and excessive nodes fail as a whole", () => {
  const s = fresh();
  s.observation.hand[0].name = "x".repeat(EVIDENCE_LIMITS.documentBytes + 1);
  expect(projectSnapshot(s)).toEqual({ ok: false, code: "OVERSIZE" });
  const n = fresh();
  n.observation.hand = Array(EVIDENCE_LIMITS.nodes + 1).fill(
    n.observation.hand[0],
  );
  expect(projectSnapshot(n)).toEqual({ ok: false, code: "OVERSIZE" });
});
test("poll r+2 before original Ack r+1 cannot replace the immediate authority", () => {
  const s = fresh(),
    store = new PublicEvidenceStore();
  store.observe(s);
  const token = store.beginAttempt(s, { type: "EndTurn" });
  store.observe(next(s, "3"));
  const after = next(s);
  after.computer_pending = true;
  store.complete(token, { accepted_revision: "2", snapshot: after });
  const frozen = receipt(store)[0].text;
  expect(JSON.parse(frozen).ack.snapshot.observation.revision).toBe("2");
  expect(JSON.parse(frozen).ack.snapshot.computer_pending).toBe(true);
  expect(current(store).snapshot.observation.revision).toBe("3");
  after.observation.turn = 999;
  store.observe(next(s, "4"));
  expect(receipt(store)[0].text).toBe(frozen);
});
test("before is the command closure snapshot, not a later observation", () => {
  const s = fresh(),
    store = new PublicEvidenceStore();
  store.observe(next(s, "3"));
  const token = store.beginAttempt(s, { type: "EndTurn" });
  store.complete(token, { accepted_revision: "2", snapshot: next(s) });
  const r = JSON.parse(receipt(store)[0].text);
  expect(r.expected_revision).toBe("1");
  expect(r.before.observation.revision).toBe("1");
});
test("duplicate observation/session setup and repeated completion are idempotent", () => {
  const s = fresh(),
    store = new PublicEvidenceStore();
  store.beginSession(s.game_id, s, "new-game-return");
  const t = store.beginAttempt(s, { type: "EndTurn" });
  store.complete(t, { accepted_revision: "2", snapshot: next(s) });
  const old = receipt(store)[0].text;
  store.beginSession(s.game_id, s, "new-game-return");
  expect(store.observe(s)).toBe(false);
  store.complete(t, { accepted_revision: "2", snapshot: next(s) });
  expect(receipt(store)).toHaveLength(1);
  expect(receipt(store)[0].text).toBe(old);
});
test("new session and StrictMode cleanup epoch reject stale acknowledgements", () => {
  const s = fresh(),
    store = new PublicEvidenceStore();
  store.observe(s);
  const t = store.beginAttempt(s, { type: "EndTurn" });
  store.invalidate();
  store.observe(s);
  store.complete(t, { accepted_revision: "2", snapshot: next(s) });
  expect(receipt(store)).toHaveLength(0);
  const t2 = store.beginAttempt(s, { type: "EndTurn" });
  const other = fresh();
  other.game_id = "different";
  store.beginSession(other.game_id, other, "load-return");
  store.complete(t2, { accepted_revision: "2", snapshot: next(s) });
  expect(receipt(store)).toHaveLength(0);
  expect(current(store).snapshot.game_id).toBe("different");
});
test("failed and unsafe attempts cannot impersonate prior successful receipts", () => {
  const s = fresh(),
    store = new PublicEvidenceStore();
  store.observe(s);
  const a = store.beginAttempt(s, { type: "EndTurn" });
  store.complete(a, { accepted_revision: "2", snapshot: next(s) });
  const b = store.beginAttempt(s, { type: "EndTurn" });
  store.reject(b);
  expect(store.view().lastAttempt).toBe("rejected");
  expect(receipt(store)).toHaveLength(1);
  const c = store.beginAttempt(s, { type: "EndTurn", private: "SENTINEL" });
  store.complete(c, { accepted_revision: "2", snapshot: next(s) });
  expect(store.view().lastAttempt).toBe("SCHEMA_MISMATCH");
  expect(JSON.stringify(store.view())).not.toContain("SENTINEL");
});
test("pin is stable, but unknown current input becomes unavailable not stale-green", () => {
  const s = fresh(),
    store = new PublicEvidenceStore();
  store.observe(s);
  store.pin();
  const pin = store.view().documents.find((d) => d.id === "pinned")!.text;
  store.observe(next(s));
  expect(store.view().documents.find((d) => d.id === "pinned")!.text).toBe(pin);
  s.observation.seed = "SENTINEL";
  store.observe(s);
  expect(current(store).kind).toBe("unavailable");
  expect(store.view().documents[0].text).not.toContain("SENTINEL");
});
test("receipt count and byte budgets evict whole oldest receipts", () => {
  const s = fresh(),
    store = new PublicEvidenceStore();
  store.observe(s);
  for (let i = 0; i < 10; i++) {
    const t = store.beginAttempt(s, { type: "EndTurn" });
    store.complete(t, { accepted_revision: "2", snapshot: next(s) });
  }
  expect(receipt(store)).toHaveLength(8);
  expect(receipt(store)[0].label).toBe("玩家动作回执#3");
  const big = fresh(),
    large = new PublicEvidenceStore();
  big.observation.hand[0].name = "x".repeat(275000);
  large.observe(big);
  for (let i = 0; i < 9; i++) {
    const t = large.beginAttempt(big, { type: "EndTurn" });
    large.complete(t, { accepted_revision: "2", snapshot: next(big) });
  }
  const docs = receipt(large);
  expect(docs.length).toBeGreaterThan(0);
  expect(docs.length).toBeLessThan(8);
  expect(
    docs.reduce((n, d) => n + new TextEncoder().encode(d.text).length, 0),
  ).toBeLessThanOrEqual(EVIDENCE_LIMITS.ringBytes);
});
test("oversize receipt is unavailable, never partial field truncation", () => {
  const s = fresh(),
    store = new PublicEvidenceStore();
  s.observation.hand[0].name = "x".repeat(600000);
  store.observe(s);
  const t = store.beginAttempt(s, { type: "EndTurn" });
  store.complete(t, { accepted_revision: "2", snapshot: next(s) });
  expect(receipt(store)).toHaveLength(0);
  expect(store.view().lastAttempt).toBe("OVERSIZE");
});
test("same-ID occurrences count disabled/unplayable cards and recompute in hand order", () => {
  expect(
    handOccurrences([{ card_id: "A" }, { card_id: "B" }, { card_id: "A" }]),
  ).toEqual([1, 1, 2]);
  expect(handOccurrences([{ card_id: "A" }, { card_id: "A" }])).toEqual([1, 2]);
  expect(cardMachineLabel("CS1_130", 1)).toBe(
    ' [CardId="CS1_130"; occurrence=1]',
  );
  expect(cardMachineLabel(null, 1)).toContain("未提供");
});
test("chunk joins exactly, never splits surrogate pairs or permits invalid widths", () => {
  const text = "a".repeat(16383) + "😀" + "中".repeat(35000);
  const chunks = splitEvidence(text);
  expect(chunks.join("")).toBe(text);
  expect(chunks.every((c) => c.length <= 16384)).toBe(true);
  expect(chunks[0].length).toBe(16383);
  expect(splitEvidence("")).toEqual([""]);
  expect(() => splitEvidence("x", 1)).toThrow();
});
test("an evicted completion cannot reinsert an old action on a duplicate callback", () => {
  const s = fresh(),
    store = new PublicEvidenceStore();
  store.observe(s);
  const first = store.beginAttempt(s, { type: "EndTurn" });
  store.complete(first, { accepted_revision: "2", snapshot: next(s) });
  for (let i = 0; i < 8; i++) {
    const t = store.beginAttempt(s, { type: "EndTurn" });
    store.complete(t, { accepted_revision: "2", snapshot: next(s) });
  }
  const labels = receipt(store).map((d) => d.label);
  store.complete(first, { accepted_revision: "2", snapshot: next(s) });
  expect(receipt(store).map((d) => d.label)).toEqual(labels);
});
test("u64 revision remains an exact decimal string, never converted to JS number", () => {
  const s = fresh();
  s.observation.revision = "18446744073709551615";
  const result = projectSnapshot(s);
  expect(result.ok).toBe(true);
  if (result.ok)
    expect(result.value.observation.revision).toBe("18446744073709551615");
});

const v118 = (): any => {
  const raw = fresh();
  raw.observation.release.release_id = "classic-4944-classes-v47";
  raw.observation.release.ruleset_id = "classic-slice-rules-v109";
  for (const player of raw.observation.players) {
    player.overload_locked = 2;
    player.overload_pending = 3;
    Object.assign(player.board[0], {
      cost_reduction: 3,
      granted_windfury: true,
      ancestral_spirits: 2,
    });
  }
  raw.observation.hand[0].cost_reduction = 3;
  raw.observation.tracking_candidates[0].cost_reduction = 1;
  return raw;
};

test("v118 One and Ack preserve both players public overload/enchantments and own cost reduction exactly", () => {
  expectPublicWire(v118());
});
test("v118 omitted fields stay omitted and explicit zero/false are preserved without legacy digest defaults", () => {
  const raw = fresh();
  expectPublicWire(raw);
  const projected = projectSnapshot(raw);
  if (!projected.ok) throw new Error("fixture rejected");
  expect(projected.value.observation.players[0]).not.toHaveProperty(
    "overload_locked",
  );
  expect(projected.value.observation.hand[0]).not.toHaveProperty(
    "cost_reduction",
  );
  for (const player of raw.observation.players) {
    player.overload_locked = 0;
    player.overload_pending = 0;
    Object.assign(player.board[0], {
      cost_reduction: 0,
      granted_windfury: false,
      ancestral_spirits: 0,
    });
  }
  raw.observation.hand[0].cost_reduction = 0;
  expectPublicWire(raw);
});

const shamanU8Paths = [
  "observation.hand.0.cost_reduction",
  "observation.tracking_candidates.0.cost_reduction",
  ...[0, 1].flatMap((i) => [
    `observation.players.${i}.overload_pending`,
    `observation.players.${i}.overload_locked`,
    `observation.players.${i}.board.0.cost_reduction`,
    `observation.players.${i}.board.0.ancestral_spirits`,
  ]),
];
test.each(shamanU8Paths)(
  "v118 u8 %s accepts boundary values but rejects every malformed value",
  (path) => {
    for (const value of [0, 255, -1, 256, 1.5, "3", true, null, {}, []]) {
      const raw = v118();
      const keys = path.split(".");
      const field = keys.pop()!;
      keys.reduce((obj, key) => obj[key], raw)[field] = value;
      expect(projectSnapshot(raw).ok, String(value)).toBe(
        value === 0 || value === 255,
      );
      expect(
        projectAck({ accepted_revision: "1", snapshot: raw }).ok,
        String(value),
      ).toBe(value === 0 || value === 255);
    }
  },
);
test.each([0, 1])(
  "v118 granted_windfury is a strict boolean on public board %i",
  (i) => {
    for (const value of [true, false, 0, 1, "true", null, {}]) {
      const raw = v118();
      raw.observation.players[i].board[0].granted_windfury = value;
      expect(projectSnapshot(raw).ok).toBe(typeof value === "boolean");
    }
  },
);
test.each([
  "hand",
  "deck",
  "cost_reduction",
  "ancestral_spirit",
  "rng_state",
  "seed",
])(
  "v118 cannot place hidden or misspelled %s on the opponent player",
  (field) => {
    const raw = v118();
    raw.observation.players[1][field] = "PRIVATE_SHAMAN_SENTINEL";
    const store = new PublicEvidenceStore();
    store.observe(raw);
    expect(projectSnapshot(raw)).toEqual({
      ok: false,
      code: "SCHEMA_MISMATCH",
    });
    expect(JSON.stringify(store.view())).not.toContain(
      "PRIVATE_SHAMAN_SENTINEL",
    );
  },
);
// Mirrors shaman_dto_tests.rs: serde omits zero upgrades/attack_deficit,
// but always serializes play_order (even zero). This is not a native run.
const doomhammerWeapon = () => ({
  card_id: "EX1_567",
  attack: 2,
  durability: 7,
  play_order: 47,
});
test.each([0, 1])(
  "Doomhammer native WeaponView shape survives One/Ack exactly on player %i, including legacy omissions",
  (i) => {
    const raw = v118();
    const weapon = doomhammerWeapon();
    raw.observation.players[i].weapon = weapon;
    expectPublicWire(raw);
    expect(Object.keys(weapon).sort()).toEqual([
      "attack",
      "card_id",
      "durability",
      "play_order",
    ]);
    const legacy = { card_id: "EX1_567", attack: 2, durability: 7 };
    raw.observation.players[i].weapon = legacy;
    expectPublicWire(raw);
    expect(legacy).not.toHaveProperty("play_order");
  },
);
test.each([0, 1])(
  "Doomhammer WeaponView rejects hidden, unknown and enchantment keys in One/Ack on player %i",
  (i) => {
    for (const field of [
      "windfury",
      "granted_windfury",
      "ancestral_spirits",
      "cost_reduction",
      "hand",
      "deck",
      "seed",
      "rng_state",
      "unknown_weapon_field",
    ]) {
      const raw = v118();
      raw.observation.players[i].weapon = {
        ...doomhammerWeapon(),
        [field]: "PRIVATE_WEAPON_SENTINEL",
      };
      const rejected = { ok: false, code: "SCHEMA_MISMATCH" };
      expect(projectSnapshot(raw), field).toEqual(rejected);
      expect(
        projectAck({ accepted_revision: "1", snapshot: raw }),
        field,
      ).toEqual(rejected);
      const store = new PublicEvidenceStore();
      store.observe(raw);
      expect(JSON.stringify(store.view())).not.toContain(
        "PRIVATE_WEAPON_SENTINEL",
      );
    }
  },
);

test.each([0, 1])(
  "Doomhammer WeaponView play_order preserves u32 boundaries and rejects malformed One/Ack values on player %i",
  (i) => {
    const raw = v118();
    const weapon = doomhammerWeapon() as Record<string, unknown>;
    raw.observation.players[i].weapon = weapon;
    delete weapon.play_order;
    expectPublicWire(raw);
    for (const value of [
      0,
      47,
      4294967295,
      -1,
      4294967296,
      1.5,
      "47",
      true,
      null,
      {},
      [],
      NaN,
      Infinity,
    ]) {
      weapon.play_order = value;
      const accepted =
        typeof value === "number" &&
        Number.isSafeInteger(value) &&
        value >= 0 &&
        value <= 4294967295;
      if (accepted) expectPublicWire(raw);
      else {
        const rejected = { ok: false, code: "SCHEMA_MISMATCH" };
        expect(projectSnapshot(raw), String(value)).toEqual(rejected);
        expect(
          projectAck({ accepted_revision: "1", snapshot: raw }),
          String(value),
        ).toEqual(rejected);
      }
    }
  },
);
