use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_cleave().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let required: [Vec<CardId>; 2] = [
        ["CS2_114", "CS2_114", "CS2_142"]
            .into_iter()
            .map(Into::into)
            .collect(),
        [
            "CS2_231", "CS2_231", "EX1_010", "GVG_091", "EX1_032", "EX1_556", "FP1_007", "CS2_200",
            "CS2_200",
        ]
        .into_iter()
        .map(Into::into)
        .collect(),
    ];
    let decks = std::array::from_fn(|i| {
        let mut deck = required[i].clone();
        for option in deck_rules(&content, classes[i]).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == option.card_id).count()
                    < usize::from(option.max_copies)
            {
                deck.push(option.card_id.clone());
            }
        }
        deck
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn cleave(g: &mut Game) -> Transition {
    let card = hand(g, PlayerId::One, "CS2_114");
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    )
}
#[test]
fn fewer_than_two_enemies_rejects_atomically_without_random_consumption() {
    for count in 0..2 {
        let mut g = setup(1);
        if count == 1 {
            minion(&mut g, PlayerId::Two, "CS2_231");
        }
        let card = hand(&mut g, PlayerId::One, "CS2_114");
        assert!(!g
            .legal_actions(PlayerId::One)
            .iter()
            .any(|a| matches!(a.action,Action::PlayCard {card:c,..} if c==card)));
        let before = g.full_information_digest();
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::PlayCard {
                        card,
                        target: None,
                        position: None,
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(g.full_information_digest(), before);
    }
}
#[test]
fn random_selection_ignores_stealth_and_targeting_protection() {
    let mut g = setup(2);
    minion(&mut g, PlayerId::Two, "EX1_010");
    minion(&mut g, PlayerId::Two, "GVG_091");
    let own_health = g.p(PlayerId::One).health;
    let enemy_health = g.p(PlayerId::Two).health;
    let result = cleave(&mut g);
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 2);
    assert_eq!(
        (g.p(PlayerId::One).health, g.p(PlayerId::Two).health),
        (own_health, enemy_health)
    );
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Damaged { amount: 2, .. }))
            .count(),
        2
    );
}
#[test]
fn both_hits_precede_deathrattles_and_new_bodies_are_not_reselected() {
    let mut g = setup(3);
    minion(&mut g, PlayerId::Two, "EX1_556");
    g.pm(PlayerId::Two).board[0].damage = 1;
    minion(&mut g, PlayerId::Two, "FP1_007");
    let result = cleave(&mut g);
    assert_eq!(g.p(PlayerId::Two).board.len(), 2);
    assert!(g.p(PlayerId::Two).board.iter().all(|m| m.damage == 0));
    assert!(g
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.card.0 == "skele21"));
    assert!(g
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.card.0 == "FP1_007t"));
    let last_hit = result
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    let first_death = result
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    assert!(last_hit < first_death);
}
#[test]
fn spell_damage_and_divine_shield_use_existing_damage_semantics() {
    let mut g = setup(4);
    minion(&mut g, PlayerId::One, "CS2_142");
    minion(&mut g, PlayerId::Two, "CS2_200");
    minion(&mut g, PlayerId::Two, "EX1_032");
    let result = cleave(&mut g);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 3);
    assert_eq!(g.p(PlayerId::Two).board[1].damage, 0);
    assert!(!g.p(PlayerId::Two).board[1].divine_shield);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Damaged { amount: 3, .. }))
            .count(),
        1
    );
}
#[test]
fn same_seed_reproduces_distinct_target_pairs_and_other_seeds_vary() {
    let mut results = std::collections::BTreeSet::new();
    for seed in 0..24 {
        let mut pair = Vec::new();
        for _ in 0..2 {
            let mut g = setup(seed);
            for id in [
                "CS2_200", "CS2_200", "EX1_010", "GVG_091", "EX1_032", "EX1_556", "FP1_007",
            ] {
                minion(&mut g, PlayerId::Two, id);
            }
            let result = cleave(&mut g);
            let targets: std::collections::BTreeSet<_> = result
                .events
                .iter()
                .filter_map(|e| match e {
                    PlayerEvent::Damaged {
                        target: Target::Minion(h),
                        ..
                    }
                    | PlayerEvent::ShieldLost {
                        target: Target::Minion(h),
                        ..
                    } => Some(*h),
                    _ => None,
                })
                .collect();
            assert_eq!(targets.len(), 2);
            pair.push((targets, g.full_information_digest()));
        }
        assert_eq!(pair[0], pair[1]);
        results.insert(pair.remove(0).0);
    }
    assert!(results.len() > 1);
}
#[test]
fn profile_gate_and_public_hypothesis_preserve_random_legal_actions() {
    let mut g = setup(5);
    minion(&mut g, PlayerId::Two, "CS2_200");
    minion(&mut g, PlayerId::Two, "CS2_200");
    hand(&mut g, PlayerId::One, "CS2_114");
    let view = g.observe(PlayerId::One);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 42,
    };
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v23".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}
