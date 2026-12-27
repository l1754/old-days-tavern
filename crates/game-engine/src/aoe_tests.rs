use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::tgt_aoe().unwrap());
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
    game
}

fn play(game: &mut Game, actor: PlayerId, id: &str, position: u8) {
    set_active(game, actor);
    let card = hand(game, actor, id);
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position: Some(position),
            choice: None,
        },
    );
}

fn ready(game: &mut Game, actor: PlayerId) {
    set_active(game, actor);
    game.state.turn = 11;
}

fn board_ids(game: &Game, p: PlayerId) -> Vec<String> {
    game.p(p)
        .board
        .iter()
        .map(|m| m.card.card.0.clone())
        .collect()
}

/// Handle-free event trace: damage amounts plus deaths and summons with owners,
/// so nested Death Phase order is visible without depending on handle values.
fn trace(result: &Transition) -> Vec<String> {
    result
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Died { owner, card } => Some(format!("Died:{}@{owner:?}", card.0)),
            PlayerEvent::Summoned { owner, card, .. } => {
                Some(format!("Summoned:{}@{owner:?}", card.0))
            }
            PlayerEvent::Damaged { amount, .. } => Some(format!("Damage:{amount}")),
            _ => None,
        })
        .collect()
}

#[test]
fn deathrattle_sweeps_open_a_second_death_phase() {
    let mut game = setup();
    play(&mut game, PlayerId::One, "FP1_024", 0);
    play(&mut game, PlayerId::Two, "GVG_076", 0);
    play(&mut game, PlayerId::Two, "FP1_024", 1);
    set_active(&mut game, PlayerId::One);
    let whirlwind = hand(&mut game, PlayerId::One, "EX1_400");
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::PlayCard {
            card: whirlwind,
            target: None,
            position: None,
            choice: None,
        },
    );
    // Phase 1 kills only the 1/1 sheep. Its 2-damage sweep resolves before the
    // next Death Phase is created, and the two 1/3 ghouls die there in public
    // play order; their own sweeps then hit an empty board.
    assert_eq!(
        trace(&result),
        [
            "Damage:1",
            "Damage:1",
            "Damage:1",
            "Died:GVG_076@Two",
            "Damage:2",
            "Damage:2",
            "Died:FP1_024@One",
            "Died:FP1_024@Two",
        ]
    );
    assert!(board_ids(&game, PlayerId::One).is_empty());
    assert!(board_ids(&game, PlayerId::Two).is_empty());
    assert_eq!(game.state.minions_died_this_turn, 3);
    assert_eq!(game.p(PlayerId::One).health, 30);
    assert_eq!(game.p(PlayerId::Two).health, 30);
}

#[test]
fn combat_sweep_resolves_before_the_later_death_phase() {
    let mut game = setup();
    play(&mut game, PlayerId::One, "GVG_076", 0);
    play(&mut game, PlayerId::One, "FP1_012", 1);
    play(&mut game, PlayerId::Two, "FP1_002", 0);
    ready(&mut game, PlayerId::One);
    let sheep = game.p(PlayerId::One).board[0].card.id;
    let creeper = game.p(PlayerId::Two).board[0].card.id;
    let attacker = Target::Minion(game.handle(PlayerId::One, sheep));
    let defender = Target::Minion(game.handle(PlayerId::One, creeper));
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::Attack { attacker, defender },
    );
    // Combat leaves the 1/2 creeper at one health; the sheep's sweep kills it in
    // the next phase, where its own deathrattle summons two untouched 1/1s. The
    // 3/5 belcher survives the sweep with three health.
    assert_eq!(
        trace(&result),
        [
            "Damage:1",
            "Damage:1",
            "Died:GVG_076@One",
            "Damage:2",
            "Damage:2",
            "Died:FP1_002@Two",
            "Summoned:FP1_002t@Two",
            "Summoned:FP1_002t@Two",
        ]
    );
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_012"]);
    assert_eq!(board_ids(&game, PlayerId::Two), ["FP1_002t", "FP1_002t"]);
    let view = game.observe(PlayerId::Two);
    assert_eq!(view.players[0].board[0].health, 3);
    assert_eq!(
        (
            view.players[1].board[0].health,
            view.players[1].board[1].health
        ),
        (1, 1)
    );
    assert_eq!(game.state.minions_died_this_turn, 2);
    assert_eq!(game.p(PlayerId::One).health, 30);
    assert_eq!(game.p(PlayerId::Two).health, 30);
}

