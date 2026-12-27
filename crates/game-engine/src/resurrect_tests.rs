use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup_with(seed: u64, catalog: Result<ContentCatalog, String>) -> Game {
    let content = Arc::new(catalog.unwrap());
    let classes = [Class::Warrior; 2];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    game
}

fn resurrect(seed: u64) -> Game {
    setup_with(seed, game_content::tgt_resurrect())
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

fn end_turn(game: &mut Game) {
    let actor = game.active_player();
    apply(game, actor, Action::EndTurn);
}

/// Places an extra body straight from the catalog: the deck holds a single
/// legendary, but the rulebook's example needs three Kel'Thuzads in play.
fn place(game: &mut Game, p: PlayerId, id: &str) -> EntityId {
    let entity = EntityId(game.state.next_entity);
    game.state.next_entity += 1;
    let def = game.def(&CardId::from(id)).clone();
    game.state.next_play_order += 1;
    let play_order = game.state.next_play_order;
    let (divine_shield, stealth) = (
        def.keywords.contains(&Keyword::DivineShield),
        def.keywords.contains(&Keyword::Stealth),
    );
    game.pm(p).board.push(Minion {
        temporary_control: Vec::new(),
        granted_divine_shield: false,
        wisdom_casters: Vec::new(),
        original_owner: None,
        corruption_casters: Vec::new(),
        nightmare_casters: Vec::new(),
        granted_windfury: false,
        copy_at_end: false,
        ancestral_spirits: 0,
        forest_deathrattles: 0,
        expires_this_turn: false,
        card: CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: entity,
            card: CardId::from(id),
        },
        damage: 0,
        attack_bonus: 0,
        attack_reduction: 0,
        health_reduction: 0,
        temporary_attack_bonus: 0,
        immune_this_turn: false,
        set_max_health: None,
        aura_attack_bonus: 0,
        spell_damage_bonus: 0,
        aura_health_bonus: 0,
        health_bonus: 0,
        minimum_health_one: false,
        granted_charge: false,
        granted_taunt: false,
        control_changed_this_turn: false,
        attacks: 0,
        summoned_turn: 0,
        play_order,
        divine_shield,
        frozen: false,
        silenced: false,
        stealth,
        concealed_until: None,
    });
    game.refresh_handles();
    entity
}

/// Mortally wounds the named minions and runs a Death Phase through a real
/// Whirlwind play.
fn kill(game: &mut Game, owner: PlayerId, ids: &[&str]) {
    for id in ids {
        let health = game.content.card(&CardId::from(*id)).unwrap().health;
        let index = game
            .p(owner)
            .board
            .iter()
            .position(|m| m.card.card.0 == *id)
            .expect("victim on board");
        game.pm(owner).board[index].damage = u32::from(health);
    }
    set_active(game, PlayerId::One);
    let card = hand(game, PlayerId::One, "EX1_400");
    apply(
        game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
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
fn kelthuzad_revives_this_turns_friendly_deaths_on_the_right_side() {
    let mut game = resurrect(4944);
    play(&mut game, PlayerId::One, "FP1_013", Some(0));
    play(&mut game, PlayerId::One, "CS2_173", Some(1));
    let victim = game.p(PlayerId::One).board[1].card.id;
    kill(&mut game, PlayerId::One, &["CS2_173"]);
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_013"]);
    let log = game.observe(PlayerId::One).death_log;
    assert_eq!(log.len(), 1, "the death is public");
    assert_eq!(
        (log[0].card.0.as_str(), log[0].owner, log[0].turn),
        ("CS2_173", PlayerId::One, game.state.turn)
    );
    end_turn(&mut game);
    // The turn ends, the trigger revives a fresh copy at the right side, and the
    // revived body is summoning sick.
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_013", "CS2_173"]);
    let revived = &game.p(PlayerId::One).board[1];
    assert_ne!(revived.card.id, victim, "a fresh copy, not the old entity");
    assert_eq!(revived.damage, 0);
    assert_eq!(
        revived.summoned_turn,
        game.state.turn - 1,
        "it was summoned at the end of the previous turn"
    );
    assert_eq!(game.state.minions_died_this_turn, 0, "a new turn started");
    assert_eq!(game.observe(PlayerId::One).death_log.len(), 1);
    // A hypothesis is built from the active player's observation, so hand the
    // turn over once more before rebuilding the state.
    end_turn(&mut game);
    assert_eq!(game.active_player(), PlayerId::One);
    let view = game.observe(PlayerId::One);
    let guessed = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_173".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_173".into(); view.players[1].hand_count],
        simulation_seed: 5,
    };
    let simulated = Game::from_hypothesis(game.content.clone(), &view, guessed).unwrap();
    assert_eq!(simulated.observe(PlayerId::One), view);
}

