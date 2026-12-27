use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup_with_seed(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_random_summon().unwrap());
    setup_catalog(content, seed)
}

fn setup_catalog(content: Arc<ContentCatalog>, seed: u64) -> Game {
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

fn board_ids(game: &Game, p: PlayerId) -> Vec<String> {
    game.p(p)
        .board
        .iter()
        .map(|m| m.card.card.0.clone())
        .collect()
}

fn candidates(game: &Game, cost: u8) -> Vec<String> {
    game.content
        .cards()
        .values()
        .filter(|c| c.collectible && c.kind == CardKind::Minion && c.cost == cost)
        .map(|c| c.id.0.clone())
        .collect()
}

/// Equips a shredder on turn one's board, gives the opponent Harrison Jones and
/// lets the shredder die in combat, returning the summoned card and the death
/// events of that attack.
fn shredder_trade(seed: u64) -> (Game, Transition) {
    let mut game = setup_with_seed(seed);
    play(&mut game, PlayerId::One, "GVG_096", Some(0));
    play(&mut game, PlayerId::Two, "EX1_558", Some(0));
    set_active(&mut game, PlayerId::One);
    game.state.turn += 1;
    let shredder = game.p(PlayerId::One).board[0].card.id;
    let harrison = game.p(PlayerId::Two).board[0].card.id;
    let attacker = Target::Minion(game.handle(PlayerId::One, shredder));
    let defender = Target::Minion(game.handle(PlayerId::One, harrison));
    let result = apply(
        &mut game,
        PlayerId::One,
        Action::Attack { attacker, defender },
    );
    (game, result)
}

#[test]
fn shredder_summons_a_random_two_cost_body_in_place() {
    let (game, result) = shredder_trade(4944);
    // The 4/3 dies to the 5/4 and its deathrattle summons one random body.
    let boarded = board_ids(&game, PlayerId::One);
    assert_eq!(boarded.len(), 1);
    let pool = candidates(&game, 2);
    assert!(pool.contains(&boarded[0]), "{boarded:?} not in {pool:?}");
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Summoned { .. }))
            .count(),
        1
    );
    assert_eq!(game.state.minions_died_this_turn, 2);
    let body = &game.observe(PlayerId::One).players[0].board[0];
    assert!(body.summoning_sick && !body.can_attack);
    assert_eq!(game.content.card(&body.card_id).unwrap().cost, 2);
}

#[test]
fn random_bodies_repeat_with_a_seed_and_vary_across_seeds() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..24 {
        let first = board_ids(&shredder_trade(seed).0, PlayerId::One);
        let again = board_ids(&shredder_trade(seed).0, PlayerId::One);
        assert_eq!(first, again, "seed {seed} must be reproducible");
        seen.insert(first[0].clone());
    }
    assert!(
        seen.len() > 1,
        "seeds must be able to pick different bodies"
    );
    let pool = candidates(&setup_with_seed(1), 2);
    assert!(seen.iter().all(|id| pool.contains(id)));
}

#[test]
fn a_full_board_refuses_without_consuming_randomness() {
    use super::tests::minion;
    let mut game = setup_with_seed(4944);
    for id in [
        "CS2_120", "CS2_120", "CS2_173", "CS2_173", "EX1_015", "EX1_015", "EX1_029",
    ] {
        minion(&mut game, PlayerId::One, id);
    }
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    let before = game.state.rng.clone();
    let mut events = Vec::new();
    game.summon_random(PlayerId::One, Some(2), None, 0, &mut events);
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    assert!(events.is_empty(), "a refused summon creates no event");
    assert_eq!(game.state.rng, before, "a refused summon draws nothing");
}

