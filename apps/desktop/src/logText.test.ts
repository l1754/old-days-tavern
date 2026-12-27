import { describe, expect, it } from "vitest";
import {
  groupText,
  lineText,
  renderBatch,
  renderEvents,
  renderLog,
  turnTally,
} from "./logText";
import type { CardDef, EventBatch, PlayerEvent, PlayerId } from "./types";

const card = (id: string, name: string): [string, CardDef] => [
  id,
  { id, name } as unknown as CardDef,
];

const cards = new Map<string, CardDef>([
  card("CS2_029", "火球术"),
  card("CS2_022", "变形术"),
  card("CS2_025", "奥术飞弹"),
  card("CS2_173", "石牙野猪"),
  card("EX1_066", "冰风雪人"),
  card("EX1_023", "银色侍从"),
  card("FP1_002t", "鬼灵蜘蛛"),
  card("CS2_022t", "绵羊"),
  card("EX1_016", "希尔瓦娜斯·风行者"),
  card("EX1_409", "升级！"),
  card("EX1_245", "大地震击"),
  card("GVG_076", "机械绵羊"),
  card("CS2_106", "炽炎战斧"),
  card("EX1_298", "炎魔之王拉格纳罗斯"),
]);

const batch = (...events: PlayerEvent[]): EventBatch => ({
  sequence: "7",
  actor: "One",
  events,
});

const render = (events: PlayerEvent[], viewer: PlayerId = "One") =>
  renderBatch(batch(...events), cards, viewer);

const text = (events: PlayerEvent[], viewer: PlayerId = "One") =>
  render(events, viewer).map(groupText).join("\n");

const kinds = (events: PlayerEvent[]) =>
  render(events).flatMap((group) => group.lines.map((line) => line.kind));

describe("log rendering: damage", () => {
  it("names the spell source, the target and the life change", () => {
    const groups = render([
      {
        Damaged: {
          target: { Hero: "Two" },
          amount: 6,
          source: { Card: { owner: "One", card: "CS2_029" } },
          life_before: 30,
          life_after: 24,
        },
      },
    ]);
    expect(groups).toHaveLength(1);
    expect(groups[0].lines).toHaveLength(1);
    expect(lineText(groups[0].lines[0])).toBe(
      "你的 火球术 对 对手的英雄 造成 6 点伤害（30 → 24）",
    );
    const tones = groups[0].lines[0].segments.map((segment) => segment.tone);
    expect(tones).toContain("damage");
    expect(tones).toContain("life");
    expect(tones).toContain("card");
  });

  it("names a minion target from target_card and keeps the damage substring", () => {
    const line = text([
      {
        Damaged: {
          target: { Minion: 7 },
          amount: 2,
          target_card: "EX1_066",
          source: { Card: { owner: "Two", card: "CS2_025" } },
          life_before: 5,
          life_after: 3,
        },
      },
    ]);
    expect(line).toBe("对手的 奥术飞弹 对 冰风雪人 造成 2 点伤害（5 → 3）");
    expect(line).toContain("造成 2 点伤害");
    expect(line).toContain("冰风雪人");
  });

  it("degrades to a source-free sentence instead of inventing a source", () => {
    const line = text([{ Damaged: { target: { Hero: "Two" }, amount: 2 } }]);
    expect(line).toBe("一次效果 对 对手的英雄 造成 2 点伤害");
    expect(line).not.toContain("undefined");
  });

  it("never guesses numbers that the event did not publish", () => {
    const line = text([{ Damaged: { target: { Hero: "One" } } }]);
    expect(line).toBe("一次效果 对 你的英雄 造成伤害");
    expect(line).not.toMatch(/\d/);
  });

  it("shows armour absorption next to the damage", () => {
    const line = text([
      {
        Damaged: {
          target: { Hero: "Two" },
          amount: 5,
          armor_absorbed: 3,
          source: { Card: { owner: "One", card: "CS2_029" } },
          life_before: 30,
          life_after: 28,
        },
      },
    ]);
    expect(line).toBe(
      "你的 火球术 对 对手的英雄 造成 5 点伤害（30 → 28），护甲吸收 3",
    );
    expect(
      render([
        {
          Damaged: {
            target: { Hero: "Two" },
            amount: 5,
            armor_absorbed: 3,
          },
        },
      ])[0].lines[0].segments.some((segment) => segment.tone === "armor"),
    ).toBe(true);
  });

  it("reads the same batch from the other player's point of view", () => {
    const line = text(
      [
        {
          Damaged: {
            target: { Hero: "Two" },
            amount: 4,
            source: { Card: { owner: "One", card: "CS2_029" } },
          },
        },
      ],
      "Two",
    );
    expect(line).toBe("对手的 火球术 对 你的英雄 造成 4 点伤害");
  });
});

