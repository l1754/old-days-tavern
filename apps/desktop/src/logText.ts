import type { CardDef, EventBatch, PlayerEvent, PlayerId } from "./types";
import { displayCardText } from "./cardText";

/**
 * Semantic colour for one fragment of a log line. The view maps every tone to
 * exactly one CSS class (`.tone-<name>`), so colours never leak into this
 * module: it stays a pure function of the event batch and the card catalogue.
 */
export type Tone =
  | "damage"
  | "life"
  | "heal"
  | "armor"
  | "buff"
  | "keyword"
  | "freeze"
  | "silence"
  | "death"
  | "card"
  | "who"
  | "draw"
  | "burn"
  | "secret"
  | "turn"
  | "muted";

/** One run of text that shares a tone; `badge` renders a keyword chip. */
export interface Segment {
  text: string;
  tone?: Tone;
  badge?: boolean;
}

/** One rendered line. `detail` lines are indented under their group header. */
export interface LogLine {
  segments: Segment[];
  kind: "action" | "detail" | "turn" | "death";
}

/** Lines produced by one batch, kept together so the view can key them. */
export interface LogGroup {
  key: string;
  lines: LogLine[];
}

type Fields = Record<string, unknown>;

type TargetKey = `hero:${PlayerId}` | `minion:${number}`;

interface Ctx {
  cards: Map<string, CardDef>;
  viewer: PlayerId;
}

interface Rendered {
  segments: Segment[];
  kind: LogLine["kind"];
  /** turn: its own title line; open: a header that following lines detail. */
  role: "turn" | "open" | "line";
  /** Set on damage lines so a same-batch ShieldLost can join this line. */
  damageKey?: TargetKey;
  /** Set on ShieldLost so it can find the damage line it belongs to. */
  shieldKey?: TargetKey;
  /** Segments a ShieldLost appends when it joins that damage line instead. */
  shieldJoin?: Segment[];
}

interface OpenLine {
  segments: Segment[];
  kind: LogLine["kind"];
  damageKey?: TargetKey;
}

const OPEN_ROLES = new Set(["Attacked", "Played", "HeroPower"]);

const isFields = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const asString = (value: unknown): string | undefined =>
  typeof value === "string" && value.length > 0 ? value : undefined;

const asNumber = (value: unknown): number | undefined =>
  typeof value === "number" && Number.isFinite(value) ? value : undefined;

const asPlayer = (value: unknown): PlayerId | undefined =>
  value === "One" || value === "Two" ? value : undefined;

function firstPlayer(
  fields: Fields,
  keys: readonly string[],
): PlayerId | undefined {
  for (const key of keys) {
    const player = asPlayer(fields[key]);
    if (player) return player;
  }
  return undefined;
}

function otherPlayer(player: PlayerId): PlayerId {
  return player === "One" ? "Two" : "One";
}

function sideText(ctx: Ctx, player: PlayerId | undefined): string | undefined {
  if (!player) return undefined;
  return player === ctx.viewer ? "你的" : "对手的";
}

function whoText(ctx: Ctx, player: PlayerId | undefined): string | undefined {
  if (!player) return undefined;
  return player === ctx.viewer ? "你" : "对手";
}

function cardName(ctx: Ctx, id: unknown): string | undefined {
  const raw = asString(id);
  if (!raw) return undefined;
  return displayCardText(ctx.cards.get(raw)?.name ?? raw);
}

export function targetKey(target: unknown): TargetKey | undefined {
  if (!isFields(target)) return undefined;
  const hero = asPlayer(target.Hero);
  if (hero) return `hero:${hero}`;
  const minion = asNumber(target.Minion);
  if (minion !== undefined) return `minion:${minion}`;
  return undefined;
}

function heroOf(target: unknown): PlayerId | undefined {
  return isFields(target) ? asPlayer(target.Hero) : undefined;
}

/**
 * Names a target, or returns undefined when the event published no card id.
 * A minion handle means nothing to a player, so an unnamed minion is left out
 * of the sentence rather than given a made-up name.
 */
function describeTarget(
  ctx: Ctx,
  target: unknown,
  cardId: unknown,
  owner: PlayerId | undefined,
): Segment[] | undefined {
  if (!targetKey(target)) return undefined;
  const heroOwner = heroOf(target);
  if (heroOwner) {
    return [{ text: `${sideText(ctx, heroOwner) ?? ""}英雄`, tone: "who" }];
  }
  const name = cardName(ctx, cardId);
  if (!name) return undefined;
  const side = sideText(ctx, owner);
  const segments: Segment[] = [];
  if (side) segments.push({ text: `${side} `, tone: "who" });
  segments.push({ text: name, tone: "card" });
  return segments;
}

