//! v46 normal-rule unit tests for all 25 collectible Warlock cards.
//! Private prepared fixtures below are NOT legal prefixes/replay, AI, or disk evidence.
//! Every tested play/power/attack/turn goes through a currently legal Game Action.
use super::tests::{begin, set_active};
use super::warlock_test_support::{catalog, game};
use super::*;

const ONE: PlayerId = PlayerId::One;
const TWO: PlayerId = PlayerId::Two;
const BANE_POOL: [&str; 6] = [
    "EX1_306", "CS2_065", "EX1_319", "EX1_301", "CS2_059", "CS2_064",
];

// Private rule-unit fixture only; shared game() itself stays in legal Mulligan.
fn prepared(seed: u64) -> Game {
    let mut g = game(seed, [Class::Warlock; 2]);
    begin(&mut g);
    set_active(&mut g, ONE);
    for p in PlayerId::ALL {
        let s = g.pm(p);
        s.hand.clear();
        s.deck.clear();
        s.board.clear();
        s.graveyard.clear();
        s.health = 30;
        s.armor = 0;
        s.fatigue = 0;
        s.mana = 10;
        s.max_mana = 10;
        // Turn tests must not introduce incidental fatigue damage.
        deck(&mut g, p, &["CS2_182", "CS2_120"]);
    }
    g.refresh_handles();
    g
}

fn instance(g: &mut Game, card: &str) -> CardInstance {
    let id = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    CardInstance {
        id,
        card: card.into(),
        cost_reduction: 0,
        cost_increase: 0,
    }
}

fn deck(g: &mut Game, p: PlayerId, cards: &[&str]) -> Vec<EntityId> {
    let cards: Vec<_> = cards.iter().map(|card| instance(g, card)).collect();
    let ids = cards.iter().map(|card| card.id).collect();
    g.pm(p).deck = cards;
    g.refresh_handles();
    ids
}

fn give(g: &mut Game, card: &str) -> EntityId {
    assert!(g.p(ONE).hand.len() < 10);
    g.create_hand_card(ONE, card.into(), &mut vec![]);
    let id = g.p(ONE).hand.last().unwrap().id;
    g.refresh_handles();
    id
}

fn body(g: &mut Game, p: PlayerId, card: &str) -> EntityId {
    let position = g.p(p).board.len();
    let id = g
        .summon_token(p, &card.into(), position, &mut vec![])
        .unwrap();
    let i = g.locate(id).unwrap().1;
    g.pm(p).board[i].summoned_turn = 0;
    g.refresh_handles();
    id
}

fn apply(g: &mut Game, p: PlayerId, action: Action) -> [Transition; 2] {
    assert!(
        g.legal_actions(p).iter().any(|a| a.action == action),
        "{action:?}"
    );
    g.apply_for_both(
        p,
        ActionRequest {
            expected_revision: g.revision(),
            action,
        },
    )
    .unwrap()
}

fn play_entity(
    g: &mut Game,
    id: EntityId,
    target: Option<InternalTarget>,
    position: Option<usize>,
) -> [Transition; 2] {
    g.refresh_handles();
    let card = &g.p(ONE).hand.iter().find(|c| c.id == id).unwrap().card;
    let is_minion = g.def(card).kind == CardKind::Minion;
    let target = target.map(|t| match t {
        InternalTarget::Hero(p) => Target::Hero(p),
        InternalTarget::Minion(entity) => Target::Minion(g.handle(ONE, entity)),
    });
    let action = Action::PlayCard {
        card: g.handle(ONE, id),
        target,
        position: is_minion.then(|| position.unwrap_or(g.p(ONE).board.len()) as u8),
        choice: None,
    };
    apply(g, ONE, action)
}

fn play(g: &mut Game, card: &str, target: Option<InternalTarget>) -> EntityId {
    let id = give(g, card);
    play_entity(g, id, target, None);
    id
}

fn end(g: &mut Game) {
    let p = g.active_player();
    apply(g, p, Action::EndTurn);
}

