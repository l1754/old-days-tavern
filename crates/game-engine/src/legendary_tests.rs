use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn config(content: &ContentCatalog, classes: [Class; 2]) -> GameConfig {
    GameConfig {
        seed: 4944,
        classes,
        decks: classes
            .map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap()),
    }
}

fn setup() -> Game {
    let content = Arc::new(game_content::tgt_legendary().unwrap());
    let mut cfg = config(&content, [Class::Mage; 2]);
    for deck in &mut cfg.decks {
        for id in ["CS2_142", "CS2_200", "EX1_032"] {
            if !deck.contains(&id.into()) {
                let slot = deck
                    .iter()
                    .position(|c| {
                        ![
                            "EX1_563", "FP1_010", "CS2_203", "CS2_029", "CS2_142", "CS2_200",
                            "EX1_032",
                        ]
                        .contains(&c.0.as_str())
                    })
                    .unwrap();
                deck[slot] = id.into();
            }
        }
    }
    let mut game = Game::new(content, cfg).unwrap();
    begin(&mut game);
    game
}

#[test]
fn singleton_limits_share_deck_inspection_construction_and_public_choices() {
    for content in [
        game_content::classic_legendary().unwrap(),
        game_content::tgt_legendary().unwrap(),
    ] {
        let content = Arc::new(content);
        for class in [Class::Mage, Class::Warrior] {
            let rules = deck_rules(&content, class).unwrap();
            let cfg = config(&content, [class, class]);
            for id in ["EX1_563", "FP1_010"] {
                if content.card(&id.into()).is_none() {
                    continue;
                }
                assert_eq!(
                    rules
                        .choices
                        .iter()
                        .find(|c| c.card_id.0 == id)
                        .unwrap()
                        .max_copies,
                    1
                );
                assert_eq!(cfg.decks[0].iter().filter(|c| c.0 == id).count(), 1);
                assert!(inspect_deck(&content, class, &cfg.decks[0]).is_empty());
                let mut bad = cfg.clone();
                let slot = bad.decks[0].iter().position(|c| c.0 != id).unwrap();
                bad.decks[0][slot] = id.into();
                assert_eq!(
                    inspect_deck(&content, class, &bad.decks[0]),
                    vec![DeckIssue::TooManyCopies {
                        card: id.into(),
                        limit: 1,
                        count: 2
                    }]
                );
                assert!(matches!(
                    Game::new(content.clone(), bad),
                    Err(RuleError::InvalidDeck)
                ));
            }
            assert!(Game::new(content.clone(), cfg).is_ok());
            assert_eq!(
                rules
                    .choices
                    .iter()
                    .find(|c| c.card_id.0 == "EX1_170")
                    .unwrap()
                    .max_copies,
                2
            );
        }
    }
}

#[test]
fn malygos_stacks_spell_power_for_its_owner_only_and_silence_removes_five() {
    for actor in PlayerId::ALL {
        let mut game = setup();
        set_active(&mut game, actor);
        minion(&mut game, actor, "EX1_563");
        minion(&mut game, actor, "CS2_142");
        minion(&mut game, actor.other(), "EX1_563");
        assert_eq!(game.observe(actor).players[actor.index()].spell_damage, 6);
        let fireball = hand(&mut game, actor, "CS2_029");
        let result = apply(
            &mut game,
            actor,
            Action::PlayCard {
                card: fireball,
                target: Some(Target::Hero(actor.other())),
                position: None,
                choice: None,
            },
        );
        assert!(result.events.iter().any(|e| matches!(e, PlayerEvent::Damaged { target: Target::Hero(p), amount: 12, .. } if *p == actor.other())));
        let result = apply(
            &mut game,
            actor,
            Action::UseHeroPower {
                target: Some(Target::Hero(actor.other())),
            },
        );
        assert!(result
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::Damaged { amount: 1, .. })));
        let source = game.observe(actor).players[actor.index()]
            .board
            .iter()
            .find(|m| m.card_id.0 == "EX1_563")
            .unwrap()
            .handle;
        let owl = hand(&mut game, actor, "CS2_203");
        apply(
            &mut game,
            actor,
            Action::PlayCard {
                card: owl,
                target: Some(Target::Minion(source)),
                position: Some(0),
                choice: None,
            },
        );
        let view = game.observe(actor);
        assert_eq!(view.players[actor.index()].spell_damage, 1);
        assert_eq!(view.players[actor.other().index()].spell_damage, 5);
        apply(&mut game, actor, Action::EndTurn);
        apply(&mut game, actor.other(), Action::EndTurn);
        let fireball = hand(&mut game, actor, "CS2_029");
        let result = apply(
            &mut game,
            actor,
            Action::PlayCard {
                card: fireball,
                target: Some(Target::Hero(actor.other())),
                position: None,
                choice: None,
            },
        );
        assert!(result
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::Damaged { amount: 7, .. })));
        assert_eq!(game.p(actor.other()).health, 10);
    }
}

#[test]
fn maexxna_uses_normal_combat_poison_and_both_players_can_control_the_same_legendary() {
    let mut game = setup();
    set_active(&mut game, PlayerId::One);
    minion(&mut game, PlayerId::One, "EX1_563");
    let spider = minion(&mut game, PlayerId::One, "FP1_010");
    let ogre = minion(&mut game, PlayerId::Two, "CS2_200");
    let action = Action::Attack {
        attacker: Target::Minion(game.handle(PlayerId::One, spider)),
        defender: Target::Minion(game.handle(PlayerId::One, ogre)),
    };
    let result = apply(&mut game, PlayerId::One, action);
    assert!(game.locate(ogre).is_none());
    assert_eq!(game.p(PlayerId::One).board[1].damage, 6);
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { amount: 2, .. })));
    assert_eq!(game.state.minions_died_this_turn, 1);

    let mut game = setup();
    set_active(&mut game, PlayerId::One);
    let one = minion(&mut game, PlayerId::One, "FP1_010");
    let two = minion(&mut game, PlayerId::Two, "FP1_010");
    let action = Action::Attack {
        attacker: Target::Minion(game.handle(PlayerId::One, one)),
        defender: Target::Minion(game.handle(PlayerId::One, two)),
    };
    apply(&mut game, PlayerId::One, action);
    assert!(game.p(PlayerId::One).board.is_empty() && game.p(PlayerId::Two).board.is_empty());
    assert_eq!(game.state.minions_died_this_turn, 2);
}

#[test]
fn rarity_metadata_requires_the_new_declared_profile_without_relabeling_old_definitions() {
    let content = game_content::tgt_legendary().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = TGT_POISONOUS_RULESET.into();
    let mut cards = content.cards().clone();
    let unsupported =
        ContentCatalog::checked_parts(manifest.clone(), cards.clone(), "test".into()).unwrap();
    assert_eq!(semantics_for(&unsupported), None);
    for def in cards.values_mut() {
        def.rarity = None;
    }
    let old_shape = ContentCatalog::checked_parts(manifest, cards, "test".into()).unwrap();
    assert_eq!(
        semantics_for(&old_shape),
        Some(TGT_POISONOUS_SEMANTICS_VERSION)
    );
    assert!(game_content::tgt_poisonous()
        .unwrap()
        .cards()
        .values()
        .all(|c| c.rarity.is_none()));
}
