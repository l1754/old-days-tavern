import type {
  Action,
  MinionView,
  Observation,
  PlayerView,
  Snapshot,
} from "./types";

// Only the renderer-bound One wire. No engine IDs, raw events or Replay input.
export type PublicAction = Action | { type: "TurnTimeout" };
type PublicMinion = MinionView & {
  temporary_attack_bonus?: number;
  aura_attack_bonus?: number;
  aura_health_bonus?: number;
};
type PublicPlayer = Omit<
  PlayerView,
  "class" | "board" | "weapon" | "secrets"
> & {
  class: PlayerView["class"] | "Dream";
  board: PublicMinion[];
  weapon: (NonNullable<PlayerView["weapon"]> & { play_order?: number }) | null;
  secrets?: { play_order: number; card_id?: string | null }[];
};
export type PublicObservation = Omit<
  Observation,
  "players" | "legal_actions"
> & {
  players: [PublicPlayer, PublicPlayer];
  legal_actions: { action_id: number; action: PublicAction }[];
};
export type PublicSnapshot = Omit<Snapshot, "observation" | "log"> & {
  observation: PublicObservation;
};
export type PublicAck = { accepted_revision: string; snapshot: PublicSnapshot };
export type EvidenceCode =
  | "NO_SESSION"
  | "SCHEMA_MISMATCH"
  | "OVERSIZE"
  | "STALE_SESSION"
  | "REJECTED"
  | "NO_ACK"
  | "RECEIPT_EVICTED";
export type Result<T> =
  { ok: true; value: T } | { ok: false; code: EvidenceCode };
type Rule =
  | {
      kind: "scalar";
      type: "string" | "boolean" | "integer" | "null" | "revision" | "handle";
    }
  | { kind: "literal"; value: unknown }
  | { kind: "enum"; values: unknown[] }
  | { kind: "object"; fields: Record<string, Rule>; required: string[] }
  | { kind: "array"; item: Rule }
  | { kind: "tuple"; items: Rule[] }
  | { kind: "union"; choices: Rule[] }
  | { kind: "ref"; name: string }
  | { kind: "ignored" };
const text: Rule = { kind: "scalar", type: "string" },
  integer: Rule = { kind: "scalar", type: "integer" },
  boolean: Rule = { kind: "scalar", type: "boolean" },
  nil: Rule = { kind: "scalar", type: "null" },
  revision: Rule = { kind: "scalar", type: "revision" },
  handle: Rule = { kind: "scalar", type: "handle" };