fn stats(g: &Game, id: EntityId) -> (u32, u32) {
    let (p, i) = g.locate(id).unwrap();
    let m = &g.p(p).board[i];
    (
        g.minion_attack(m),
        g.minion_max_health(m).saturating_sub(m.damage),
    )
}

fn ids(cards: &[CardInstance]) -> Vec<EntityId> {
    let mut ids: Vec<_> = cards.iter().map(|c| c.id).collect();
    ids.sort_by_key(|id| id.0);
    ids
}

fn cost(g: &Game, id: EntityId) -> u8 {
    let handle = g.handle(ONE, id);
    g.observe(ONE)
        .hand
        .iter()
        .find(|c| c.handle == handle)
        .unwrap()
        .cost
}

fn discards(t: &Transition) -> Vec<CardId> {
    t.events
        .iter()
        .filter_map(|event| match event {
            PlayerEvent::Discarded { card, .. } => Some(card.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn normal46_shared_support_keeps_mulligan_and_legal_class_decks() {
    let content = catalog();
    assert_eq!(content.identity().release_id, "classic-4944-classes-v46");
    for class in [
        Class::Druid,
        Class::Hunter,
        Class::Mage,
        Class::Paladin,
        Class::Priest,
        Class::Rogue,
        Class::Shaman,
        Class::Warlock,
        Class::Warrior,
    ] {
        let fixed = game_content::fixed_deck_for(&content.identity().release_id, class).unwrap();
        assert!(
            inspect_deck(&content, class, &fixed).is_empty(),
            "{class:?}"
        );
        let g = game(46, [Class::Warlock, class]);
        assert_eq!(g.state.phase, Phase::Mulligan);
        assert_eq!(g.p(TWO).class, class);
        for p in PlayerId::ALL {
            assert!(g
                .legal_actions(p)
                .iter()
                .any(|a| matches!(a.action, Action::Mulligan { .. })));
        }
    }
}

#[test]
fn normal46_life_tap_pays_two_health_and_draws_an_existing_instance() {
    let mut g = prepared(1);
    let drawn = deck(&mut g, ONE, &["CS2_182"])[0];
    apply(&mut g, ONE, Action::UseHeroPower { target: None });
    assert_eq!(g.p(ONE).health, 28);
    assert_eq!(g.p(ONE).mana, 8);
    assert!(g.p(ONE).power_used);
    assert_eq!(ids(&g.p(ONE).hand), vec![drawn]);
    assert!(g.p(ONE).deck.is_empty());
}

#[test]
fn normal46_shadow_bolt_deals_four_to_the_chosen_minion() {
    let mut g = prepared(2);
    let target = body(&mut g, TWO, "CS2_182");
    play(&mut g, "CS2_057", Some(InternalTarget::Minion(target)));
    assert_eq!(stats(&g, target), (4, 1));
    assert_eq!(g.p(ONE).mana, 7);
    assert_eq!((g.p(ONE).health, g.p(TWO).health), (30, 30));
}

#[test]
fn normal46_drain_life_deals_two_and_heals_its_caster_two() {
    let mut g = prepared(3);
    g.pm(ONE).health = 20;
    play(&mut g, "CS2_061", Some(InternalTarget::Hero(TWO)));
    assert_eq!((g.p(ONE).health, g.p(TWO).health), (22, 28));
    assert_eq!(g.p(ONE).mana, 7);
}

#[test]
fn normal46_sacrificial_pact_destroys_a_demon_and_heals_five() {
    let mut g = prepared(4);
    g.pm(ONE).health = 20;
    let demon = body(&mut g, TWO, "CS2_065");
    play(&mut g, "NEW1_003", Some(InternalTarget::Minion(demon)));
    assert!(g.locate(demon).is_none());
    assert!(g.p(TWO).graveyard.iter().any(|c| c.id == demon));
    assert_eq!(g.p(ONE).health, 25);
    assert_eq!(g.p(ONE).mana, 10);
}

#[test]
fn normal46_corruption_waits_until_the_casters_next_start() {
    let mut g = prepared(5);
    let target = body(&mut g, TWO, "CS2_182");
    play(&mut g, "CS2_063", Some(InternalTarget::Minion(target)));
    assert_eq!(g.p(TWO).board[0].corruption_casters, vec![ONE]);
    assert_eq!(stats(&g, target), (4, 5));
    end(&mut g);
    assert_eq!(g.active_player(), TWO);
    assert!(g.locate(target).is_some());
    end(&mut g);
    assert_eq!(g.active_player(), ONE);
    assert!(g.locate(target).is_none());
    assert!(g.p(TWO).graveyard.iter().any(|c| c.id == target));
}

#[test]
fn normal46_mortal_coil_lethal_one_damage_draws_one_real_card() {
    let mut g = prepared(6);
    let drawn = deck(&mut g, ONE, &["CS2_182"])[0];
    let target = body(&mut g, TWO, "CS2_231");
    play(&mut g, "EX1_302", Some(InternalTarget::Minion(target)));
    assert!(g.locate(target).is_none());
    assert_eq!(ids(&g.p(ONE).hand), vec![drawn]);
    assert!(g.p(ONE).deck.is_empty());
}

#[test]
fn normal46_mortal_coil_surviving_target_takes_one_without_drawing() {
    let mut g = prepared(7);
    let waiting = deck(&mut g, ONE, &["CS2_120"]);
    let target = body(&mut g, TWO, "CS2_182");
    play(&mut g, "EX1_302", Some(InternalTarget::Minion(target)));
    assert_eq!(stats(&g, target), (4, 4));
    assert!(g.p(ONE).hand.is_empty());
    assert_eq!(ids(&g.p(ONE).deck), waiting);
}

#[test]
fn normal46_power_overwhelming_adds_four_four_then_destroys_at_end() {
    let mut g = prepared(8);
    let target = body(&mut g, ONE, "CS2_120");
    play(&mut g, "EX1_316", Some(InternalTarget::Minion(target)));
    assert_eq!(stats(&g, target), (6, 7));
    assert!(g.p(ONE).board[0].expires_this_turn);
    end(&mut g);
    assert!(g.locate(target).is_none());
    assert!(g.p(ONE).graveyard.iter().any(|c| c.id == target));
}

#[test]
fn normal46_flame_imp_play_deals_three_to_own_hero() {
    let mut g = prepared(9);
    let imp = play(&mut g, "EX1_319", None);
    assert_eq!(stats(&g, imp), (3, 2));
    assert_eq!((g.p(ONE).health, g.p(TWO).health), (27, 30));
    assert_eq!(g.p(ONE).mana, 9);
}

#[test]
fn normal46_voidwalker_enters_as_one_three_taunt_and_takes_an_attack() {
    let mut g = prepared(10);
    let attacker = body(&mut g, TWO, "CS2_120");
    let walker = play(&mut g, "CS2_065", None);
    assert_eq!(stats(&g, walker), (1, 3));
    assert!(g.minion_taunt(&g.p(ONE).board[0]));
    end(&mut g);
    let attacker = Target::Minion(g.handle(TWO, attacker));
    let defender = Target::Minion(g.handle(TWO, walker));
    assert!(!g.legal_actions(TWO).iter().any(|a| {
        matches!(a.action, Action::Attack { attacker: a, defender: Target::Hero(ONE) } if a == attacker)
    }));
    apply(&mut g, TWO, Action::Attack { attacker, defender });
    assert_eq!(stats(&g, walker), (1, 1));
    assert_eq!(g.p(ONE).health, 30);
}

#[test]
fn normal46_blood_imp_is_stealthed_and_buffs_another_friend_at_own_end() {
    let mut g = prepared(11);
    let friend = body(&mut g, ONE, "CS2_120");
    let imp = play(&mut g, "CS2_059", None);
    let (_, i) = g.locate(imp).unwrap();
    assert!(g.p(ONE).board[i].stealth);
    assert_eq!(stats(&g, imp), (0, 1));
    end(&mut g);
    assert_eq!(stats(&g, friend), (2, 4));
    assert_eq!(stats(&g, imp), (0, 1));
}

#[test]
fn normal46_succubus_play_discards_one_remaining_hand_card() {
    let mut g = prepared(12);
    for card in ["CS2_120", "CS2_182", "CS2_231"] {
        give(&mut g, card);
    }
    let candidates = ids(&g.p(ONE).hand);
    let succubus = give(&mut g, "EX1_306");
    let t = play_entity(&mut g, succubus, None, None);
    assert_eq!(stats(&g, succubus), (4, 3));
    assert_eq!(g.p(ONE).hand.len(), 2);
    assert!(g.p(ONE).hand.iter().all(|c| candidates.contains(&c.id)));
    let discarded = discards(&t[ONE.index()]);
    assert_eq!(discarded.len(), 1);
    assert!(["CS2_120", "CS2_182", "CS2_231"].contains(&discarded[0].0.as_str()));
}

#[test]
fn normal46_soulfire_is_zero_mana_four_damage_and_one_discard() {
    let mut g = prepared(13);
    for card in ["CS2_120", "CS2_182", "CS2_231"] {
        give(&mut g, card);
    }
    let soul = give(&mut g, "EX1_308");
    assert_eq!(cost(&g, soul), 0);
    let t = play_entity(&mut g, soul, Some(InternalTarget::Hero(TWO)), None);
    assert_eq!(g.p(TWO).health, 26);
    assert_eq!(g.p(ONE).mana, 10);
    assert_eq!(g.p(ONE).hand.len(), 2);
    let discarded = discards(&t[ONE.index()]);
    assert_eq!(discarded.len(), 1);
    assert!(["CS2_120", "CS2_182", "CS2_231"].contains(&discarded[0].0.as_str()));
}

#[test]
fn normal46_demonfire_buffs_a_friendly_demon_two_two() {
    let mut g = prepared(14);
    let demon = body(&mut g, ONE, "CS2_065");
    play(&mut g, "EX1_596", Some(InternalTarget::Minion(demon)));
    assert_eq!(stats(&g, demon), (3, 5));
    assert_eq!(g.p(ONE).board[0].damage, 0);
}

#[test]
fn normal46_demonfire_damages_enemy_demons_and_friendly_non_demons() {
    for (owner, card, expected) in [(TWO, "CS2_065", (1, 1)), (ONE, "CS2_182", (4, 3))] {
        let mut g = prepared(15);
        let target = body(&mut g, owner, card);
        play(&mut g, "EX1_596", Some(InternalTarget::Minion(target)));
        assert_eq!(stats(&g, target), expected, "{owner:?} {card}");
        assert_eq!(g.p(owner).board[0].damage, 2);
    }
}

#[test]
fn normal46_felguard_play_destroys_one_maximum_mana_crystal() {
    let mut g = prepared(16);
    let guard = play(&mut g, "EX1_301", None);
    assert_eq!(stats(&g, guard), (3, 5));
    assert!(g.minion_taunt(&g.p(ONE).board[0]));
    assert_eq!((g.p(ONE).mana, g.p(ONE).max_mana), (7, 9));
    assert_eq!(g.p(TWO).max_mana, 10);
}

#[test]
fn normal46_void_terror_consumes_its_inserted_left_and_right_neighbors() {
    let mut g = prepared(17);
    let left = body(&mut g, ONE, "CS2_120");
    let right = body(&mut g, ONE, "CS2_182");
    let far = body(&mut g, ONE, "CS2_231");
    g.pm(ONE).board[0].damage = 1;
    g.pm(ONE).board[1].damage = 2;
    let terror = give(&mut g, "EX1_304");
    play_entity(&mut g, terror, None, Some(1));
    assert!(g.locate(left).is_none());
    assert!(g.locate(right).is_none());
    assert_eq!(stats(&g, terror), (9, 8)); // 3/3 + 2/2 + 4/3, not maximum health.
    assert_eq!(stats(&g, far), (1, 1));
    assert_eq!(
        g.p(ONE).board.iter().map(|m| m.card.id).collect::<Vec<_>>(),
        vec![terror, far]
    );
}

#[test]
fn normal46_sense_demons_draws_existing_demons_not_neutral_cards() {
    let mut g = prepared(18);
    let original = deck(&mut g, ONE, &["CS2_120", "EX1_319", "CS2_182", "CS2_065"]);
    play(&mut g, "EX1_317", None);
    assert_eq!(ids(&g.p(ONE).hand), vec![original[1], original[3]]);
    assert_eq!(
        g.p(ONE).deck.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![original[0], original[2]]
    );
    assert!(g
        .p(ONE)
        .hand
        .iter()
        .all(|c| g.def(&c.card).race == Some(Race::Demon)));
    assert_eq!(g.p(ONE).fatigue, 0);
}

#[test]
fn normal46_sense_demons_fallback_creates_playable_one_one_imps() {
    let mut g = prepared(19);
    let waiting = deck(&mut g, ONE, &["CS2_182"]);
    play(&mut g, "EX1_317", None);
    assert_eq!(g.p(ONE).hand.len(), 2);
    assert!(g.p(ONE).hand.iter().all(|c| c.card.0 == "EX1_317t"));
    assert_eq!(ids(&g.p(ONE).deck), waiting);
    assert_eq!((g.p(ONE).health, g.p(ONE).fatigue), (30, 0));
    let imp = g.p(ONE).hand[0].id;
    play_entity(&mut g, imp, None, None);
    assert_eq!(stats(&g, imp), (1, 1));
    assert_eq!(g.def(&g.p(ONE).board[0].card.card).race, Some(Race::Demon));
    assert_eq!(g.p(ONE).mana, 6);
}

#[test]
fn normal46_hellfire_hits_both_heroes_and_both_boards_for_three() {
    let mut g = prepared(20);
    let friend = body(&mut g, ONE, "CS2_182");
    let victim = body(&mut g, TWO, "CS2_120");
    let survivor = body(&mut g, TWO, "CS2_182");
    play(&mut g, "CS2_062", None);
    assert_eq!((g.p(ONE).health, g.p(TWO).health), (27, 27));
    assert_eq!(stats(&g, friend), (4, 2));
    assert_eq!(stats(&g, survivor), (4, 2));
    assert!(g.locate(victim).is_none());
}

#[test]
fn normal46_shadowflame_sacrifices_a_friend_and_hits_only_enemy_minions() {
    let mut g = prepared(21);
    let sacrifice = body(&mut g, ONE, "CS2_182");
    let untouched = body(&mut g, ONE, "CS2_120");
    let victim = body(&mut g, TWO, "CS2_120");
    let survivor = body(&mut g, TWO, "CS2_200");
    play(&mut g, "EX1_303", Some(InternalTarget::Minion(sacrifice)));
    assert!(g.locate(sacrifice).is_none());
    assert!(g.locate(victim).is_none());
    assert_eq!(stats(&g, survivor), (6, 3));
    assert_eq!(stats(&g, untouched), (2, 3));
    assert_eq!((g.p(ONE).health, g.p(TWO).health), (30, 30));
}

#[test]
fn normal46_pit_lord_play_deals_five_to_own_hero() {
    let mut g = prepared(22);
    let lord = play(&mut g, "EX1_313", None);
    assert_eq!(stats(&g, lord), (5, 6));
    assert_eq!((g.p(ONE).health, g.p(TWO).health), (25, 30));
    assert_eq!(g.p(ONE).mana, 6);
}

#[test]
fn normal46_summoning_portal_reduces_played_minion_costs_with_local_floor() {
    let mut g = prepared(23);
    let croc = give(&mut g, "CS2_120");
    let yeti = give(&mut g, "CS2_182");
    let wisp = give(&mut g, "CS2_231");
    let bolt = give(&mut g, "CS2_057");
    assert_eq!((cost(&g, croc), cost(&g, yeti), cost(&g, wisp)), (2, 4, 0));
    let portal = play(&mut g, "EX1_315", None);
    assert_eq!(stats(&g, portal), (0, 4));
    assert_eq!(g.def(&g.p(ONE).board[0].card.card).race, None);
    assert_eq!((cost(&g, croc), cost(&g, yeti), cost(&g, wisp)), (1, 2, 0));
    assert_eq!(cost(&g, bolt), 3);
    play_entity(&mut g, croc, None, None);
    assert_eq!(g.p(ONE).mana, 5);
    play_entity(&mut g, yeti, None, None);
    assert_eq!(g.p(ONE).mana, 3);
    play_entity(&mut g, wisp, None, None);
    assert_eq!(g.p(ONE).mana, 3);
    assert_eq!(g.p(ONE).board.len(), 4);
}

#[test]
fn normal46_doomguard_discards_two_then_attacks_immediately_with_charge() {
    let mut g = prepared(24);
    for card in ["CS2_120", "CS2_182", "CS2_231"] {
        give(&mut g, card);
    }
    let guard = give(&mut g, "EX1_310");
    let t = play_entity(&mut g, guard, None, None);
    assert_eq!(stats(&g, guard), (5, 7));
    assert_eq!(g.p(ONE).hand.len(), 1);
    let discarded = discards(&t[ONE.index()]);
    assert_eq!(discarded.len(), 2);
    assert_ne!(discarded[0], discarded[1]);
    assert!(discarded
        .iter()
        .all(|c| ["CS2_120", "CS2_182", "CS2_231"].contains(&c.0.as_str())));
    let attacker = Target::Minion(g.handle(ONE, guard));
    apply(
        &mut g,
        ONE,
        Action::Attack {
            attacker,
            defender: Target::Hero(TWO),
        },
    );
    assert_eq!(g.p(TWO).health, 25);
    assert_eq!(stats(&g, guard), (5, 7));
}

#[test]
fn normal46_bane_kill_summons_from_fixed_pool_without_battlecry() {
    let mut g = prepared(25);
    let def = g.def(&"EX1_320".into());
    let pool = def
        .effects
        .iter()
        .find_map(|effect| match effect {
            EffectOp::DamageAndSummonDemonIfKilled { amount: 2, demons } => Some(demons),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        pool.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
        BANE_POOL.to_vec()
    );
    let retained = give(&mut g, "CS2_182");
    let victim = body(&mut g, TWO, "CS2_231");
    let witness = body(&mut g, TWO, "CS2_182");
    play(&mut g, "EX1_320", Some(InternalTarget::Minion(victim)));
    assert!(g.locate(victim).is_none());
    assert_eq!(g.p(ONE).board.len(), 1);
    let summoned = &g.p(ONE).board[0];
    assert!(BANE_POOL.contains(&summoned.card.card.0.as_str()));
    assert_eq!(g.def(&summoned.card.card).race, Some(Race::Demon));
    assert_eq!(
        stats(&g, summoned.card.id),
        (
            u32::from(g.def(&summoned.card.card).attack),
            u32::from(g.def(&summoned.card.card).health)
        )
    );
    assert_eq!(ids(&g.p(ONE).hand), vec![retained]); // No Succubus battlecry.
    assert_eq!(g.p(ONE).max_mana, 10); // No Felguard battlecry.
    assert_eq!((g.p(ONE).health, g.p(TWO).health), (30, 30)); // No Imp/Infernal battlecry.
    assert_eq!(stats(&g, witness), (4, 5));
}

#[test]
fn normal46_dread_infernal_battlecry_hits_every_other_character_for_one() {
    let mut g = prepared(26);
    let friend = body(&mut g, ONE, "CS2_182");
    let enemy = body(&mut g, TWO, "CS2_120");
    let infernal = play(&mut g, "CS2_064", None);
    assert_eq!(stats(&g, infernal), (6, 6));
    assert_eq!(stats(&g, friend), (4, 4));
    assert_eq!(stats(&g, enemy), (2, 2));
    assert_eq!((g.p(ONE).health, g.p(TWO).health), (29, 29));
}

#[test]
fn normal46_siphon_soul_destroys_the_chosen_minion_and_heals_three() {
    let mut g = prepared(27);
    g.pm(ONE).health = 20;
    let victim = body(&mut g, TWO, "CS2_200");
    play(&mut g, "EX1_309", Some(InternalTarget::Minion(victim)));
    assert!(g.locate(victim).is_none());
    assert!(g.p(TWO).graveyard.iter().any(|c| c.id == victim));
    assert_eq!(g.p(ONE).health, 23);
    assert_eq!(g.p(ONE).mana, 4);
}

#[test]
fn normal46_twisting_nether_destroys_both_boards_not_heroes() {
    let mut g = prepared(28);
    let friend = body(&mut g, ONE, "CS2_200");
    let enemy = body(&mut g, TWO, "CS2_182");
    play(&mut g, "EX1_312", None);
    for p in PlayerId::ALL {
        assert!(g.p(p).board.is_empty());
        assert_eq!(g.p(p).health, 30);
    }
    assert!(g.p(ONE).graveyard.iter().any(|c| c.id == friend));
    assert!(g.p(TWO).graveyard.iter().any(|c| c.id == enemy));
    assert_eq!(g.p(ONE).mana, 2);
}

#[test]
fn normal46_jaraxxus_play_replaces_hero_with_fifteen_and_three_eight_weapon() {
    let mut g = prepared(29);
    g.pm(ONE).health = 7;
    let jaraxxus = play(&mut g, "EX1_323", None);
    assert!(g.locate(jaraxxus).is_none());
    assert!(g.p(ONE).board.is_empty());
    assert_eq!(g.p(ONE).health, 15);
    assert_eq!(g.hero_max_health(ONE), 15);
    assert_eq!(g.hero_race(ONE), Some(Race::Demon));
    assert_eq!(g.p(ONE).hero_card_id, Some("EX1_323h".into()));
    assert_eq!(g.p(ONE).hero_power_override, Some("EX1_tk33".into()));
    let weapon = g.p(ONE).weapon.as_ref().unwrap();
    assert_eq!(weapon.card.card.0, "EX1_323w");
    assert_eq!((g.def(&weapon.card.card).attack, weapon.durability), (3, 8));
    apply(
        &mut g,
        ONE,
        Action::Attack {
            attacker: Target::Hero(ONE),
            defender: Target::Hero(TWO),
        },
    );
    assert_eq!(g.p(TWO).health, 27);
    assert_eq!(g.p(ONE).weapon.as_ref().unwrap().durability, 7);
}

#[test]
fn normal46_inferno_power_spends_two_and_summons_a_six_six_demon() {
    let mut g = prepared(30);
    play(&mut g, "EX1_323", None);
    end(&mut g);
    end(&mut g);
    apply(&mut g, ONE, Action::UseHeroPower { target: None });
    assert_eq!(g.p(ONE).mana, 8);
    assert!(g.p(ONE).power_used);
    assert_eq!(g.p(ONE).board.len(), 1);
    let infernal = &g.p(ONE).board[0];
    assert_eq!(infernal.card.card.0, "EX1_tk34");
    assert_eq!(stats(&g, infernal.card.id), (6, 6));
    assert_eq!(g.def(&infernal.card.card).race, Some(Race::Demon));
    assert_eq!((g.p(ONE).health, g.p(TWO).health), (15, 30));
}

// Only this five-card batch is new; earlier full-batch drafts above are preserved.
mod first5 {
    use super::*;

    // Private rule-unit preparation, NOT legal-prefix, AI, replay, or disk evidence.
    // Shared game() still constructs legal v46 Mulligan; each tested play uses
    // play_entity -> apply -> legal_actions + Game::apply_for_both(PlayCard).
    fn first5_game(seed: u64) -> Game {
        assert_eq!(catalog().identity().release_id, "classic-4944-classes-v46");
        let g = prepared(seed);
        assert_eq!(g.state.phase, Phase::Playing);
        assert_eq!(g.active_player(), ONE);
        for p in PlayerId::ALL {
            assert!(g.p(p).hand.is_empty());
            assert!(g.p(p).board.is_empty());
            assert!(g.p(p).secrets.is_empty());
            assert_eq!((g.p(p).health, g.p(p).armor), (30, 0));
        }
        g
    }

    #[test]
    fn normal46_first5_ex1_319_flame_imp_play_self_damage_and_body() {
        let mut g = first5_game(46_319);
        let imp = give(&mut g, "EX1_319");
        assert_eq!(cost(&g, imp), 1);
        play_entity(&mut g, imp, None, Some(0));
        assert_eq!(stats(&g, imp), (3, 2));
        assert_eq!(g.p(ONE).board[0].card.id, imp);
        assert_eq!(g.p(ONE).board.len(), 1);
        assert_eq!((g.p(ONE).health, g.p(TWO).health), (27, 30));
        assert_eq!(g.p(ONE).mana, 9);
        assert!(g.p(ONE).hand.is_empty());
    }

    #[test]
    fn normal46_first5_ex1_313_pit_lord_play_self_damage_and_body() {
        let mut g = first5_game(46_313);
        let lord = give(&mut g, "EX1_313");
        assert_eq!(cost(&g, lord), 4);
        play_entity(&mut g, lord, None, Some(0));
        assert_eq!(stats(&g, lord), (5, 6));
        assert_eq!(g.p(ONE).board[0].card.id, lord);
        assert_eq!(g.p(ONE).board.len(), 1);
        assert_eq!((g.p(ONE).health, g.p(TWO).health), (25, 30));
        assert_eq!(g.p(ONE).mana, 6);
        assert!(g.p(ONE).hand.is_empty());
    }

    #[test]
    fn normal46_first5_cs2_057_shadow_bolt_play_hits_minion_for_four() {
        let mut g = first5_game(46_057);
        let target = body(&mut g, TWO, "CS2_182");
        assert_eq!(stats(&g, target), (4, 5));
        let bolt = give(&mut g, "CS2_057");
        play_entity(&mut g, bolt, Some(InternalTarget::Minion(target)), None);
        assert_eq!(stats(&g, target), (4, 1));
        assert_eq!(g.p(TWO).board.len(), 1);
        assert_eq!((g.p(ONE).health, g.p(TWO).health), (30, 30));
        assert_eq!(g.p(ONE).mana, 7);
        assert!(g.p(ONE).hand.is_empty());
    }

    #[test]
    fn normal46_first5_cs2_061_drain_life_play_damage_and_fixed_heal() {
        let mut g = first5_game(46_061);
        g.pm(ONE).health = 20;
        let target = body(&mut g, TWO, "CS2_182");
        assert_eq!(stats(&g, target), (4, 5));
        let drain = give(&mut g, "CS2_061");
        play_entity(&mut g, drain, Some(InternalTarget::Minion(target)), None);
        assert_eq!(stats(&g, target), (4, 3));
        assert_eq!((g.p(ONE).health, g.p(TWO).health), (22, 30));
        assert_eq!(g.p(ONE).mana, 7);
        assert!(g.p(ONE).hand.is_empty());
    }

    #[test]
    fn normal46_first5_ex1_308_soulfire_play_zero_cost_four_and_one_discard() {
        let mut g = first5_game(46_308);
        g.pm(ONE).mana = 0;
        for card in ["CS2_120", "CS2_182", "CS2_231"] {
            give(&mut g, card);
        }
        let candidates = g.p(ONE).hand.clone();
        let soul = give(&mut g, "EX1_308");
        assert_eq!(cost(&g, soul), 0);
        let t = play_entity(&mut g, soul, Some(InternalTarget::Hero(TWO)), None);
        assert_eq!((g.p(ONE).health, g.p(TWO).health), (30, 26));
        assert_eq!(g.p(ONE).mana, 0);
        assert_eq!(g.p(ONE).hand.len(), 2);
        let remaining = ids(&g.p(ONE).hand);
        assert!(!remaining.contains(&soul));
        assert!(remaining
            .iter()
            .all(|id| candidates.iter().any(|c| c.id == *id)));
        let removed: Vec<_> = candidates
            .iter()
            .filter(|c| !remaining.contains(&c.id))
            .collect();
        assert_eq!(removed.len(), 1);
        assert_eq!(discards(&t[ONE.index()]), vec![removed[0].card.clone()]);
        assert!(g.p(ONE).graveyard.iter().any(|c| c.id == removed[0].id));
    }
}