function describeSource(ctx: Ctx, source: unknown): Segment[] | undefined {
  if (!isFields(source)) return undefined;
  const entry = Object.entries(source)[0];
  if (!entry) return undefined;
  const [tag, body] = entry;
  const fields = isFields(body) ? body : {};
  const side = sideText(ctx, firstPlayer(fields, ["owner"]));
  const name = cardName(ctx, fields.card);
  switch (tag) {
    case "Card":
    case "Minion":
    case "Weapon": {
      if (!name) return undefined;
      const segments: Segment[] = [];
      if (side) segments.push({ text: `${side} `, tone: "who" });
      segments.push({ text: name, tone: "card" });
      return segments;
    }
    case "Hero":
      return [{ text: `${side ?? ""}英雄`, tone: "who" }];
    case "HeroPower":
      return [{ text: `${side ?? ""}英雄技能`, tone: "who" }];
    case "Fatigue":
      return [{ text: `${side ?? ""}疲劳`, tone: "damage" }];
    default:
      return undefined;
  }
}

function pushLifeChange(segments: Segment[], fields: Fields): void {
  const before = asNumber(fields.life_before);
  const after = asNumber(fields.life_after);
  if (before === undefined || after === undefined) return;
  segments.push({ text: `（${before} → ${after}）`, tone: "life" });
}

function pushCounts(segments: Segment[], fields: Fields): void {
  const hand = asNumber(fields.hand_after);
  const deck = asNumber(fields.deck_after);
  if (hand === undefined && deck === undefined) return;
  const parts: Segment[] = [];
  if (hand !== undefined) parts.push({ text: `手牌 ${hand} 张` });
  if (deck !== undefined) {
    if (parts.length > 0) parts.push({ text: "，" });
    parts.push({ text: `牌库还剩 ${deck} 张` });
  }
  segments.push({ text: "（", tone: "muted" }, ...parts, {
    text: "）",
    tone: "muted",
  });
}

/** How a line sits in its group decides how much of the sentence it repeats. */
type DetailMode = "none" | "detail" | "attack";

function damageSegments(
  ctx: Ctx,
  fields: Fields,
  owners: Map<TargetKey, PlayerId>,
  mode: DetailMode,
): Rendered {
  const key = targetKey(fields.target);
  const target = describeTarget(
    ctx,
    fields.target,
    fields.target_card,
    key ? owners.get(key) : undefined,
  );
  const source = describeSource(ctx, fields.source);
  const amount = asNumber(fields.amount);
  const segments: Segment[] = [];
  if (mode === "attack" && target) {
    // The header already names both sides, so the row only says who took what.
    segments.push(...target, { text: " 受到 " });
    segments.push({
      text: amount === undefined ? "伤害" : `${amount} 点伤害`,
      tone: "damage",
    });
  } else {
    if (source) segments.push(...source);
    else if (mode === "none")
      segments.push({ text: "一次效果", tone: "muted" });
    if (target)
      segments.push({ text: segments.length > 0 ? " 对 " : "对 " }, ...target);
    if (amount === undefined) {
      segments.push({
        text: segments.length > 0 ? " 造成伤害" : "造成伤害",
        tone: "damage",
      });
    } else {
      segments.push(
        { text: segments.length > 0 ? " 造成 " : "造成 " },
        { text: `${amount} 点伤害`, tone: "damage" },
      );
    }
  }
  pushLifeChange(segments, fields);
  const armor = asNumber(fields.armor_absorbed);
  if (armor !== undefined && armor > 0)
    segments.push({ text: `，护甲吸收 ${armor}`, tone: "armor" });
  return { segments, kind: "action", role: "line", damageKey: key };
}

function healedSegments(
  ctx: Ctx,
  fields: Fields,
  owners: Map<TargetKey, PlayerId>,
): Rendered {
  const key = targetKey(fields.target);
  const target = describeTarget(
    ctx,
    fields.target,
    fields.target_card,
    key ? owners.get(key) : undefined,
  );
  const source = describeSource(ctx, fields.source);
  const amount = asNumber(fields.amount);
  const segments: Segment[] = [];
  if (source && target)
    segments.push(...source, { text: " 为 " }, ...target, {
      text: " ",
    });
  else if (source) segments.push(...source, { text: " " });
  else if (target) segments.push(...target, { text: " " });
  if (amount === undefined) segments.push({ text: "恢复生命", tone: "heal" });
  else segments.push({ text: `恢复 ${amount} 点生命`, tone: "heal" });
  pushLifeChange(segments, fields);
  return { segments, kind: "action", role: "line" };
}

