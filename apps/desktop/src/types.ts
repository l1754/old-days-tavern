export type PlayerId = "One" | "Two";
/** DREAM is a non-playable archive class used only by Ysera cards. */
export type CardClass = HeroClass | "Dream";
export type HeroClass =
  | "Neutral"
  | "Mage"
  | "Warrior"
  | "Druid"
  | "Hunter"
  | "Paladin"
  | "Priest"
  | "Rogue"
  | "Shaman"
  | "Warlock";
export type Race =
  "Mech" | "Murloc" | "Pirate" | "Beast" | "Dragon" | "Demon" | "Totem";
export type TargetKind = "Character" | "Minion" | "Hero" | "DemonCharacter";
export type Target = { Hero: PlayerId } | { Minion: number };
export type Action =
  | { type: "Mulligan"; cards: number[] }
  | {
      type: "PlayCard";
      card: number;
      target: Target | null;
      position: number | null;
      /** Public Choose One branch. Absent for every card without branches. */
      choice?: string | null;
    }
  | { type: "Attack"; attacker: Target; defender: Target }
  | { type: "UseHeroPower"; target: Target | null }
  | { type: "ChooseTracking"; card: number }
  | { type: "EndTurn" }
  | { type: "Concede" };
export interface LegalAction {
  action_id: number;
  action: Action;
}
export interface CardView {
  cost_reduction?: number;
  cost_increase?: number;
  handle: number;
  card_id: string;
  name: string;
  cost: number;
}
export interface TemporaryControlView {
  return_to: PlayerId;
  expires_turn: number;
  sequence: number;
}
export interface MinionView {
  cost_reduction?: number;
  granted_windfury?: boolean;
  ancestral_spirits?: number;
  temporary_control?: TemporaryControlView[];
  cost_increase?: number;
  original_owner?: PlayerId;
  nightmare_casters?: PlayerId[];
  corruption_casters?: PlayerId[];
  forest_deathrattles?: number;
  expires_this_turn?: boolean;
  minimum_health_one?: boolean;
  immune_this_turn?: boolean;
  set_max_health?: number;
  marked_health_bonus?: number;
  marked_health_reduction?: number;
  control_changed_this_turn?: boolean;
  play_order: number;
  poisonous: boolean;
  spell_damage: number;
  handle: number;
  card_id: string;
  name: string;
  attack: number;
  health: number;
  max_health: number;
  taunt: boolean;
  windfury: boolean;
  granted_charge?: boolean;
  granted_taunt?: boolean;
  granted_divine_shield?: boolean;
  wisdom_casters?: PlayerId[];
  marked_attack_bonus?: number;
  marked_attack_reduction?: number;
  stealth: boolean;
  concealed_until?: PlayerId;
  elusive: boolean;
  divine_shield: boolean;
  frozen: boolean;
  silenced: boolean;
  attacks_used: number;
  summoning_sick: boolean;
  summoned_this_turn: boolean;
  can_attack: boolean;
}
export interface PlayerView {
  overload_pending?: number;
  overload_locked?: number;
  hero_card_id?: string | null;
  hero_max_health?: number | null;
  hero_race?: Race | null;
  hero_power_card_id?: string | null;
  secrets?: { play_order: number; card_id?: string }[];
  commanding_shout?: boolean;
  hero_attack_bonus?: number;
  fatigue: number;
  spell_damage: number;
  minions_played_this_turn?: number;
  cards_played_this_turn?: number;
  next_spell_discount?: number;
  pending_head_cracks?: number;
  class: HeroClass;
  health: number;
  armor: number;
  mana: number;
  max_mana: number;
  hand_count: number;
  deck_count: number;
  board: MinionView[];
  weapon: {
    card_id: string;
    attack: number;
    durability: number;
    attack_deficit?: number;
    upgrades?: number;
    play_order?: number;
  } | null;
  power_used: boolean;
  next_secret_free?: boolean;
  spells_free_this_turn?: boolean;
  spells_free_next_turn?: boolean;
  immune?: boolean;
  frozen: boolean;
  hero_attacks_used: number;
}
export interface Observation {
  minions_died_this_turn: number;
  died_this_game?: string[];
  death_log?: { card: string; owner: PlayerId; turn: number }[];
  revision: string;
  viewer: PlayerId;
  release: {
    release_id: string;
    content_digest: string;
    ruleset_id: string;
    rng_version: string;
  };
  phase: "Mulligan" | "Playing" | "Finished";
  active_player: PlayerId;
  turn: number;
  players: [PlayerView, PlayerView];
  hand: CardView[];
  hand_attack_bonuses?: [CardView["handle"], number][];
  temporary_reductions?: [CardView["handle"], number][];
  tracking_candidates?: CardView[];
  legal_actions: LegalAction[];
  outcome: { Winner: PlayerId } | "Draw" | null;
}
/** New public events; all older event shapes remain accepted. */
export type WarlockPlayerEvent =
  | { Discarded: { player: PlayerId; card: string; hand_after: number } }
  | {
      HeroReplaced: {
        player: PlayerId;
        hero: string;
        hero_power: string;
        health: number;
        max_health: number;
        race: Race;
      };
    }
  | { HeroDestroyed: { player: PlayerId; hero: string } };