describe("log rendering: healing", () => {
  it("names the hero power source and the healed target", () => {
    const line = text([
      {
        Healed: {
          target: { Minion: 3 },
          amount: 5,
          target_card: "EX1_066",
          source: { HeroPower: { owner: "One" } },
          life_before: 2,
          life_after: 7,
        },
      },
    ]);
    expect(line).toBe("你的英雄技能 为 冰风雪人 恢复 5 点生命（2 → 7）");
  });

  it("keeps the old healing substring when no source is published", () => {
    const line = text([{ Healed: { target: { Hero: "One" }, amount: 3 } }]);
    expect(line).toBe("你的英雄 恢复 3 点生命");
    expect(line).toContain("恢复 3 点生命");
  });
});

describe("log rendering: attack grouping", () => {
  it("opens a group header and turns both damage events into details", () => {
    const groups = render([
      {
        Attacked: {
          player: "One",
          attacker: { Minion: 4 },
          defender: { Minion: 9 },
          attacker_card: "CS2_173",
          defender_card: "EX1_066",
        },
      },
      { Damaged: { target: { Minion: 9 }, amount: 1, target_card: "EX1_066" } },
      { Damaged: { target: { Minion: 4 }, amount: 2, target_card: "CS2_173" } },
    ]);
    expect(groups).toHaveLength(1);
    expect(groups[0].lines.map(lineText)).toEqual([
      "你的 石牙野猪 攻击 对手的 冰风雪人",
      "对手的 冰风雪人 受到 1 点伤害",
      "你的 石牙野猪 受到 2 点伤害",
    ]);
    expect(groups[0].lines.map((line) => line.kind)).toEqual([
      "action",
      "detail",
      "detail",
    ]);
  });

  it("falls back to the old attack sentence when the event has no targets", () => {
    expect(text([{ Attacked: { player: "Two" } }])).toBe("对手发起攻击");
  });

  it("keeps the 造成 N 点伤害 wording for spell and AOE groups", () => {
    const groups = render([
      { Played: { player: "One", card: "CS2_025" } },
      { Damaged: { target: { Minion: 9 }, amount: 2, target_card: "EX1_066" } },
      { Damaged: { target: { Minion: 4 }, amount: 2, target_card: "CS2_173" } },
    ]);
    expect(groups[0].lines[0].kind).toBe("action");
    const details = groups[0].lines.slice(1).map(lineText);
    expect(details).toEqual([
      "对 冰风雪人 造成 2 点伤害",
      "对 石牙野猪 造成 2 点伤害",
    ]);
    expect(details.every((detail) => detail.includes("造成 2 点伤害"))).toBe(
      true,
    );
  });

  it("keeps 造成 N 点伤害 for damage that an attack triggers", () => {
    const groups = render([
      {
        Attacked: {
          player: "One",
          attacker: { Minion: 4 },
          defender: { Minion: 9 },
          attacker_card: "CS2_173",
          defender_card: "EX1_066",
        },
      },
      { Damaged: { target: { Minion: 9 }, amount: 1, target_card: "EX1_066" } },
      { Damaged: { target: { Minion: 4 }, amount: 2, target_card: "CS2_173" } },
      { Died: { owner: "One", card: "CS2_173" } },
      { Damaged: { target: { Hero: "Two" }, amount: 2 } },
      { Damaged: { target: { Hero: "One" }, amount: 2 } },
    ]);
    const details = groups[0].lines.slice(1).map(lineText);
    expect(details).toHaveLength(5);
    expect(details[0]).toBe("对手的 冰风雪人 受到 1 点伤害");
    expect(details[1]).toBe("你的 石牙野猪 受到 2 点伤害");
    expect(details[2]).toBe("你的 石牙野猪 被消灭");
    expect(details[3]).toBe("对 对手的英雄 造成 2 点伤害");
    expect(details[4]).toBe("对 你的英雄 造成 2 点伤害");
    expect(details.join(" ")).toContain("造成 2 点伤害");
  });
});

