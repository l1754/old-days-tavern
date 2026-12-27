use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_cone_of_cold().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Mage {
            &[
                "EX1_275", "EX1_275", "EX1_563", "CS2_142", "CS2_200", "EX1_393",
            ]
        } else {
            &[
                "CS2_200", "CS2_200", "CS2_182", "CS2_182", "CS2_231", "EX1_008", "NEW1_023",
                "EX1_010", "EX1_556", "EX1_402", "EX1_604",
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
            seed: 9,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn cast(g: &mut Game, id: EntityId) -> Transition {
    let card = hand(g, PlayerId::One, "EX1_275");
    let target = Some(Target::Minion(g.handle(PlayerId::One, id)));
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    )
}
#[test]
fn center_hits_exact_three_original_same_side_neighbors_and_edges_hit_two() {
    for index in [0, 1, 2, 3] {
        let mut g = setup();
        let own = minion(&mut g, PlayerId::One, "CS2_200");
        let ids = [
            minion(&mut g, PlayerId::Two, "CS2_200"),
            minion(&mut g, PlayerId::Two, "CS2_182"),
            minion(&mut g, PlayerId::Two, "CS2_200"),
            minion(&mut g, PlayerId::Two, "CS2_182"),
        ];
        let calls = g.state.rng.calls;
        cast(&mut g, ids[index]);
        assert_eq!(g.state.rng.calls, calls);
        assert_eq!(g.p(PlayerId::One).board[0].card.id, own);
        assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
        for (i, m) in g.p(PlayerId::Two).board.iter().enumerate() {
            let hit = i.abs_diff(index) <= 1;
            assert_eq!(m.damage, u32::from(hit));
            assert_eq!(m.frozen, hit);
        }
    }
}
#[test]
fn shield_blocks_damage_but_not_freeze_and_single_body_does_not_cross_sides() {
    let mut g = setup();
    minion(&mut g, PlayerId::One, "CS2_200");
    let id = minion(&mut g, PlayerId::Two, "EX1_008");
    cast(&mut g, id);
    let m = &g.p(PlayerId::Two).board[0];
    assert!(m.frozen);
    assert!(!m.divine_shield);
    assert_eq!(m.damage, 0);
    assert!(!g.p(PlayerId::One).board[0].frozen);
}
#[test]
fn adjacent_protected_and_stealthed_bodies_are_hit_but_cannot_be_primary_target() {
    let mut g = setup();
    let protected = minion(&mut g, PlayerId::Two, "NEW1_023");
    let target = minion(&mut g, PlayerId::Two, "CS2_200");
    let stealth = minion(&mut g, PlayerId::Two, "EX1_010");
    let card = hand(&mut g, PlayerId::One, "EX1_275");
    for id in [protected, stealth] {
        let target = Some(Target::Minion(g.handle(PlayerId::One, id)));
        let before = g.state.clone();
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::PlayCard {
                        card,
                        target,
                        position: None,
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(g.state, before);
    }
    cast(&mut g, target);
    let m = &g.p(PlayerId::Two).board[0];
    assert_eq!(m.card.id, protected);
    assert_eq!(m.damage, 1);
    assert!(m.frozen);
    assert!(g.locate(stealth).is_none());
}
#[test]
fn damage_and_freeze_finish_before_deathrattle_and_new_body_is_not_frozen() {
    let mut g = setup();
    let golem = minion(&mut g, PlayerId::Two, "EX1_556");
    g.pm(PlayerId::Two).board[0].damage = 2;
    let target = minion(&mut g, PlayerId::Two, "CS2_200");
    let t = cast(&mut g, target);
    assert!(g.locate(golem).is_none());
    let token = g
        .p(PlayerId::Two)
        .board
        .iter()
        .find(|m| m.card.card.0 == "skele21")
        .unwrap();
    assert_eq!(token.damage, 0);
    assert!(!token.frozen);
    let freeze = t
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::Frozen { .. }))
        .unwrap();
    let died = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    assert!(freeze < died);
}
#[test]
fn friendly_target_snapshots_spell_power_once_and_can_enable_enrage() {
    let mut g = setup();
    let amani = minion(&mut g, PlayerId::One, "EX1_393");
    let kobold = minion(&mut g, PlayerId::One, "CS2_142");
    minion(&mut g, PlayerId::One, "CS2_200");
    cast(&mut g, kobold);
    assert!(g.locate(kobold).is_none());
    let m = &g.p(PlayerId::One).board[0];
    assert_eq!(m.card.id, amani);
    assert_eq!(m.damage, 2);
    assert_eq!(g.minion_attack(m), 5);
    assert!(m.frozen);
    assert_eq!(g.p(PlayerId::One).board[1].damage, 2);
}
#[test]
fn lethal_smith_and_frothing_share_the_damage_batch_then_freeze() {
    let mut g = setup();
    let smith = minion(&mut g, PlayerId::Two, "EX1_402");
    g.pm(PlayerId::Two).board[0].damage = 3;
    let target = minion(&mut g, PlayerId::Two, "CS2_200");
    let frothing = minion(&mut g, PlayerId::Two, "EX1_604");
    cast(&mut g, target);
    assert!(g.locate(smith).is_none());
    assert_eq!(g.p(PlayerId::Two).armor, 3);
    assert_eq!(g.attack_value(InternalTarget::Minion(frothing)), 5);
    assert!(g.p(PlayerId::Two).board.iter().all(|m| m.frozen));
}
#[test]
fn legal_insertion_positions_change_later_cone_coverage() {
    let mut base = setup();
    let a = minion(&mut base, PlayerId::Two, "CS2_200");
    let b = minion(&mut base, PlayerId::Two, "CS2_200");
    for position in [0, 1] {
        let mut g = base.clone();
        set_active(&mut g, PlayerId::Two);
        let card = hand(&mut g, PlayerId::Two, "CS2_231");
        apply(
            &mut g,
            PlayerId::Two,
            Action::PlayCard {
                card,
                target: None,
                position: Some(position),
                choice: None,
            },
        );
        set_active(&mut g, PlayerId::One);
        cast(&mut g, a);
        let (owner, i) = g.locate(b).unwrap();
        assert_eq!(
            g.p(owner).board[i].damage,
            if position == 0 { 1 } else { 0 }
        );
    }
}
#[test]
fn illegal_hero_or_missing_target_is_atomic_and_old_profile_rejects_operation() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "EX1_275");
    for target in [None, Some(Target::Hero(PlayerId::Two))] {
        let state = g.state.clone();
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::PlayCard {
                        card,
                        target,
                        position: None,
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(g.state, state);
    }
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v32".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}
