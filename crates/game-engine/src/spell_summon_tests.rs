use super::tests::{apply, begin, hand, set_active};
use super::*;

fn catalog() -> ContentCatalog {
    game_content::classic_class_spells().unwrap()
}

fn setup() -> Game {
    let mut decks = [
        game_content::fixed_deck(Class::Mage).unwrap(),
        game_content::fixed_deck(Class::Warrior).unwrap(),
    ];
    decks[0][0] = "CS2_027".into();
    let mut game = Game::new(
        Arc::new(catalog()),
        GameConfig {
            seed: 1,
            classes: [Class::Mage, Class::Warrior],
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    hand(&mut game, PlayerId::One, "CS2_027");
    game
}

#[test]
fn mirror_image_uses_available_slots_and_never_consumes_randomness() {
    for existing in [0, 6, 7] {
        let mut game = setup();
        for _ in 0..existing {
            game.summon_token(PlayerId::One, &CardId::from("CS2_120"), 0, &mut Vec::new());
        }
        let card = hand(&mut game, PlayerId::One, "CS2_027");
        let action = Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        };
        let before = game.full_information_digest();
        let rng = game.state.rng.clone();
        let next = game.state.next_entity;
        let legal = game
            .legal_actions(PlayerId::One)
            .iter()
            .any(|a| a.action == action);
        assert_eq!(legal, existing < 7);
        if existing == 7 {
            assert!(game
                .apply(
                    PlayerId::One,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action,
                    }
                )
                .is_err());
            assert_eq!(game.full_information_digest(), before);
        } else {
            apply(&mut game, PlayerId::One, action);
            let count = (7 - existing).min(2);
            assert_eq!(game.state.next_entity, next + count as u32);
            assert_eq!(game.p(PlayerId::One).board.len(), existing + count);
            let view = game.observe(PlayerId::One);
            for body in &view.players[0].board[existing..] {
                assert_eq!(body.card_id.0, "CS2_mirror");
                assert_eq!((body.attack, body.health), (0, 2));
                assert!(body.taunt);
                assert!(!body.can_attack);
            }
            let rebuilt = Game::from_hypothesis(
                game.content.clone(),
                &view,
                HiddenHypothesis {
                    opponent_secrets: Vec::new(),
                    decks: std::array::from_fn(|i| {
                        vec!["CS2_231".into(); view.players[i].deck_count]
                    }),
                    opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
                    simulation_seed: 9,
                },
            )
            .unwrap();
            assert_eq!(rebuilt.observe(PlayerId::One), view);
        }
        assert_eq!(game.state.rng, rng);
    }
}

#[test]
fn spell_summon_rejects_old_semantics_and_invalid_references() {
    let content = catalog();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = EQUIP_RULESET.into();
    let old =
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap();
    assert!(semantics_for(&old).is_none());
    for count in [0, 31] {
        let mut cards = content.cards().clone();
        cards.get_mut(&CardId::from("CS2_027")).unwrap().effects = vec![EffectOp::SummonToken {
            card: "CS2_mirror".into(),
            count,
        }];
        assert!(
            ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into())
                .is_err()
        );
    }
    let mut cards = content.cards().clone();
    cards
        .get_mut(&CardId::from("CS2_mirror"))
        .unwrap()
        .collectible = true;
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
    let mut cards = content.cards().clone();
    cards.get_mut(&CardId::from("CS2_027")).unwrap().effects = vec![EffectOp::SummonToken {
        card: "missing".into(),
        count: 2,
    }];
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
}

#[test]
fn execute_filters_targets_and_destroys_through_shield_with_deathrattle() {
    let mut decks = [
        game_content::fixed_deck(Class::Warrior).unwrap(),
        game_content::fixed_deck(Class::Mage).unwrap(),
    ];
    decks[0][0] = "CS2_108".into();
    let mut game = Game::new(
        Arc::new(catalog()),
        GameConfig {
            seed: 4,
            classes: [Class::Warrior, Class::Mage],
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    let card = hand(&mut game, PlayerId::One, "CS2_108");
    for owner in [PlayerId::One, PlayerId::Two, PlayerId::Two, PlayerId::Two] {
        game.summon_token(owner, &CardId::from("EX1_556"), 0, &mut Vec::new());
    }
    game.pm(PlayerId::One).board[0].damage = 1;
    game.pm(PlayerId::Two).board[0].damage = 1;
    game.pm(PlayerId::Two).board[0].divine_shield = true;
    game.pm(PlayerId::Two).board[1].damage = 1;
    game.pm(PlayerId::Two).board[1].stealth = true;
    game.refresh_handles();
    let valid_id = game.p(PlayerId::Two).board[0].card.id;
    let valid = Target::Minion(game.handle(PlayerId::One, valid_id));
    let own = Target::Minion(game.handle(PlayerId::One, game.p(PlayerId::One).board[0].card.id));
    let full = Target::Minion(game.handle(PlayerId::One, game.p(PlayerId::Two).board[2].card.id));
    let choices: Vec<_> = game
        .legal_actions(PlayerId::One)
        .into_iter()
        .filter_map(|a| match a.action {
            Action::PlayCard {
                card: c, target, ..
            } if c == card => target,
            _ => None,
        })
        .collect();
    assert_eq!(choices, vec![valid]);
    let rng = game.state.rng.clone();
    for target in [own, full, Target::Hero(PlayerId::Two)] {
        let digest = game.full_information_digest();
        assert!(game
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::PlayCard {
                        card,
                        target: Some(target),
                        position: None,
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(game.full_information_digest(), digest);
    }
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(valid),
            position: None,
            choice: None,
        },
    );
    assert!(game.locate(valid_id).is_none());
    assert_eq!(game.state.minions_died_this_turn, 1);
    assert!(game
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.card.0 == "skele21"));
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    assert_eq!(game.state.rng, rng);
}
