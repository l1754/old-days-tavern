use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::tgt_polymorph().unwrap());
    let classes = [Class::Mage, Class::Warrior];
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
    game
}

fn play(game: &mut Game, actor: PlayerId, id: &str, position: Option<u8>) {
    set_active(game, actor);
    let card = hand(game, actor, id);
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    );
}

fn polymorph(game: &mut Game, actor: PlayerId, target: Target) {
    set_active(game, actor);
    let card = hand(game, actor, "CS2_022");
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    );
}

fn board_ids(game: &Game, p: PlayerId) -> Vec<String> {
    game.p(p)
        .board
        .iter()
        .map(|m| m.card.card.0.clone())
        .collect()
}

#[test]
fn polymorph_replaces_a_minion_without_a_death_or_a_summon() {
    let mut game = setup();
    play(&mut game, PlayerId::Two, "FP1_002", Some(0));
    let creeper = game.p(PlayerId::Two).board[0].card.id;
    let handle = game.handle(PlayerId::One, creeper);
    let before = game.observe(PlayerId::One).players[1].board[0].clone();
    set_active(&mut game, PlayerId::One);
    let spell = hand(&mut game, PlayerId::One, "CS2_022");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: spell,
            target: Some(Target::Minion(handle)),
            position: None,
            choice: None,
        },
    );
    // A transformation is neither a death nor a summon: no lizard rattle fires.
    assert_eq!(
        result
            .events
            .iter()
            .filter_map(|e| match e {
                PlayerEvent::Transformed { from, to, .. } => Some(format!("{}->{}", from.0, to.0)),
                PlayerEvent::Died { card, .. } => Some(format!("Died:{}", card.0)),
                PlayerEvent::Summoned { card, .. } => Some(format!("Summoned:{}", card.0)),
                _ => None,
            })
            .collect::<Vec<_>>(),
        ["FP1_002->CS2_tk1"]
    );
    assert_eq!(board_ids(&game, PlayerId::Two), ["CS2_tk1"]);
    assert_eq!(game.state.minions_died_this_turn, 0);
    assert!(game.p(PlayerId::Two).graveyard.is_empty());
    let sheep = &game.observe(PlayerId::One).players[1].board[0];
    assert_eq!((sheep.attack, sheep.health, sheep.max_health), (1, 1, 1));
    assert!(!sheep.taunt && !sheep.silenced && !sheep.frozen);
    // The replacement is a new entity in the same slot with the same public age.
    assert_ne!(sheep.handle, before.handle);
    assert_eq!(sheep.play_order, before.play_order);
    assert_eq!(
        sheep.summoned_this_turn, before.summoned_this_turn,
        "transformation is not a summon, so it keeps its age"
    );
}

#[test]
fn polymorph_detaches_keywords_damage_and_status() {
    let mut game = setup();
    play(&mut game, PlayerId::Two, "FP1_024", Some(0));
    play(&mut game, PlayerId::Two, "EX1_020", Some(1));
    {
        let board = &mut game.pm(PlayerId::Two).board;
        board[0].damage = 2;
        board[0].silenced = true;
        board[0].frozen = true;
        board[0].attacks = 1;
    }
    let ghoul = game.p(PlayerId::Two).board[0].card.id;
    let sunwalker = game.p(PlayerId::Two).board[1].card.id;
    let ghoul_handle = game.handle(PlayerId::One, ghoul);
    let sunwalker_handle = game.handle(PlayerId::One, sunwalker);
    polymorph(&mut game, PlayerId::One, Target::Minion(ghoul_handle));
    polymorph(&mut game, PlayerId::One, Target::Minion(sunwalker_handle));
    let board = &game.observe(PlayerId::One).players[1].board;
    assert_eq!(
        board
            .iter()
            .map(|m| m.card_id.0.as_str())
            .collect::<Vec<_>>(),
        ["CS2_tk1", "CS2_tk1"]
    );
    for sheep in board {
        // Full health, no taunt/divine shield, no silence, no freeze, but the
        // already-spent swing stays spent.
        assert_eq!((sheep.attack, sheep.health, sheep.max_health), (1, 1, 1));
        assert!(!sheep.taunt && !sheep.divine_shield && !sheep.silenced && !sheep.frozen);
    }
    assert_eq!(board[0].attacks_used, 1);
    assert_eq!(board[1].attacks_used, 0);
    assert_eq!(game.state.minions_died_this_turn, 0);
    // A mortally wounded minion that is transformed no longer dies.
    let mut lethal = setup();
    play(&mut lethal, PlayerId::Two, "FP1_024", Some(0));
    lethal.pm(PlayerId::Two).board[0].damage = 3;
    let ghoul = lethal.p(PlayerId::Two).board[0].card.id;
    let handle = lethal.handle(PlayerId::One, ghoul);
    polymorph(&mut lethal, PlayerId::One, Target::Minion(handle));
    assert_eq!(board_ids(&lethal, PlayerId::Two), ["CS2_tk1"]);
    assert_eq!(lethal.state.minions_died_this_turn, 0);
}

#[test]
fn polymorph_needs_level_twenty_one_and_rebuilds_in_hypotheses() {
    let content = Arc::new(game_content::tgt_polymorph().unwrap());
    let mage = game_content::fixed_deck_for(&content.identity().release_id, Class::Mage).unwrap();
    let warrior =
        game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior).unwrap();
    for ruleset in [TGT_WEAPON_DEATHRATTLE_RULESET, TGT_AOE_RULESET] {
        let mut manifest = content.manifest().clone();
        manifest.ruleset_id = ruleset.into();
        let forged =
            ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into())
                .unwrap();
        assert_eq!(semantics_for(&forged), None, "{ruleset}");
        assert!(matches!(
            Game::new(
                Arc::new(forged),
                GameConfig {
                    seed: 1,
                    classes: [Class::Mage, Class::Warrior],
                    decks: [mage.clone(), warrior.clone()],
                }
            ),
            Err(RuleError::UnsupportedRules)
        ));
    }

    let mut game = setup();
    play(&mut game, PlayerId::Two, "FP1_002", Some(0));
    let creeper = game.p(PlayerId::Two).board[0].card.id;
    let handle = game.handle(PlayerId::One, creeper);
    polymorph(&mut game, PlayerId::One, Target::Minion(handle));
    set_active(&mut game, PlayerId::One);
    let view = game.observe(PlayerId::One);
    assert_eq!(view.players[1].board[0].card_id.0, "CS2_tk1");
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: [
            vec!["CS2_231".into(); view.players[0].deck_count],
            vec!["CS2_231".into(); view.players[1].deck_count],
        ],
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 7,
    };
    let rebuilt = Game::from_hypothesis(game.content.clone(), &view, hidden).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
}
