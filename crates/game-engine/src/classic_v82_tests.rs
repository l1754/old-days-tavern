use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game(seed: u64) -> Game {
    let content = Arc::new(game_content::classic_classes_v17().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v17", Class::Mage).unwrap();
    let mut g = Game::new(
        content,
        GameConfig {
            seed,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn stock(g: &mut Game, p: PlayerId, id: &str) {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(p).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
}
fn body(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    stock(g, p, id);
    minion(g, p, id)
}

#[test]
fn faceless_without_any_target_stays_a_three_three() {
    let mut g = game(82);
    let c = hand(&mut g, PlayerId::One, "EX1_564");
    assert!(g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action,Action::PlayCard{card,target:None,..} if card==c)));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: c,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_564");
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 3);
}

#[test]
fn faceless_copies_current_damage_and_enchantments_but_not_target_age_or_entity() {
    let mut g = game(83);
    let target = body(&mut g, PlayerId::Two, "CS2_182");
    g.pm(PlayerId::Two).board[0].attack_bonus = 2;
    g.pm(PlayerId::Two).board[0].health_bonus = 3;
    g.pm(PlayerId::Two).board[0].damage = 2;
    g.pm(PlayerId::Two).board[0].divine_shield = true;
    g.pm(PlayerId::Two).board[0].frozen = true;
    let c = hand(&mut g, PlayerId::One, "EX1_564");
    let source = g.resolve(PlayerId::One, c).unwrap();
    let choice = Some(Target::Minion(g.handle(PlayerId::One, target)));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: c,
            target: choice,
            position: Some(0),

            choice: None,
        },
    );
    let copied = &g.p(PlayerId::One).board[0];
    assert_eq!(copied.card.id, source);
    assert_eq!(copied.card.card.0, "CS2_182");
    assert_eq!(
        (
            g.minion_attack(copied),
            g.minion_max_health(copied),
            copied.damage
        ),
        (6, 8, 2)
    );
    assert!(copied.divine_shield && copied.frozen);
    assert_eq!(copied.summoned_turn, g.state.turn);
    assert_eq!(copied.attacks, 0);
    assert_eq!(g.p(PlayerId::Two).board[0].card.id, target);
    assert!(g.state.death_log.is_empty());
}

#[test]
fn faceless_copy_reconstructs_public_board_without_exposing_hidden_zones() {
    let mut g = game(103);
    let target = body(&mut g, PlayerId::Two, "CS2_182");
    g.pm(PlayerId::Two).board[0].play_order = 1;
    g.state.next_play_order = 1;
    let card = hand(&mut g, PlayerId::One, "EX1_564");
    let target = Some(Target::Minion(g.handle(PlayerId::One, target)));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: Some(0),
            choice: None,
        },
    );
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
        simulation_seed: 103,
    };
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &view, guess)
            .unwrap()
            .observe(PlayerId::One),
        view
    );
}

#[test]
fn faceless_cannot_choose_enemy_stealth_but_can_choose_own_stealth() {
    let mut g = game(84);
    let enemy = body(&mut g, PlayerId::Two, "CS2_182");
    let own = body(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::Two).board[0].stealth = true;
    g.pm(PlayerId::One).board[0].stealth = true;
    let c = hand(&mut g, PlayerId::One, "EX1_564");
    let targets: Vec<_> = g
        .legal_actions(PlayerId::One)
        .iter()
        .filter_map(|a| match a.action {
            Action::PlayCard { card, target, .. } if card == c => Some(target),
            _ => None,
        })
        .collect();
    assert!(targets.contains(&Some(Target::Minion(g.handle(PlayerId::One, own)))));
    assert!(!targets.contains(&Some(Target::Minion(g.handle(PlayerId::One, enemy)))));
    assert!(targets.iter().all(Option::is_some));
}