/**
 * "对手的 炎魔之王拉格纳罗斯 对 你的英雄 的 8 点伤害 被 寒冰屏障 挡下".
 *
 * The source is never invented: without it the "对" clause is dropped and the
 * sentence opens on the target, exactly like the damage line degrades. A
 * missing amount leaves the number out, and an unknown cause is not guessed at
 * either (the line keeps "被挡下" but names no mechanism).
 */
function preventedSegments(
  ctx: Ctx,
  fields: Fields,
  owners: Map<TargetKey, PlayerId>,
): Rendered {
  const key = targetKey(fields.target);
  // `target_owner` is authoritative for the moment of the hit, so a minion that
  // never attacked still gets its "你的/对手的" prefix; the Attacked map is only
  // the fallback for events written without the field.
  const owner = key ? owners.get(key) : undefined;
  const target = describeTarget(
    ctx,
    fields.target,
    fields.target_card,
    asPlayer(fields.target_owner) ?? owner,
  );
  const source = describeSource(ctx, fields.source);
  const amount = asNumber(fields.amount);
  const cause = asString(fields.cause);
  const segments: Segment[] = [];
  if (source) segments.push(...source);
  if (target) {
    if (source) segments.push({ text: " 对 " });
    segments.push(...target);
  }
  // Only a half that named somebody can carry the possessive "的"; otherwise
  // the sentence would open on a stray " 的 ". The missing-number form drops
  // both the space and the number, exactly like "造成 6 点伤害"/"造成伤害".
  if (amount === undefined) {
    segments.push({
      text: source || target ? " 的伤害" : "伤害",
      tone: "damage",
    });
  } else {
    if (source || target) segments.push({ text: " 的 " });
    segments.push({ text: `${amount} 点伤害`, tone: "damage" });
  }
  if (cause === "IceBlock" || cause === "Immune") {
    segments.push(
      { text: " 被 " },
      {
        text: cause === "Immune" ? "免疫" : "寒冰屏障",
        tone: "keyword",
        badge: true,
      },
      { text: " 挡下", tone: "muted" },
    );
  } else {
    segments.push({ text: " 被挡下", tone: "muted" });
  }
  return { segments, kind: "action", role: "line" };
}

/**
 * Keyword gains all share one sentence: the minion is named from `target_card`
 * and the keyword becomes a badge. Taunt used to keep a legacy "一个随从获得"
 * wording for two desktop QA scripts; those scripts now assert the named form,
 * so every keyword gain reads the same way.
 */
function namedGainedSegments(
  ctx: Ctx,
  fields: Fields,
  owners: Map<TargetKey, PlayerId>,
  after: string,
  tone: Tone,
  badge: boolean,
): Rendered {
  const key = targetKey(fields.target);
  const target = describeTarget(
    ctx,
    fields.target,
    fields.target_card,
    key ? owners.get(key) : undefined,
  );
  const segments: Segment[] = target
    ? [...target, { text: " 获得了" }]
    : [{ text: "一个随从获得了" }];
  segments.push({ text: after, tone, badge });
  return { segments, kind: "action", role: "line" };
}

function affectedSegments(
  ctx: Ctx,
  fields: Fields,
  owners: Map<TargetKey, PlayerId>,
  subject: string,
  verb: string,
  tone: Tone,
  badge: boolean,
): Rendered {
  const key = targetKey(fields.target);
  const target = describeTarget(
    ctx,
    fields.target,
    fields.target_card,
    key ? owners.get(key) : undefined,
  );
  const segments: Segment[] = target
    ? [...target, { text: " 被" }]
    : [{ text: `${subject}被` }];
  segments.push({ text: verb, tone, badge });
  return { segments, kind: "action", role: "line" };
}