#[test]
fn the_trigger_fires_at_the_end_of_every_turn() {
    let mut game = resurrect(7);
    play(&mut game, PlayerId::One, "FP1_013", Some(0));
    play(&mut game, PlayerId::One, "CS2_173", Some(1));
    end_turn(&mut game);
    assert_eq!(game.active_player(), PlayerId::Two);
    // The opponent kills our body with their own Whirlwind during their turn.
    game.pm(PlayerId::Two).mana = 10;
    game.pm(PlayerId::Two).max_mana = 10;
    let card = hand(&mut game, PlayerId::Two, "EX1_400");
    apply(
        &mut game,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_013"]);
    end_turn(&mut game);
    // Kel'Thuzad belongs to player one, but the end of player two's turn is
    // still the end of a turn.
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_013", "CS2_173"]);
    let revived = &game.p(PlayerId::One).board[1];
    assert_eq!(revived.summoned_turn, game.state.turn - 1);
}

#[test]
fn other_owners_and_earlier_turns_are_not_revived() {
    let mut game = resurrect(3);
    play(&mut game, PlayerId::One, "FP1_013", Some(0));
    play(&mut game, PlayerId::One, "CS2_173", Some(1));
    kill(&mut game, PlayerId::One, &["CS2_173"]);
    // The opponent loses a body of the same card this turn.
    play(&mut game, PlayerId::Two, "CS2_173", Some(0));
    kill(&mut game, PlayerId::Two, &["CS2_173"]);
    end_turn(&mut game);
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_013", "CS2_173"]);
    assert!(
        board_ids(&game, PlayerId::Two).is_empty(),
        "the enemy's death stays"
    );
    // A later turn cannot revive the previous turn's deaths again.
    end_turn(&mut game);
    end_turn(&mut game);
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_013", "CS2_173"]);
}

#[test]
fn every_living_trigger_revives_the_same_death() {
    let mut game = resurrect(11);
    place(&mut game, PlayerId::One, "FP1_013");
    place(&mut game, PlayerId::One, "FP1_013");
    let doomed = place(&mut game, PlayerId::One, "FP1_013");
    let victim = place(&mut game, PlayerId::One, "CS2_173");
    assert_eq!(board_ids(&game, PlayerId::One).len(), 4);
    let health = u32::from(game.content.card(&CardId::from("FP1_013")).unwrap().health);
    let index = game
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.id == doomed)
        .unwrap();
    game.pm(PlayerId::One).board[index].damage = health;
    let index = game
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.id == victim)
        .unwrap();
    game.pm(PlayerId::One).board[index].damage =
        u32::from(game.content.card(&CardId::from("CS2_173")).unwrap().health);
    let mut events = vec![];
    game.checkpoint(&mut events);
    assert_eq!(board_ids(&game, PlayerId::One), ["FP1_013", "FP1_013"]);
    end_turn(&mut game);
    // Rulebook example: killing one of three Kel'Thuzads leaves four in play,
    // because each living one revives the same death event.
    // Two living triggers, two death events of this turn: each trigger revives
    // both events, so four fresh bodies arrive.
    let ids = board_ids(&game, PlayerId::One);
    assert_eq!(ids.iter().filter(|id| *id == "FP1_013").count(), 4);
    assert_eq!(ids.iter().filter(|id| *id == "CS2_173").count(), 2);
    assert_eq!(ids.len(), 6);
}

#[test]
fn a_full_board_refuses_the_extra_revivals() {
    let mut game = resurrect(5);
    place(&mut game, PlayerId::One, "FP1_013");
    place(&mut game, PlayerId::One, "FP1_013");
    for id in ["CS2_120", "FP1_001", "FP1_012", "EX1_170"] {
        place(&mut game, PlayerId::One, id);
    }
    place(&mut game, PlayerId::One, "CS2_173");
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    let victim = game
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "CS2_120")
        .unwrap()
        .card
        .id;
    let index = game
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.id == victim)
        .unwrap();
    game.pm(PlayerId::One).board[index].damage =
        u32::from(game.content.card(&CardId::from("CS2_120")).unwrap().health);
    let mut events = vec![];
    game.checkpoint(&mut events);
    assert_eq!(game.p(PlayerId::One).board.len(), 6);
    end_turn(&mut game);
    // The first living trigger refills the seventh slot; the second one can no
    // longer place its copy and refuses without creating an entity.
    let ids = board_ids(&game, PlayerId::One);
    assert_eq!(ids.len(), 7);
    assert_eq!(ids.iter().filter(|id| *id == "CS2_120").count(), 1);
}

#[test]
fn the_trigger_needs_the_new_level() {
    let content = game_content::tgt_resurrect().unwrap();
    for (ruleset, supported) in [
        ("tgt-slice-rules-v17", false),
        ("tgt-slice-rules-v18", true),
        ("classic-slice-rules-v18", false),
    ] {
        let mut manifest = content.manifest().clone();
        manifest.ruleset_id = ruleset.into();
        let rebuilt =
            ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into())
                .ok()
                .and_then(|c| semantics_for(&c))
                .is_some();
        assert_eq!(rebuilt, supported, "{ruleset}");
    }
}
