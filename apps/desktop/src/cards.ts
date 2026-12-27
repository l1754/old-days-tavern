import type { CardDef, PlayerView } from "./types";
import modelTexts from "./modelTexts.json";
import archive7234 from "./text7234.json";
const text7234: Record<string, string> = archive7234;
import { text6284 } from "./text6284";

const ORIGINAL_POWERS = {
  Druid: "CS2_017",
  Hunter: "DS1h_292",
  Mage: "CS2_034",
  Paladin: "CS2_101",
  Priest: "CS1h_001",
  Rogue: "CS2_083b",
  Shaman: "CS2_049",
  Warlock: "CS2_056",
  Warrior: "CS2_102",
  Neutral: "",
} as const;

/** Public identity wins. Old DTOs fall back to the original power, never a token. */
export function heroPowerCard(
  cards: ReadonlyMap<string, CardDef>,
  player: Pick<PlayerView, "class" | "hero_power_card_id">,
) {
  return cards.get(player.hero_power_card_id || ORIGINAL_POWERS[player.class]);
}

/** A copied replacement preserves the starting class, not the old hero identity. */
export function heroCard(
  cards: ReadonlyMap<string, CardDef>,
  player: Pick<PlayerView, "hero_card_id">,
) {
  const card = player.hero_card_id ? cards.get(player.hero_card_id) : undefined;
  return card?.kind === "Hero" ? card : undefined;
}
import { displayCardText } from "./cardText";

export type MinionRace = NonNullable<CardDef["race"]>;

const RACE_LABELS: Record<MinionRace, string> = {
  Mech: "机械",
  Murloc: "鱼人",
  Pirate: "海盗",
  Beast: "野兽",
  Dragon: "龙",
  Demon: "恶魔",
  Totem: "图腾",
};

const RACE_SHORT: Record<MinionRace, string> = {
  Mech: "械",
  Murloc: "鱼",
  Pirate: "海",
  Beast: "兽",
  Dragon: "龙",
  Demon: "魔",
  Totem: "图",
};

/** Full Chinese tribe name, or an empty string for cards without a race. */
export function raceLabel(race: CardDef["race"]) {
  return race ? RACE_LABELS[race] : "";
}

/** One-character marker for the small card-corner badge. */
export function raceShortLabel(race: CardDef["race"]) {
  return race ? RACE_SHORT[race] : "";
}

export const KEYWORD_CHIP_LABELS: Record<string, string> = {
  Taunt: "嘲讽",
  DivineShield: "圣盾",
  Charge: "冲锋",
  ChargeWhileWeapon: "有武器冲锋",
  Windfury: "风怒",
  Stealth: "潜行",
  Elusive: "魔免",
  Poisonous: "剧毒",
  FreezeOnDamage: "冻结",
};

const CHIP_ORDER = [
  "Taunt",
  "DivineShield",
  "Charge",
  "ChargeWhileWeapon",
  "Windfury",
  "Stealth",
  "Elusive",
  "Poisonous",
  "FreezeOnDamage",
] as const;

/** Compact keyword chips for the card's keyword row, ordered by play importance. */
export function keywordChips(c: CardDef | undefined): string[] {
  if (!c) return [];
  const chips: string[] = [];
  for (const key of CHIP_ORDER) {
    if (c.keywords.includes(key)) chips.push(KEYWORD_CHIP_LABELS[key]);
  }
  if (c.spell_damage) chips.push(`法强+${c.spell_damage}`);
  if (c.deathrattle?.length) chips.push("亡语");
  if (c.secret) chips.push("奥秘");
  return chips;
}

export function referenceLabel(
  cards: ReadonlyMap<string, CardDef>,
  id: string,
) {
  const card = cards.get(id);
  if (!card) return "未知卡牌";
  return displayCardText(
    card.kind === "Weapon"
      ? `${card.name}（${card.attack}/${card.durability}）`
      : card.name,
  );
}

/** Archived branch wording, keyed by the engine's public branch id. */
const CHOICE_LABELS: Record<string, string> = {
  EX1_154a: "造成3点伤害",
  EX1_154b: "造成1点伤害并抽一张牌",
  EX1_164a: "获得两个法力水晶",
  EX1_164b: "抽三张牌",
  // The archive numbers Starfall's sweep as "a" although the printed text lists
  // the five-damage clause first, so the labels follow the printed clauses.
  NEW1_007a: "对所有敌方随从造成2点伤害",
  NEW1_007b: "对一个随从造成5点伤害",
  EX1_166a: "造成2点伤害",
  EX1_166b: "沉默一个随从",
  EX1_160a: "召唤一个3/2的猎豹",
  EX1_160b: "使你的随从获得+1/+1",
  EX1_155a: "使一个随从获得+4攻击力",
  EX1_155b: "使一个随从获得+4生命值和嘲讽",
  NEW1_008a: "抽两张牌",
  NEW1_008b: "为一个角色恢复5点生命值",
  EX1_165a: "猎豹形态：冲锋",
  EX1_165b: "熊形态：+2生命值并具有嘲讽",
  EX1_178a: "扎根：+5生命值并具有嘲讽",
  EX1_178b: "拔根：+5攻击力",
  EX1_573a: "使所有其他友方随从获得+2/+2",
  EX1_573b: "召唤两个2/2并具有嘲讽的树人",
};

export function choiceLabel(choice: string) {
  return displayCardText(CHOICE_LABELS[choice] ?? text7234[choice] ?? choice);
}

export function modelDescription(
  c: CardDef,
  tokenName?: (id: string) => string,
) {
  const patch = c.revision.split("-")[0];
  const overrides: Record<string, string> | undefined =
    patch === "4944" || patch === "6284" ? modelTexts[patch] : undefined;
  const archived =
    overrides || patch === "7234"
      ? (overrides?.[c.id] ?? text7234[c.id])
      : undefined;
  return archived?.replace(/\s+/g, " ").trim() || description(c, tokenName);
}

export function description(c: CardDef, tokenName?: (id: string) => string) {
  if (
    c.revision === "7234-r1" &&
    !c.deathrattle?.some((effect) => effect.op === "SummonRandomMinion") &&
    Object.hasOwn(text7234, c.id)
  ) {
    return displayCardText(text7234[c.id]);
  }
  // Keep the shared rarity and timing labels for existing end-of-turn cards.
  if (
    c.revision === "6284-r1" &&
    !c.end_of_turn?.length &&
    Object.hasOwn(text6284, c.id)
  ) {
    return displayCardText(text6284[c.id]);
  }
  return displayCardText(rawDescription(c, tokenName));
}

