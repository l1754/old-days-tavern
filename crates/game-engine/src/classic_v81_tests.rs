use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game() -> Game {
    let content = Arc::new(game_content::classic_classes_v16().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v16", Class::Mage).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 81,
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

#[test]
fn millhouse_makes_only_opponents_next_turn_spells_free_then_expires() {
    let mut g = game();
    let spell = g.def(&"CS2_029".into()).clone();
    assert!(spell.cost > 0);
    let card = hand(&mut g, PlayerId::One, "NEW1_029");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert!(g.p(PlayerId::Two).spells_free_next_turn);
    assert!(!g.p(PlayerId::Two).spells_free_this_turn);
    assert!(!g.p(PlayerId::One).spells_free_this_turn);
    assert_eq!(g.card_cost(PlayerId::Two, &spell), spell.cost);
    let view = g.observe(PlayerId::One);
    assert!(view.players[1].spells_free_next_turn);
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
        simulation_seed: 81,
    };
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &view, guess)
            .unwrap()
            .observe(PlayerId::One),
        view
    );
    g.start_turn(PlayerId::Two, &mut vec![]);
    assert!(g.p(PlayerId::Two).spells_free_this_turn);
    assert!(!g.p(PlayerId::Two).spells_free_next_turn);
    assert_eq!(g.card_cost(PlayerId::Two, &spell), 0);
    let minion = g.def(&"NEW1_029".into()).clone();
    assert_eq!(g.card_cost(PlayerId::Two, &minion), minion.cost);
    g.start_turn(PlayerId::One, &mut vec![]);
    assert!(!g.p(PlayerId::Two).spells_free_this_turn);
    assert_eq!(g.card_cost(PlayerId::Two, &spell), spell.cost);
}

#[test]
fn either_players_cho_copies_spell_to_other_hand_without_recasting() {
    let mut g = game();
    body(&mut g, PlayerId::One, "EX1_100");
    body(&mut g, PlayerId::Two, "EX1_100");
    stock(&mut g, PlayerId::One, "CS2_029");
    let spell = hand(&mut g, PlayerId::One, "CS2_029");
    let before = g.p(PlayerId::Two).hand.len();
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: spell,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::Two).hand.len(), before + 2);
    assert_eq!(
        g.p(PlayerId::Two)
            .hand
            .iter()
            .filter(|c| c.card.0 == "CS2_029")
            .count(),
        2
    );
    assert_eq!(
        g.p(PlayerId::One)
            .graveyard
            .iter()
            .filter(|c| c.card.0 == "CS2_029")
            .count(),
        1
    );
}

#[test]
fn cho_full_opponent_hand_rejects_copies_without_burning_spell() {
    let mut g = game();
    body(&mut g, PlayerId::Two, "EX1_100");
    while g.p(PlayerId::Two).hand.len() < 10 {
        g.create_hand_card(PlayerId::Two, "CS2_231".into(), &mut vec![]);
    }
    stock(&mut g, PlayerId::One, "CS2_029");
    let spell = hand(&mut g, PlayerId::One, "CS2_029");
    let outcome = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: spell,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::Two).hand.len(), 10);
    assert!(outcome
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::CreationFailed { .. })));
}

#[test]
fn cho_cross_class_spell_is_legal_in_hand_but_never_in_starting_deck() {
    let content = Arc::new(game_content::classic_classes_v16().unwrap());
    let decks = [Class::Mage, Class::Warrior]
        .map(|class| game_content::fixed_deck_for("classic-4944-classes-v16", class).unwrap());
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 82,
            classes: [Class::Mage, Class::Warrior],
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    body(&mut g, PlayerId::Two, "EX1_100");
    g.pm(PlayerId::Two).board[0].play_order = 1;
    g.state.next_play_order = 1;
    stock(&mut g, PlayerId::One, "CS2_029");
    let spell = hand(&mut g, PlayerId::One, "CS2_029");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: spell,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    assert!(g
        .p(PlayerId::Two)
        .hand
        .iter()
        .any(|c| c.card.0 == "CS2_029"));
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let view = g.observe(PlayerId::Two);
    let hypothesis = HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g
            .p(PlayerId::One)
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        opponent_secrets: vec![],
        simulation_seed: 82,
    };
    let mut illegal = HiddenHypothesis {
        decks: hypothesis.decks.clone(),
        opponent_hand: hypothesis.opponent_hand.clone(),
        opponent_secrets: vec![],
        simulation_seed: 82,
    };
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &view, hypothesis)
            .unwrap()
            .observe(PlayerId::Two),
        view
    );
    illegal.decks[PlayerId::Two.index()][0] = "CS2_029".into();
    assert!(matches!(
        Game::from_hypothesis(g.content.clone(), &view, illegal),
        Err(RuleError::InvalidDeck)
    ));
}

