use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup(actor: PlayerId, enemy_uses_axe: bool) -> Game {
    let content = Arc::new(game_content::tgt_weapon_draw().unwrap());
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
    for owner in [actor, actor.other()] {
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
        if owner != actor && enemy_uses_axe {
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

fn fill_hand(game: &mut Game, p: PlayerId, count: usize) {
    while game.p(p).hand.len() < count {
        let card = game.pm(p).deck.pop().expect("deck has spare cards");
        game.pm(p).hand.push(card);
    }
}

#[test]
fn harrison_draws_the_captured_durability_and_leaves_both_owners_in_place() {
    for actor in PlayerId::ALL {
        for enemy_uses_axe in [false, true] {
            let mut game = setup(actor, enemy_uses_axe);
            let card = hand(&mut game, actor, "EX1_558");
            let view = game.observe(actor);
            let enemy = &view.players[actor.other().index()];
            let durability = enemy.weapon.as_ref().unwrap().durability;
            assert_eq!(durability, if enemy_uses_axe { 1 } else { 2 });
            let own_weapon = view.players[actor.index()].weapon.clone();
            let deck_before = view.players[actor.index()].deck_count;
            let hand_before = view.hand.len();
            let grave_before = game.p(actor.other()).graveyard.len();
            let rng = game.state.rng.clone();
            assert!(view.legal_actions.iter().any(|a| matches!(
                a.action,
                Action::PlayCard { card: h, target: None, position: Some(0) , ..} if h == card
            )));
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
            let own = &after.players[actor.index()];
            assert!(after.players[actor.other().index()].weapon.is_none());
            assert_eq!(own.weapon, own_weapon);
            assert_eq!(own.deck_count, deck_before - usize::from(durability));
            assert_eq!(after.hand.len(), hand_before - 1 + usize::from(durability));
            assert_eq!(own.mana, view.players[actor.index()].mana - 5);
            assert_eq!(
                result
                    .events
                    .iter()
                    .filter(|e| matches!(e, PlayerEvent::WeaponBroken { .. }))
                    .count(),
                1
            );
            assert_eq!(
                result
                    .events
                    .iter()
                    .filter(|e| matches!(e, PlayerEvent::Drawn { .. }))
                    .count(),
                usize::from(durability)
            );
            assert!(!result
                .events
                .iter()
                .any(|e| matches!(e, PlayerEvent::Damaged { .. } | PlayerEvent::Died { .. })));
            assert_eq!(game.p(actor.other()).graveyard.len(), grave_before + 1);
            assert_eq!(game.state.minions_died_this_turn, 0);
            assert_eq!(game.state.rng, rng);
        }
    }
}

#[test]
fn missing_weapon_still_plays_the_body_without_events_or_draws() {
    let mut game = setup(PlayerId::One, false);
    game.pm(PlayerId::Two).weapon = None;
    let card = hand(&mut game, PlayerId::One, "EX1_558");
    let before = game.observe(PlayerId::One);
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
    let after = game.observe(PlayerId::One);
    assert_eq!(after.players[0].deck_count, before.players[0].deck_count);
    assert_eq!(after.hand.len(), before.hand.len() - 1);
    assert_eq!(after.players[0].board.len(), 1);
    assert!(!result.events.iter().any(|e| matches!(
        e,
        PlayerEvent::WeaponBroken { .. } | PlayerEvent::Drawn { .. }
    )));
}

#[test]
fn burn_and_fatigue_follow_the_captured_count_including_lethal_draws() {
    // Burned draw: hand 9 after paying the card, two draws, the second burns.
    let mut game = setup(PlayerId::One, false);
    let card = hand(&mut game, PlayerId::One, "EX1_558");
    fill_hand(&mut game, PlayerId::One, 10);
    game.refresh_handles();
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
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Burned { .. }))
            .count(),
        1
    );
    assert_eq!(game.observe(PlayerId::One).hand.len(), 10);
    assert_eq!(game.state.minions_died_this_turn, 0);

    // Lethal fatigue: both draws resolve, then the sequence checkpoint ends the game.
    let mut game = setup(PlayerId::One, false);
    let card = hand(&mut game, PlayerId::One, "EX1_558");
    game.pm(PlayerId::One).deck.clear();
    game.pm(PlayerId::One).fatigue = 2;
    game.pm(PlayerId::One).health = 6;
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
    assert_eq!(game.p(PlayerId::One).fatigue, 4);
    assert_eq!(game.p(PlayerId::One).health, -1);
    assert_eq!(game.outcome(), Some(Outcome::Winner(PlayerId::Two)));
    let sequence: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Damaged { amount, .. } => Some(*amount),
            PlayerEvent::WeaponBroken { .. } => Some(0),
            PlayerEvent::Finished { .. } => Some(9),
            _ => None,
        })
        .collect();
    assert_eq!(sequence, [0, 3, 4, 9]);
}