describe("log rendering: shield and keywords", () => {
  it("folds a shield loss into the damage line of the same target", () => {
    const groups = render([
      { Played: { player: "Two", card: "CS2_025" } },
      {
        Damaged: {
          target: { Minion: 3 },
          amount: 1,
          target_card: "CS2_173",
          life_before: 2,
          life_after: 1,
        },
      },
      { ShieldLost: { target: { Minion: 3 }, target_card: "CS2_173" } },
    ]);
    expect(groups[0].lines).toHaveLength(2);
    expect(lineText(groups[0].lines[0])).toBe("对手打出 奥术飞弹");
    const detail = lineText(groups[0].lines[1]);
    expect(detail).toBe(
      "对 石牙野猪 造成 1 点伤害（2 → 1），圣盾被击破，未受到伤害",
    );
    expect(detail).toContain("圣盾被击破，未受到伤害");
  });

  it("keeps the old shield substring when the shield loss has no damage line", () => {
    const groups = render([
      {
        Attacked: {
          player: "One",
          attacker: { Minion: 4 },
          defender: { Minion: 9 },
          attacker_card: "CS2_173",
          defender_card: "EX1_023",
        },
      },
      { ShieldLost: { target: { Minion: 9 }, target_card: "EX1_023" } },
    ]);
    expect(groups[0].lines.map((line) => line.kind)).toEqual([
      "action",
      "detail",
    ]);
    expect(lineText(groups[0].lines[1])).toBe(
      "对手的 银色侍从 圣盾被击破，未受到伤害",
    );
  });

  it("reports the blocked amount when the shield loss publishes one", () => {
    // Joined into the damage line of the same target: only the trailing
    // clause changes, and it still carries the "圣盾被击破" substring that the
    // desktop QA scripts assert.
    const groups = render([
      { Played: { player: "Two", card: "CS2_025" } },
      {
        Damaged: {
          target: { Minion: 3 },
          amount: 1,
          target_card: "CS2_173",
          life_before: 2,
          life_after: 1,
        },
      },
      {
        ShieldLost: {
          target: { Minion: 3 },
          target_card: "CS2_173",
          amount: 4,
        },
      },
    ]);
    const joined = lineText(groups[0].lines[1]);
    expect(joined).toBe(
      "对 石牙野猪 造成 1 点伤害（2 → 1），圣盾被击破，挡下 4 点伤害",
    );
    expect(joined).toContain("圣盾被击破");
    // A lone line reports the same amount.
    expect(
      text([
        {
          ShieldLost: {
            target: { Minion: 9 },
            target_card: "EX1_023",
            amount: 3,
          },
        },
      ]),
    ).toBe("银色侍从 圣盾被击破，挡下 3 点伤害");
    // Without the field the wording stays byte for byte what it was.
    expect(
      text([{ ShieldLost: { target: { Minion: 9 }, target_card: "EX1_023" } }]),
    ).toBe("银色侍从 圣盾被击破，未受到伤害");
  });

  it("renders a lone shield loss as a single line", () => {
    expect(text([{ ShieldLost: { target: { Minion: 9 } } }])).toBe(
      "圣盾被击破，未受到伤害",
    );
    expect(text([{ ShieldLost: {} }])).toContain("圣盾被击破");
  });

  it("freezes and silences a named minion with a badge", () => {
    const frozen = text([
      { Frozen: { target: { Minion: 5 }, target_card: "EX1_066" } },
    ]);
    expect(frozen).toBe("冰风雪人 被冻结");
    const frozenSegments = render([
      { Frozen: { target: { Minion: 5 }, target_card: "EX1_066" } },
    ])[0].lines[0].segments;
    expect(frozenSegments.some((segment) => segment.tone === "freeze")).toBe(
      true,
    );
    expect(frozenSegments.some((segment) => segment.badge)).toBe(true);
    expect(text([{ Frozen: { target: { Minion: 5 } } }])).toBe("角色被冻结");
    expect(
      text([{ Silenced: { target: { Minion: 5 }, target_card: "EX1_066" } }]),
    ).toBe("冰风雪人 被沉默");
    expect(text([{ Silenced: { target: { Minion: 5 } } }])).toBe("随从被沉默");
  });

  it("names the taunting minion exactly like charge and attack gain", () => {
    const groups = render([
      { TauntGained: { target: { Minion: 5 }, target_card: "EX1_066" } },
    ]);
    const line = lineText(groups[0].lines[0]);
    expect(line).toBe("冰风雪人 获得了嘲讽");
    expect(line).toContain("冰风雪人");
    expect(line).toContain("嘲讽");
    expect(line).not.toContain("一个随从获得了");
    const segments = groups[0].lines[0].segments;
    expect(segments.some((segment) => segment.tone === "keyword")).toBe(true);
    expect(segments.some((segment) => segment.badge)).toBe(true);
    // Without a card id there is still no invented name.
    expect(text([{ TauntGained: { target: { Minion: 5 } } }])).toBe(
      "一个随从获得了嘲讽",
    );
    expect(
      text([
        { ChargeGained: { target: { Minion: 5 }, target_card: "EX1_066" } },
      ]),
    ).toBe("冰风雪人 获得了冲锋");
  });

  it("keeps the hero attack-gain wording that the UI tests assert", () => {
    expect(
      text([{ AttackGained: { target: { Hero: "One" }, amount: 4 } }]),
    ).toBe("你的英雄获得了 +4 攻击力");
    expect(
      text([
        {
          AttackGained: {
            target: { Minion: 5 },
            amount: 2,
            target_card: "EX1_066",
          },
        },
      ]),
    ).toBe("冰风雪人 获得了 +2 攻击力");
  });
});

