use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup(content: Arc<ContentCatalog>) -> Game {
    let classes = [Class::Warrior; 2];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 7,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn play(game: &mut Game, id: &str) -> Transition {
    let card = hand(game, PlayerId::One, id);
    apply(
        game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: (game.def(&CardId::from(id)).kind == CardKind::Minion).then_some(0),
            choice: None,
        },
    )
}

#[test]
fn battlecry_equips_a_fresh_token_without_drawing_or_spending_its_cost() {
    for catalog in [
        game_content::classic_equip().unwrap(),
        game_content::tgt_equip().unwrap(),
    ] {
        let mut game = setup(Arc::new(catalog));
        let deck = game.p(PlayerId::One).deck.len();
        // Move the actual card from deck to hand before checking the draw bound.
        hand(&mut game, PlayerId::One, "EX1_398");
        let deck_after_hand = game.p(PlayerId::One).deck.len();
        let rng = game.state.rng.clone();
        let result = play(&mut game, "EX1_398");
        let weapon = game.p(PlayerId::One).weapon.as_ref().unwrap();
        assert_eq!(weapon.card.card.0, "EX1_398t");
        assert_eq!(weapon.durability, 2);
        assert_eq!(game.def(&weapon.card.card).attack, 2);
        assert_ne!(weapon.card.id, game.p(PlayerId::One).board[0].card.id);
        assert!(weapon.play_order > game.p(PlayerId::One).board[0].play_order);
        assert_eq!(game.p(PlayerId::One).mana, 6);
        assert_eq!(game.p(PlayerId::One).deck.len(), deck_after_hand);
        assert!(deck_after_hand <= deck);
        assert_eq!(game.state.rng, rng);
        assert!(result.events.iter().any(|e| matches!(e,
            PlayerEvent::WeaponEquipped { player: PlayerId::One, card } if card.0 == "EX1_398t")));
        let view = game.observe(PlayerId::One);
        let simulated = Game::from_hypothesis(
            game.content.clone(),
            &view,
            HiddenHypothesis {
                opponent_secrets: Vec::new(),
                decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
                opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
                simulation_seed: 123,
            },
        )
        .unwrap();
        assert_eq!(simulated.observe(PlayerId::One), view);
    }
}

#[test]
fn replacing_deaths_bite_equips_before_its_deathrattle_and_counts_only_minion_deaths() {
    let mut game = setup(Arc::new(game_content::tgt_equip().unwrap()));
    play(&mut game, "FP1_021");
    minion(&mut game, PlayerId::One, "CS2_173");
    game.pm(PlayerId::One).mana = 10;
    let result = play(&mut game, "EX1_398");
    assert_eq!(
        game.p(PlayerId::One).weapon.as_ref().unwrap().card.card.0,
        "EX1_398t"
    );
    let body = game
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "EX1_398")
        .unwrap();
    assert_eq!(
        body.damage, 1,
        "the battlecry minion is already in play during the old weapon's sweep"
    );
    assert_eq!(game.state.minions_died_this_turn, 1);
    assert_eq!(game.state.death_log.len(), 1);
    let equipped = result
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::WeaponEquipped { .. }))
        .unwrap();
    let damage = result
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    assert!(equipped < damage);
}

#[test]
fn replacing_a_weapon_never_refreshes_the_hero_attack_allowance() {
    let mut game = setup(Arc::new(game_content::tgt_equip().unwrap()));
    play(&mut game, "CS2_106");
    apply(
        &mut game,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
        },
    );
    game.pm(PlayerId::One).mana = 10;
    play(&mut game, "EX1_398");
    assert_eq!(game.p(PlayerId::One).hero_attacks, 1);
    assert!(!game.legal_actions(PlayerId::One).iter().any(|a| matches!(
        a.action,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            ..
        }
    )));
}

#[test]
fn summoning_weaponsmith_does_not_execute_its_battlecry() {
    let mut game = setup(Arc::new(game_content::tgt_equip().unwrap()));
    play(&mut game, "CS2_106");
    let weapon = game.p(PlayerId::One).weapon.clone();
    let next_entity = game.state.next_entity;
    let rng = game.state.rng.clone();
    let mut events = Vec::new();
    // Random summoning and revival both use this placement path.
    game.summon_token(PlayerId::One, &CardId::from("EX1_398"), 0, &mut events);
    assert_eq!(game.p(PlayerId::One).board[0].card.card.0, "EX1_398");
    assert_eq!(game.p(PlayerId::One).weapon, weapon);
    assert_eq!(game.state.next_entity, next_entity + 1);
    assert_eq!(game.state.rng, rng);
    assert_eq!(events.len(), 1);
    assert!(matches!(events[0], Event::Summoned { .. }));
}

#[test]
fn old_profiles_reject_the_new_effect_and_token_is_not_constructible() {
    let catalog = game_content::tgt_equip().unwrap();
    for rules in [TGT_RESURRECT_RULESET, CONTROL_RULESET] {
        let mut manifest = catalog.manifest().clone();
        manifest.ruleset_id = rules.into();
        let old = ContentCatalog::checked_parts(manifest, catalog.cards().clone(), "test".into())
            .unwrap();
        assert!(semantics_for(&old).is_none());
    }
    for class in [Class::Mage, Class::Warrior] {
        assert!(!deck_rules(&catalog, class)
            .unwrap()
            .choices
            .iter()
            .any(|c| c.card_id.0 == "EX1_398t"));
    }
}