/// Makes `id` mortally wounded, then lets a Whirlwind trigger the death phase
/// and returns the summoned body.
fn kill_and_read_body(content: Arc<ContentCatalog>, id: &str, seed: u64) -> (Game, String) {
    let mut game = setup_catalog(content, seed);
    play(&mut game, PlayerId::One, id, Some(0));
    let health = game.content.card(&CardId::from(id)).unwrap().health;
    game.pm(PlayerId::One).board[0].damage = u32::from(health);
    play(&mut game, PlayerId::One, "EX1_400", None);
    let body = game
        .p(PlayerId::One)
        .board
        .first()
        .map(|m| m.card.card.0.clone())
        .unwrap_or_default();
    (game, body)
}

#[test]
fn filtered_random_summons_stay_inside_their_pool() {
    let content = Arc::new(game_content::tgt_random_summon2().unwrap());
    let four_cost: Vec<String> = content
        .cards()
        .values()
        .filter(|c| c.collectible && c.kind == CardKind::Minion && c.cost == 4)
        .map(|c| c.id.0.clone())
        .collect();
    let legendaries: Vec<String> = content
        .cards()
        .values()
        .filter(|c| {
            c.collectible && c.kind == CardKind::Minion && c.rarity == Some(Rarity::Legendary)
        })
        .map(|c| c.id.0.clone())
        .collect();
    assert!(four_cost.len() >= 8 && legendaries.len() >= 4);
    let mut seen_four = std::collections::BTreeSet::new();
    let mut seen_legendary = std::collections::BTreeSet::new();
    for seed in 0..16 {
        let (_, sky) = kill_and_read_body(content.clone(), "GVG_105", seed);
        assert!(four_cost.contains(&sky), "sky golem summoned {sky}");
        seen_four.insert(sky);
        let (_, sneed) = kill_and_read_body(content.clone(), "GVG_114", seed);
        assert!(legendaries.contains(&sneed), "sneed summoned {sneed}");
        seen_legendary.insert(sneed);
    }
    assert!(seen_four.len() > 1 && seen_legendary.len() > 1);
}

#[test]
fn gvg_shredder_uses_only_the_partial_7234_pool_without_later_cards() {
    let content = Arc::new(game_content::gvg_shredder().unwrap());
    let pool = candidates(&setup_catalog(content.clone(), 1), 2);
    assert!(pool.contains(&"GVG_081".to_owned()));
    assert!(!pool.contains(&"FP1_002".to_owned()));
    assert!(!pool.iter().any(|id| id.starts_with("AT_")));
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..32 {
        let (game, body) = kill_and_read_body(content.clone(), "GVG_096", seed);
        assert!(
            pool.contains(&body),
            "seed {seed} summoned {body} outside {pool:?}"
        );
        assert_eq!(board_ids(&game, PlayerId::One), vec![body.clone()]);
        seen.insert(body);
    }
    assert!(seen.len() > 1, "GvG random summons must vary by seed");
}

#[test]
fn gvg_shredder_rejects_the_frozen_v1_ruleset() {
    let current = game_content::gvg_shredder().unwrap();
    let mut manifest = current.manifest().clone();
    manifest.ruleset_id = GVG_RULESET.into();
    let forged =
        ContentCatalog::checked_parts(manifest, current.cards().clone(), "test".into()).unwrap();
    assert_eq!(semantics_for(&forged), None);
    let deck = game_content::fixed_deck_for("gvg-7234-slice-v2", Class::Warrior).unwrap();
    assert!(matches!(
        Game::new(
            Arc::new(forged),
            GameConfig {
                seed: 7234,
                classes: [Class::Warrior; 2],
                decks: [deck.clone(), deck],
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
}

#[test]
fn rarity_filters_need_level_twenty_three() {
    let content = Arc::new(game_content::tgt_random_summon2().unwrap());
    let warrior =
        game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior).unwrap();
    for ruleset in [TGT_RANDOM_SUMMON_RULESET, TGT_POLYMORPH_RULESET] {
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

#[test]
fn random_summon_needs_level_twenty_two() {
    let content = Arc::new(game_content::tgt_random_summon().unwrap());
    let warrior =
        game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior).unwrap();
    for ruleset in [TGT_POLYMORPH_RULESET, TGT_WEAPON_DEATHRATTLE_RULESET] {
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
