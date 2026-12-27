use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::tgt_slam().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Warrior {
            &[
                "EX1_391", "EX1_391", "EX1_402", "EX1_604", "CS2_142", "CS2_200", "EX1_096",
                "EX1_110",
            ]
        } else {
            &[
                "CS2_200", "EX1_008", "EX1_110", "FP1_024", "EX1_010", "FP1_008",
            ]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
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
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 8,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}
fn play(g: &mut Game, card: EntityHandle, id: EntityId) -> Transition {
    let target = Target::Minion(g.handle(PlayerId::One, id));
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    )
}
fn slam(g: &mut Game, id: EntityId) -> Transition {
    let card = hand(g, PlayerId::One, "EX1_391");
    play(g, card, id)
}

#[test]
fn surviving_target_draws_after_damage_and_friendly_triggers() {
    let mut g = setup();
    let smith = minion(&mut g, PlayerId::One, "EX1_402");
    let berserker = minion(&mut g, PlayerId::One, "EX1_604");
    let deck = g.p(PlayerId::One).deck.len();
    let card = hand(&mut g, PlayerId::One, "EX1_391");
    let before = g.p(PlayerId::One).hand.len();
    let remaining = g.p(PlayerId::One).deck.len();
    let mut same = g.clone();
    let transition = play(&mut g, card, smith);
    play(&mut same, card, smith);
    assert_eq!(g.full_information_digest(), same.full_information_digest());
    assert!(remaining <= deck);
    assert_eq!(g.p(PlayerId::One).deck.len(), remaining - 1);
    assert_eq!(g.p(PlayerId::One).hand.len(), before);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 2);
    assert_eq!(g.p(PlayerId::One).armor, 1);
    assert_eq!(g.attack_value(InternalTarget::Minion(berserker)), 3);
    let armor = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::ArmorGained { .. }))
        .unwrap();
    let draw = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Drawn { .. }))
        .unwrap();
    assert!(armor < draw);
}

#[test]
fn shield_counts_as_survival_but_spell_damage_can_turn_a_survivor_into_a_kill() {
    let mut g = setup();
    let shield = minion(&mut g, PlayerId::Two, "EX1_008");
    let transition = slam(&mut g, shield);
    assert!(g.locate(shield).is_some());
    assert!(transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::ShieldLost { .. })));
    assert!(transition.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Drawn {
            player: PlayerId::One,
            ..
        }
    )));
    let smith = minion(&mut g, PlayerId::One, "EX1_402");
    minion(&mut g, PlayerId::One, "CS2_142");
    g.pm(PlayerId::One).board[0].damage = 1;
    let transition = slam(&mut g, smith);
    assert!(g.locate(smith).is_none());
    assert!(!transition.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Drawn {
            player: PlayerId::One,
            ..
        }
    )));
}

#[test]
fn deathrattle_replacement_is_not_the_original_target_surviving() {
    let mut g = setup();
    let cairne = minion(&mut g, PlayerId::Two, "EX1_110");
    g.pm(PlayerId::Two).board[0].damage = 3;
    let transition = slam(&mut g, cairne);
    assert!(g.locate(cairne).is_none());
    assert_eq!(g.p(PlayerId::Two).board[0].card.card.0, "EX1_110t");
    assert!(!transition.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Drawn {
            player: PlayerId::One,
            ..
        }
    )));
}

#[test]
fn killed_friendly_hoarder_only_draws_its_deathrattle_card() {
    let mut g = setup();
    let hoarder = minion(&mut g, PlayerId::One, "EX1_096");
    let transition = slam(&mut g, hoarder);
    assert_eq!(
        transition
            .events
            .iter()
            .filter(|e| matches!(
                e,
                PlayerEvent::Drawn {
                    player: PlayerId::One,
                    ..
                }
            ))
            .count(),
        1
    );
    let death = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    let draw = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Drawn { .. }))
        .unwrap();
    assert!(death < draw);
}

#[test]
fn surviving_draw_uses_fatigue_after_new_armor_then_one_checkpoint() {
    for fatigue in [0, 1] {
        let mut g = setup();
        let smith = minion(&mut g, PlayerId::One, "EX1_402");
        let card = hand(&mut g, PlayerId::One, "EX1_391");
        let deck = std::mem::take(&mut g.pm(PlayerId::One).deck);
        g.pm(PlayerId::One).graveyard.extend(deck);
        g.pm(PlayerId::One).health = 1;
        g.pm(PlayerId::One).fatigue = fatigue;
        play(&mut g, card, smith);
        assert_eq!(g.p(PlayerId::One).fatigue, fatigue + 1);
        assert_eq!(g.p(PlayerId::One).health, if fatigue == 0 { 1 } else { 0 });
        assert_eq!(
            g.outcome(),
            if fatigue == 0 {
                None
            } else {
                Some(Outcome::Winner(PlayerId::Two))
            }
        );
    }
}

#[test]
fn a_full_legal_hand_has_room_for_the_draw_after_slam_is_paid() {
    let mut g = setup();
    let victim = minion(&mut g, PlayerId::Two, "CS2_200");
    let card = hand(&mut g, PlayerId::One, "EX1_391");
    while g.p(PlayerId::One).hand.len() < 10 {
        let c = g.pm(PlayerId::One).deck.pop().unwrap();
        g.pm(PlayerId::One).hand.push(c);
    }
    g.refresh_handles();
    let transition = play(&mut g, card, victim);
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert!(!transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Burned { .. })));
}

#[test]
fn illegal_hero_and_protected_target_do_not_spend_mana_or_rng_and_old_rules_reject_op() {
    let mut g = setup();
    let elusive = minion(&mut g, PlayerId::Two, "FP1_008");
    let card = hand(&mut g, PlayerId::One, "EX1_391");
    for target in [
        Target::Hero(PlayerId::Two),
        Target::Minion(g.handle(PlayerId::One, elusive)),
    ] {
        let before = g.state.clone();
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::PlayCard {
                        card,
                        target: Some(target),
                        position: None,
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(g.state, before);
    }
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v27".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}