const ref = (name: string): Rule => ({ kind: "ref", name });
const literal = (value: unknown): Rule => ({ kind: "literal", value });
const enumeration = (values: unknown[]): Rule => ({ kind: "enum", values });
const object = (
  fields: Record<string, Rule>,
  required: string[] = Object.keys(fields),
): Rule => ({ kind: "object", fields, required });
const array = (item: Rule): Rule => ({ kind: "array", item });
const tuple = (...items: Rule[]): Rule => ({ kind: "tuple", items });
const union = (...choices: Rule[]): Rule => ({ kind: "union", choices });
// Explicit closed public Rust wire, including fields absent from the older TS DTO.
const rules: Record<string, Rule> = {
  PlayerId: enumeration(["One", "Two"]),
  Race: enumeration(["Demon", "Murloc", "Pirate", "Beast", "Dragon", "Totem"]),
  U8: enumeration(Array.from({ length: 256 }, (_, n) => n)),
  HeroMaxHealth: enumeration(Array.from({ length: 256 }, (_, n) => n)),
  Revision: revision,
  HeroClass: enumeration([
    "Neutral",
    "Mage",
    "Warrior",
    "Druid",
    "Hunter",
    "Paladin",
    "Priest",
    "Rogue",
    "Shaman",
    "Warlock",
    "Dream",
  ]),
  Release: object(
    {
      release_id: text,
      content_digest: text,
      ruleset_id: text,
      rng_version: text,
    },
    ["release_id", "content_digest", "ruleset_id", "rng_version"],
  ),
  Target: union(
    object({ Hero: ref("PlayerId") }, ["Hero"]),
    object({ Minion: ref("EntityHandle") }, ["Minion"]),
  ),
  Action: union(
    object({ type: literal("Mulligan"), cards: array(ref("EntityHandle")) }, [
      "type",
      "cards",
    ]),
    object(
      {
        type: literal("PlayCard"),
        card: ref("EntityHandle"),
        target: union(ref("Target"), nil),
        position: union(integer, nil),
        choice: union(text, nil),
      },
      ["type", "card", "target", "position"],
    ),
    object(
      {
        type: literal("Attack"),
        attacker: ref("Target"),
        defender: ref("Target"),
      },
      ["type", "attacker", "defender"],
    ),
    object(
      { type: literal("UseHeroPower"), target: union(ref("Target"), nil) },
      ["type", "target"],
    ),
    object({ type: literal("ChooseTracking"), card: ref("EntityHandle") }, [
      "type",
      "card",
    ]),
    object({ type: literal("EndTurn") }, ["type"]),
    object({ type: literal("Concede") }, ["type"]),
    object({ type: literal("TurnTimeout") }, ["type"]),
  ),
  LegalAction: object({ action_id: integer, action: ref("Action") }, [
    "action_id",
    "action",
  ]),
  CardView: object(
    {
      cost_increase: integer,
      cost_reduction: ref("U8"),
      handle: ref("EntityHandle"),
      card_id: text,
      name: text,
      cost: integer,
    },
    ["handle", "card_id", "name", "cost"],
  ),
  TemporaryControl: object(
    { return_to: ref("PlayerId"), expires_turn: integer, sequence: integer },
    ["return_to", "expires_turn", "sequence"],
  ),
  MinionView: object(
    {
      cost_increase: integer,
      cost_reduction: ref("U8"),
      forest_deathrattles: integer,
      ancestral_spirits: ref("U8"),
      granted_windfury: boolean,
      set_max_health: integer,
      marked_health_bonus: integer,
      marked_health_reduction: integer,
      play_order: integer,
      spell_damage: integer,
      handle: ref("EntityHandle"),
      attack: integer,
      health: integer,
      max_health: integer,
      marked_attack_bonus: integer,
      marked_attack_reduction: integer,
      attacks_used: integer,
      expires_this_turn: boolean,
      minimum_health_one: boolean,
      immune_this_turn: boolean,
      control_changed_this_turn: boolean,
      poisonous: boolean,
      taunt: boolean,
      windfury: boolean,
      granted_charge: boolean,
      granted_taunt: boolean,
      granted_divine_shield: boolean,
      stealth: boolean,
      concealed_until: ref("PlayerId"),
      elusive: boolean,
      divine_shield: boolean,
      frozen: boolean,
      silenced: boolean,
      summoning_sick: boolean,
      summoned_this_turn: boolean,
      can_attack: boolean,
      card_id: text,
      name: text,
      temporary_control: array(ref("TemporaryControl")),
      original_owner: ref("PlayerId"),
      nightmare_casters: array(ref("PlayerId")),
      corruption_casters: array(ref("PlayerId")),
      wisdom_casters: array(ref("PlayerId")),
      temporary_attack_bonus: integer,
      aura_attack_bonus: integer,
      aura_health_bonus: integer,
    },
    [
      "play_order",
      "poisonous",
      "spell_damage",
      "handle",
      "card_id",
      "name",
      "attack",
      "health",
      "max_health",
      "taunt",
      "windfury",
      "stealth",
      "elusive",
      "divine_shield",
      "frozen",
      "silenced",
      "attacks_used",
      "summoning_sick",
      "summoned_this_turn",
      "can_attack",
    ],
  ),
  Weapon: object(
    {
      card_id: text,
      attack: integer,
      durability: integer,
      attack_deficit: integer,
      upgrades: integer,
      play_order: ref("EntityHandle"),
    },
    ["card_id", "attack", "durability"],
  ),
  SecretOne: object({ play_order: integer, card_id: union(text, nil) }, [
    "play_order",
  ]),
  SecretTwo: object({ play_order: integer, card_id: nil }, ["play_order"]),
  PlayerOne: object(
    {
      hero_card_id: union(text, nil),
      hero_max_health: union(ref("HeroMaxHealth"), nil),
      hero_race: union(ref("Race"), nil),
      hero_power_card_id: union(text, nil),
      commanding_shout: boolean,
      hero_attack_bonus: integer,
      fatigue: integer,
      spell_damage: integer,
      minions_played_this_turn: integer,
      cards_played_this_turn: integer,
      next_spell_discount: ref("U8"),
      pending_head_cracks: ref("U8"),
      class: ref("HeroClass"),
      health: integer,
      armor: integer,
      mana: integer,
      max_mana: integer,
      overload_pending: ref("U8"),
      overload_locked: ref("U8"),
      hand_count: integer,
      deck_count: integer,
      board: array(ref("MinionView")),
      weapon: union(ref("Weapon"), nil),
      power_used: boolean,
      next_secret_free: boolean,
      spells_free_this_turn: boolean,
      spells_free_next_turn: boolean,
      immune: boolean,
      frozen: boolean,
      hero_attacks_used: integer,
      secrets: array(ref("SecretOne")),
    },
    [
      "fatigue",
      "spell_damage",
      "class",
      "health",
      "armor",
      "mana",
      "max_mana",
      "hand_count",
      "deck_count",
      "board",
      "weapon",
      "power_used",
      "frozen",
      "hero_attacks_used",
    ],
  ),
  PlayerTwo: object(
    {
      hero_card_id: union(text, nil),
      hero_max_health: union(ref("HeroMaxHealth"), nil),
      hero_race: union(ref("Race"), nil),
      hero_power_card_id: union(text, nil),
      commanding_shout: boolean,
      hero_attack_bonus: integer,
      fatigue: integer,
      spell_damage: integer,
      minions_played_this_turn: integer,
      cards_played_this_turn: integer,
      next_spell_discount: ref("U8"),
      pending_head_cracks: ref("U8"),
      class: ref("HeroClass"),
      health: integer,
      armor: integer,
      mana: integer,
      max_mana: integer,
      overload_pending: ref("U8"),
      overload_locked: ref("U8"),
      hand_count: integer,
      deck_count: integer,
      board: array(ref("MinionView")),
      weapon: union(ref("Weapon"), nil),
      power_used: boolean,
      next_secret_free: boolean,
      spells_free_this_turn: boolean,
      spells_free_next_turn: boolean,
      immune: boolean,
      frozen: boolean,
      hero_attacks_used: integer,
      secrets: array(ref("SecretTwo")),
    },
    [
      "fatigue",
      "spell_damage",
      "class",
      "health",
      "armor",
      "mana",
      "max_mana",
      "hand_count",
      "deck_count",
      "board",
      "weapon",
      "power_used",
      "frozen",
      "hero_attacks_used",
    ],
  ),
  DeathLogEntry: object({ card: text, owner: ref("PlayerId"), turn: integer }, [
    "card",
    "owner",
    "turn",
  ]),
  Outcome: union(
    nil,
    literal("Draw"),
    object({ Winner: ref("PlayerId") }, ["Winner"]),
  ),
  OneObservation: object(
    {
      minions_died_this_turn: integer,
      died_this_game: array(text),
      death_log: array(ref("DeathLogEntry")),
      revision: ref("Revision"),
      viewer: literal("One"),
      release: ref("Release"),
      phase: enumeration(["Mulligan", "Playing", "Finished"]),
      active_player: ref("PlayerId"),
      turn: integer,
      players: tuple(ref("PlayerOne"), ref("PlayerTwo")),
      hand: array(ref("CardView")),
      tracking_candidates: array(ref("CardView")),
      legal_actions: array(ref("LegalAction")),
      outcome: ref("Outcome"),
    },
    [
      "minions_died_this_turn",
      "revision",
      "viewer",
      "release",
      "phase",
      "active_player",
      "turn",
      "players",
      "hand",
      "legal_actions",
      "outcome",
    ],
  ),
  Timer: object({ remaining_ms: integer, limit_ms: integer, paused: boolean }, [
    "remaining_ms",
    "limit_ms",
    "paused",
  ]),
  PublicSnapshot: object(
    {
      game_id: text,
      observation: ref("OneObservation"),
      timer: ref("Timer"),
      computer_pending: boolean,
    },
    ["game_id", "observation", "timer", "computer_pending"],
  ),
  PublicAck: object(
    { accepted_revision: ref("Revision"), snapshot: ref("PublicSnapshot") },
    ["accepted_revision", "snapshot"],
  ),
  EntityHandle: handle,
};
const rawSnapshot = object({
  game_id: text,
  observation: ref("OneObservation"),
  timer: ref("Timer"),
  computer_pending: boolean,
  log: { kind: "ignored" },
});
const rawAck = object({ accepted_revision: revision, snapshot: rawSnapshot });
export const EVIDENCE_LIMITS = Object.freeze({
  documentBytes: 1048576,
  ringBytes: 4194304,
  receipts: 8,
  nodes: 25000,
  depth: 16,
  chunkUnits: 16384,
});
class EvidenceError extends Error {
  constructor(readonly code: EvidenceCode = "SCHEMA_MISMATCH") {
    super(code);
  }
}
const fail = (): never => {
  throw new EvidenceError();
};
const byteLength = (value: string) => new TextEncoder().encode(value).length;
function decode(
  value: unknown,
  rule: Rule,
  budget: { nodes: number },
  depth = 0,
): any {
  if (++budget.nodes > EVIDENCE_LIMITS.nodes || depth > EVIDENCE_LIMITS.depth)
    throw new EvidenceError("OVERSIZE");
  if (rule.kind === "ref")
    return decode(value, rules[rule.name], budget, depth);
  if (rule.kind === "ignored") return undefined;
  if (rule.kind === "scalar") {
    const t = rule.type;
    if (
      t === "null"
        ? value !== null
        : t === "integer" || t === "handle"
          ? !Number.isSafeInteger(value) ||
            (t === "handle" &&
              ((value as number) < 0 || (value as number) > 4294967295))
          : t === "revision"
            ? typeof value !== "string" || !/^(0|[1-9][0-9]*)$/.test(value)
            : typeof value !== t
    )
      fail();
    if (
      typeof value === "string" &&
      value.length > EVIDENCE_LIMITS.documentBytes
    )
      throw new EvidenceError("OVERSIZE");
    return value;
  }
  if (rule.kind === "literal") {
    if (value !== rule.value) fail();
    return value;
  }
  if (rule.kind === "enum") {
    if (!rule.values.includes(value)) fail();
    return value;
  }
  if (rule.kind === "union") {
    const start = budget.nodes;
    for (const candidate of rule.choices) {
      try {
        budget.nodes = start;
        return decode(value, candidate, budget, depth);
      } catch (e) {
        if (e instanceof EvidenceError && e.code === "OVERSIZE") throw e;
      }
    }
    return fail();
  }
  if (rule.kind === "array" || rule.kind === "tuple") {
    if (
      !Array.isArray(value) ||
      Object.getPrototypeOf(value) !== Array.prototype
    )
      return fail();
    if (value.length > EVIDENCE_LIMITS.nodes)
      throw new EvidenceError("OVERSIZE");
    if (rule.kind === "tuple" && value.length !== rule.items.length) fail();
    const keys = Reflect.ownKeys(value);
    if (keys.length !== value.length + 1) fail();
    const output = [];
    for (let i = 0; i < value.length; i++) {
      const d = Object.getOwnPropertyDescriptor(value, String(i));
      if (!d || !("value" in d) || !d.enumerable) return fail();
      output.push(
        decode(
          d.value,
          rule.kind === "tuple" ? rule.items[i] : rule.item,
          budget,
          depth + 1,
        ),
      );
    }
    return Object.freeze(output);
  }
  if (
    !value ||
    typeof value !== "object" ||
    ![Object.prototype, null].includes(Object.getPrototypeOf(value))
  )
    return fail();
  const descriptors = Object.getOwnPropertyDescriptors(value);
  for (const key of Reflect.ownKeys(value)) {
    if (
      typeof key !== "string" ||
      !Object.prototype.hasOwnProperty.call(rule.fields, key) ||
      !("value" in descriptors[key]) ||
      !descriptors[key].enumerable
    )
      fail();
  }
  for (const key of rule.required)
    if (!Object.prototype.hasOwnProperty.call(descriptors, key)) fail();
  const output: Record<string, unknown> = {};
  for (const key of Object.keys(rule.fields).sort()) {
    if (
      Object.prototype.hasOwnProperty.call(descriptors, key) &&
      rule.fields[key].kind !== "ignored"
    )
      output[key] = decode(
        descriptors[key].value,
        rule.fields[key],
        budget,
        depth + 1,
      );
  }
  return Object.freeze(output);
}
function canonical(value: any): any {
  if (Array.isArray(value)) return value.map(canonical);
  if (value && typeof value === "object")
    return Object.fromEntries(
      Object.keys(value)
        .sort()
        .map((key) => [key, canonical(value[key])]),
    );
  return value;
}
function encode(value: unknown): string {
  const result = JSON.stringify(canonical(value), null, 2);
  if (byteLength(result) > EVIDENCE_LIMITS.documentBytes)
    throw new EvidenceError("OVERSIZE");
  return result;
}
function project<T>(input: unknown, rule: Rule): Result<T> {
  try {
    const value = decode(input, rule, { nodes: 0 }) as T;
    encode(value);
    return { ok: true, value };
  } catch (e) {
    return {
      ok: false,
      code: e instanceof EvidenceError ? e.code : "SCHEMA_MISMATCH",
    };
  }
}
export const projectSnapshot = (input: unknown) =>
  project<PublicSnapshot>(input, rawSnapshot);
