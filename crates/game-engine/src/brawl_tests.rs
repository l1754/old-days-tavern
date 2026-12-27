use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_brawl().unwrap());
    let classes = [Class::Warrior, Class::Warrior];
    let decks = classes.map(|class| {
        let wanted: &[&str] = &[
            "EX1_407", "EX1_407", "EX1_008", "EX1_010", "GVG_091", "EX1_556", "FP1_007", "EX1_402",
            "EX1_604", "EX1_097", "CS2_200", "CS2_200",
        ];
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                deck.push(c.card_id.clone());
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
fn cast(g: &mut Game) -> Transition {
    let card = hand(g, PlayerId::One, "EX1_407");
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
fn fewer_than_two_is_illegal_atomically() {
    for count in 0..2 {
        let mut g = setup(9);
        if count == 1 {
            minion(&mut g, PlayerId::Two, "CS2_200");
        }
        let card = hand(&mut g, PlayerId::One, "EX1_407");
        let before = g.full_information_digest();
        assert!(!g
            .legal_actions(PlayerId::One)
            .iter()
            .any(|a| matches!(a.action, Action::PlayCard {card:c,..} if c==card)));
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
fn both_sides_public_pool_one_draw_destroys_without_damage_or_shield_loss() {
    let mut g = setup(9);
    for (p, id) in [
        (PlayerId::One, "EX1_008"),
        (PlayerId::One, "EX1_010"),
        (PlayerId::One, "GVG_091"),
        (PlayerId::Two, "CS2_200"),
    ] {
        minion(&mut g, p, id);
    }
    let pool: Vec<_> = PlayerId::ALL
        .iter()
        .flat_map(|p| g.p(*p).board.iter().map(|m| m.card.id))
        .collect();
    let mut expected = g.state.rng.clone();
    let survivor = pool[expected.below(pool.len())];
    let t = cast(&mut g);
    assert_eq!(g.state.rng, expected);
    let left: Vec<_> = PlayerId::ALL
        .iter()
        .flat_map(|p| g.p(*p).board.iter().map(|m| m.card.id))
        .collect();
    assert_eq!(left, vec![survivor]);
    assert!(!t
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    assert_eq!(g.state.death_log.len(), 3);
}
#[test]
fn snapshot_does_not_destroy_new_deathrattle_bodies_and_order_is_play_order() {
    let mut g = setup(9);
    minion(&mut g, PlayerId::Two, "EX1_556");
    minion(&mut g, PlayerId::One, "FP1_007");
    minion(&mut g, PlayerId::Two, "CS2_200");
    let original: Vec<_> = PlayerId::ALL
        .iter()
        .flat_map(|p| g.p(*p).board.iter())
        .map(|m| (m.play_order, m.card.id, m.card.card.clone()))
        .collect();
    let mut rng = g.state.rng.clone();
    let survivor = original[rng.below(original.len())].1;
    let mut dead: Vec<_> = original.into_iter().filter(|m| m.1 != survivor).collect();
    dead.sort_by_key(|m| m.0);
    cast(&mut g);
    assert_eq!(
        g.state
            .death_log
            .iter()
            .map(|r| r.card.clone())
            .collect::<Vec<_>>(),
        dead.into_iter().map(|m| m.2).collect::<Vec<_>>()
    );
    assert_eq!(g.state.death_log.len(), 2);
    let bodies: Vec<_> = PlayerId::ALL
        .iter()
        .flat_map(|p| g.p(*p).board.iter())
        .collect();
    assert!(bodies.len() >= 2);
    assert!(bodies
        .iter()
        .any(|m| ["EX1_556t", "FP1_007t"].contains(&m.card.card.0.as_str())));
    assert!(g.state.death_log[0].card != g.state.death_log[1].card);
}
#[test]
fn destroyed_damage_triggers_do_not_gain_attack_or_armor() {
    let mut g = setup(9);
    minion(&mut g, PlayerId::One, "EX1_402");
    minion(&mut g, PlayerId::One, "EX1_604");
    minion(&mut g, PlayerId::Two, "CS2_200");
    let t = cast(&mut g);
    assert_eq!(g.p(PlayerId::One).armor, 0);
    assert!(!t.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged { .. } | PlayerEvent::AttackGained { .. }
    )));
}

#[test]
fn deterministic_all_candidates_can_survive_and_survivor_keeps_shield() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..64 {
        let mut g = setup(seed);
        for (p, id) in [
            (PlayerId::One, "EX1_008"),
            (PlayerId::One, "EX1_010"),
            (PlayerId::One, "GVG_091"),
            (PlayerId::Two, "CS2_200"),
        ] {
            minion(&mut g, p, id);
        }
        let mut same = g.clone();
        cast(&mut g);
        cast(&mut same);
        assert_eq!(g.full_information_digest(), same.full_information_digest());
        let m = PlayerId::ALL
            .iter()
            .flat_map(|p| g.p(*p).board.iter())
            .next()
            .unwrap();
        seen.insert(m.card.card.clone());
        if m.card.card.0 == "EX1_008" {
            assert!(m.divine_shield);
        }
    }
    assert_eq!(seen.len(), 4);
}
#[test]
fn abomination_loser_can_kill_original_survivor_in_later_death_phase() {
    for seed in 0..64 {
        let mut g = setup(seed);
        minion(&mut g, PlayerId::One, "EX1_097");
        minion(&mut g, PlayerId::Two, "CS2_200");
        g.pm(PlayerId::Two).board[0].damage = 5;
        let t = cast(&mut g);
        if g.state.death_log.len() == 2 {
            assert!(PlayerId::ALL.iter().all(|p| g.p(*p).board.is_empty()));
            assert_eq!(g.p(PlayerId::One).health, 28);
            assert_eq!(g.p(PlayerId::Two).health, 28);
            assert!(t
                .events
                .iter()
                .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
            return;
        }
    }
    panic!("no Abomination loser sample");
}
#[test]
fn older_profile_rejects_new_primitive() {
    let c = game_content::tgt_brawl().unwrap();
    let mut manifest = c.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v34".into();
    let old =
        ContentCatalog::checked_parts(manifest, c.cards().clone(), "synthetic-old-brawl".into())
            .unwrap();
    assert!(semantics_for(&old).is_none());
}