const PALADIN_4944_TEXT: Record<string, string> = {
  EX1_363: "选择一个随从，每当它进行攻击时，抽一张牌。",
  EX1_619: "将所有随从的生命值变为1。",
  CS2_094: "造成3点伤害，抽一张牌。",
  EX1_132: "奥秘：当你的英雄受到伤害时，对敌方英雄造成等量伤害。",
  CS2_093: "对所有敌人造成2点伤害。",
  EX1_382: "战吼：使一个敌方随从的攻击力变为1。",
  EX1_355: "使一个随从的攻击力翻倍。",
  EX1_383: "圣盾，嘲讽，亡语：装备一把5/3的灰烬使者。",
  EX1_379: "奥秘：当你的对手召唤一个随从，使该随从的生命值降为1。",
  EX1_136: "奥秘：当一个你的随从死亡时，使其回到战场，并具有1点生命值。",
  EX1_360: "使一个随从的攻击力变为1。",
  EX1_349: "抽若干数量的牌，直到你的手牌数量等同于你的对手的手牌数量。",
  EX1_384: "造成8点伤害，随机分配给敌方角色。",
  CS2_088: "战吼：为你的英雄恢复6点生命值。",
  EX1_365: "抽一张牌，并造成等同于其法力值消耗的伤害。",
  EX1_362: "战吼：使一个其他友方随从获得圣盾。",
  CS2_097: "每当你的英雄进攻时，为其恢复2点生命值。",
  EX1_354: "恢复8点生命值，抽三张牌。",
  EX1_366: "每当你召唤一个随从，使它获得+1/+1，这把武器失去1点耐久度。",
  CS2_092: "使一个随从获得+4/+4。（+4攻击力/+4生命值）",
  EX1_371: "使一个随从获得圣盾。",
  EX1_130:
    "奥秘：当一个敌人攻击时，召唤一个2/1的防御者，并使其成为攻击的目标。",
  CS2_087: "使一个随从获得+3攻击力。",
  CS2_089: "恢复6点生命值。",
};

/** Frozen 4944 zhCN text, stripped only of formatting/number markers. */
const PRIEST_4944_TEXT: Record<string, string> = {
  CS2_236: "使一个随从的生命值翻倍。",
  EX1_335: "该随从的攻击力等同于其生命值。",
  CS1_112: "对所有敌方角色造成2点伤害，为所有友方角色恢复2点生命值。",
  EX1_332: "沉默一个随从。",
  EX1_625t: "英雄技能\n造成2点伤害。",
  EX1_345t: "控心术无效！你的对手的牌库中没有随从牌了！",
  EX1_625t2: "英雄技能\n造成3点伤害。",
  CS2_235: "每当一个随从获得治疗时，抽一张牌。",
  CS2_004: "使一个随从获得+2生命值。\n抽一张牌。",
  EX1_624: "造成5点伤害。为你的英雄恢复5点生命值。",
  DS1_233: "对敌方英雄造成5点伤害。",
  EX1_625:
    "你的英雄技能变为“造成2点伤害”，如果已经处于暗影形态下：改为“造成3点伤害”。",
  EX1_334: "直到回合结束，获得一个攻击力小于或等于3的敌方随从的控制权。",
  EX1_626: "沉默所有敌方随从，抽一张牌。",
  EX1_591: "你的恢复生命值的牌和技能改为造成等量的伤害。",
  EX1_345: "随机复制对手的牌库中的一张随从牌，并将其置入战场。",
  EX1_339: "复制对手的牌库中的两张牌，并将其置入你的手牌。",
  EX1_623: "战吼：使一个友方随从获得+3生命值。",
  CS2_003: "随机复制你的对手手牌中的一张牌，将其置入你的手牌。",
  EX1_350: "使你的法术牌和英雄技能的伤害和治疗效果翻倍。",
  CS1_130: "造成2点伤害。",
  EX1_622: "消灭一个攻击力大于或等于5的随从。",
  CS1_129: "使一个随从的攻击力等同于其生命值。",
  EX1_091: "战吼：获得一个攻击力小于或等于2的敌方随从的控制权。",
  CS2_234: "消灭一个攻击力小于或等于3的随从。",
  EX1_341: "在你的回合开始时，随机为一个受到伤害的友方角色恢复3点生命值。",
  CS1_113: "获得一个敌方随从的控制权。",
  EX1_621: "为所有随从恢复4点生命值。",
};

/** Source-manifest revision 3; empty source text intentionally remains empty. */
const WARLOCK_4944_TEXT: Record<string, string> = {
  CS2_057: "对一个随从造成4点伤害。",
  CS2_059: "潜行，在你的回合结束时，使另一个随机友方随从获得+1生命值。",
  CS2_061: "造成2点伤害，为你的英雄恢复2点生命值。",
  CS2_062: "对所有角色造成3点伤害。",
  CS2_063: "选择一个敌方随从，在你的回合开始时，消灭该随从。",
  CS2_064: "战吼：对所有其他角色造成1点伤害。",
  CS2_065: "嘲讽",
  EX1_301: "嘲讽，战吼：摧毁你的一个法力水晶。",
  EX1_302: "对一个随从造成1点伤害，如果死亡缠绕将其杀死，抽一张牌。",
  EX1_303: "消灭一个友方随从，对所有敌方随从造成等同于其攻击力的伤害。",
  EX1_304: "战吼：消灭该随从两侧的随从，并获得他们的攻击力和生命值。",
  EX1_306: "战吼：随机弃一张牌。",
  EX1_308: "造成4点伤害，随机弃一张牌。",
  EX1_309: "消灭一个随从，为你的英雄恢复3点生命值。",
  EX1_310: "冲锋，战吼：随机弃两张牌。",
  EX1_312: "消灭所有随从。",
  EX1_313: "战吼：对你的英雄造成5点伤害。",
  EX1_315: "你的随从牌法力值消耗减少（2）点，但消耗不能少于（1）点。",
  EX1_316: "使一个友方随从获得+4/+4，在回合结束时，将其消灭。",
  EX1_317: "从你的牌库中随机将2张恶魔牌置入你的手牌。",
  EX1_319: "战吼：对你的英雄造成3点伤害。",
  EX1_320: "对一个角色造成2点伤害，如果末日灾祸杀死该角色，随机召唤一个恶魔。",
  EX1_323: "战吼：消灭你的英雄，并用加拉克苏斯大王替换他。",
  EX1_596: "对一个随从造成2点伤害，如果该随从是友方恶魔，则改为使其获得+2/+2。",
  NEW1_003: "牺牲一个恶魔，为你的英雄恢复5点生命值。",
  EX1_317t: "你的恶魔用完了！但至少...还有小鬼。",
  EX1_323h: "",
  EX1_323w: "",
  EX1_tk33: "英雄技能\n召唤一个6/6的地狱火。",
  EX1_tk34: "",
};