export const projectAck = (input: unknown) => project<PublicAck>(input, rawAck);
export const projectAction = (input: unknown) =>
  project<PublicAction>(input, ref("Action"));
export function cardMachineLabel(
  id: string | null | undefined,
  occurrence: number,
) {
  return typeof id === "string"
    ? ` [CardId=${JSON.stringify(id)}; occurrence=${occurrence}]`
    : " [CardId未提供]";
}
export function handOccurrences(
  hand: readonly { card_id: string }[],
): number[] {
  const seen = new Map<string, number>();
  return hand.map((card) => {
    const n = (seen.get(card.card_id) ?? 0) + 1;
    seen.set(card.card_id, n);
    return n;
  });
}
export function splitEvidence(
  text: string,
  units: number = EVIDENCE_LIMITS.chunkUnits,
): string[] {
  if (
    !Number.isSafeInteger(units) ||
    units < 2 ||
    units > EVIDENCE_LIMITS.chunkUnits
  )
    throw new EvidenceError();
  const chunks = [];
  for (let from = 0; from < text.length;) {
    let end = Math.min(from + units, text.length);
    const last = text.charCodeAt(end - 1);
    if (end < text.length && last >= 0xd800 && last <= 0xdbff) end--;
    chunks.push(text.slice(from, end));
    from = end;
  }
  return chunks.length ? chunks : [""];
}
export type EvidenceDocument = Readonly<{
  id: string;
  token: string;
  sequence: string;
  label: string;
  text: string;
}>;
type Source =
  | "committed-snapshot"
  | "bootstrap-snapshot-return"
  | "new-game-return"
  | "load-return"
  | "backup-return";