describe("log rendering: cards, draws and secrets", () => {
  it("does not leak the opponent's drawn card when the event hides it", () => {
    const line = text([
      { Drawn: { player: "Two", card: null, hand_after: 3, deck_after: 20 } },
    ]);
    expect(line).toBe("对手抽了一张牌（手牌 3 张，牌库还剩 20 张）");
    expect(line).not.toContain("null");
    expect(line).not.toContain("undefined");
    expect(text([{ Drawn: { player: "One", card: "CS2_029" } }])).toBe(
      "你抽了一张牌：火球术",
    );
  });

  it("renders a burn with the burned card and the hand after it", () => {
    const line = text([
      { Burned: { player: "One", card: "CS2_173", hand_after: 10 } },
    ]);
    expect(line).toBe("你的手牌已满，石牙野猪被弃置（手牌 10 张）");
    expect(
      render([
        { Burned: { player: "One", card: "CS2_173" } },
      ])[0].lines[0].segments.some((segment) => segment.tone === "burn"),
    ).toBe(true);
  });

  it("distinguishes secret destruction from activation", () => {
    expect(
      text([{ SecretDestroyed: { player: "Two", card: "CS2_025" } }]),
    ).toBe("对手的奥秘被摧毁：奥术飞弹");
  });

  it("never names an unrevealed enemy secret", () => {
    const line = text([{ SecretPlayed: { player: "Two", card: null } }]);
    expect(line).toBe("对手设置了一个奥秘");
    expect(text([{ SecretRevealed: { player: "Two", card: "CS2_025" } }])).toBe(
      "对手的奥秘触发：奥术飞弹",
    );
  });

  it("keeps the control-change, transform and weapon-death substrings", () => {
    expect(
      text([{ ControlChanged: { card: "EX1_016", from: "Two", to: "One" } }]),
    ).toContain("的控制权转移给");
    expect(
      text([
        { Transformed: { owner: "Two", from: "CS2_173", to: "CS2_022t" } },
      ]),
    ).toBe("对手的 石牙野猪 变形为 绵羊");
    expect(text([{ Transformed: { owner: "Two", to: "CS2_022t" } }])).toBe(
      "一个随从变形为 绵羊",
    );
    expect(text([{ WeaponBroken: { player: "One" } }])).toBe("你的武器被摧毁");
    expect(text([{ WeaponBroken: { player: "One" } }])).toContain(
      "的武器被摧毁",
    );
  });

  it("keeps the armour, hero-health and weapon-upgrade sentences", () => {
    expect(text([{ ArmorGained: { player: "Two", amount: 8 } }])).toBe(
      "对手获得 8 点护甲",
    );
    expect(text([{ HeroHealthSet: { player: "One", health: 15 } }])).toBe(
      "你的剩余生命值成为 15",
    );
    expect(text([{ HeroHealthSet: { player: "One", health: 15 } }])).toContain(
      "剩余生命值成为 15",
    );
    expect(text([{ WeaponUpgraded: { player: "One" } }])).toBe(
      "你的武器获得了+1/+1",
    );
  });
});

