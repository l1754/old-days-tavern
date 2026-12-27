use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game() -> Game {
    let content = Arc::new(game_content::classic_classes_v15().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v15", Class::Mage).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 80,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}
fn stock(g: &mut Game, owner: PlayerId, id: &str) {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(owner).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
}
fn body(g: &mut Game, owner: PlayerId, id: &str) -> EntityId {
    stock(g, owner, id);
    minion(g, owner, id)
}
fn stats(g: &Game, id: EntityId) -> (u32, u32) {
    let (p, i) = g.locate(id).unwrap();
    (
        g.minion_attack(&g.p(p).board[i]),
        g.minion_max_health(&g.p(p).board[i]),
    )
}

#[test]
fn murk_eye_counts_both_sides_other_murlocs_and_silence_resets_it() {
    let mut g = game();
    let murk = body(&mut g, PlayerId::One, "EX1_062");
    body(&mut g, PlayerId::One, "CS2_168");
    let enemy = body(&mut g, PlayerId::Two, "CS2_168");
    g.recompute_auras();
    assert_eq!(stats(&g, murk), (4, 4));
    g.checkpoint_with_destroyed(&mut vec![], &[enemy]);
    assert_eq!(stats(&g, murk), (3, 4));
    g.effects(
        PlayerId::Two,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(murk)),
        false,
        None,
        &mut vec![],
    );
    g.recompute_auras();
    assert_eq!(stats(&g, murk), (2, 4));
}

#[test]
fn crab_is_optional_only_without_murlocs_and_destroyed_friendly_counts() {
    let mut g = game();
    let first = hand(&mut g, PlayerId::One, "NEW1_017");
    assert!(g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action,
        Action::PlayCard {card,target:None,..} if card==first)));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: first,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    let crab = g.p(PlayerId::One).board[0].card.id;
    assert_eq!(stats(&g, crab), (1, 2));
    let friendly = body(&mut g, PlayerId::One, "CS2_168");
    let enemy = body(&mut g, PlayerId::Two, "CS2_168");
    let non_murloc = body(&mut g, PlayerId::Two, "CS2_231");
    stock(&mut g, PlayerId::One, "NEW1_017");
    let second = hand(&mut g, PlayerId::One, "NEW1_017");
    let targets: Vec<_> = g
        .legal_actions(PlayerId::One)
        .iter()
        .filter_map(|a| match a.action {
            Action::PlayCard { card, target, .. } if card == second => Some(target),
            _ => None,
        })
        .collect();
    let friendly_target = Target::Minion(g.handle(PlayerId::One, friendly));
    let enemy_target = Target::Minion(g.handle(PlayerId::One, enemy));
    assert!(targets.iter().all(Option::is_some));
    assert!(targets.contains(&Some(friendly_target)) && targets.contains(&Some(enemy_target)));
    assert!(!targets.contains(&Some(Target::Minion(g.handle(PlayerId::One, non_murloc)))));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: second,
            target: Some(friendly_target),
            position: Some(0),
            choice: None,
        },
    );
    assert!(g.locate(friendly).is_none());
    let new_crab = g.p(PlayerId::One).board[0].card.id;
    assert_eq!(stats(&g, new_crab), (3, 4));
    assert_eq!(stats(&g, crab), (1, 2));
}

#[test]
fn parrot_tutors_only_a_pirate_and_preserves_deck_entity() {
    let mut g = game();
    // Only the tagged Pirate can be selected among these deliberately seeded cards.
    let content = g.content.clone();
    g.pm(PlayerId::One)
        .deck
        .retain(|c| content.card(&c.card).unwrap().race != Some(Race::Pirate));
    stock(&mut g, PlayerId::One, "CS2_146");
    let pirate = g.p(PlayerId::One).deck.last().unwrap().id;
    stock(&mut g, PlayerId::One, "CS2_231");
    let parrot = hand(&mut g, PlayerId::One, "NEW1_016");
    let before = g.p(PlayerId::One).deck.len();
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: parrot,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), before - 1);
    assert!(g.p(PlayerId::One).hand.iter().any(|c| c.id == pirate));
}

#[test]
fn parrot_burns_tutored_pirate_if_hand_is_full() {
    let mut g = game();
    // Purge other Pirates so only the planted entity is eligible.
    let content = g.content.clone();
    g.pm(PlayerId::One)
        .deck
        .retain(|c| content.card(&c.card).unwrap().race != Some(Race::Pirate));
    stock(&mut g, PlayerId::One, "CS2_146");
    let pirate = g.p(PlayerId::One).deck.last().unwrap().id;
    let parrot = hand(&mut g, PlayerId::One, "NEW1_016");
    while g.p(PlayerId::One).hand.len() < 10 {
        g.create_hand_card(PlayerId::One, "CS2_231".into(), &mut vec![]);
    }
    // The played parrot leaves a hand slot; fill it through a direct effect to exercise full-hand tutor.
    let mut events = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::DrawRandomPirateFromDeck],
        None,
        false,
        None,
        &mut events,
    );
    assert!(events
        .iter()
        .any(|e| matches!(e,Event::Burned(PlayerId::One,id,..) if id.0=="CS2_146")));
    assert!(g.p(PlayerId::One).graveyard.iter().any(|c| c.id == pirate));
    assert!(g
        .p(PlayerId::One)
        .hand
        .iter()
        .any(|c| c.id == g.resolve(PlayerId::One, parrot).unwrap()));
}

#[test]
fn pint_sized_discount_is_first_minion_only_and_publicly_reconstructible() {
    let mut g = game();
    let source = body(&mut g, PlayerId::One, "EX1_076");
    g.pm(PlayerId::One).board[0].play_order = 1;
    g.state.next_play_order = 1;
    let def = g.def(&"CS2_231".into()).clone();
    assert_eq!(g.card_cost(PlayerId::One, &def), def.cost.saturating_sub(1));
    stock(&mut g, PlayerId::One, "CS2_231");
    let first = hand(&mut g, PlayerId::One, "CS2_231");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: first,
            target: None,
            position: Some(1),
            choice: None,
        },
    );
    assert!(g.locate(source).is_some());
    assert_eq!(g.p(PlayerId::One).minions_played_this_turn, 1);
    assert_eq!(g.card_cost(PlayerId::One, &def), def.cost);
    let view = g.observe(PlayerId::One);
    assert_eq!(view.players[0].minions_played_this_turn, 1);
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
        simulation_seed: 80,
    };
    let restored = Game::from_hypothesis(g.content.clone(), &view, guess).unwrap();
    assert_eq!(restored.observe(PlayerId::One), view);
    g.start_turn(PlayerId::Two, &mut vec![]);
    g.start_turn(PlayerId::One, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).minions_played_this_turn, 0);
    assert_eq!(g.card_cost(PlayerId::One, &def), def.cost.saturating_sub(1));
}

#[test]
fn v79_rejects_new_beast_metadata_and_model_rejects_bad_crab() {
    let content = game_content::classic_classes_v15().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v79".into();
    let old = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v15", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            old,
            GameConfig {
                seed: 80,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut cards = content.cards().clone();
    cards.get_mut(&"NEW1_017".into()).unwrap().targeting = None;
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
}