/** Frozen 4944 zhCN wording, including the two required noncollectible tokens. */
const SHAMAN_4944_TEXT: Record<string, string> = {
  CS2_037: "对一个敌方角色造成1点伤害，并使其冻结。",
  CS2_038: "选择一个随从，当该随从被消灭时，它将返回战场。",
  CS2_039: "使一个随从获得风怒。",
  CS2_041: "为一个随从恢复所有生命值并使其获得嘲讽。",
  CS2_042: "战吼：造成3点伤害。",
  CS2_045: "在本回合中，使一个友方角色获得+3攻击力。",
  CS2_046: "在本回合中，使你的随从获得+3攻击力。",
  CS2_053: "抽一张牌，该牌的法力值消耗减少（3）点。",
  EX1_238: "造成3点伤害，过载：（1）",
  EX1_241: "造成5点伤害，过载：（2）",
  EX1_243: "风怒，过载：（2）",
  EX1_244: "使你的图腾获得+2生命值。",
  EX1_245: "沉默一个随从，然后对其造成1点伤害。",
  EX1_246: "使一个随从变形成为一个0/1并具有嘲讽的青蛙。",
  EX1_247: "过载：（1）",
  EX1_248: "召唤2个2/3并具有嘲讽的幽灵狼。过载：（2）",
  EX1_250: "嘲讽，过载：（3）",
  EX1_251: "对两个随机敌方随从造成2点伤害，过载：（2）",
  EX1_258: "每当你使用一张具有过载的牌，便获得+1/+1。",
  EX1_259: "对所有敌方随从造成2到3点伤害，过载：（2）",
  EX1_565: "相邻的随从获得+2攻击力。",
  EX1_567: "风怒，过载：（2）",
  EX1_575: "在你的回合结束时，抽一张牌。",
  EX1_587: "战吼：使一个友方随从获得风怒。",
  EX1_tk11: "嘲讽",
  hexfrog: "嘲讽",
  NEW1_010: "风怒，冲锋，圣盾，嘲讽",
};

