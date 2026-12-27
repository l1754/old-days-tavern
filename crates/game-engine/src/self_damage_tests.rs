use super::tests::{begin, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_acolyte().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "EX1_007", "EX1_007", "EX1_402", "EX1_402", "EX1_604", "EX1_604", "EX1_400", "CS2_114",
            "CS2_231", "CS2_231", "EX1_008",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for option in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == option.card_id).count()
                    < usize::from(option.max_copies)
            {
                deck.push(option.card_id.clone());
            }
        }
        deck
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 1,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

#[test]
fn self_draw_ignores_other_targets_shield_and_zero_but_counts_lethal() {
    let mut g = setup();
    let id = minion(&mut g, PlayerId::One, "EX1_007");
    let other = minion(&mut g, PlayerId::One, "EX1_008");
    let mut e = Vec::new();
    let deck = g.p(PlayerId::One).deck.len();
    g.damage(InternalTarget::Minion(id), 0, None, &mut e);
    g.pm(PlayerId::One).board[0].divine_shield = true;
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    g.damage(InternalTarget::Minion(other), 1, None, &mut e);
    g.damage(InternalTarget::Hero(PlayerId::One), 1, None, &mut e);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck);
    g.damage(InternalTarget::Minion(id), 10, None, &mut e);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 1);
    assert!(g.locate(id).is_some());
    g.checkpoint(&mut e);
    assert!(g.locate(id).is_none());
}
#[test]
fn self_draw_fatigue_finishes_all_lethal_sources_without_recursion() {
    let mut g = setup();
    let a = minion(&mut g, PlayerId::One, "EX1_007");
    let b = minion(&mut g, PlayerId::One, "EX1_007");
    g.pm(PlayerId::One).deck.clear();
    g.pm(PlayerId::One).health = 1;
    let mut e = Vec::new();
    g.damage_batch(
        &[InternalTarget::Minion(a), InternalTarget::Minion(b)],
        3,
        None,
        &mut e,
    );
    assert_eq!(g.p(PlayerId::One).fatigue, 2);
    assert_eq!(g.p(PlayerId::One).health, -2);
    assert!(g.locate(a).is_some() && g.locate(b).is_some());
    g.checkpoint(&mut e);
    assert!(g.locate(a).is_none() && g.locate(b).is_none());
}
#[test]
fn self_draw_silence_and_control_use_current_controller() {
    let mut g = setup();
    let a = minion(&mut g, PlayerId::One, "EX1_007");
    let mut m = g.pm(PlayerId::One).board.remove(0);
    m.silenced = true;
    g.pm(PlayerId::Two).board.push(m);
    let mut e = Vec::new();
    let n = g.p(PlayerId::Two).deck.len();
    g.damage(InternalTarget::Minion(a), 1, None, &mut e);
    assert_eq!(g.p(PlayerId::Two).deck.len(), n);
    g.pm(PlayerId::Two).board[0].silenced = false;
    g.damage(InternalTarget::Minion(a), 1, None, &mut e);
    assert_eq!(g.p(PlayerId::Two).deck.len(), n - 1);
}
#[test]
fn self_draw_full_hand_burns_and_each_positive_hit_draws_once() {
    let mut g = setup();
    let a = minion(&mut g, PlayerId::One, "EX1_007");
    while g.p(PlayerId::One).hand.len() < 10 {
        let c = g.pm(PlayerId::One).deck.pop().unwrap();
        g.pm(PlayerId::One).hand.push(c);
    }
    let n = g.p(PlayerId::One).deck.len();
    let mut e = Vec::new();
    g.damage(InternalTarget::Minion(a), 1, None, &mut e);
    g.damage(InternalTarget::Minion(a), 1, None, &mut e);
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert_eq!(g.p(PlayerId::One).deck.len(), n - 2);
    assert_eq!(
        e.iter()
            .filter(|x| matches!(x, Event::Burned(PlayerId::One, ..)))
            .count(),
        2
    );
}

#[test]
fn self_draw_source_order_controls_fatigue_armor_interaction() {
    for draw_first in [true, false] {
        let mut g = setup();
        let a = minion(&mut g, PlayerId::One, "EX1_007");
        let smith = minion(&mut g, PlayerId::One, "EX1_402");
        g.pm(PlayerId::One).board[0].play_order = if draw_first { 1 } else { 2 };
        g.pm(PlayerId::One).board[1].play_order = if draw_first { 2 } else { 1 };
        g.pm(PlayerId::One).deck.clear();
        let mut e = Vec::new();
        g.damage(InternalTarget::Minion(a), 1, None, &mut e);
        assert_eq!(g.p(PlayerId::One).health, if draw_first { 29 } else { 30 });
        assert_eq!(g.p(PlayerId::One).armor, if draw_first { 1 } else { 0 });
        assert!(g.locate(smith).is_some());
    }
}

fn gurubashi_setup() -> (Game, EntityId) {
    let mut g = setup();
    g.content = Arc::new(game_content::classic_gurubashi().unwrap());
    g.summon_token(PlayerId::One, &"EX1_399".into(), 0, &mut Vec::new());
    let id = g.p(PlayerId::One).board[0].card.id;
    (g, id)
}
#[test]
fn gurubashi_per_hit_bonus_survives_full_heal_and_control_not_transform() {
    let (mut g, id) = gurubashi_setup();
    let mut e = Vec::new();
    g.damage(InternalTarget::Minion(id), 2, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 5);
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 8);
    g.heal(InternalTarget::Minion(id), 30, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 8);
    let m = g.pm(PlayerId::One).board.remove(0);
    g.pm(PlayerId::Two).board.push(m);
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 11);
    g.summon_token(PlayerId::One, &"EX1_399".into(), 0, &mut e);
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 2);
    g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut e);
    assert_eq!(g.p(PlayerId::Two).board[0].attack_bonus, 0);
}
#[test]
fn gurubashi_self_only_zero_shield_silence_and_lethal() {
    let (mut g, id) = gurubashi_setup();
    let other = minion(&mut g, PlayerId::One, "EX1_008");
    let mut e = Vec::new();
    g.damage(InternalTarget::Minion(other), 1, None, &mut e);
    g.damage(InternalTarget::Hero(PlayerId::One), 1, None, &mut e);
    g.damage(InternalTarget::Minion(id), 0, None, &mut e);
    g.pm(PlayerId::One).board[0].divine_shield = true;
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 2);
    g.damage(InternalTarget::Minion(id), 7, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 5);
    g.checkpoint(&mut e);
    assert!(g.locate(id).is_none());
    let (mut g, id) = gurubashi_setup();
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 2);
    assert!(g.locate(id).is_some());
}

#[test]
fn self_trigger_capabilities_are_rejected_by_older_rules_and_illegal_actions_are_atomic() {
    let g = setup();
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v42".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "mislabelled".into())
            .unwrap();
    let config = GameConfig {
        seed: 1,
        classes: [Class::Warrior; 2],
        decks: [
            game_content::fixed_deck_for("classic-4944-acolyte-v1", Class::Warrior).unwrap(),
            game_content::fixed_deck_for("classic-4944-acolyte-v1", Class::Warrior).unwrap(),
        ],
    };
    assert!(Game::new(Arc::new(old), config).is_err());
    let mut g = setup();
    let card = super::tests::hand(&mut g, PlayerId::One, "EX1_007");
    let before = g.state.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::Two)),
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.state, before);
}