function renderEvent(
  name: string,
  fields: Fields,
  ctx: Ctx,
  owners: Map<TargetKey, PlayerId>,
  mode: DetailMode,
): Rendered | undefined {
  switch (name) {
    case "TurnStarted": {
      const who = whoText(ctx, asPlayer(fields.player));
      const turn = asNumber(fields.turn);
      const segments: Segment[] = [];
      if (turn !== undefined) {
        segments.push(
          { text: `第 ${turn} 回合`, tone: "turn" },
          { text: " · ", tone: "turn" },
        );
      }
      segments.push({ text: `${who ?? "你"}的回合`, tone: "turn" });
      return { segments, kind: "turn", role: "turn" };
    }
    case "AttackRedirected": {
      const attacker = describeTarget(
        ctx,
        fields.attacker,
        asString(fields.attacker_card),
        asPlayer(fields.attacker_owner),
      );
      const defender = describeTarget(
        ctx,
        fields.defender,
        asString(fields.defender_card),
        asPlayer(fields.defender_owner),
      );
      return {
        segments: [
          { text: "误导：", tone: "secret" },
          ...(attacker ?? [{ text: "攻击者" }]),
          { text: "的攻击目标改为" },
          ...(defender ?? [{ text: "另一个角色" }]),
        ],
        kind: "action",
        role: "line",
      };
    }
    case "Attacked": {
      const player = asPlayer(fields.player);
      const defenderKey = targetKey(fields.defender);
      const defenderOwner =
        defenderKey && !defenderKey.startsWith("hero:") && player
          ? otherPlayer(player)
          : undefined;
      const attackerKey = targetKey(fields.attacker);
      if (player && attackerKey) owners.set(attackerKey, player);
      if (defenderOwner && defenderKey) owners.set(defenderKey, defenderOwner);
      const from = describeTarget(
        ctx,
        fields.attacker,
        fields.attacker_card,
        player,
      );
      const to = describeTarget(
        ctx,
        fields.defender,
        fields.defender_card,
        defenderOwner,
      );
      if (!from || !to) {
        const who = whoText(ctx, player);
        return {
          segments: [
            { text: who ? `${who}发起攻击` : "发起攻击", tone: "who" },
          ],
          kind: "action",
          role: "open",
        };
      }
      return {
        segments: [...from, { text: " 攻击 " }, ...to],
        kind: "action",
        role: "open",
      };
    }
    case "Played": {
      const who = whoText(ctx, asPlayer(fields.player));
      const name2 = cardName(ctx, fields.card);
      // Only a minion carries on-play stats and only the engine knows them: a
      // spell, weapon or secret leaves both fields out and the line stays short.
      // The numbers are never read from the card definition, because a played
      // body may already be buffed or damaged.
      const attack = asNumber(fields.attack);
      const health = asNumber(fields.health);
      const segments: Segment[] = [];
      if (who) segments.push({ text: `${who}打出`, tone: "who" });
      else segments.push({ text: "打出" });
      segments.push({ text: " " });
      segments.push(
        name2
          ? { text: name2, tone: "card" }
          : { text: "一张牌", tone: "muted" },
      );
      if (attack !== undefined && health !== undefined)
        segments.push({ text: ` ${attack}/${health}`, tone: "muted" });
      return { segments, kind: "action", role: "open" };
    }
    case "HeroPower": {
      const who = whoText(ctx, asPlayer(fields.player));
      return {
        segments: [
          { text: who ? `${who}使用英雄技能` : "使用英雄技能", tone: "who" },
        ],
        kind: "action",
        role: "open",
      };
    }
    case "Damaged":
      return damageSegments(ctx, fields, owners, mode);
    case "DamagePrevented":
      return preventedSegments(ctx, fields, owners);
    case "Healed":
      return healedSegments(ctx, fields, owners);
    case "ShieldLost": {
      const key = targetKey(fields.target);
      const target = describeTarget(
        ctx,
        fields.target,
        fields.target_card,
        key ? owners.get(key) : undefined,
      );
      // A shield that publishes the absorbed amount reports it; one written
      // before that field existed keeps the old "未受到伤害" clause byte for
      // byte, because the desktop QA scripts assert that substring.
      const amount = asNumber(fields.amount);
      const blocked: Segment[] | undefined =
        amount !== undefined && amount > 0
          ? [
              { text: "，挡下 ", tone: "muted" },
              { text: `${amount} 点伤害`, tone: "damage" },
            ]
          : undefined;
      const segments: Segment[] = [];
      if (target) segments.push(...target, { text: " " });
      segments.push(
        { text: "圣盾被击破", tone: "keyword", badge: true },
        ...(blocked ?? [{ text: "，未受到伤害", tone: "muted" as Tone }]),
      );
      return {
        segments,
        kind: "action",
        role: "line",
        shieldKey: key,
        shieldJoin: [
          { text: "，圣盾被击破", tone: "keyword" },
          ...(blocked ?? [{ text: "，未受到伤害", tone: "keyword" as Tone }]),
        ],
      };
    }
    case "Died": {
      const side = sideText(ctx, asPlayer(fields.owner));
      const name2 = cardName(ctx, fields.card);
      const segments: Segment[] = [];
      if (side) segments.push({ text: `${side} `, tone: "who" });
      segments.push(
        name2
          ? { text: name2, tone: "card" }
          : { text: "一个随从", tone: "muted" },
      );
      segments.push({ text: " 被消灭", tone: "death" });
      return { segments, kind: "death", role: "line" };
    }
    case "Summoned": {
      const who = whoText(ctx, asPlayer(fields.owner));
      const name2 = cardName(ctx, fields.card);
      const attack = asNumber(fields.attack);
      const health = asNumber(fields.health);
      const segments: Segment[] = [];
      if (who) segments.push({ text: `${who}召唤了`, tone: "who" });
      else segments.push({ text: "召唤了" });
      segments.push({ text: " " });
      segments.push(
        name2
          ? { text: name2, tone: "card" }
          : { text: "一个随从", tone: "muted" },
      );
      if (attack !== undefined && health !== undefined)
        segments.push({ text: ` ${attack}/${health}`, tone: "muted" });
      return { segments, kind: "action", role: "line" };
    }
    case "TauntGained":
      return namedGainedSegments(ctx, fields, owners, "嘲讽", "keyword", true);
    case "ChargeGained":
      return namedGainedSegments(ctx, fields, owners, "冲锋", "keyword", true);
    case "AttackGained": {
      const amount = asNumber(fields.amount);
      const hero = heroOf(fields.target);
      if (hero) {
        const segments: Segment[] = [
          { text: `${sideText(ctx, hero)}英雄获得了`, tone: "who" },
          {
            text: ` +${amount ?? 0} 攻击力`,
            tone: "buff",
          },
        ];
        return { segments, kind: "action", role: "line" };
      }
      return namedGainedSegments(
        ctx,
        fields,
        owners,
        amount === undefined ? " +攻击力" : ` +${amount} 攻击力`,
        "buff",
        false,
      );
    }
    case "Silenced":
      return affectedSegments(
        ctx,
        fields,
        owners,
        "随从",
        "沉默",
        "silence",
        true,
      );
    case "Frozen":
      return affectedSegments(
        ctx,
        fields,
        owners,
        "角色",
        "冻结",
        "freeze",
        true,
      );
    case "Thawed":
      return affectedSegments(
        ctx,
        fields,
        owners,
        "角色",
        "解除冻结",
        "freeze",
        false,
      );
    case "Revealed":
      return affectedSegments(
        ctx,
        fields,
        owners,
        "随从",
        "解除潜行",
        "keyword",
        false,
      );
    case "ArmorGained": {
      const who = whoText(ctx, asPlayer(fields.player));
      const amount = asNumber(fields.amount);
      const segments: Segment[] = [];
      if (who) segments.push({ text: who, tone: "who" });
      segments.push({ text: "获得 " });
      segments.push({ text: `${amount ?? 0} 点护甲`, tone: "armor" });
      return { segments, kind: "action", role: "line" };
    }
    case "Discarded": {
      const who = whoText(ctx, asPlayer(fields.player));
      const segments: Segment[] = [
        { text: who ? `${who}弃掉了 ` : "弃掉了 ", tone: "who" },
      ];
      segments.push({
        text: cardName(ctx, fields.card) ?? "一张牌",
        tone: "card",
      });
      pushCounts(segments, fields);
      return { segments, kind: "action", role: "line" };
    }
    case "HeroReplaced": {
      const who = whoText(ctx, asPlayer(fields.player));
      const segments: Segment[] = [
        { text: `${who ?? "玩家"}的英雄替换为 `, tone: "who" },
        { text: cardName(ctx, fields.hero) ?? "新英雄", tone: "card" },
      ];
      const health = asNumber(fields.health);
      const max = asNumber(fields.max_health);
      if (health !== undefined && max !== undefined)
        segments.push({ text: `（生命 ${health}/${max}）`, tone: "life" });
      const power = cardName(ctx, fields.hero_power);
      if (power)
        segments.push({ text: "，英雄技能：" }, { text: power, tone: "card" });
      return { segments, kind: "action", role: "line" };
    }
    case "HeroDestroyed": {
      const side = sideText(ctx, asPlayer(fields.player));
      return {
        segments: [
          { text: `${side ?? ""}英雄 `, tone: "who" },
          { text: cardName(ctx, fields.hero) ?? "英雄", tone: "card" },
          { text: " 被消灭", tone: "death" },
        ],
        kind: "death",
        role: "line",
      };
    }
    case "Drawn": {
      const who = whoText(ctx, asPlayer(fields.player));
      const name2 = cardName(ctx, fields.card);
      const segments: Segment[] = [];
      segments.push({
        text: who ? `${who}抽了一张牌` : "抽了一张牌",
        tone: "who",
      });
      if (name2) segments.push({ text: "：" }, { text: name2, tone: "card" });
      pushCounts(segments, fields);
      return { segments, kind: "action", role: "line" };
    }
    case "Burned": {
      const who = whoText(ctx, asPlayer(fields.player));
      const name2 = cardName(ctx, fields.card);
      const segments: Segment[] = [
        { text: who ? `${who}的手牌已满，` : "手牌已满，" },
      ];
      segments.push(
        name2
          ? { text: name2, tone: "card" }
          : { text: "一张牌", tone: "muted" },
      );
      segments.push({ text: "被弃置", tone: "burn" });
      pushCounts(segments, fields);
      return { segments, kind: "action", role: "line" };
    }
    case "Created": {
      const who = whoText(ctx, asPlayer(fields.player));
      const name2 = cardName(ctx, fields.card);
      const segments: Segment[] = [
        { text: who ? `${who}获得了一张牌` : "获得了一张牌", tone: "who" },
      ];
      if (name2) segments.push({ text: "：" }, { text: name2, tone: "card" });
      return { segments, kind: "action", role: "line" };
    }
    case "CopiedSpell": {
      const who = whoText(ctx, asPlayer(fields.player));
      const name2 = cardName(ctx, fields.card) ?? "一张牌";
      return {
        segments: [
          { text: who ? `${who}获得一张【` : "获得一张【", tone: "who" },
          { text: name2, tone: "card" },
          { text: "】的复制（游学者周卓）" },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "CreationFailed": {
      const who = whoText(ctx, asPlayer(fields.player));
      return {
        segments: [
          {
            text: who
              ? `${who}的手牌已满，无法获得生成牌`
              : "手牌已满，无法获得生成牌",
            tone: "who",
          },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "SecretPlayed": {
      const who = whoText(ctx, asPlayer(fields.player));
      const name2 = cardName(ctx, fields.card);
      const segments: Segment[] = [
        {
          text: who ? `${who}设置了一个奥秘` : "设置了一个奥秘",
          tone: "secret",
        },
      ];
      if (name2) segments.push({ text: "：" }, { text: name2, tone: "card" });
      return { segments, kind: "action", role: "line" };
    }
    case "SecretDestroyed": {
      const who = whoText(ctx, asPlayer(fields.player));
      const name2 = cardName(ctx, fields.card) ?? "一个奥秘";
      return {
        segments: [
          {
            text: who ? `${who}的奥秘被摧毁：` : "奥秘被摧毁：",
            tone: "secret",
          },
          { text: name2, tone: "card" },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "SecretRevealed": {
      const who = whoText(ctx, asPlayer(fields.player));
      const name2 = cardName(ctx, fields.card) ?? "一个奥秘";
      return {
        segments: [
          { text: who ? `${who}的奥秘触发：` : "奥秘触发：", tone: "secret" },
          { text: name2, tone: "card" },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "WeaponEquipped": {
      const who = whoText(ctx, asPlayer(fields.player));
      const name2 = cardName(ctx, fields.card) ?? "一把武器";
      return {
        segments: [
          { text: who ? `${who}装备了 ` : "装备了 ", tone: "who" },
          { text: name2, tone: "card" },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "WeaponUpgraded": {
      const who = whoText(ctx, asPlayer(fields.player));
      return {
        segments: [
          {
            text: who ? `${who}的武器获得了+1/+1` : "武器获得了+1/+1",
            tone: "buff",
          },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "WeaponBroken": {
      const who = whoText(ctx, asPlayer(fields.player));
      return {
        segments: [
          { text: who ? `${who}的武器被摧毁` : "武器被摧毁", tone: "death" },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "Returned": {
      const who = whoText(ctx, asPlayer(fields.owner));
      const name2 = cardName(ctx, fields.card) ?? "一张牌";
      return {
        segments: [
          { text: name2, tone: "card" },
          { text: `回到${who ?? "其拥有者"}的手牌`, tone: "who" },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "Transformed": {
      const side = sideText(ctx, asPlayer(fields.owner));
      const from = cardName(ctx, fields.from);
      const to = cardName(ctx, fields.to) ?? "另一张牌";
      const spaced = Boolean(side && from);
      const segments: Segment[] = [];
      if (spaced) segments.push({ text: `${side} `, tone: "who" });
      else segments.push({ text: "一个随从", tone: "muted" });
      if (from) segments.push({ text: from, tone: "card" });
      segments.push({ text: spaced ? " 变形为 " : "变形为 " });
      segments.push({ text: to, tone: "card" });
      return { segments, kind: "action", role: "line" };
    }
    case "ControlChanged": {
      const name2 = cardName(ctx, fields.card) ?? "随从";
      const to = whoText(ctx, asPlayer(fields.to)) ?? "对手";
      return {
        segments: [
          { text: name2, tone: "card" },
          { text: `的控制权转移给${to}`, tone: "who" },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "HeroHealthSet": {
      const who = whoText(ctx, asPlayer(fields.player));
      const health = asNumber(fields.health);
      return {
        segments: [
          {
            text: `${who ? `${who}的` : ""}剩余生命值成为 ${health ?? 0}`,
            tone: "life",
          },
        ],
        kind: "action",
        role: "line",
      };
    }
    case "MulliganDone": {
      const who = whoText(ctx, asPlayer(fields.player));
      return {
        segments: [{ text: who ? `${who}完成换牌` : "完成换牌", tone: "who" }],
        kind: "action",
        role: "line",
      };
    }
    case "Finished": {
      const segments: Segment[] = [{ text: "对局结束" }];
      const outcome = fields.outcome;
      if (isFields(outcome)) {
        const winner = asPlayer(outcome.Winner);
        if (winner)
          segments.push({
            text: ` · ${whoText(ctx, winner)}获胜`,
            tone: "turn",
          });
      } else if (outcome === "Draw") {
        segments.push({ text: " · 平局", tone: "turn" });
      }
      return { segments, kind: "action", role: "line" };
    }
    default:
      return undefined;
  }
}

export function readEvent(
  event: PlayerEvent,
): { name: string; fields: Fields } | undefined {
  if (!isFields(event)) return undefined;
  const entry = Object.entries(event)[0];
  if (!entry) return undefined;
  const [name, value] = entry;
  return { name, fields: isFields(value) ? value : {} };
}

/**
 * Renders one event batch into grouped lines.
 *
 * Grouping rules (docs/NEXT_BATTLE_LOG.md §5): `TurnStarted` is a title line,
 * `Attacked`/`Played`/`HeroPower` open a group whose following events become
 * indented details, and a `ShieldLost` joins the damage line of the same
 * target inside the batch instead of becoming a line of its own (there it
 * reports the amount it absorbed, when the event published one).
 *
 * Missing contract fields degrade to a shorter sentence: the source is never
 * invented and a number is never guessed.
 */
export function renderBatch(
  batch: EventBatch,
  cards: Map<string, CardDef>,
  viewer: PlayerId = "One",
): LogGroup[] {
  const ctx: Ctx = { cards, viewer };
  const groups: LogGroup[] = [];
  const owners = new Map<TargetKey, PlayerId>();
  let open:
    | {
        key: string;
        mode: "attack" | "source";
        attackRows: number;
        lines: OpenLine[];
      }
    | undefined;

  const flush = () => {
    if (open && open.lines.length > 0) {
      groups.push({
        key: open.key,
        lines: open.lines.map((line) => ({
          segments: line.segments,
          kind: line.kind,
        })),
      });
    }
    open = undefined;
  };

  batch.events.forEach((event, index) => {
    const parsed = readEvent(event);
    if (!parsed) return;
    // Only the two rows of the combat exchange use the short "X 受到 N" form;
    // anything the attack triggers afterwards keeps the plain damage wording.
    const mode: DetailMode =
      open === undefined
        ? "none"
        : open.mode === "attack" && open.attackRows < 2
          ? "attack"
          : "detail";
    const rendered = renderEvent(parsed.name, parsed.fields, ctx, owners, mode);
    if (!rendered || rendered.segments.length === 0) return;
    const key = `${batch.sequence}:${index}`;
    const line: OpenLine = {
      segments: rendered.segments,
      kind: rendered.kind,
      damageKey: rendered.damageKey,
    };
    if (rendered.role === "turn") {
      flush();
      groups.push({
        key,
        lines: [{ segments: line.segments, kind: line.kind }],
      });
      return;
    }
    if (rendered.role === "open" || OPEN_ROLES.has(parsed.name)) {
      flush();
      open = {
        key,
        mode: parsed.name === "Attacked" ? "attack" : "source",
        attackRows: 0,
        lines: [line],
      };
      return;
    }
    if (open) {
      if (rendered.shieldKey) {
        const previous = [...open.lines]
          .reverse()
          .find((entry) => entry.damageKey === rendered.shieldKey);
        if (previous && rendered.shieldJoin) {
          previous.segments.push(...rendered.shieldJoin);
          return;
        }
      }
      if (mode === "attack" && rendered.damageKey !== undefined)
        open.attackRows += 1;
      open.lines.push({ ...line, kind: "detail" });
      return;
    }
    flush();
    groups.push({ key, lines: [{ segments: line.segments, kind: line.kind }] });
  });
  flush();
  return groups;
}

/** Renders a whole log; `key` of each group stays unique across batches. */
export function renderLog(
  batches: EventBatch[],
  cards: Map<string, CardDef>,
  viewer: PlayerId = "One",
): LogGroup[] {
  return batches.flatMap((batch) => renderBatch(batch, cards, viewer));
}

/**
 * Renders one replay frame. A frame publishes the events of the single step the
 * cursor sits on, so they form one batch and reuse the live renderer unchanged.
 */
export function renderEvents(
  events: PlayerEvent[],
  cards: Map<string, CardDef>,
  viewer: PlayerId = "One",
): LogGroup[] {
  return renderBatch(
    { sequence: "replay", actor: viewer, events },
    cards,
    viewer,
  );
}

/** Owner carried by a `LogSource`; every variant publishes one. */
function sourceOwner(source: unknown): PlayerId | undefined {
  if (!isFields(source)) return undefined;
  const body = Object.values(source)[0];
  return isFields(body) ? asPlayer(body.owner) : undefined;
}

/**
 * Damage arithmetic for the turn in progress, computed from the event log only.
 *
 * `dealt` sums damage whose `Damaged.source` belongs to the viewer and `taken`
 * sums damage whose target belongs to the viewer. Both sides are read from the
 * events themselves; the current snapshot must never stand in for them, or a
 * later turn would be shown under the numbers of an earlier one.
 *
 * `target_owner` makes the target side exact: it names the controller of the
 * damaged body at the moment of the hit, so damage dealt to a minion that never
 * attacked is counted too. Only events written before that field existed can
 * stay unattributed, and for those the `Attacked` pair is the fallback (the
 * attacker carries `player`, and an attack never targets a friendly minion).
 * With neither source of ownership the damage is left out rather than guessed.
 */
export interface TurnTally {
  /** Turn of the last `TurnStarted`; absent before the first one. */
  turn?: number;
  dealt: number;
  taken: number;
}

/** Tallies the current turn, resetting at every `TurnStarted`. */
export function turnTally(
  batches: EventBatch[],
  viewer: PlayerId = "One",
): TurnTally {
  const tally: TurnTally = { dealt: 0, taken: 0 };
  const owners = new Map<TargetKey, PlayerId>();
  for (const batch of batches) {
    for (const event of batch.events) {
      const parsed = readEvent(event);
      if (!parsed) continue;
      const { name, fields } = parsed;
      if (name === "TurnStarted") {
        tally.turn = asNumber(fields.turn) ?? tally.turn;
        tally.dealt = 0;
        tally.taken = 0;
        owners.clear();
        continue;
      }
      if (name === "Attacked") {
        const player = asPlayer(fields.player);
        const attacker = targetKey(fields.attacker);
        if (player && attacker) owners.set(attacker, player);
        const defender = targetKey(fields.defender);
        if (player && defender && !defender.startsWith("hero:"))
          owners.set(defender, otherPlayer(player));
        continue;
      }
      if (name !== "Damaged") continue;
      const amount = asNumber(fields.amount);
      if (amount === undefined || amount <= 0) continue;
      const dealtBy = sourceOwner(fields.source);
      const key = targetKey(fields.target);
      // target_owner is authoritative; the hero target and the Attacked map are
      // the fallback for events written before that field existed.
      const belongsTo =
        asPlayer(fields.target_owner) ??
        heroOf(fields.target) ??
        (key ? owners.get(key) : undefined);
      if (dealtBy === viewer) tally.dealt += amount;
      if (belongsTo === viewer) tally.taken += amount;
    }
  }
  return tally;
}

/** Plain text of one line, used by tests and by callers that need a string. */
export function lineText(line: LogLine): string {
  return line.segments.map((segment) => segment.text).join("");
}

/** Plain text of a group, one line per entry. */
export function groupText(group: LogGroup): string {
  return group.lines.map(lineText).join("\n");
}