describe("log rendering: grouping and structure", () => {
  it("turns a summon into a detail line with the summon substring and stats", () => {
    const groups = render([
      { Played: { player: "One", card: "EX1_409" } },
      { Summoned: { owner: "One", card: "FP1_002t", attack: 1, health: 1 } },
    ]);
    expect(groups).toHaveLength(1);
    expect(groups[0].lines.map(lineText)).toEqual([
      "你打出 升级！",
      "你召唤了 鬼灵蜘蛛 1/1",
    ]);
    expect(lineText(groups[0].lines[1])).toContain("召唤了 鬼灵蜘蛛");
    expect(groups[0].lines[1].kind).toBe("detail");
    expect(text([{ Summoned: { owner: "Two", card: "FP1_002t" } }])).toBe(
      "对手召唤了 鬼灵蜘蛛",
    );
  });

  it("makes the turn start its own title line and closes the open group", () => {
    const groups = render([
      { Played: { player: "One", card: "EX1_409" } },
      { Damaged: { target: { Hero: "Two" }, amount: 2 } },
      { TurnStarted: { player: "Two", turn: 3 } },
    ]);
    expect(groups).toHaveLength(2);
    expect(groupText(groups[0])).toBe(
      "你打出 升级！\n对 对手的英雄 造成 2 点伤害",
    );
    expect(lineText(groups[1].lines[0])).toBe("第 3 回合 · 对手的回合");
    expect(kinds([{ TurnStarted: { player: "One", turn: 1 } }])).toEqual([
      "turn",
    ]);
  });

  it("renders the end of the game with the winning side", () => {
    expect(text([{ Finished: { outcome: { Winner: "Two" } } }])).toBe(
      "对局结束 · 对手获胜",
    );
    expect(text([{ Finished: { outcome: "Draw" } }])).toBe("对局结束 · 平局");
    expect(text([{ Finished: {} }])).toBe("对局结束");
  });

  it("groups a hero power with its damage detail", () => {
    const groups = render([
      { HeroPower: { player: "One" } },
      {
        Damaged: {
          target: { Hero: "Two" },
          amount: 1,
          life_before: 30,
          life_after: 29,
        },
      },
    ]);
    expect(groups[0].lines.map(lineText)).toEqual([
      "你使用英雄技能",
      "对 对手的英雄 造成 1 点伤害（30 → 29）",
    ]);
    expect(groups[0].lines[1].kind).toBe("detail");
  });

  it("survives malformed and unknown events without crashing or leaking text", () => {
    const groups = renderLog(
      [
        batch("Unused"),
        batch(undefined as unknown as PlayerEvent),
        batch({}),
        batch({ Damaged: null }),
        batch({ Damaged: {} }),
        batch({ UnknownEvent: { player: "One" } }),
        batch({ Damaged: { target: { Minion: "x" }, amount: "3" } }),
      ],
      cards,
    );
    const rendered = groups.map(groupText).join("\n");
    expect(rendered).not.toContain("undefined");
    expect(rendered).not.toContain("null");
    expect(rendered).not.toContain("[object");
  });

  it("keeps every line free of the literal undefined for a long mixed log", () => {
    const rendered = text([
      { TurnStarted: { player: "One", turn: 1 } },
      { MulliganDone: { player: "One", count: 3 } },
      { Played: { player: "One", card: "CS2_029" } },
      {
        Damaged: {
          target: { Minion: 2 },
          amount: 6,
          target_card: "EX1_066",
          source: { Card: { owner: "One", card: "CS2_029" } },
          life_before: 5,
          life_after: 0,
        },
      },
      { Died: { owner: "Two", card: "EX1_066" } },
      { Summoned: { owner: "Two", card: "FP1_002t", attack: 1, health: 1 } },
      { Returned: { owner: "Two", card: "CS2_173" } },
      { Created: { player: "One", card: null } },
      { CreationFailed: { player: "One" } },
      { CopiedSpell: { player: "One", card: "CS2_029" } },
      { WeaponEquipped: { player: "One", card: "CS2_106" } },
      { Revealed: { target: { Minion: 2 } } },
      { Thawed: { target: { Minion: 2 } } },
      { Finished: { outcome: { Winner: "One" } } },
    ]);
    expect(rendered).not.toContain("undefined");
    expect(rendered).toContain(
      "你的 火球术 对 冰风雪人 造成 6 点伤害（5 → 0）",
    );
    expect(rendered).toContain("对手的 冰风雪人 被消灭");
    expect(rendered).toContain("你获得了一张牌");
    expect(rendered).toContain("对局结束 · 你获胜");
  });
});

