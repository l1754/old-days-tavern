use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_arcane_missiles().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Mage {
            &["EX1_277", "EX1_277", "CS2_142", "EX1_563"]
        } else {
            &[
                "CS2_231", "EX1_556", "EX1_008", "EX1_402", "EX1_097", "EX1_414", "EX1_604",
                "NEW1_023", "EX1_010",
            ]
        };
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
            seed: 1,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g.state.rng = rng::Rng::new(seed);
    g
}
fn cast(g: &mut Game) -> Transition {
    let card = hand(g, PlayerId::One, "EX1_277");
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
fn spell_power_adds_projectiles_not_damage_and_single_pool_consumes_each_draw() {
    for (source, count) in [(None, 3), (Some("CS2_142"), 4), (Some("EX1_563"), 8)] {
        let mut g = setup(0);
        if let Some(id) = source {
            minion(&mut g, PlayerId::One, id);
        }
        let calls = g.state.rng.calls;
        let t = cast(&mut g);
        assert_eq!(g.p(PlayerId::Two).health, 30 - count);
        assert_eq!(g.state.rng.calls - calls, count as u64);
        assert_eq!(
            t.events
                .iter()
                .filter(|e| matches!(e, PlayerEvent::Damaged { amount: 1, .. }))
                .count(),
            count as usize
        );
    }
}
#[test]
fn mortally_wounded_body_is_excluded_before_its_death_event() {
    let mut g = setup(0);
    let id = minion(&mut g, PlayerId::Two, "CS2_231");
    let t = cast(&mut g);
    assert!(g.locate(id).is_none());
    assert_eq!(g.p(PlayerId::Two).health, 28);
    assert_eq!(g.state.rng.calls, 3);
    let last = t
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    let died = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    assert!(last < died);
}
#[test]
fn deathrattle_body_is_not_available_to_remaining_missiles() {
    let mut g = setup(0);
    let id = minion(&mut g, PlayerId::Two, "EX1_556");
    g.pm(PlayerId::Two).board[0].damage = 2;
    let t = cast(&mut g);
    assert!(g.locate(id).is_none());
    let body = &g.p(PlayerId::Two).board[0];
    assert_eq!(body.card.card.0, "skele21");
    assert_eq!(body.damage, 0);
    assert_eq!(g.p(PlayerId::Two).health, 28);
    let last = t
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    let summoned = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Summoned { .. }))
        .unwrap();
    assert!(last < summoned);
}
#[test]
fn shield_costs_a_missile_then_later_hit_can_kill_the_same_body() {
    let mut g = setup(0);
    let id = minion(&mut g, PlayerId::Two, "EX1_008");
    let t = cast(&mut g);
    assert!(g.locate(id).is_none());
    assert_eq!(g.p(PlayerId::Two).health, 29);
    assert_eq!(g.state.rng.calls, 3);
    assert_eq!(
        t.events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::ShieldLost { .. }))
            .count(),
        1
    );
}
#[test]
fn dying_smith_stays_a_trigger_source_and_new_armor_absorbs_later_projectile() {
    let seed = (0..100)
        .find(|seed| {
            let mut r = rng::Rng::new(*seed);
            r.below(4) == 1 && r.below(3) == 1 && r.below(2) == 0
        })
        .unwrap();
    let mut g = setup(seed);
    minion(&mut g, PlayerId::Two, "EX1_402");
    g.pm(PlayerId::Two).board[0].damage = 3;
    minion(&mut g, PlayerId::Two, "CS2_231");
    let frothing = minion(&mut g, PlayerId::Two, "EX1_604");
    cast(&mut g);
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
    assert_eq!(g.p(PlayerId::Two).armor, 1);
    assert_eq!(g.p(PlayerId::Two).health, 30);
    assert_eq!(g.attack_value(InternalTarget::Minion(frothing)), 4);
}
#[test]
fn hero_lethal_does_not_skip_other_targets_or_final_deathrattle_draw() {
    let seed = (0..100)
        .find(|seed| rng::Rng::new(*seed).below(2) == 0)
        .unwrap();
    let mut g = setup(seed);
    g.pm(PlayerId::One).health = 1;
    g.pm(PlayerId::Two).health = 1;
    minion(&mut g, PlayerId::Two, "EX1_097");
    g.pm(PlayerId::Two).board[0].damage = 3;
    cast(&mut g);
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert_eq!(g.state.rng.calls, 2);
    assert_eq!(g.outcome(), Some(Outcome::Draw));
}
#[test]
fn empty_live_pool_stops_without_extra_rng_consumption() {
    let mut g = setup(0);
    g.pm(PlayerId::Two).health = 1;
    cast(&mut g);
    assert_eq!(g.state.rng.calls, 1);
    assert_eq!(g.outcome(), Some(Outcome::Winner(PlayerId::One)));
}
#[test]
fn random_damage_can_hit_protected_and_stealthed_minions() {
    for card in ["NEW1_023", "EX1_010"] {
        let mut g = setup(0);
        let id = minion(&mut g, PlayerId::Two, card);
        cast(&mut g);
        assert!(
            g.locate(id).is_none(),
            "random targeting bypasses protection and stealth"
        );
    }
}
#[test]
fn determinism_tracks_changing_pool_and_seeds_vary_visible_hits() {
    let mut results = std::collections::BTreeSet::new();
    for seed in 0..24 {
        let mut g = setup(seed);
        minion(&mut g, PlayerId::Two, "EX1_414");
        minion(&mut g, PlayerId::Two, "CS2_231");
        let mut same = g.clone();
        assert_eq!(cast(&mut g), cast(&mut same));
        assert_eq!(g.full_information_digest(), same.full_information_digest());
        results.insert((
            g.p(PlayerId::Two).health,
            g.p(PlayerId::Two).board.len(),
            g.p(PlayerId::Two).board[0].damage,
        ));
    }
    assert!(results.len() > 1);
}
#[test]
fn supplied_target_is_illegal_atomic_and_previous_profile_rejects_new_effect() {
    let mut g = setup(0);
    let card = hand(&mut g, PlayerId::One, "EX1_277");
    let state = g.state.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::Two)),
                    position: None,
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.state, state);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v31".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}