const ROGUE_4944_TEXT: Record<string, string> = {
  NEW1_006: "Draw a card. Combo: Draw 2 cards instead.",
  NEW1_005: "连击：将一个随从移回其拥有者的手牌。",
  EX1_129: "对所有敌方随从造成1点伤害，抽一张牌。",
  CS2_072: "对一个未受伤害的随从造成2点伤害。",
  EX1_131: "连击：召唤一个2/1的迪菲亚强盗。",
  EX1_613: "连击：在本回合中，使用此牌前每打出一张其他牌，便获得+2/+2。",
  EX1_145: "在本回合中，你所施放的下一个法术的法力值消耗减少（3）点。",
  EX1_144: "使一个友方随从移回你的手牌，它的法力值消耗减少（2）点。",
  CS2_074: "使你的武器获得+2攻击力。",
  EX1_278: "造成1点伤害，抽一张牌。",
  EX1_124: "造成2点伤害；连击：改为造成4点伤害。",
  EX1_137: "对敌方英雄造成2点伤害；连击：在下个回合将其移回你的手牌。",
  EX1_522: "潜行，消灭任何受到该随从伤害的随从。",
  CS2_233: "摧毁你的武器，对所有敌方角色造成等同于其攻击力的伤害。",
  NEW1_004: "将所有随从移回其拥有者的手牌。",
  EX1_128: "直到你的下个回合，使所有友方随从获得潜行。",
  CS2_076: "消灭一个敌方随从。",
  CS2_075: "对敌方英雄造成3点伤害。",
  EX1_134: "连击：造成2点伤害。",
  CS2_080: "",
  EX1_133: "战吼：造成1点伤害。连击：改为造成2点伤害。",
  NEW1_014: "战吼：使一个友方随从获得潜行。",
  EX1_126: "使一个敌方随从对其相邻的随从造成等同于其攻击力的伤害。",
  EX1_581: "将一个敌方随从移回你的对手的手牌。",
  CS2_073: "使一个随从获得+2攻击力；连击：改为获得+4攻击力。",
  CS2_077: "抽四张牌。",
};
function rawDescription(c: CardDef, tokenName?: (id: string) => string) {
  if (c.class === "Rogue" && ROGUE_4944_TEXT[c.id])
    return ROGUE_4944_TEXT[c.id];
  if (Object.prototype.hasOwnProperty.call(SHAMAN_4944_TEXT, c.id))
    return SHAMAN_4944_TEXT[c.id];
  if (
    c.class === "Warlock" &&
    Object.prototype.hasOwnProperty.call(WARLOCK_4944_TEXT, c.id)
  )
    return WARLOCK_4944_TEXT[c.id];
  if (c.class === "Priest" && PRIEST_4944_TEXT[c.id])
    return PRIEST_4944_TEXT[c.id];
  // Frozen 4944 wording, not an interpretation of modern card effects.
  if (c.class === "Paladin" && PALADIN_4944_TEXT[c.id])
    return PALADIN_4944_TEXT[c.id];
  if (c.secret?.trigger === "RedirectHeroAttack")
    return "奥秘：当一个角色攻击你的英雄时，改为该角色攻击另一个随机角色。";
  if (c.secret?.trigger === "SummonSnakesOnMinionAttacked")
    return "奥秘：当你的随从受到攻击时，召唤3条1/1的蛇。";
  if (c.secret?.trigger === "ReturnAttackingMinion")
    return "奥秘：当一个敌方随从进攻时，将其移回其拥有者的手中，并使其法力值消耗增加（2）点。";
  if (c.id === "EX1_544")
    return "所有随从失去潜行，摧毁所有敌方奥秘，抽一张牌。";
  if (c.id === "EX1_536") return "每当有一张奥秘牌被揭示时，便获得+1耐久度。";
  if (c.id === "DS1_184")
    return "检视你的牌库顶的三张牌，将其中一张置入手牌，弃掉其余牌。";
  if (c.id === "CS2_084") return "使一个随从的生命值变为1。";
  if (c.id === "EX1_549")
    return "在本回合中，使一只野兽获得+2攻击力并具有免疫。";
  if (c.id === "DS1_188") return "你的英雄在攻击时具有免疫。";
  if (c.id === "EX1_531") return "每当一个友方野兽死亡时，便获得+2/+1。";
  if (c.id === "CS2_237") return "每当你召唤一个野兽，抽一张牌。";
  if (c.id === "DS1_178") return "你的野兽获得冲锋。";
  if (c.id === "EX1_539")
    return "造成$3点伤害，如果你有任何野兽在场上，则改为造成$5点伤害。";
  if (c.id === "DS1_070") return "战吼：使一个友方野兽获得+2/+2并获得嘲讽。";
  if (c.id === "EX1_537")
    return "对一个随从造成$5点伤害，并对其相邻的随从造成$2点伤害。";
  if (c.id === "DS1_175") return "你的其他野兽获得+1攻击力。";
  if (c.id === "NEW1_031") return "随机召唤一个野兽伙伴。";
  if (c.id === "NEW1_033") return "其他友方随从获得+1攻击力。";
  if (c.id === "EX1_538")
    return "战场上每有一个敌方随从，便召唤一个1/1并具有冲锋的猎犬。";
  if (c.id === "DS1_183") return "对两个随机敌方随从造成$3点伤害。";
  if (c.id === "EX1_617") return "随机消灭一个敌方随从。";
  if (c.id === "EX1_534") return "亡语：召唤两个2/2的土狼。";
  if (c.id === "DS1_185") return "造成$2点伤害。";
  if (c.id === "EX1_173") return "造成5点伤害，抽一张牌。";
  if (c.id === "EX1_578") return "对一个随从造成等同于你的英雄攻击力的伤害。";
  if (c.id === "CS2_012")
    return "对一个敌人造成4点伤害，并对所有其他敌人造成1点伤害。";
  if (c.id === "EX1_154")
    return "抉择：对一个随从造成3点伤害；或者造成1点伤害并抽一张牌。";
  if (c.id === "EX1_164") return "抉择：获得两个法力水晶；或者抽三张牌。";
  if (c.id === "NEW1_007")
    return "抉择：对一个随从造成5点伤害；或者对所有敌方随从造成2点伤害。";
  if (c.id === "EX1_166") return "抉择：造成2点伤害；或者沉默一个随从。";
  if (c.id === "EX1_160")
    return "抉择：使你的随从获得+1/+1；或者召唤一个3/2的猎豹。";
  if (c.id === "EX1_155")
    return "抉择：使一个随从获得+4攻击力；或者+4生命值并具有嘲讽。";
  if (c.id === "NEW1_008") return "抉择：抽两张牌；或者恢复5点生命值。";
  if (c.id === "EX1_165") return "抉择：冲锋；或者+2生命值并具有嘲讽。";
  if (c.id === "EX1_178") return "抉择：+5攻击力；或者+5生命值并具有嘲讽。";
  if (c.id === "EX1_573")
    return "抉择：使你的所有其他随从获得+2/+2；或者召唤两个2/2并具有嘲讽的树人。";
  if (c.id === "EX1_158")
    return "使你的所有随从获得“亡语：召唤一个2/2的树人。”";
  if (c.id === "EX1_571")
    return "召唤三个2/2并具有冲锋的树人，在回合结束时，消灭这些树人。";
  if (c.id === "EX1_tk9") return "冲锋；在回合结束时消灭该随从。";
  const keywords: string[] = c.keywords.map((k) =>
    k === "CantAttack"
      ? "无法攻击"
      : k === "ChargeWhileWeapon"
        ? "当你装备武器时具有冲锋"
        : k === "FreezeOnDamage"
          ? "冻结任何受到该随从伤害的角色"
          : k === "Poisonous"
            ? "消灭任何受到该随从伤害的随从"
            : k === "Elusive"
              ? c.id === "DREAM_01"
                ? "无法成为法术或英雄技能的目标。"
                : "无法被法术或英雄技能指定"
              : k === "Taunt"
                ? "嘲讽"
                : k === "DivineShield"
                  ? "圣盾"
                  : k === "Stealth"
                    ? "潜行"
                    : k === "Windfury"
                      ? "风怒"
                      : "冲锋",
  );
  if (c.minion_attack_reduces_attack)
    keywords.push("攻击随从时消耗1点攻击力而非耐久度");
  const effects = c.effects.map((e) => {
    switch (e.op) {
      case "SetAttackToCurrentHealth":
        return "使一个随从的攻击力等同于其生命值";
      case "DoubleCurrentHealth":
        return "使一个随从的生命值翻倍";
      case "HealAllMinions":
        return `为所有随从恢复${e.amount}点生命值`;
      case "HolyNova":
        return `对所有敌方角色造成${e.damage}点伤害，为所有友方角色恢复${e.healing}点生命值`;
      case "HolyFire":
        return `造成${e.damage}点伤害。为你的英雄恢复${e.healing}点生命值`;
      case "DestroyMinionWithAttackAtMost":
        return `消灭一个攻击力小于或等于${e.attack}的随从`;
      case "ControlChosenEnemyMinion":
        return `${e.temporary ? "直到回合结束，" : ""}获得一个${e.max_attack === null ? "" : `攻击力小于或等于${e.max_attack}的`}敌方随从的控制权`;
      case "CopyRandomEnemyHandCard":
        return "随机复制你的对手手牌中的一张牌，将其置入你的手牌";
      case "CopyEnemyDeckCards":
        return `复制对手的牌库中的${e.count}张牌，并将其置入你的手牌`;
      case "SummonCopyEnemyDeckMinion":
        return "随机复制对手的牌库中的一张随从牌，并将其置入战场";
      case "UpgradeShadowform":
        return "你的英雄技能变为“造成2点伤害”，如果已经处于暗影形态下：改为“造成3点伤害”";
      case "SilenceEnemyMinions":
        return "沉默所有敌方随从";
    }
    return e.op === "BuffMinionStats"
      ? `使一个随从获得+${e.attack}/+${e.health}`
      : e.op === "GiveDivineShield"
        ? "使一个随从获得圣盾"
        : e.op === "SetMinionAttack"
          ? `使一个随从的攻击力变为${e.attack}`
          : e.op === "DoubleMinionAttack"
            ? "使一个随从的攻击力翻倍"
            : e.op === "DamageAllEnemies"
              ? `对所有敌人造成${e.amount}点伤害`
              : e.op === "DrawToOpponentHandSize"
                ? "抽牌直到你的手牌数量等同于对手"
                : e.op === "DrawAndDamageByCost"
                  ? "抽一张牌，并造成等同于其法力值消耗的伤害"
                  : e.op === "BlessingOfWisdom"
                    ? "选择一个随从，每当它进行攻击时，抽一张牌"
                    : e.op === "SetAllMinionHealthOne"
                      ? "将所有随从的生命值变为1"
                      : e.op === "Flare"
                        ? "所有随从失去潜行，摧毁所有敌方奥秘，抽一张牌。"
                        : e.op === "DamageAllCharactersExceptCard"
                          ? `对除了伊瑟拉之外的所有角色造成${e.amount}点伤害。`
                          : e.op === "ReturnChosenMinionToOwnerHand"
                            ? "使一个随从移回其拥有者的手牌。"
                            : e.op === "NightmareChosenMinion"
                              ? `使一个随从获得+${e.attack}/+${e.health}，在你的下一个回合开始时，消灭该随从。`
                              : e.op === "GiveBothPlayersRandomPowerChord"
                                ? "让两位玩家都具有摇滚的能力！（双方各获得一张强力和弦牌）"
                                : e.op === "SummonRandomMurlocs"
                                  ? `召唤三只、四只或者五只1/1的鱼人。`
                                  : e.op === "DamageChosenAndDraw"
                                    ? `造成${e.amount}点伤害。抽一张牌。`
                                    : e.op === "SummonRandomHordeChampion"
                                      ? "随机召唤一名部落勇士。"
                                      : e.op === "CopyChosenMinion"
                                        ? "选择另一个随从，成为它的复制"
                                        : e.op === "SummonRandomInvention"
                                          ? "随机召唤一件发明"
                                          : e.op ===
                                              "HealRandomDamagedCharacter"
                                            ? `随机为一个受伤的角色恢复${e.amount}点生命值`
                                            : e.op === "BuffRandomMinion"
                                              ? `随机使一个随从获得+${e.attack}/+${e.health}`
                                              : e.op ===
                                                  "OpponentSpellsCostZeroNextTurn"
                                                ? "在下个回合中，敌方法术的法力值消耗为（0）点"
                                                : e.op ===
                                                    "TransformRandomOtherMinion"
                                                  ? `随机使另一个随从变形成为${tokenName ? tokenName(e.devilsaur) : "魔暴龙"}或${tokenName ? tokenName(e.squirrel) : "松鼠"}`
                                                  : e.op ===
                                                      "DrawRandomPirateFromDeck"
                                                    ? "随机将一张海盗牌从你的牌库置入你的手牌"
                                                    : e.op ===
                                                        "DestroyMurlocAndGainStats"
                                                      ? `消灭一个鱼人，并获得+${e.attack}/+${e.health}`
                                                      : e.op ===
                                                          "SwapMinionAttackHealth"
                                                        ? "使一个随从的攻击力和生命值互换"
                                                        : e.op ===
                                                            "GrantOpponentManaCrystal"
                                                          ? "使你的对手获得一个法力水晶"
                                                          : e.op ===
                                                              "ReturnOtherFriendlyMinionToHand"
                                                            ? "使一个友方随从从战场上移回你的手牌"
                                                            : e.op ===
                                                                "BuffOtherMurlocsHealth"
                                                              ? `使所有其他鱼人获得+${e.amount}生命值`
                                                              : e.op ===
                                                                  "ConsumeAllDivineShields"
                                                                ? `所有随从失去圣盾。每有一个随从失去圣盾，便获得+${e.per_shield}/+${e.per_shield}。`
                                                                : e.op ===
                                                                    "CommandingShout"
                                                                  ? "本回合你的随从生命值无法降到1点以下。抽一张牌。"
                                                                  : e.op ===
                                                                      "NextSecretCostsZero"
                                                                    ? "在本回合中，你使用的下一个奥秘的法力值消耗为（0）点"
                                                                    : e.op ===
                                                                        "BuffSelfIfSecret"
                                                                      ? `如果在回合结束时你控制任何奥秘，该随从便获得+${e.attack}/+${e.health}`
                                                                      : e.op ===
                                                                          "SummonRandomTotem"
                                                                        ? "随机召唤一个图腾"
                                                                        : e.op ===
                                                                            "UpgradeWeapon"
                                                                          ? "如果你有武器，使其获得+1/+1；否则装备一把1/3的武器"
                                                                          : e.op ===
                                                                              "GainHeroAttackThisTurn"
                                                                            ? `在本回合中，使你的英雄获得 +${e.amount} 攻击力`
                                                                            : e.op ===
                                                                                "DrawForBothPlayers"
                                                                              ? `每个玩家抽 ${e.count} 张牌`
                                                                              : e.op ===
                                                                                  "GrantAdjacentTaunt"
                                                                                ? e.stats
                                                                                  ? "使相邻的随从获得+1/+1和嘲讽"
                                                                                  : "使相邻的随从获得嘲讽"
                                                                                : e.op ===
                                                                                    "GrantAdjacentSpellDamage"
                                                                                  ? `使相邻的随从获得法术伤害+${e.amount}`
                                                                                  : e.op ===
                                                                                      "ControlRandomEnemyMinionIfAtLeast"
                                                                                    ? `如果你的对手拥有${e.count}个或者更多随从，随机控制其中一个`
                                                                                    : e.op ===
                                                                                        "DamageRandomOtherCharacters"
                                                                                      ? `造成${e.count}点伤害，随机分配于其他角色身上`
                                                                                      : e.op ===
                                                                                          "DiscardHandAndDestroyOtherMinions"
                                                                                        ? "消灭所有其他随从，并弃掉你的手牌"
                                                                                        : e.op ===
                                                                                            "GiveOpponentCards"
                                                                                          ? `使你的对手获得${e.count}个香蕉`
                                                                                          : e.op ===
                                                                                              "BuffAnyMinion"
                                                                                            ? `使一个随从获得+${e.attack}/+${e.health}`
                                                                                            : e.op ===
                                                                                                "DestroyEnemyTauntMinion"
                                                                                              ? "消灭一个具有嘲讽的敌方随从"
                                                                                              : e.op ===
                                                                                                  "DestroyMinionWithAttackAtLeast"
                                                                                                ? `消灭一个攻击力大于或等于 ${e.attack} 的随从`
                                                                                                : e.op ===
                                                                                                    "ReduceOpposingWeaponDurability"
                                                                                                  ? "使对手的武器失去1点耐久度"
                                                                                                  : e.op ===
                                                                                                      "GainAttackFromWeapon"
                                                                                                    ? "获得等同于你的武器当前攻击力的攻击力"
                                                                                                    : e.op ===
                                                                                                        "BuffSelfForOtherFriendlyMinions"
                                                                                                      ? "每有一个其他友方随从，便获得+1/+1"
                                                                                                      : e.op ===
                                                                                                          "DamageSelf"
                                                                                                        ? `对自身造成 ${e.amount} 点伤害`
                                                                                                        : e.op ===
                                                                                                            "HealFriendlyCharacters"
                                                                                                          ? `为所有友方角色恢复 ${e.amount} 点生命`
                                                                                                          : e.op ===
                                                                                                              "SetHeroHealth"
                                                                                                            ? `使一个英雄的剩余生命值成为 ${e.health}`
                                                                                                            : e.op ===
                                                                                                                "GainAttackAndDamage"
                                                                                                              ? `使一个随从获得 +${e.attack} 攻击力，并对其造成 ${e.damage} 点伤害`
                                                                                                              : e.op ===
                                                                                                                  "DamageAndFreezeAdjacent"
                                                                                                                ? `对一个随从及其相邻随从造成 ${e.amount} 点伤害，并冻结它们`
                                                                                                                : e.op ===
                                                                                                                    "DamageRandomMissiles"
                                                                                                                  ? `造成 ${e.count} 点伤害，随机分配给敌方角色`
                                                                                                                  : e.op ===
                                                                                                                      "FreezeOrDamageIfFrozen"
                                                                                                                    ? `冻结一个角色；如果它已经被冻结，则改为造成 ${e.amount} 点伤害`
                                                                                                                    : e.op ===
                                                                                                                        "DamageAndDrawIfSurvives"
                                                                                                                      ? `对一个随从造成 ${e.amount} 点伤害；如果它依然存活，则抽一张牌`
                                                                                                                      : e.op ===
                                                                                                                          "DamageEqualToArmor"
                                                                                                                        ? "对一个随从造成等同于你的护甲值的伤害"
                                                                                                                        : e.op ===
                                                                                                                            "DamageByHeroHealth"
                                                                                                                          ? `造成 ${e.amount} 点伤害；如果你的生命值不高于 ${e.threshold} 点，则改为 ${e.low_health_amount} 点`
                                                                                                                          : e.op ===
                                                                                                                              "BuffFriendlyMinion"
                                                                                                                            ? `使一个友方随从获得+${e.attack}/+${e.health}`
                                                                                                                            : e.op ===
                                                                                                                                "BuffDamagedMinion"
                                                                                                                              ? `使一个受伤的随从获得+${e.attack}/+${e.health}`
                                                                                                                              : e.op ===
                                                                                                                                  "GainAttackAndCharge"
                                                                                                                                ? `使一个友方随从获得+${e.attack}攻击力和冲锋`
                                                                                                                                : e.op ===
                                                                                                                                    "DestroyAllMinionsExceptRandomOne"
                                                                                                                                  ? "随机保留一个随从，消灭其他所有随从"
                                                                                                                                  : e.op ===
                                                                                                                                      "DestroyDamagedEnemyMinion"
                                                                                                                                    ? "消灭一个受伤的敌方随从"
                                                                                                                                    : e.op ===
                                                                                                                                        "SummonToken"
                                                                                                                                      ? `召唤 ${e.count} 个${tokenName ? tokenName(e.card) : "随从"}`
                                                                                                                                      : e.op ===
                                                                                                                                          "EquipWeapon"
                                                                                                                                        ? `装备${tokenName ? tokenName(e.card) : "一把武器"}`
                                                                                                                                        : e.op ===
                                                                                                                                            "DestroyOpposingWeapon"
                                                                                                                                          ? "摧毁对手的武器"
                                                                                                                                          : e.op ===
                                                                                                                                              "DestroyOpposingWeaponAndDraw"
                                                                                                                                            ? "摧毁对手的武器，并抽取等同于其耐久度的牌"
                                                                                                                                            : e.op ===
                                                                                                                                                "DestroyRandomEnemyMinion"
                                                                                                                                              ? `随机消灭一个攻击力不高于 ${e.max_attack} 的敌方随从`
                                                                                                                                              : e.op ===
                                                                                                                                                  "Silence"
                                                                                                                                                ? "沉默一个随从"
                                                                                                                                                : e.op ===
                                                                                                                                                    "Damage"
                                                                                                                                                  ? `${e.target === "OpposingHero" ? "对敌方英雄" : e.target === "ActingHero" ? "对你的英雄" : ""}造成 ${e.amount} 点伤害`
                                                                                                                                                  : e.op ===
                                                                                                                                                      "Heal"
                                                                                                                                                    ? `${e.target === "ActingHero" ? "为你的英雄" : ""}恢复 ${e.amount} 点生命`
                                                                                                                                                    : e.op ===
                                                                                                                                                        "DamageRandomEnemyMinions"
                                                                                                                                                      ? `对 ${e.count} 个随机敌方随从各造成 ${e.amount} 点伤害`
                                                                                                                                                      : e.op ===
                                                                                                                                                          "DamageMinions"
                                                                                                                                                        ? `对${e.scope === "Enemy" ? "所有敌方" : "所有"}随从造成 ${e.amount} 点伤害`
                                                                                                                                                        : e.op ===
                                                                                                                                                            "Freeze"
                                                                                                                                                          ? "冻结一个角色"
                                                                                                                                                          : e.op ===
                                                                                                                                                              "FreezeMinions"
                                                                                                                                                            ? `冻结${e.scope === "Enemy" ? "所有敌方" : "所有"}随从`
                                                                                                                                                            : e.op ===
                                                                                                                                                                "DrawForDamagedFriendlyCharacters"
                                                                                                                                                              ? "每有一个受伤的友方角色，便抽一张牌"
                                                                                                                                                              : e.op ===
                                                                                                                                                                  "Draw"
                                                                                                                                                                ? `抽 ${e.count} 张牌`
                                                                                                                                                                : e.op ===
                                                                                                                                                                    "Armor"
                                                                                                                                                                  ? `获得 ${e.amount} 点护甲`
                                                                                                                                                                  : e.op ===
                                                                                                                                                                      "Transform"
                                                                                                                                                                    ? `使一个随从变形成为${tokenName ? tokenName(e.into) : e.into}`
                                                                                                                                                                    : e.op ===
                                                                                                                                                                        "GainManaCrystal"
                                                                                                                                                                      ? "获得一个空的法力水晶"
                                                                                                                                                                      : e.op ===
                                                                                                                                                                          "BuffCharactersThisTurn"
                                                                                                                                                                        ? `在本回合中，使你的所有角色获得 +${e.attack} 攻击力`
                                                                                                                                                                        : e.op ===
                                                                                                                                                                            "BuffChosenMinionAndTaunt"
                                                                                                                                                                          ? `使一个随从获得嘲讽和 +${e.attack}/+${e.health}`
                                                                                                                                                                          : e.op ===
                                                                                                                                                                              "DestroyChosenMinionOpponentDraws"
                                                                                                                                                                            ? `消灭一个随从 · 你的对手抽 ${e.count} 张牌`
                                                                                                                                                                            : e.op ===
                                                                                                                                                                                "GainTwoManaCrystals"
                                                                                                                                                                              ? "获得两个空的法力水晶"
                                                                                                                                                                              : e.op ===
                                                                                                                                                                                  "DamageEqualToHeroAttack"
                                                                                                                                                                                ? "对一个随从造成等同于你的英雄攻击力的伤害。"
                                                                                                                                                                                : e.op ===
                                                                                                                                                                                    "SwipeEnemyCharacters"
                                                                                                                                                                                  ? `对一个敌人造成${e.primary}点伤害，并对所有其他敌人造成${e.others}点伤害。`
                                                                                                                                                                                  : e.op ===
                                                                                                                                                                                        "BuffFriendlyMinions" ||
                                                                                                                                                                                      e.op ===
                                                                                                                                                                                        "BuffOtherFriendlyMinions"
                                                                                                                                                                                    ? `使你的随从获得+${e.attack}/+${e.health}`
                                                                                                                                                                                    : e.op ===
                                                                                                                                                                                        "ChooseOneSelfBuff"
                                                                                                                                                                                      ? `获得+${e.attack}/+${e.health}${e.taunt ? "和嘲讽" : ""}`
                                                                                                                                                                                      : e.op ===
                                                                                                                                                                                          "TemporaryMana"
                                                                                                                                                                                        ? `本回合获得 ${e.amount} 点法力`
                                                                                                                                                                                        : "未实现的卡牌效果";
  });
  if (c.race_other_attack_aura || c.race_other_health_aura) {
    const race = c.race === "Pirate" ? "海盗" : "鱼人";
    const stats =
      c.race_other_attack_aura && c.race_other_health_aura
        ? `+${c.race_other_attack_aura}/+${c.race_other_health_aura}`
        : c.race_other_attack_aura
          ? `+${c.race_other_attack_aura}攻击力`
          : `+${c.race_other_health_aura}生命值`;
    keywords.push(
      `${c.race_other_friendly_only ? "你的其他" : "所有其他"}${race}获得${stats}`,
    );
  }
  if (c.murloc_other_attack_aura)
    keywords.push(
      `战场上每有一个其他鱼人，便获得+${c.murloc_other_attack_aura}攻击力`,
    );
  if (c.first_minion_cost_discount)
    keywords.push(
      `在每个回合中，你使用的第一张随从牌的法力值消耗减少（${c.first_minion_cost_discount}）点`,
    );
  if (c.murloc_summon_attack)
    keywords.push(
      `每当有一个鱼人被召唤，便获得+${c.murloc_summon_attack}攻击力`,
    );
  if (c.spell_damage) keywords.push(`法术伤害 +${c.spell_damage}`);
  if (c.friendly_minion_damage_armor)
    keywords.push(
      `每当一个友方随从受到伤害，获得 ${c.friendly_minion_damage_armor} 点护甲值`,
    );
  if (c.friendly_minion_death_draw)
    keywords.push(
      `每当你的其他随从死亡时，抽${c.friendly_minion_death_draw === 1 ? "一" : c.friendly_minion_death_draw}张牌。`,
    );
  if (c.minion_death_attack)
    keywords.push(`每当一个随从死亡，获得 +${c.minion_death_attack} 攻击力`);
  if (c.minion_damage_attack)
    keywords.push(
      `每当一个随从受到伤害，获得 +${c.minion_damage_attack} 攻击力`,
    );
  if (c.self_damage_attack)
    keywords.push(`每当该随从受到伤害，获得 +${c.self_damage_attack} 攻击力`);
  if (c.self_damage_draw)
    keywords.push(`每当该随从受到伤害，抽 ${c.self_damage_draw} 张牌`);
  if (c.damaged_attack)
    keywords.push(
      `激怒：+${c.damaged_attack} 攻击力${c.damaged_windfury ? "并具有风怒" : ""}`,
    );
  if (c.damaged_weapon_attack)
    keywords.push(`激怒：你的武器获得+${c.damaged_weapon_attack}攻击力。`);
  if (c.healed_character_attack)
    keywords.push(
      `每当一个角色获得治疗时，便获得+${c.healed_character_attack}攻击力。`,
    );
  if (c.secret_play_stats)
    keywords.push(
      `每当有一张奥秘牌被使用时，便获得+${c.secret_play_stats}/+${c.secret_play_stats}。`,
    );
  if (c.card_play_stats)
    keywords.push(
      `每当你使用一张牌，便获得+${c.card_play_stats}/+${c.card_play_stats}`,
    );
  if (c.card_play_summon)
    keywords.push(
      `每当你使用一张牌，召唤一个${tokenName ? tokenName(c.card_play_summon) : "随从"}`,
    );
  if (c.friendly_summon_charge_max_attack)
    keywords.push(
      `每当你召唤一个攻击力小于或等于 ${c.friendly_summon_charge_max_attack} 的随从，使其获得冲锋`,
    );
  if (c.spell_cast_add_card)
    keywords.push(
      `每当你施放一个法术，将一张${c.spell_cast_add_card === "CS2_029" ? "火球术" : c.spell_cast_add_card}置入你的手牌`,
    );
  if (c.secret?.trigger === "HeroAttackedArmor")
    keywords.push(`奥秘：当你的英雄受到攻击时，获得 ${c.secret.amount} 点护甲`);
  if (c.secret?.trigger === "DamagePlayedMinion")
    keywords.push(
      `奥秘：当对手打出随从牌时，对其造成 ${c.secret.amount} 点伤害`,
    );
  if (c.secret?.trigger === "DamageAllEnemiesOnHeroAttacked")
    keywords.push(
      `奥秘：当你的英雄受到攻击时，对所有敌人造成 ${c.secret.amount} 点伤害`,
    );
  if (c.secret?.trigger === "CounterSpell")
    keywords.push("奥秘：当你的对手施放一个法术时，反制该法术");
  if (c.secret?.trigger === "SummonCopyOfPlayedMinion")
    keywords.push("奥秘：当你的对手打出一张随从牌时，召唤一个该随从的复制");
  if (c.secret?.trigger === "PreventFatalDamage")
    keywords.push(
      "奥秘：当你的英雄将要承受致命伤害时，防止这些伤害，并使其在本回合中获得免疫",
    );
  if (c.secret?.trigger === "DestroyAttackingMinion")
    keywords.push("奥秘：当一个随从攻击你的英雄时，将其消灭");
  if (c.secret?.trigger === "RedirectSpellToToken")
    keywords.push(
      "奥秘：当一个敌方法术以一个随从为目标时，召唤一个1/3的随从并使其成为新的目标",
    );
  if (c.spell_cast_copy_to_opponent)
    keywords.push("每当一个玩家施放一个法术，便将其复制置入另一个玩家的手牌");
  if (c.spell_cast_draw)
    keywords.push(`每当你施放一个法术，抽 ${c.spell_cast_draw} 张牌`);
  if (c.spell_cost_discount)
    keywords.push(`你的法术的法力值消耗减少 ${c.spell_cost_discount} 点`);
  if (c.global_minion_cost_increase)
    keywords.push(
      `召唤所有随从的法力值消耗增加（${c.global_minion_cost_increase}）点。`,
    );
  if (c.friendly_minion_cost_increase)
    keywords.push(
      `你的随从牌的法力值消耗增加（${c.friendly_minion_cost_increase}）点。`,
    );
  if (c.spell_cast_attack)
    keywords.push(`每当你施放一个法术，获得 +${c.spell_cast_attack} 攻击力`);
  if (c.spell_cast_temporary_attack)
    keywords.push(
      `在本回合中，每当你施放一个法术，便获得+${c.spell_cast_temporary_attack}攻击力`,
    );
  if (c.spell_cast_damage_all_minions)
    keywords.push(
      `每当你施放一个法术，对所有随从造成${c.spell_cast_damage_all_minions}点伤害`,
    );
  if (c.spell_cast_summon_card)
    keywords.push(
      `每当你施放一个法术，召唤一个${tokenName ? tokenName(c.spell_cast_summon_card) : "随从"}`,
    );
  if (c.cost_reduction === "OtherCardsInHand")
    keywords.push("你每有一张其他手牌，费用减1");
  else if (c.cost_reduction === "HeroDamage")
    keywords.push("你的英雄每损失1点生命值，费用减1");
  else if (c.cost_reduction === "MinionsOnBattlefield")
    keywords.push("战场上每有一个其他随从，费用减1");
  else if (c.cost_reduction === "WeaponAttack")
    keywords.push("你的武器每有1点攻击力，费用减1");
  else if (c.cost_reduction === "MinionsDiedThisTurn")
    keywords.push("本回合每死亡一个随从，费用减 1");
  const deathrattle = (c.deathrattle ?? []).map((e) =>
    e.op === "Damage"
      ? `对${e.target === "OpposingHero" ? "敌方" : "你的"}英雄造成 ${e.amount} 点伤害`
      : e.op === "Draw"
        ? `抽 ${e.count} 张牌`
        : e.op === "Heal"
          ? `为${e.target === "OpposingHero" ? "敌方" : "你的"}英雄恢复 ${e.amount} 点生命`
          : e.op === "OpponentDraws"
            ? `你的对手抽 ${e.count} 张牌`
            : e.op === "OpponentSummonsFromDeck"
              ? "你的对手从牌库置入一个随从"
              : e.op === "DamageMinions"
                ? `对所有随从造成 ${e.amount} 点伤害`
                : e.op === "SummonRandomMinion"
                  ? e.rarity === "Legendary"
                    ? "随机召唤一个传说随从"
                    : `随机召唤一个 ${e.cost} 费随从`
                  : e.op === "TakeControl"
                    ? "随机获得一个敌方随从的控制权"
                    : e.op === "SummonTokenIfDied"
                      ? `如果${tokenName ? tokenName(e.requires) : e.requires}也在本局对战中死亡，召唤 ${e.count} 个${tokenName ? tokenName(e.card) : e.card}`
                      : `召唤 ${e.count} 个${tokenName ? tokenName(e.card) : e.card}`,
  );
  const text = effects.join(" · ");
  const startOfTurnParts = (c.start_of_turn ?? []).map((e) => {
    switch (e.op) {
      case "HealRandomDamagedFriendlyCharacter":
        return `随机为一个受到伤害的友方角色恢复${e.amount}点生命值`;
      case "DamageRandomEnemyCharacter":
        return `对一个随机敌人造成${e.amount}点伤害`;
      case "DestroySelfAndDraw":
        return `消灭该随从，并抽${e.count}张牌`;
      case "TransformRandomOtherMinion":
        return `随机使另一个随从变形成为${tokenName ? tokenName(e.into) : "小鸡"}`;
      case "DrawWithHalfChance":
        return "你有50%的几率额外抽一张牌";
      case "DestroyAllMinions":
        return "消灭所有随从";
      case "SwapWithRandomHandMinion":
        return "随机将你的手牌中的一张随从牌与该随从交换";
      default: {
        const unexpected: never = e;
        return unexpected;
      }
    }
  });
  const startOfTurn = startOfTurnParts.length
    ? [`在你的回合开始时，${startOfTurnParts.join("，并")}`]
    : [];
  const endOfTurnParts = (c.end_of_turn ?? []).map((e) => {
    switch (e.op) {
      case "Draw":
        return `抽${e.count}张牌`;
      case "SummonMinionsDiedThisTurn":
        return "召唤所有在本回合中死亡的友方随从";
      case "BuffSelfIfSecret":
        return `如果你控制任何奥秘，该随从便获得+${e.attack}/+${e.health}`;
      case "BuffSelf":
        return `获得+${e.attack}/+${e.health}`;
      case "BuffRandomFriendlyMinion":
        return `使另一个随机友方随从获得+${e.attack || e.health}${e.attack ? "攻击力" : "生命值"}`;
      case "BuffRandomMinion":
        return `随机使一个随从获得+${e.attack}/+${e.health}`;
      case "HealRandomDamagedCharacter":
        return `随机为一个受伤的角色恢复${e.amount}点生命值`;
      case "DamageAllOtherCharacters":
        return `对所有其他角色造成${e.amount}点伤害`;
      case "CreateRandomDreamCard":
        return "获得一张梦境牌。";
      case "HealFriendlyMinionsAtOwnTurnEnd":
        return `为所有友方随从恢复${e.amount}点生命值`;
      case "DamageSelf":
        return `对该随从造成${e.amount}点伤害`;
      case "SummonToken":
        if (e.card === "NEW1_040t") return "召唤一个2/2并具有嘲讽的豺狼人";
        if (e.card === "EX1_598") return "召唤一个1/1的小鬼";
        return `召唤${e.count}个${tokenName ? tokenName(e.card) : "随从"}`;
      case "DamageRandomEnemyCharacter":
        return `对一个随机敌人造成${e.amount}点伤害`;
      default: {
        const unexpected: never = e;
        return unexpected;
      }
    }
  });
  const endOfTurn = endOfTurnParts.length
    ? [
        `${c.id === "NEW1_038" || c.id === "FP1_013" ? "在每个回合结束时" : "在你的回合结束时"}，${endOfTurnParts.join("，并")}`,
      ]
    : [];
  return (
    [
      ...(c.rarity === "Legendary" ? ["传说"] : []),
      ...keywords,
      ...(deathrattle.length ? [`亡语：${deathrattle.join(" · ")}`] : []),
      ...(text ? [c.kind === "Minion" ? `战吼：${text}` : text] : []),
      ...startOfTurn,
      ...endOfTurn,
    ].join(" · ") || "朴实无华，值得信赖。"
  );
}