describe("turn tally", () => {
  const spell = (owner: PlayerId) => ({ Card: { owner, card: "CS2_029" } });

  it("sums the damage each side dealt and took in the turn in progress", () => {
    const tally = turnTally([
      batch(
        { TurnStarted: { player: "One", turn: 1 } },
        {
          Damaged: { target: { Hero: "Two" }, amount: 6, source: spell("One") },
        },
        {
          Damaged: { target: { Hero: "One" }, amount: 3, source: spell("Two") },
        },
        { Healed: { target: { Hero: "One" }, amount: 5 } },
      ),
    ]);
    expect(tally).toEqual({ turn: 1, dealt: 6, taken: 3 });
  });

  it("attributes combat damage through the attack that caused it", () => {
    const tally = turnTally([
      batch(
        { TurnStarted: { player: "Two", turn: 2 } },
        {
          Attacked: {
            player: "Two",
            attacker: { Minion: 9 },
            defender: { Minion: 4 },
            attacker_card: "CS2_173",
            defender_card: "EX1_066",
          },
        },
        {
          Damaged: {
            target: { Minion: 4 },
            amount: 2,
            target_card: "EX1_066",
            source: { Card: { owner: "Two", card: "CS2_173" } },
          },
        },
        {
          Damaged: {
            target: { Minion: 9 },
            amount: 1,
            target_card: "CS2_173",
            source: { Card: { owner: "One", card: "EX1_066" } },
          },
        },
      ),
    ]);
    expect(tally).toEqual({ turn: 2, dealt: 1, taken: 2 });
  });

  it("restarts the sums at every turn start", () => {
    const tally = turnTally([
      batch(
        { TurnStarted: { player: "One", turn: 1 } },
        {
          Damaged: { target: { Hero: "Two" }, amount: 5, source: spell("One") },
        },
      ),
      batch(
        { TurnStarted: { player: "Two", turn: 2 } },
        {
          Damaged: {
            target: { Hero: "Two" },
            amount: 2,
            source: { Fatigue: { owner: "One" } },
          },
        },
      ),
    ]);
    expect(tally).toEqual({ turn: 2, dealt: 2, taken: 0 });
  });

  it("counts damage to a minion that never attacked once target_owner says whose it is", () => {
    const log = [
      batch(
        { TurnStarted: { player: "Two", turn: 4 } },
        {
          Damaged: {
            target: { Minion: 6 },
            amount: 3,
            target_card: "EX1_066",
            target_owner: "One",
            source: { Card: { owner: "Two", card: "CS2_025" } },
          },
        },
      ),
    ];
    // Nothing in this turn ever attacks, so only target_owner can attribute it.
    expect(turnTally(log)).toEqual({ turn: 4, dealt: 0, taken: 3 });
    expect(turnTally(log, "Two")).toEqual({ turn: 4, dealt: 3, taken: 0 });
  });

  it("leaves out damage that neither target_owner nor an attack can attribute", () => {
    const tally = turnTally([
      batch(
        { TurnStarted: { player: "One", turn: 4 } },
        // An event written before target_owner existed: only an attack could say
        // whose minion this is, and this turn has none.
        {
          Damaged: {
            target: { Minion: 6 },
            amount: 3,
            target_card: "EX1_066",
            source: { Card: { owner: "Two", card: "CS2_025" } },
          },
        },
        { Damaged: { target: { Hero: "Two" } } },
        {
          Damaged: {
            target: { Hero: "Two" },
            amount: 0,
            source: spell("One"),
          },
        },
        { UnknownEvent: { amount: 9 } },
      ),
    ]);
    expect(tally).toEqual({ turn: 4, dealt: 0, taken: 0 });
    expect(turnTally([])).toEqual({ dealt: 0, taken: 0 });
  });

  it("keeps the two boards apart when one spell hits both sides in a turn", () => {
    // Mirrors the engine: one hit on each board, no Attacked event anywhere.
    const log = [
      batch(
        { TurnStarted: { player: "Two", turn: 5 } },
        {
          Damaged: {
            target: { Minion: 3 },
            amount: 1,
            target_card: "EX1_066",
            target_owner: "One",
            source: { Card: { owner: "Two", card: "CS2_025" } },
          },
        },
        {
          Damaged: {
            target: { Minion: 7 },
            amount: 1,
            target_card: "CS2_173",
            target_owner: "Two",
            source: { Card: { owner: "Two", card: "CS2_025" } },
          },
        },
      ),
    ];
    expect(turnTally(log)).toEqual({ turn: 5, dealt: 0, taken: 1 });
    expect(turnTally(log, "Two")).toEqual({ turn: 5, dealt: 2, taken: 1 });
  });

  it("reads the same log from the other player's point of view", () => {
    const log = [
      batch(
        { TurnStarted: { player: "Two", turn: 3 } },
        {
          Damaged: {
            target: { Hero: "One" },
            amount: 7,
            source: { HeroPower: { owner: "Two" } },
          },
        },
      ),
    ];
    expect(turnTally(log)).toEqual({ turn: 3, dealt: 0, taken: 7 });
    expect(turnTally(log, "Two")).toEqual({ turn: 3, dealt: 7, taken: 0 });
  });
});