#[test]
fn gelbin_inventions_come_only_from_four_archived_ids_and_full_board_skips_rng() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..96 {
        let mut g = game(seed);
        let c = hand(&mut g, PlayerId::One, "EX1_112");
        apply(
            &mut g,
            PlayerId::One,
            Action::PlayCard {
                card: c,
                target: None,
                position: Some(0),
                choice: None,
            },
        );
        seen.insert(g.p(PlayerId::One).board[1].card.card.0.clone());
    }
    assert_eq!(
        seen,
        ["Mekka1", "Mekka2", "Mekka3", "Mekka4"]
            .map(str::to_string)
            .into_iter()
            .collect()
    );
    let mut g = game(96);
    for _ in 0..6 {
        body(&mut g, PlayerId::One, "CS2_182");
    }
    let c = hand(&mut g, PlayerId::One, "EX1_112");
    let before = g.state.rng.calls;
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card: c,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).board.len(), 7);
    assert_eq!(g.state.rng.calls, before);
}

#[test]
fn homing_chicken_dies_before_its_three_draws_and_regular_turn_draw() {
    let mut g = game(97);
    let chicken = body(&mut g, PlayerId::One, "Mekka1");
    let before = g.p(PlayerId::One).hand.len();
    let mut events = vec![];
    g.start_turn(PlayerId::One, &mut events);
    assert!(g.locate(chicken).is_none());
    assert_eq!(g.p(PlayerId::One).hand.len(), before + 4);
    let death = events
        .iter()
        .position(|e| matches!(e,Event::Died(PlayerId::One,id) if id.0=="Mekka1"))
        .unwrap();
    let draw = events
        .iter()
        .position(|e| matches!(e, Event::Drawn(PlayerId::One, ..)))
        .unwrap();
    assert!(death < draw);
}

#[test]
fn repair_bot_heals_only_a_damaged_character_and_no_candidate_spends_no_rng() {
    let mut g = game(98);
    body(&mut g, PlayerId::One, "Mekka2");
    g.pm(PlayerId::One).health = 20;
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).health, 26);
    let mut g = game(99);
    body(&mut g, PlayerId::One, "Mekka2");
    let before = g.state.rng.calls;
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.state.rng.calls, before);
}

#[test]
fn emboldener_can_buff_itself_permanently() {
    let mut g = game(100);
    let id = body(&mut g, PlayerId::One, "Mekka3");
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let (p, i) = g.locate(id).unwrap();
    let m = &g.p(p).board[i];
    assert_eq!((g.minion_attack(m), g.minion_max_health(m)), (1, 5));
}

#[test]
fn poultryizer_transforms_only_another_minion_without_death() {
    let mut g = game(101);
    let source = body(&mut g, PlayerId::One, "Mekka4");
    let victim = body(&mut g, PlayerId::Two, "CS2_182");
    g.pm(PlayerId::Two).board[0].health_bonus = 3;
    let mut events = vec![];
    g.start_turn(PlayerId::One, &mut events);
    assert!(g.locate(victim).is_none());
    assert!(g.locate(source).is_some());
    let chicken = &g.p(PlayerId::Two).board[0];
    assert_eq!(chicken.card.card.0, "Mekka4t");
    assert_eq!(
        (g.minion_attack(chicken), g.minion_max_health(chicken)),
        (1, 1)
    );
    assert!(g.state.death_log.is_empty());
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::Died(_, _) | Event::Summoned(..))));
    let mut empty = game(102);
    body(&mut empty, PlayerId::One, "Mekka4");
    let before = empty.state.rng.calls;
    empty.start_turn(PlayerId::One, &mut vec![]);
    assert_eq!(empty.state.rng.calls, before);
}

#[test]
fn v81_rejects_v82_effects_and_catalog_rejects_malformed_chicken() {
    let content = game_content::classic_classes_v17().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v81".into();
    let old = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v17", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            old,
            GameConfig {
                seed: 82,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut cards = content.cards().clone();
    cards.get_mut(&"Mekka4t".into()).unwrap().attack = 2;
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
}
