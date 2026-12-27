use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game() -> Game {
    let content = Arc::new(game_content::classic_classes_v14().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v14", Class::Mage).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 79,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn stock(game: &mut Game, owner: PlayerId, id: &str) {
    let entity = EntityId(game.state.next_entity);
    game.state.next_entity += 1;
    game.pm(owner).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
}

fn body(game: &mut Game, owner: PlayerId, card: &str) -> EntityId {
    stock(game, owner, card);
    minion(game, owner, card)
}

fn stats(game: &Game, id: EntityId) -> (u32, u32) {
    let (p, index) = game.locate(id).unwrap();
    let m = &game.p(p).board[index];
    (game.minion_attack(m), game.minion_max_health(m))
}

#[test]
fn oracle_and_warleader_buff_other_murlocs_on_both_sides_and_stack() {
    let mut g = game();
    let oracle = body(&mut g, PlayerId::One, "EX1_508");
    let leader = body(&mut g, PlayerId::One, "EX1_507");
    let friendly = body(&mut g, PlayerId::One, "CS2_168");
    let enemy = body(&mut g, PlayerId::Two, "CS2_168");
    let printed = g.def(&"CS2_168".into()).clone();
    g.recompute_auras();
    for id in [friendly, enemy] {
        assert_eq!(
            stats(&g, id),
            (u32::from(printed.attack) + 3, u32::from(printed.health) + 1)
        );
    }
    assert_eq!(stats(&g, oracle), (3, 2)); // Leader buffs the Oracle, never itself.
    assert_eq!(stats(&g, leader), (4, 3)); // Oracle buffs the Leader.
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(leader)),
        false,
        None,
        &mut vec![],
    );
    g.recompute_auras();
    assert_eq!(
        stats(&g, enemy),
        (u32::from(printed.attack) + 1, u32::from(printed.health))
    );
}

#[test]
fn stacked_warleaders_rebuild_public_hypothesis() {
    let mut g = game();
    let target = minion(&mut g, PlayerId::One, "EX1_508");
    minion(&mut g, PlayerId::One, "EX1_507");
    minion(&mut g, PlayerId::Two, "EX1_507");
    for (i, m) in g.pm(PlayerId::One).board.iter_mut().enumerate() {
        m.play_order = (i + 1) as u32;
    }
    g.pm(PlayerId::Two).board[0].play_order = 3;
    g.state.next_play_order = 3;
    g.recompute_auras();
    assert_eq!(stats(&g, target), (5, 3));
    let view = g.observe(PlayerId::One);
    let guess = HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g
            .p(PlayerId::Two)
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        opponent_secrets: vec![],
        simulation_seed: 79,
    };
    let restored = Game::from_hypothesis(g.content.clone(), &view, guess).unwrap();
    assert_eq!(restored.observe(PlayerId::One), view);
}

#[test]
fn southsea_captain_only_buffs_other_friendly_pirates() {
    let mut g = game();
    let captain = body(&mut g, PlayerId::One, "NEW1_027");
    let own = body(&mut g, PlayerId::One, "CS2_146");
    let enemy = body(&mut g, PlayerId::Two, "CS2_146");
    let printed = g.def(&"CS2_146".into()).clone();
    g.recompute_auras();
    assert_eq!(stats(&g, captain), (3, 3));
    assert_eq!(
        stats(&g, own),
        (u32::from(printed.attack) + 1, u32::from(printed.health) + 1)
    );
    assert_eq!(
        stats(&g, enemy),
        (u32::from(printed.attack), u32::from(printed.health))
    );
}

#[test]
fn tidecaller_watches_any_players_other_murloc_summons() {
    let mut g = game();
    let own = body(&mut g, PlayerId::One, "EX1_509");
    let enemy = body(&mut g, PlayerId::Two, "EX1_509");
    for owner in [PlayerId::Two, PlayerId::One] {
        stock(&mut g, owner, "CS2_168");
        let card = g.pm(owner).deck.pop().unwrap();
        let at = g.p(owner).board.len();
        let mut events = vec![];
        g.summon_instance(owner, card, at, &mut events);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::AttackGained(..)))
                .count(),
            2
        );
    }
    assert_eq!(stats(&g, own).0, 3);
    assert_eq!(stats(&g, enemy).0, 3);
}

#[test]
fn coldlight_seer_buffs_every_other_murloc_but_not_nonmurlocs() {
    let mut g = game();
    let own = body(&mut g, PlayerId::One, "CS2_168");
    let enemy = body(&mut g, PlayerId::Two, "CS2_168");
    let pirate = body(&mut g, PlayerId::One, "CS2_146");
    let old_own = stats(&g, own).1;
    let old_enemy = stats(&g, enemy).1;
    let old_pirate = stats(&g, pirate).1;
    let card = hand(&mut g, PlayerId::One, "EX1_103");
    let result = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(2),
            choice: None,
        },
    );
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Played { card, .. } if card.0 == "EX1_103")));
    assert_eq!(stats(&g, own).1, old_own + 2);
    assert_eq!(stats(&g, enemy).1, old_enemy + 2);
    assert_eq!(stats(&g, pirate).1, old_pirate);
    let seer = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "EX1_103")
        .unwrap()
        .card
        .id;
    assert_eq!(stats(&g, seer).1, 3);
}

#[test]
fn v78_rejects_tribal_metadata_and_bad_aura_shape_is_invalid() {
    let content = game_content::classic_classes_v14().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v78".into();
    let old = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v14", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            old,
            GameConfig {
                seed: 79,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut cards = content.cards().clone();
    cards
        .get_mut(&"NEW1_027".into())
        .unwrap()
        .race_other_attack_aura = 2;
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
}
