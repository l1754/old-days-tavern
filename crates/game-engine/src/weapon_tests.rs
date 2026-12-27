use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup_with(extras: &[(&str, PlayerId, usize)]) -> Game {
    let content = Arc::new(game_content::tgt_weapon_deathrattle().unwrap());
    let classes = [Class::Warrior; 2];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    for (id, owner, index) in extras {
        decks[owner.index()][*index] = (*id).into();
    }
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

/// Hands the turn to `actor` with a fresh hero swing.
fn take_turn(game: &mut Game, actor: PlayerId) {
    set_active(game, actor);
    game.pm(actor).hero_attacks = 0;
}

fn board_ids(game: &Game, p: PlayerId) -> Vec<String> {
    game.p(p)
        .board
        .iter()
        .map(|m| m.card.card.0.clone())
        .collect()
}

fn trace(result: &Transition) -> Vec<String> {
    result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Died { owner, card } => Some(format!("Died:{}@{owner:?}", card.0)),
            PlayerEvent::Summoned { owner, card, .. } => {
                Some(format!("Summoned:{}@{owner:?}", card.0))
            }
            PlayerEvent::WeaponBroken { player } => Some(format!("Broken@{player:?}")),
            PlayerEvent::Damaged { amount, .. } => Some(format!("Damage:{amount}")),
            _ => None,
        })
        .collect()
}

/// Equips Death's Bite and leaves its durability at one so a single swing
/// breaks it inside the same action as the combat damage.
fn equip_ready_axe(game: &mut Game) {
    play(game, PlayerId::One, "FP1_021", None);
    game.pm(PlayerId::One).weapon.as_mut().unwrap().durability = 1;
    take_turn(game, PlayerId::One);
}

#[test]
fn broken_weapon_sweeps_and_never_counts_as_a_minion_death() {
    let mut game = setup_with(&[]);
    equip_ready_axe(&mut game);
    play(&mut game, PlayerId::Two, "FP1_002", Some(0));
    take_turn(&mut game, PlayerId::One);
    let creeper = game.p(PlayerId::Two).board[0].card.id;
    let defender = Target::Minion(game.handle(PlayerId::One, creeper));
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender,
        },
    );
    // The swing kills the 1/2 creeper and breaks the axe, so the next Death
    // Phase resolves the creeper's deathrattle and the axe's sweep together; the
    // axe was equipped first, so its sweep lands before the spiders exist.
    assert_eq!(
        trace(&result),
        [
            "Damage:4",
            "Damage:1",
            "Broken@One",
            "Died:FP1_002@Two",
            "Summoned:FP1_002t@Two",
            "Summoned:FP1_002t@Two",
        ]
    );
    assert!(game.p(PlayerId::One).weapon.is_none());
    assert_eq!(board_ids(&game, PlayerId::Two), ["FP1_002t", "FP1_002t"]);
    let spiders = &game.observe(PlayerId::Two).players[1].board;
    assert_eq!((spiders[0].health, spiders[1].health), (1, 1));
    assert_eq!(game.state.minions_died_this_turn, 1);
    // The weapon reaches the graveyard without ever counting as a minion death.
    assert_eq!(game.p(PlayerId::One).graveyard.len(), 1);
    assert_eq!(game.p(PlayerId::One).graveyard[0].card.0, "FP1_021");
}

