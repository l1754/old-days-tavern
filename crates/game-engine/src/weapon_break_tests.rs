use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup(actor: PlayerId, enemy_weapon: bool) -> Game {
    let content = Arc::new(game_content::tgt_weapon_break().unwrap());
    let classes = [Class::Warrior; 2];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 4944,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    for owner in [actor.other(), actor] {
        if owner != actor && !enemy_weapon {
            continue;
        }
        set_active(&mut game, owner);
        let axe = hand(&mut game, owner, "CS2_106");
        apply(
            &mut game,
            owner,
            Action::PlayCard {
                card: axe,
                target: None,
                position: None,
                choice: None,
            },
        );
        if owner != actor {
            apply(
                &mut game,
                owner,
                Action::Attack {
                    attacker: Target::Hero(owner),
                    defender: Target::Hero(actor),
                },
            );
        }
    }
    set_active(&mut game, actor);
    game
}

#[test]
fn ooze_only_destroys_the_opponents_current_weapon_and_has_no_target_or_damage() {
    for actor in PlayerId::ALL {
        for equipped in [false, true] {
            let mut game = setup(actor, equipped);
            game.pm(actor.other()).frozen = true;
            game.pm(actor.other()).armor = 4;
            let card = hand(&mut game, actor, "EX1_066");
            let view = game.observe(actor);
            assert!(view
                .legal_actions
                .iter()
                .filter(|a| matches!(a.action, Action::PlayCard { card: h, .. } if h == card))
                .all(|a| matches!(a.action, Action::PlayCard { target: None, .. })));
            let digest = game.full_information_digest();
            assert!(game
                .apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::PlayCard {
                            card,
                            target: Some(Target::Hero(actor.other())),
                            position: Some(0),
                            choice: None,
                        }
                    }
                )
                .is_err());
            assert_eq!(game.full_information_digest(), digest);
            let rng = game.state.rng.clone();
            let grave = game.p(actor.other()).graveyard.len();
            let result = apply(
                &mut game,
                actor,
                Action::PlayCard {
                    card,
                    target: None,
                    position: Some(0),
                    choice: None,
                },
            );
            let after = game.observe(actor);
            assert!(after.players[actor.other().index()].weapon.is_none());
            assert_eq!(
                after.players[actor.index()].weapon,
                view.players[actor.index()].weapon
            );
            assert_eq!(
                after.players[actor.other().index()].health,
                view.players[actor.other().index()].health
            );
            assert!(after.players[actor.other().index()].frozen);
            assert_eq!(after.players[actor.other().index()].armor, 4);
            assert_eq!(
                after.players[actor.other().index()].hero_attacks_used,
                view.players[actor.other().index()].hero_attacks_used
            );
            assert_eq!(
                after.players[actor.index()].mana,
                view.players[actor.index()].mana - 2
            );
            assert_eq!(
                game.p(actor.other()).graveyard.len(),
                grave + usize::from(equipped)
            );
            assert_eq!(game.state.minions_died_this_turn, 0);
            assert_eq!(game.state.rng, rng);
            assert_eq!(result.events.iter().filter(|e| matches!(e, PlayerEvent::WeaponBroken { player } if *player == actor.other())).count(), usize::from(equipped));
            assert!(!result.events.iter().any(|e| matches!(
                e,
                PlayerEvent::Damaged { .. } | PlayerEvent::Died { .. } | PlayerEvent::Drawn { .. }
            )));
        }
    }
}

#[test]
fn already_broken_weapon_cannot_be_destroyed_a_second_time() {
    let mut game = setup(PlayerId::One, true);
    set_active(&mut game, PlayerId::Two);
    game.pm(PlayerId::Two).hero_attacks = 0;
    let broken = apply(
        &mut game,
        PlayerId::Two,
        Action::Attack {
            attacker: Target::Hero(PlayerId::Two),
            defender: Target::Hero(PlayerId::One),
        },
    );
    assert!(broken.events.iter().any(|e| matches!(
        e,
        PlayerEvent::WeaponBroken {
            player: PlayerId::Two
        }
    )));
    let grave = game.p(PlayerId::Two).graveyard.len();
    set_active(&mut game, PlayerId::One);
    let card = hand(&mut game, PlayerId::One, "EX1_066");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::WeaponBroken { .. })));
    assert_eq!(game.p(PlayerId::Two).graveyard.len(), grave);
}

#[test]
fn hypotheses_keep_weapon_durability_and_old_profiles_reject_new_destruction() {
    let mut game = setup(PlayerId::One, true);
    let card = hand(&mut game, PlayerId::One, "EX1_066");
    let view = game.observe(PlayerId::One);
    assert_eq!(view.players[1].weapon.as_ref().unwrap().durability, 1);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 7,
    };
    let mut simulation = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    let action = Action::PlayCard {
        card,
        target: None,
        position: Some(0),
        choice: None,
    };
    apply(&mut game, PlayerId::One, action.clone());
    apply(&mut simulation, PlayerId::One, action);
    assert_eq!(
        game.observe(PlayerId::One),
        simulation.observe(PlayerId::One)
    );
    let mut manifest = game.content.manifest().clone();
    manifest.ruleset_id = TGT_LEGENDARY_RULESET.into();
    let mut cards = game.content.cards().clone();
    let old =
        ContentCatalog::checked_parts(manifest.clone(), cards.clone(), "test".into()).unwrap();
    assert_eq!(semantics_for(&old), None);
    cards.get_mut(&"EX1_066".into()).unwrap().effects.clear();
    let old_shape = ContentCatalog::checked_parts(manifest, cards, "test".into()).unwrap();
    assert_eq!(
        semantics_for(&old_shape),
        Some(TGT_LEGENDARY_SEMANTICS_VERSION)
    );
}