export type PendingEvidence = Readonly<{
  epoch: number;
  sequence: number;
  before: Result<PublicSnapshot>;
  action: Result<PublicAction>;
}>;
export type EvidenceView = {
  documents: EvidenceDocument[];
  session: number;
  lastAttempt: string;
};
const schema = "one-public-evidence-v1";
const unavailable = (code: EvidenceCode) =>
  JSON.stringify({ schema, kind: "unavailable", code }, null, 2);
export class PublicEvidenceStore {
  private epoch = 0;
  private sequence = 0;
  private documentSequence = 0;
  private game: string | null = null;
  private currentValue: PublicSnapshot | null = null;
  private current: EvidenceDocument = {
    id: "current",
    token: "current-unavailable",
    sequence: "",
    label: "当前状态",
    text: unavailable("NO_SESSION"),
  };
  private initial: EvidenceDocument | null = null;
  private pinned: EvidenceDocument | null = null;
  private completed = new WeakSet<PendingEvidence>();
  private receipts: EvidenceDocument[] = [];
  private receiptBytes = 0;
  private lastAttempt = "idle";
  private document(
    id: string,
    label: string,
    value: unknown,
  ): EvidenceDocument {
    const envelope = value as { document_sequence?: number; sequence?: number };
    const sequence = envelope.document_sequence ?? envelope.sequence;
    if (!Number.isSafeInteger(sequence) || sequence! < 1)
      throw new EvidenceError();
    return Object.freeze({
      id,
      token: `${id}:${this.epoch}:${this.documentSequence}:${this.sequence}`,
      sequence: String(sequence),
      label,
      text: encode(value),
    });
  }
  private snapshotDocument(
    kind: "current" | "session-initial" | "pinned-current",
    value: PublicSnapshot,
    source: Source,
  ): EvidenceDocument {
    return this.document(
      kind === "current"
        ? "current"
        : kind === "session-initial"
          ? "initial"
          : "pinned",
      kind === "current"
        ? "当前状态"
        : kind === "session-initial"
          ? "本会话初始"
          : "固定当前",
      {
        schema,
        kind,
        document_sequence: ++this.documentSequence,
        source,
        snapshot: value,
      },
    );
  }
  markUnavailable(code: EvidenceCode = "SCHEMA_MISMATCH") {
    this.lastAttempt = code;
  }
  beginSession(game: string, input: unknown, source: Source) {
    if (game === this.game) return;
    this.epoch++;
    this.game = game;
    this.receipts = [];
    this.receiptBytes = 0;
    this.pinned = null;
    this.initial = null;
    this.currentValue = null;
    this.lastAttempt = "idle";
    const result = projectSnapshot(input);
    try {
      if (!result.ok) throw new EvidenceError(result.code);
      this.currentValue = result.value;
      this.initial = this.snapshotDocument(
        "session-initial",
        result.value,
        source,
      );
      this.current = this.snapshotDocument("current", result.value, source);
    } catch (e) {
      const code = e instanceof EvidenceError ? e.code : "SCHEMA_MISMATCH";
      this.currentValue = null;
      this.current = {
        id: "current",
        token: "current-unavailable",
        sequence: "",
        label: "当前状态",
        text: unavailable(code),
      };
    }
  }
  observe(input: unknown): boolean {
    const result = projectSnapshot(input);
    if (!result.ok) {
      const text = unavailable(result.code);
      const changed = this.current.text !== text;
      this.currentValue = null;
      this.current = {
        id: "current",
        token: "current-unavailable",
        sequence: "",
        label: "当前状态",
        text,
      };
      return changed;
    }
    if (result.value.game_id !== this.game) {
      this.beginSession(result.value.game_id, input, "committed-snapshot");
      return true;
    }
    if (
      this.currentValue &&
      JSON.stringify(this.currentValue) === JSON.stringify(result.value)
    )
      return false;
    try {
      this.current = this.snapshotDocument(
        "current",
        result.value,
        "committed-snapshot",
      );
      this.currentValue = result.value;
    } catch (e) {
      this.currentValue = null;
      this.current = {
        id: "current",
        token: "current-unavailable",
        sequence: "",
        label: "当前状态",
        text: unavailable(
          e instanceof EvidenceError ? e.code : "SCHEMA_MISMATCH",
        ),
      };
    }
    return true;
  }
  beginAttempt(input: unknown, action: unknown): PendingEvidence {
    const before = projectSnapshot(input);
    if (before.ok && before.value.game_id !== this.game)
      this.beginSession(before.value.game_id, input, "committed-snapshot");
    this.lastAttempt = "pending";
    return Object.freeze({
      epoch: this.epoch,
      sequence: ++this.sequence,
      before,
      action: projectAction(action),
    });
  }
  complete(attempt: PendingEvidence | undefined, input: unknown) {
    if (!attempt || attempt.epoch !== this.epoch || this.completed.has(attempt))
      return;
    this.completed.add(attempt);
    if (
      this.receipts.some(
        (d) => d.id === `receipt:${this.epoch}:${attempt.sequence}`,
      )
    )
      return;
    const ack = projectAck(input);
    if (!attempt.before.ok || !attempt.action.ok || !ack.ok) {
      this.lastAttempt = !attempt.before.ok
        ? attempt.before.code
        : !attempt.action.ok
          ? attempt.action.code
          : !ack.ok
            ? ack.code
            : "NO_ACK";
      return;
    }
    if (
      attempt.before.value.game_id !== this.game ||
      ack.value.snapshot.game_id !== this.game
    ) {
      this.lastAttempt = "STALE_SESSION";
      return;
    }
    try {
      const doc = this.document(
        `receipt:${this.epoch}:${attempt.sequence}`,
        `玩家动作回执#${attempt.sequence}`,
        {
          schema,
          kind: "player-action-receipt",
          sequence: attempt.sequence,
          game_id: this.game,
          expected_revision: attempt.before.value.observation.revision,
          action: attempt.action.value,
          before: attempt.before.value,
          ack: ack.value,
        },
      );
      this.receipts.push(doc);
      this.receiptBytes += byteLength(doc.text);
      while (
        this.receipts.length > EVIDENCE_LIMITS.receipts ||
        this.receiptBytes > EVIDENCE_LIMITS.ringBytes
      )
        this.receiptBytes -= byteLength(this.receipts.shift()!.text);
      this.lastAttempt = "ack-captured";
    } catch (e) {
      this.lastAttempt =
        e instanceof EvidenceError ? e.code : "SCHEMA_MISMATCH";
    }
  }
  reject(attempt: PendingEvidence | undefined) {
    if (attempt?.epoch === this.epoch) {
      this.completed.add(attempt);
      this.lastAttempt = "rejected";
    }
  }
  pin() {
    try {
      if (!this.currentValue) throw new EvidenceError("NO_SESSION");
      this.pinned = this.snapshotDocument(
        "pinned-current",
        this.currentValue,
        "committed-snapshot",
      );
    } catch (e) {
      this.pinned = {
        id: "pinned",
        token: "pinned-unavailable",
        sequence: "",
        label: "固定当前",
        text: unavailable(
          e instanceof EvidenceError ? e.code : "SCHEMA_MISMATCH",
        ),
      };
    }
  }
  invalidate() {
    this.epoch++;
    this.game = null;
    this.currentValue = null;
    this.initial = this.pinned = null;
    this.receipts = [];
    this.receiptBytes = 0;
    this.lastAttempt = "idle";
    this.current = {
      id: "current",
      token: "current-unavailable",
      sequence: "",
      label: "当前状态",
      text: unavailable("NO_SESSION"),
    };
  }
  view(): EvidenceView {
    return {
      documents: [
        this.current,
        ...(this.initial ? [this.initial] : []),
        ...(this.pinned ? [this.pinned] : []),
        ...this.receipts,
      ],
      session: this.epoch,
      lastAttempt: this.lastAttempt,
    };
  }
}