#[test]
fn play_order_decides_between_weapon_and_minion_deathrattles() {
    // Axe first, creeper second: the sweep resolves before the spiders exist.
    let mut axe_first = setup_with(&[]);
    equip_ready_axe(&mut axe_first);
    play(&mut axe_first, PlayerId::Two, "FP1_002", Some(0));
    take_turn(&mut axe_first, PlayerId::One);
    let creeper = axe_first.p(PlayerId::Two).board[0].card.id;
    let defender = Target::Minion(axe_first.handle(PlayerId::One, creeper));
    let first = apply(
        &mut axe_first,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender,
        },
    );
    assert_eq!(
        trace(&first),
        [
            "Damage:4",
            "Damage:1",
            "Broken@One",
            "Died:FP1_002@Two",
            "Summoned:FP1_002t@Two",
            "Summoned:FP1_002t@Two",
        ]
    );
    assert_eq!(
        board_ids(&axe_first, PlayerId::Two),
        ["FP1_002t", "FP1_002t"]
    );

    // Creeper first, axe second: the spiders hatch first and the sweep kills them.
    let mut creeper_first = setup_with(&[]);
    play(&mut creeper_first, PlayerId::Two, "FP1_002", Some(0));
    play(&mut creeper_first, PlayerId::One, "FP1_021", None);
    creeper_first
        .pm(PlayerId::One)
        .weapon
        .as_mut()
        .unwrap()
        .durability = 1;
    take_turn(&mut creeper_first, PlayerId::One);
    let creeper = creeper_first.p(PlayerId::Two).board[0].card.id;
    let defender = Target::Minion(creeper_first.handle(PlayerId::One, creeper));
    let second = apply(
        &mut creeper_first,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender,
        },
    );
    assert_eq!(
        trace(&second),
        [
            "Damage:4",
            "Damage:1",
            "Broken@One",
            "Died:FP1_002@Two",
            "Summoned:FP1_002t@Two",
            "Summoned:FP1_002t@Two",
            "Damage:1",
            "Damage:1",
            "Died:FP1_002t@Two",
            "Died:FP1_002t@Two",
        ]
    );
    assert!(board_ids(&creeper_first, PlayerId::Two).is_empty());
    assert_eq!(creeper_first.state.minions_died_this_turn, 3);
}

#[test]
fn replacing_or_destroying_a_weapon_triggers_its_deathrattle() {
    // Replacing: the old axe leaves play while the new weapon is equipped.
    let mut replaced = setup_with(&[]);
    play(&mut replaced, PlayerId::One, "FP1_021", None);
    play(&mut replaced, PlayerId::Two, "FP1_002", Some(0));
    replaced.pm(PlayerId::Two).board[0].damage = 1;
    take_turn(&mut replaced, PlayerId::One);
    let second = hand(&mut replaced, PlayerId::One, "CS2_106");
    let result = apply(
        &mut replaced,
        PlayerId::One,
        Action::PlayCard {
            card: second,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(
        trace(&result),
        [
            "Broken@One",
            "Damage:1",
            "Died:FP1_002@Two",
            "Summoned:FP1_002t@Two",
            "Summoned:FP1_002t@Two",
        ]
    );
    let weapon = replaced.p(PlayerId::One).weapon.clone().unwrap();
    assert_eq!(weapon.card.card.0, "CS2_106");

    // Destroyed by an effect: the ooze removes the axe and the sweep still runs.
    let mut oozed = setup_with(&[("EX1_066", PlayerId::Two, 0)]);
    play(&mut oozed, PlayerId::One, "FP1_021", None);
    play(&mut oozed, PlayerId::Two, "FP1_002", Some(0));
    oozed.pm(PlayerId::Two).board[0].damage = 1;
    take_turn(&mut oozed, PlayerId::Two);
    let ooze = hand(&mut oozed, PlayerId::Two, "EX1_066");
    let result = apply(
        &mut oozed,
        PlayerId::Two,
        Action::PlayCard {
            card: ooze,
            target: None,
            position: Some(1),
            choice: None,
        },
    );
    assert_eq!(
        trace(&result),
        [
            "Broken@One",
            "Damage:1",
            "Damage:1",
            "Died:FP1_002@Two",
            "Summoned:FP1_002t@Two",
            "Summoned:FP1_002t@Two",
        ]
    );
    assert!(oozed.p(PlayerId::One).weapon.is_none());
}

#[test]
fn weapon_deathrattles_need_level_twenty_and_rebuild_with_their_order() {
    let content = Arc::new(game_content::tgt_weapon_deathrattle().unwrap());
    let warrior =
        game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior).unwrap();
    for ruleset in [TGT_AOE_RULESET, TGT_SUMMON_RULESET] {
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
                    classes: [Class::Warrior; 2],
                    decks: [warrior.clone(), warrior.clone()],
                }
            ),
            Err(RuleError::UnsupportedRules)
        ));
    }

    let mut game = setup_with(&[]);
    play(&mut game, PlayerId::One, "FP1_021", None);
    play(&mut game, PlayerId::Two, "FP1_002", Some(0));
    take_turn(&mut game, PlayerId::One);
    let view = game.observe(PlayerId::One);
    let weapon = view.players[0].weapon.clone().unwrap();
    assert_eq!(weapon.play_order, 1);
    assert_eq!(view.players[1].board[0].play_order, 2);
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
    assert_eq!(rebuilt.state.next_play_order, 3);
}