#[test]
fn level_sixteen_multi_draw_keeps_drawing_while_older_levels_stop_at_death() {
    // New semantics: Arcane Intellect finishes both lethally fatal fatigue draws.
    let content = Arc::new(game_content::tgt_weapon_draw().unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 9,
            classes: [Class::Mage, Class::Warrior],
            decks: [Class::Mage, Class::Warrior]
                .map(|c| game_content::fixed_deck_for("tgt-9786-weapon-draw-v1", c).unwrap()),
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    let card = hand(&mut game, PlayerId::One, "CS2_023");
    game.pm(PlayerId::One).deck.clear();
    game.pm(PlayerId::One).fatigue = 3;
    game.pm(PlayerId::One).health = 7;
    apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(game.p(PlayerId::One).fatigue, 5);
    assert_eq!(game.p(PlayerId::One).health, -2);
    assert_eq!(game.outcome(), Some(Outcome::Winner(PlayerId::Two)));

    // Legacy levels keep the early stop once the fatal checkpoint resolves.
    let content = Arc::new(game_content::classic_slice().unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 9,
            classes: [Class::Mage, Class::Warrior],
            decks: [Class::Mage, Class::Warrior].map(|c| game_content::fixed_deck(c).unwrap()),
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    let card = hand(&mut game, PlayerId::One, "CS2_023");
    game.pm(PlayerId::One).deck.clear();
    game.pm(PlayerId::One).fatigue = 3;
    game.pm(PlayerId::One).health = 4;
    apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(game.p(PlayerId::One).fatigue, 4);
    assert_eq!(game.outcome(), Some(Outcome::Winner(PlayerId::Two)));
}

#[test]
fn old_profiles_reject_the_new_effect_and_hypotheses_replay_it_faithfully() {
    let content = game_content::tgt_weapon_draw().unwrap();
    for ruleset in [TGT_WEAPON_BREAK_RULESET, WEAPON_BREAK_RULESET] {
        let mut manifest = content.manifest().clone();
        manifest.ruleset_id = ruleset.into();
        let forged =
            ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&forged), None);
    }

    let content = Arc::new(content);
    let mut game = setup(PlayerId::One, true);
    let card = hand(&mut game, PlayerId::One, "EX1_558");
    game.pm(PlayerId::One).deck.clear();
    game.pm(PlayerId::One).fatigue = 2;
    game.pm(PlayerId::One).health = 20;
    let view = game.observe(PlayerId::One);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: [vec![], vec!["CS2_231".into(); view.players[1].deck_count]],
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 7,
    };
    let mut simulation = Game::from_hypothesis(content.clone(), &view, hidden).unwrap();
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
    assert_eq!(
        game.p(PlayerId::One).fatigue,
        simulation.p(PlayerId::One).fatigue
    );
    assert_eq!(
        game.p(PlayerId::One).health,
        simulation.p(PlayerId::One).health
    );

    let mut forged = view.clone();
    forged.players[1].weapon.as_mut().unwrap().durability = 3;
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: [vec![], vec!["CS2_231".into(); forged.players[1].deck_count]],
        opponent_hand: vec!["CS2_231".into(); forged.players[1].hand_count],
        simulation_seed: 7,
    };
    assert!(Game::from_hypothesis(content, &forged, hidden).is_err());
}