#[test]
fn cho_copied_mage_secret_can_be_played_by_warrior_and_reconstructed() {
    let content = Arc::new(game_content::classic_classes_v16().unwrap());
    let decks = [Class::Mage, Class::Warrior]
        .map(|class| game_content::fixed_deck_for("classic-4944-classes-v16", class).unwrap());
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 83,
            classes: [Class::Mage, Class::Warrior],
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    body(&mut g, PlayerId::Two, "EX1_100");
    g.pm(PlayerId::Two).board[0].play_order = 1;
    g.state.next_play_order = 1;
    stock(&mut g, PlayerId::One, "EX1_294");
    let spell = hand(&mut g, PlayerId::One, "EX1_294");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: spell,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert!(g
        .p(PlayerId::Two)
        .hand
        .iter()
        .any(|c| c.card.0 == "EX1_294"));
    apply(&mut g, PlayerId::One, Action::EndTurn);
    g.pm(PlayerId::Two).mana = 10;
    g.pm(PlayerId::Two).max_mana = 10;
    g.refresh_handles();
    let copied = g
        .p(PlayerId::Two)
        .hand
        .iter()
        .find(|c| c.card.0 == "EX1_294")
        .unwrap()
        .id;
    let card = g.handle(PlayerId::Two, copied);
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
    let view = g.observe(PlayerId::Two);
    let guess = HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g
            .p(PlayerId::One)
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        opponent_secrets: g
            .p(PlayerId::One)
            .secrets
            .iter()
            .map(|s| s.card.card.clone())
            .collect(),
        simulation_seed: 83,
    };
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &view, guess)
            .unwrap()
            .observe(PlayerId::Two),
        view
    );
}

#[test]
fn tinkmaster_randomly_transforms_another_minion_into_archived_beast() {
    let mut g = game();
    let victim = body(&mut g, PlayerId::Two, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "EX1_083");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert!(g.locate(victim).is_none());
    let changed = &g.p(PlayerId::Two).board[0];
    assert!(matches!(
        changed.card.card.0.as_str(),
        "EX1_tk28" | "EX1_tk29"
    ));
    assert_eq!(
        (g.minion_attack(changed), g.minion_max_health(changed)),
        if changed.card.card.0 == "EX1_tk28" {
            (1, 1)
        } else {
            (5, 5)
        }
    );
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_083");
    assert!(g.state.death_log.is_empty());
}

#[test]
fn tinkmaster_without_other_minions_does_not_consume_rng() {
    let mut g = game();
    let card = hand(&mut g, PlayerId::One, "EX1_083");
    let before = g.state.rng.calls;
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.state.rng.calls, before);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_083");
}

#[test]
fn old_v80_rejects_legendary_effects_and_bad_token_model() {
    let content = game_content::classic_classes_v16().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v80".into();
    let old = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v16", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            old,
            GameConfig {
                seed: 81,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut cards = content.cards().clone();
    cards.get_mut(&"EX1_tk28".into()).unwrap().attack = 2;
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
}

#[test]
fn cho_copy_is_public_with_card_identity_in_both_views() {
    let mut g = game();
    body(&mut g, PlayerId::Two, "EX1_100");
    stock(&mut g, PlayerId::One, "CS2_029");
    let spell = hand(&mut g, PlayerId::One, "CS2_029");
    let views = g
        .apply_for_both(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card: spell,
                    target: Some(Target::Hero(PlayerId::Two)),
                    position: None,
                    choice: None,
                },
            },
        )
        .unwrap();
    for view in views {
        assert!(view.events.iter().any(|event| matches!(
            event,
            PlayerEvent::CopiedSpell { player: PlayerId::Two, card } if card.0 == "CS2_029"
        )));
    }
}