describe("replay frames", () => {
  it("renders a frame with the same renderer and grouping as the live log", () => {
    const frame: PlayerEvent[] = [
      { TurnStarted: { player: "Two", turn: 2 } },
      { Played: { player: "Two", card: "CS2_029" } },
      {
        Damaged: {
          target: { Hero: "One" },
          amount: 6,
          source: { Card: { owner: "Two", card: "CS2_029" } },
          life_before: 30,
          life_after: 24,
        },
      },
    ];
    expect(renderEvents(frame, cards, "One").map(groupText).join("\n")).toBe(
      "第 2 回合 · 对手的回合\n对手打出 火球术\n对手的 火球术 对 你的英雄 造成 6 点伤害（30 → 24）",
    );
    expect(
      renderEvents(frame, cards, "One").flatMap((group) =>
        group.lines.map((line) => line.kind),
      ),
    ).toEqual(["turn", "action", "detail"]);
  });

  it("does not leak the opponent's hand into a replay frame", () => {
    const rendered = renderEvents(
      [
        { Drawn: { player: "Two", card: null, hand_after: 3, deck_after: 20 } },
        { SecretPlayed: { player: "Two", card: null } },
      ],
      cards,
      "One",
    )
      .map(groupText)
      .join("\n");
    expect(rendered).toBe(
      "对手抽了一张牌（手牌 3 张，牌库还剩 20 张）\n对手设置了一个奥秘",
    );
    expect(rendered).not.toContain("null");
    expect(rendered).not.toContain("undefined");
    expect(
      renderEvents(
        [{ Drawn: { player: "One", card: "CS2_029" } }],
        cards,
        "One",
      )
        .map(groupText)
        .join(""),
    ).toBe("你抽了一张牌：火球术");
  });

  it("renders nothing for a frame without events", () => {
    expect(renderEvents([], cards)).toEqual([]);
  });
});