export type PlayerEvent =
  WarlockPlayerEvent | Record<string, unknown> | "Unused";
export interface EventBatch {
  sequence: string;
  actor: PlayerId;
  events: PlayerEvent[];
}
export interface TurnTimerView {
  remaining_ms: number;
  limit_ms: number;
  paused: boolean;
}
export interface Snapshot {
  game_id: string;
  observation: Observation;
  log: EventBatch[];
  timer: TurnTimerView;
  computer_pending: boolean;
}
export interface Command {
  protocol_version: 1;
  game_id: string;
  request_id: string;
  expected_revision: string;
  action: Action;
}
export interface Ack {
  accepted_revision: string;
  snapshot: Snapshot;
}
export interface CardDef {
  healing_to_damage?: boolean;
  spell_and_power_double?: boolean;
  healed_minion_draw?: number;
  attack_equals_health?: boolean;
  race?: Race;
  friendly_minion_cost_discount?: number;
  race_other_attack_aura?: number;
  race_other_health_aura?: number;
  race_other_friendly_only?: boolean;
  murloc_summon_attack?: number;
  murloc_other_attack_aura?: number;
  first_minion_cost_discount?: number;
  rarity?: "Free" | "Common" | "Rare" | "Epic" | "Legendary";
  cost_reduction?:
    | "MinionsDiedThisTurn"
    | "WeaponAttack"
    | "HeroDamage"
    | "MinionsOnBattlefield"
    | "OtherCardsInHand";
  spell_damage?: number;
  spell_cast_attack?: number;
  spell_cast_draw?: number;
  spell_cast_copy_to_opponent?: number;
  spell_cast_add_card?: string;
  spell_cast_damage_all_minions?: number;
  spell_cast_summon_card?: string;
  spell_cast_temporary_attack?: number;
  hero_attack_heal?: number;
  friendly_summon_stats?: number;
  secret?:
    | {
        trigger:
          | "SummonSnakesOnMinionAttacked"
          | "ReturnAttackingMinion"
          | "RedirectHeroAttack";
      }
    | { trigger: "SummonDefenderAndRedirect"; token: string }
    | {
        trigger:
          | "ReflectHeroDamage"
          | "ReviveFriendlyMinionWithOneHealth"
          | "SetPlayedMinionHealthOne";
      }
    | { trigger: "HeroAttackedArmor"; amount: number }
    | {
        trigger:
          | "CounterSpell"
          | "SummonCopyOfPlayedMinion"
          | "PreventFatalDamage"
          | "DestroyAttackingMinion";
      }
    | { trigger: "RedirectSpellToToken"; token: string }
    | {
        trigger: "DamagePlayedMinion" | "DamageAllEnemiesOnHeroAttacked";
        amount: number;
      };
  overload?: number;
  overload_play_stats?: number;
  card_play_stats?: number;
  card_play_summon?: string;
  damaged_weapon_attack?: number;
  healed_character_attack?: number;
  secret_play_stats?: number;
  friendly_summon_charge_max_attack?: number;
  spell_cost_discount?: number;
  global_minion_cost_increase?: number;
  friendly_minion_cost_increase?: number;
  friendly_minion_damage_armor?: number;
  minion_damage_attack?: number;
  minion_death_attack?: number;
  friendly_minion_death_draw?: number;
  self_damage_draw?: number;
  self_damage_attack?: number;
  damaged_attack?: number;
  damaged_windfury?: boolean;
  minion_attack_reduces_attack?: boolean;
  id: string;
  revision: string;
  name: string;
  class: CardClass;
  kind: "Minion" | "Spell" | "Weapon" | "HeroPower" | "Hero";
  cost: number;
  attack: number;
  health: number;
  durability: number;
  collectible: boolean;
  keywords: (
    | "Taunt"
    | "CantAttack"
    | "Charge"
    | "ChargeWhileWeapon"
    | "DivineShield"
    | "Windfury"
    | "Stealth"
    | "Elusive"
    | "Poisonous"
    | "FreezeOnDamage"
    | "FreezeOnDamage"
  )[];
  effects: (
    | { op: "DamageUndamaged"; amount: number }
    | { op: "ComboAttack"; base: number; combo: number }
    | { op: "ComboDamage"; base: number; combo: number }
    | { op: "ComboDraw"; base: number; combo: number }
    | { op: "ComboSummon"; card: string }
    | { op: "ComboReturnMinion" }
    | { op: "ComboReturnNextTurn" }
    | { op: "StatsPerPriorCard"; amount: number }
    | { op: "GrantStealth" }
    | { op: "ConcealFriendly" }
    | { op: "ReturnEnemyMinion" }
    | { op: "ReturnFriendlyDiscount"; amount: number }
    | { op: "ReturnAllMinions" }
    | { op: "NextSpellDiscount"; amount: number }
    | { op: "StrikeAdjacent" }
    | { op: "DestroyEnemyMinion" }
    | { op: "WeaponBurst" }
    | { op: "DamageEnemyCharacterAndFreeze"; amount: number }
    | { op: "AncestralSpirit" }
    | { op: "GrantWindfury"; friendly_only: boolean }
    | { op: "HealFullAndTaunt" }
    | { op: "BuffFriendlyCharacterThisTurn"; attack: number }
    | { op: "BuffFriendlyMinionsThisTurn"; attack: number }
    | { op: "DrawWithCostReduction"; amount: number }
    | { op: "BuffFriendlyTotemsHealth"; health: number }
    | { op: "SilenceThenDamage"; amount: number }
    | { op: "DamageRandomRangeEnemyMinions"; min: number; max: number }
    | { op: "DamageAndHealActingHero"; damage: number; healing: number }
    | { op: "SacrificialPact"; healing: number }
    | { op: "CorruptEnemyMinion" }
    | { op: "PowerOverwhelming"; attack: number; health: number }
    | { op: "DamageAndDrawIfKilled"; amount: number }
    | { op: "Demonfire"; damage: number; attack: number; health: number }
    | { op: "DiscardRandomHand"; count: number }
    | { op: "DamageAndDiscard"; damage: number; discard: number }
    | { op: "DestroyMinionAndHealActingHero"; healing: number }
    | { op: "DamageAllCharacters"; amount: number; except_source: boolean }
    | { op: "DestroyAllMinions" }
    | { op: "DestroyManaCrystal"; amount: number }
    | { op: "ConsumeAdjacentMinions" }
    | { op: "DrawDemonsOrCreateImps"; count: number; fallback: string }
    | { op: "DamageAndSummonDemonIfKilled"; amount: number; demons: string[] }
    | { op: "ReplaceHero"; hero: string; hero_power: string; weapon: string }
    | { op: "Shadowflame" }
    | { op: "SetAttackToCurrentHealth" }
    | { op: "DoubleCurrentHealth" }
    | { op: "HealAllMinions"; amount: number }
    | { op: "HolyNova"; damage: number; healing: number }
    | { op: "HolyFire"; damage: number; healing: number }
    | { op: "DestroyMinionWithAttackAtMost"; attack: number }
    | {
        op: "ControlChosenEnemyMinion";
        max_attack: number | null;
        temporary: boolean;
      }
    | { op: "CopyRandomEnemyHandCard" }
    | { op: "CopyEnemyDeckCards"; count: number }
    | { op: "SummonCopyEnemyDeckMinion"; fallback: string }
    | { op: "UpgradeShadowform" }
    | { op: "SilenceEnemyMinions" }
    | { op: "BuffMinionStats"; attack: number; health: number }
    | { op: "GiveDivineShield"; friendly_only: boolean }
    | { op: "SetMinionAttack"; attack: number; enemy_only: boolean }
    | { op: "DoubleMinionAttack" }
    | { op: "DrawToOpponentHandSize" }
    | { op: "DrawAndDamageByCost" }
    | { op: "BlessingOfWisdom" }
    | { op: "SetAllMinionHealthOne" }
    | { op: "DamageAllEnemies"; amount: number }
    | { op: "Flare" }
    | { op: "DamageAllCharactersExceptCard"; amount: number; except: string }
    | { op: "ReturnChosenMinionToOwnerHand" }
    | { op: "NightmareChosenMinion"; attack: number; health: number }
    | { op: "GiveBothPlayersRandomPowerChord"; cards: [string, string, string] }
    | { op: "Workshop"; ability: string }
    | { op: "SummonRandomMurlocs"; card: string; min: number; max: number }
    | { op: "DamageChosenAndDraw"; amount: number; count: number }
    | {
        op: "SummonRandomHordeChampion";
        cards: [string, string, string, string, string, string];
      }
    | { op: "CopyChosenMinion" }
    | { op: "SummonRandomInvention"; cards: [string, string, string, string] }
    | { op: "HealRandomDamagedCharacter"; amount: number }
    | { op: "BuffRandomMinion"; attack: number; health: number }
    | { op: "SwapMinionAttackHealth" }
    | { op: "GrantOpponentManaCrystal" }
    | { op: "OpponentSpellsCostZeroNextTurn" }
    | { op: "TransformRandomOtherMinion"; devilsaur: string; squirrel: string }
    | { op: "ReturnOtherFriendlyMinionToHand" }
    | { op: "CommandingShout" }
    | { op: "NextSecretCostsZero" }
    | { op: "BuffSelfIfSecret"; attack: number; health: number }
    | {
        op: "ChooseOneSelfBuff";
        attack: number;
        health: number;
        taunt: boolean;
      }
    | { op: "SummonRandomTotem" }
    | { op: "UpgradeWeapon"; card: string }
    | { op: "GainHeroAttackThisTurn"; amount: number }
    | { op: "GrantAdjacentTaunt"; stats: number }
    | { op: "GrantAdjacentSpellDamage"; amount: number }
    | { op: "ControlRandomEnemyMinionIfAtLeast"; count: number }
    | { op: "DamageRandomOtherCharacters"; count: number }
    | { op: "DiscardHandAndDestroyOtherMinions" }
    | { op: "GiveOpponentCards"; card: string; count: number }
    | { op: "BuffAnyMinion"; attack: number; health: number }
    | { op: "BuffFriendlyMinions"; attack: number; health: number }
    | { op: "BuffOtherFriendlyMinions"; attack: number; health: number }
    | { op: "DrawForBothPlayers"; count: number }
    | { op: "DestroyOpposingWeapon" }
    | { op: "DestroyOpposingWeaponAndDraw" }
    | { op: "DestroyRandomEnemyMinion"; max_attack: number }
    | { op: "DestroyDamagedEnemyMinion" }
    | { op: "DestroyAllMinionsExceptRandomOne" }
    | { op: "GainAttackAndCharge"; attack: number }
    | { op: "BuffDamagedMinion"; attack: number; health: number }
    | { op: "DestroyEnemyTauntMinion" }
    | { op: "DestroyMinionWithAttackAtLeast"; attack: number }
    | { op: "SetHeroHealth"; health: number }
    | { op: "BuffFriendlyMinion"; attack: number; health: number }
    | { op: "GainAttackAndDamage"; attack: number; damage: number }
    | { op: "DamageEqualToArmor" }
    | { op: "DamageEqualToHeroAttack" }
    | { op: "SwipeEnemyCharacters"; primary: number; others: number }
    | { op: "DamageAndFreezeAdjacent"; amount: number }
    | { op: "DamageRandomMissiles"; count: number }
    | { op: "FreezeOrDamageIfFrozen"; amount: number }
    | { op: "DamageAndDrawIfSurvives"; amount: number }
    | {
        op: "DamageByHeroHealth";
        threshold: number;
        amount: number;
        low_health_amount: number;
      }
    | { op: "Silence" }
    | { op: "EquipWeapon"; card: string }
    | { op: "SummonToken"; card: string; count: number }
    | { op: "Freeze"; target: "Chosen" | "ActingHero" | "OpposingHero" }
    | { op: "FreezeMinions"; scope: "Enemy" | "All" }
    | { op: "BuffSelfForOtherFriendlyMinions" }
    | { op: "BuffOtherMurlocsHealth"; amount: number }
    | { op: "DrawRandomPirateFromDeck" }
    | { op: "DestroyMurlocAndGainStats"; attack: number; health: number }
    | { op: "ConsumeAllDivineShields"; per_shield: number }
    | { op: "GainAttackFromWeapon" }
    | { op: "ReduceOpposingWeaponDurability" }
    | { op: "DamageSelf"; amount: number }
    | { op: "HealFriendlyCharacters"; amount: number }
    | { op: "DamageRandomEnemyMinions"; amount: number; count: number }
    | { op: "DamageMinions"; amount: number; scope: "Enemy" | "All" }
    | {
        op: "Damage" | "Heal";
        amount: number;
        target: "Chosen" | "ActingHero" | "OpposingHero";
      }
    | { op: "DrawForDamagedFriendlyCharacters" }
    | { op: "Draw"; count: number }
    | { op: "Armor" | "TemporaryMana"; amount: number }
    | { op: "GainManaCrystal" }
    | { op: "GainTwoManaCrystals" }
    | { op: "BuffCharactersThisTurn"; attack: number }
    | { op: "BuffChosenMinionAndTaunt"; attack: number; health: number }
    | { op: "DestroyChosenMinionOpponentDraws"; count: number }
    | { op: "Transform"; into: string }
  )[];
  deathrattle?: (
    | {
        op: "Damage";
        amount: number;
        target: "ActingHero" | "OpposingHero";
      }
    | { op: "Draw"; count: number }
    | { op: "SummonToken"; card: string; count: number }
    | { op: "SummonTokenIfDied"; card: string; count: number; requires: string }
    | {
        op: "SummonRandomMinion";
        cost?: number;
        rarity?: "Free" | "Common" | "Rare" | "Epic" | "Legendary";
      }
    | {
        op: "Heal";
        amount: number;
        target: "ActingHero" | "OpposingHero";
      }
    | { op: "OpponentDraws"; count: number }
    | { op: "OpponentSummonsFromDeck" }
    | { op: "TakeControl" }
    | { op: "DamageMinions"; amount: number; scope: "Enemy" | "All" }
  )[];
  start_of_turn?: (
    | { op: "HealRandomDamagedFriendlyCharacter"; amount: number }
    | { op: "DestroySelfAndDraw"; count: number }
    | { op: "TransformRandomOtherMinion"; into: string }
    | { op: "DamageRandomEnemyCharacter"; amount: number }
    | { op: "DrawWithHalfChance" }
    | { op: "DestroyAllMinions" }
    | { op: "SwapWithRandomHandMinion" }
  )[];
  end_of_turn?: (
    | { op: "Draw"; count: number }
    | { op: "SummonMinionsDiedThisTurn" }
    | { op: "BuffSelfIfSecret"; attack: number; health: number }
    | { op: "BuffSelf"; attack: number; health: number }
    | { op: "BuffRandomFriendlyMinion"; attack: number; health: number }
    | { op: "BuffRandomMinion"; attack: number; health: number }
    | { op: "HealRandomDamagedCharacter"; amount: number }
    | { op: "DamageAllOtherCharacters"; amount: number }
    | {
        op: "CreateRandomDreamCard";
        cards: [string, string, string, string, string];
      }
    | { op: "HealFriendlyMinionsAtOwnTurnEnd"; amount: number }
    | { op: "DamageSelf"; amount: number }
    | { op: "SummonToken"; card: string; count: number }
    | { op: "DamageRandomEnemyCharacter"; amount: number }
  )[];
  targeting?: {
    kind: TargetKind;
    requirement: "Required" | "IfAvailable";
  };
  /** Non-collectible, mutually exclusive outcomes of a public Choose One card. */
  choices?: ChoiceBranch[];
}
export interface ChoiceBranch {
  id: string;
  effects: CardDef["effects"];
  targeting?: {
    kind: TargetKind;
    requirement: "Required" | "IfAvailable";
  };
}
export interface PresetDeckView {
  id: string;
  name: string;
  class: HeroClass;
  cards: string[];
}
export interface SavedDeckView extends PresetDeckView {
  release_id: string;
}
/** Library records retain unknown historical classes without pretending they are playable. */
export interface DeckLibraryEntry {
  deck: Omit<SavedDeckView, "class"> & { class: string };
  usable: boolean;
  problem: string | null;
}
export interface DeckLibraryInfo {
  directory: string;
  exports_directory: string;
  entries: DeckLibraryEntry[];
  notices: string[];
}
export interface DeckExportReceipt {
  json_path: string;
  text_path: string;
  count: number;
}
export interface DeckImportReceipt {
  imported: number;
  skipped: number;
  notices: string[];
  library: DeckLibraryInfo;
}
export interface Bootstrap {
  app_version: string;
  preset_decks: PresetDeckView[];
  saved_decks: SavedDeckView[];
  deck_library_error?: string | null;
  releases: {
    historical_patch: string;
    date: string;
    status: string;
    id: string;
    name: string;
    description: string;
    cards: CardDef[];
    presets: { rules: DeckRules; cards: string[] }[];
  }[];
}
export interface DeckRules {
  class: HeroClass;
  required_size: number;
  choices: { card_id: string; max_copies: number }[];
}
export type DeckIssue =
  | { type: "InvalidClass" }
  | { type: "Size"; expected: number; actual: number }
  | { type: "UnknownCard" | "UnavailableCard"; card: string }
  | { type: "TooManyCopies"; card: string; limit: number; count: number };
export type Selection =
  | { kind: "card"; handle: number }
  | { kind: "attack"; attacker: Target }
  | { kind: "power" };
export interface ReplayFrame {
  position: number;
  total: number;
  observation: Observation;
  events: PlayerEvent[];
}
