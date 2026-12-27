use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    setup_with(game_content::classic_battlecry_summon().unwrap())
}
fn setup_with(content: ContentCatalog) -> Game {
    let content = Arc::new(content);
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = vec!["CS2_196".into(), "EX1_025".into()];
        for id in ["EX1_506", "CS2_151"] {
            if content.card(&id.into()).is_some() {
                deck.push(id.into());
            }
        }
        for choice in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == choice.card_id).count()
                    < usize::from(choice.max_copies)
            {
                deck.push(choice.card_id.clone());
            }
        }
        deck
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 3,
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
fn battlecry_summon_places_token_right_of_played_source_at_every_slot() {
    for (source, token) in [("CS2_196", "CS2_boar"), ("EX1_025", "EX1_025t")] {
        for position in 0..=4 {
            let mut g = setup();
            for _ in 0..4 {
                g.summon_token(PlayerId::One, &"CS2_120".into(), 0, &mut vec![]);
            }
            let card = hand(&mut g, PlayerId::One, source);
            let rng = g.state.rng.clone();
            let next = g.state.next_entity;
            let action = Action::PlayCard {
                card,
                target: None,
                position: Some(position),
                choice: None,
            };
            assert!(g
                .legal_actions(PlayerId::One)
                .iter()
                .any(|a| a.action == action));
            apply(&mut g, PlayerId::One, action);
            let board = &g.p(PlayerId::One).board;
            let body = &board[usize::from(position)];
            let kid = &board[usize::from(position) + 1];
            assert_eq!(body.card.card.0, source);
            assert_eq!(kid.card.card.0, token);
            assert_eq!(g.state.next_entity, next + 1);
            assert!(kid.play_order > body.play_order);
            assert_eq!(kid.summoned_turn, g.state.turn);
            assert!(!g.ready(PlayerId::One, kid));
            assert_eq!(g.state.rng, rng);
            assert_eq!(g.p(PlayerId::Two).board.len(), 0);
        }
    }
}
#[test]
fn battlecry_summon_six_slots_accepts_body_without_token_seven_is_atomic_failure() {
    for existing in [5, 6, 7] {
        let mut g = setup();
        for _ in 0..existing {
            g.summon_token(PlayerId::One, &"CS2_120".into(), 0, &mut vec![]);
        }
        let card = hand(&mut g, PlayerId::One, "CS2_196");
        let before = g.full_information_digest();
        let rng = g.state.rng.clone();
        let next = g.state.next_entity;
        let action = Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        };
        assert_eq!(
            g.legal_actions(PlayerId::One)
                .iter()
                .any(|a| a.action == action),
            existing < 7
        );
        if existing == 7 {
            assert!(g
                .apply(
                    PlayerId::One,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action
                    }
                )
                .is_err());
            assert_eq!(g.full_information_digest(), before);
        } else {
            apply(&mut g, PlayerId::One, action);
            assert_eq!(g.p(PlayerId::One).board.len(), 7);
            assert_eq!(g.state.next_entity, next + u32::from(existing == 5));
            assert_eq!(
                g.p(PlayerId::One)
                    .board
                    .iter()
                    .filter(|m| m.card.card.0 == "CS2_boar")
                    .count(),
                usize::from(existing == 5)
            );
        }
        assert_eq!(g.state.rng, rng);
    }
}
#[test]
fn battlecry_summon_not_triggered_by_summon_and_invalid_target_is_atomic() {
    let mut g = setup();
    let mut events = vec![];
    g.summon_token(PlayerId::One, &"CS2_196".into(), 0, &mut events);
    assert_eq!(g.p(PlayerId::One).board.len(), 1);
    let id = g.p(PlayerId::One).board[0].card.id;
    g.transform_minion(InternalTarget::Minion(id), &"EX1_025".into(), &mut events);
    assert_eq!(g.p(PlayerId::One).board.len(), 1);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_025");
    let card = hand(&mut g, PlayerId::One, "EX1_025");
    let before = g.full_information_digest();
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
    assert_eq!(g.full_information_digest(), before);
}
#[test]
fn battlecry_summon_new_content_rejected_by_old_profile() {
    let catalog = game_content::classic_battlecry_summon().unwrap();
    let mut manifest = catalog.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v47".into();
    let content =
        ContentCatalog::checked_parts(manifest, catalog.cards().clone(), "synthetic".into())
            .unwrap();
    assert!(semantics_for(&content).is_none());
}

#[test]
fn battlecry_summon_reused_bodies_keep_zero_cost_scout_and_squire_stats() {
    for (id, token, attack, health) in [("EX1_506", "EX1_506a", 1, 1), ("CS2_151", "CS2_152", 2, 2)]
    {
        for existing in [0, 5, 6] {
            let mut g = setup_with(game_content::classic_battlecry_summon_bodies().unwrap());
            for _ in 0..existing {
                g.summon_token(PlayerId::One, &"CS2_120".into(), 0, &mut vec![]);
            }
            let card = hand(&mut g, PlayerId::One, id);
            let next = g.state.next_entity;
            let rng = g.state.rng.clone();
            apply(
                &mut g,
                PlayerId::One,
                Action::PlayCard {
                    card,
                    target: None,
                    position: Some(0),
                    choice: None,
                },
            );
            if existing < 6 {
                let kid = &g.p(PlayerId::One).board[1];
                assert_eq!(kid.card.card.0, token);
                assert_eq!(
                    (g.minion_attack(kid), g.minion_max_health(kid)),
                    (attack, health)
                );
                assert!(!g.ready(PlayerId::One, kid));
            }
            assert_eq!(g.p(PlayerId::One).board.len(), (existing + 2).min(7));
            assert_eq!(g.state.next_entity, next + u32::from(existing < 6));
            assert_eq!(g.state.rng, rng);
        }
    }
}