/// Runs the same chain twice. The creeper enters play before the ghoul, so the
/// creeper's spiders exist before the ghoul's sweep would resolve.
fn sweep_chain(silence_the_ghoul: bool) -> (Vec<String>, Vec<String>, Vec<String>, u32) {
    let content = Arc::new(game_content::tgt_aoe().unwrap());
    let classes = [Class::Warrior; 2];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    if silence_the_ghoul {
        decks[0][0] = "CS2_203".into();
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
    play(&mut game, PlayerId::Two, "FP1_002", 0);
    play(&mut game, PlayerId::Two, "GVG_076", 1);
    play(&mut game, PlayerId::One, "FP1_024", 0);
    if silence_the_ghoul {
        set_active(&mut game, PlayerId::One);
        let silence = hand(&mut game, PlayerId::One, "CS2_203");
        let ghoul = game.p(PlayerId::One).board[0].card.id;
        let handle = game.handle(PlayerId::One, ghoul);
        apply(
            &mut game,
            PlayerId::One,
            Action::PlayCard {
                card: silence,
                target: Some(Target::Minion(handle)),
                position: Some(1),
                choice: None,
            },
        );
    }
    ready(&mut game, PlayerId::One);
    let ghoul = game.p(PlayerId::One).board[0].card.id;
    let sheep = game.p(PlayerId::Two).board[1].card.id;
    let attacker = Target::Minion(game.handle(PlayerId::One, ghoul));
    let defender = Target::Minion(game.handle(PlayerId::One, sheep));
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::Attack { attacker, defender },
    );
    (
        trace(&result),
        board_ids(&game, PlayerId::One),
        board_ids(&game, PlayerId::Two),
        game.state.minions_died_this_turn,
    )
}

#[test]
fn a_silenced_ghoul_sweeps_nowhere() {
    let (loud, loud_one, loud_two, loud_deaths) = sweep_chain(false);
    // Unsilenced: the creeper dies first, summons its spiders, and only then the
    // ghoul's sweep lands on them, opening a third Death Phase.
    assert_eq!(
        loud,
        [
            "Damage:1",
            "Damage:1",
            "Died:GVG_076@Two",
            "Damage:2",
            "Damage:2",
            "Died:FP1_002@Two",
            "Died:FP1_024@One",
            "Summoned:FP1_002t@Two",
            "Summoned:FP1_002t@Two",
            "Damage:1",
            "Damage:1",
            "Died:FP1_002t@Two",
            "Died:FP1_002t@Two",
        ]
    );
    assert!(loud_one.is_empty() && loud_two.is_empty());
    assert_eq!(loud_deaths, 5);

    let (quiet, quiet_one, quiet_two, quiet_deaths) = sweep_chain(true);
    // Silenced: the identical chain runs, but the ghoul's death triggers nothing
    // and the freshly summoned spiders survive at full health. The 2/1 owl that
    // delivered the silence is caught by the same sweep and dies alongside them.
    assert_eq!(
        quiet,
        [
            "Damage:1",
            "Damage:1",
            "Died:GVG_076@Two",
            "Damage:2",
            "Damage:2",
            "Damage:2",
            "Died:FP1_002@Two",
            "Died:FP1_024@One",
            "Died:CS2_203@One",
            "Summoned:FP1_002t@Two",
            "Summoned:FP1_002t@Two",
        ]
    );
    assert!(quiet_one.is_empty());
    assert_eq!(quiet_two, ["FP1_002t", "FP1_002t"]);
    assert_eq!(quiet_deaths, 4);
}

#[test]
fn sweeps_need_the_level_that_introduced_them() {
    let content = Arc::new(game_content::tgt_aoe().unwrap());
    let warrior =
        game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior).unwrap();
    for ruleset in [TGT_SUMMON_RULESET, TGT_DEATHRATTLE_RULESET] {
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
}