describe("log rendering: prevented damage", () => {
  it("names the source, the target and the blocked amount of an Ice Block", () => {
    const groups = render([
      {
        DamagePrevented: {
          target: { Hero: "One" },
          amount: 8,
          source: { Card: { owner: "Two", card: "EX1_298" } },
          cause: "IceBlock",
        },
      },
    ]);
    expect(groups).toHaveLength(1);
    expect(groups[0].lines).toHaveLength(1);
    const line = groups[0].lines[0];
    expect(lineText(line)).toBe(
      "对手的 炎魔之王拉格纳罗斯 对 你的英雄 的 8 点伤害 被 寒冰屏障 挡下",
    );
    const tones = line.segments.map((segment) => segment.tone);
    expect(tones).toContain("card");
    expect(tones).toContain("who");
    expect(tones).toContain("damage");
    expect(tones).toContain("keyword");
    expect(tones).toContain("muted");
    const cause = line.segments.find((segment) => segment.badge);
    expect(cause?.text).toBe("寒冰屏障");
    expect(cause?.tone).toBe("keyword");
    expect(
      line.segments.find((segment) => segment.text === " 挡下")?.tone,
    ).toBe("muted");
  });

  it("reads Immune as the mechanism that stopped the damage", () => {
    const line = text([
      {
        DamagePrevented: {
          target: { Hero: "Two" },
          amount: 5,
          cause: "Immune",
        },
      },
    ]);
    expect(line).toBe("对手的英雄 的 5 点伤害 被 免疫 挡下");
    expect(line).not.toContain("寒冰屏障");
    expect(
      render([
        {
          DamagePrevented: {
            target: { Hero: "Two" },
            amount: 5,
            cause: "Immune",
          },
        },
      ])[0].lines[0].segments.find((segment) => segment.badge)?.text,
    ).toBe("免疫");
    // `target_owner` names the controller of the body that was hit, so a minion
    // that never attacked still reads with its side instead of a bare name.
    expect(
      text([
        {
          DamagePrevented: {
            target: { Minion: 7 },
            amount: 3,
            target_card: "CS2_173",
            target_owner: "Two",
            cause: "Immune",
          },
        },
      ]),
    ).toBe("对手的 石牙野猪 的 3 点伤害 被 免疫 挡下");
  });

  it("drops the source clause instead of inventing a source", () => {
    const line = text([
      {
        DamagePrevented: {
          target: { Hero: "One" },
          amount: 8,
          cause: "IceBlock",
        },
      },
    ]);
    expect(line).toBe("你的英雄 的 8 点伤害 被 寒冰屏障 挡下");
    expect(line).not.toContain("一次效果");
    expect(line).not.toContain("对 ");
    expect(line).not.toContain("undefined");
  });

  it("never writes a number that the event did not publish", () => {
    const line = text([
      {
        DamagePrevented: {
          target: { Hero: "One" },
          source: { Card: { owner: "Two", card: "EX1_298" } },
          cause: "IceBlock",
        },
      },
    ]);
    expect(line).toBe(
      "对手的 炎魔之王拉格纳罗斯 对 你的英雄 的伤害 被 寒冰屏障 挡下",
    );
    expect(line).not.toMatch(/\d/);
    expect(text([{ DamagePrevented: { cause: "IceBlock" } }])).toBe(
      "伤害 被 寒冰屏障 挡下",
    );
  });
});

describe("log rendering: minion attack source", () => {
  it("names a Minion source instead of falling back to an unnamed effect", () => {
    const line = text([
      {
        Damaged: {
          target: { Hero: "Two" },
          amount: 2,
          target_owner: "Two",
          source: { Minion: { owner: "One", card: "CS2_173" } },
          life_before: 30,
          life_after: 28,
        },
      },
    ]);
    expect(line).toBe("你的 石牙野猪 对 对手的英雄 造成 2 点伤害（30 → 28）");
    expect(line).not.toContain("一次效果");
    expect(line).toContain("石牙野猪");
    expect(line).toContain("造成 2 点伤害");
  });
});

describe("log rendering: stats of a played minion", () => {
  it("appends the on-play stats when the engine published both of them", () => {
    const groups = render([
      { Played: { player: "One", card: "CS2_173", attack: 2, health: 1 } },
    ]);
    expect(groups).toHaveLength(1);
    expect(groups[0].lines.map(lineText)).toEqual(["你打出 石牙野猪 2/1"]);
    expect(groups[0].lines[0].kind).toBe("action");
    const stats = groups[0].lines[0].segments.find(
      (segment) => segment.text === " 2/1",
    );
    expect(stats?.tone).toBe("muted");
    // The same shape a summoned minion already uses.
    expect(
      render([
        { Summoned: { owner: "One", card: "CS2_173", attack: 2, health: 1 } },
      ])[0].lines[0].segments.find((segment) => segment.text === " 2/1")?.tone,
    ).toBe("muted");
  });

  it("keeps the short line for a spell and never guesses stats", () => {
    expect(text([{ Played: { player: "One", card: "CS2_029" } }])).toBe(
      "你打出 火球术",
    );
    // Half a pair is not a stat line either: both fields must be published.
    const half = text([
      { Played: { player: "One", card: "CS2_173", attack: 2 } },
    ]);
    expect(half).toBe("你打出 石牙野猪");
    expect(half).not.toMatch(/\d/);
    expect(half).not.toContain("/");
    expect(text([{ Played: { player: "One", card: "CS2_173" } }])).toBe(
      "你打出 石牙野猪",
    );
    expect(text([{ Played: { player: "One" } }])).toBe("你打出 一张牌");
  });

  it("reads the same on-play stats from the other player's point of view", () => {
    const played: PlayerEvent = {
      Played: { player: "Two", card: "EX1_066", attack: 4, health: 5 },
    };
    expect(text([played])).toBe("对手打出 冰风雪人 4/5");
    expect(text([played], "Two")).toBe("你打出 冰风雪人 4/5");
    expect(text([played])).not.toContain("undefined");
  });
});
