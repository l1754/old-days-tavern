use super::tests::{apply, begin, set_active};
#[test]
fn v43_redirect_final_minion_poison_freeze_shield_immune() {
    for card in ["EX1_170", "CS2_033"] {
        for protected in [0, 1, 2] {
            let mut g = setup();
            let a = body(&mut g, PlayerId::One, card);
            let d = body(&mut g, PlayerId::One, "CS2_200");
            g.pm(PlayerId::One).board[1].divine_shield = protected == 1;
            g.pm(PlayerId::One).board[1].immune_this_turn = protected == 2;
            secret(&mut g, PlayerId::Two, "EX1_533");
            chosen_seed(&mut g, 2, 1);
            strike(&mut g, InternalTarget::Minion(a));
            if card == "EX1_170" && protected == 0 {
                assert!(g.locate(d).is_none());
            } else {
                let (p, i) = g.locate(d).unwrap();
                let m = &g.p(p).board[i];
                assert_eq!(m.damage, if protected == 0 { 3 } else { 0 });
                assert_eq!(m.frozen, card == "CS2_033" && protected == 0);
            }
            assert_eq!(g.p(PlayerId::Two).health, 30);
        }
    }
    for card in ["EX1_170", "CS2_033"] {
        let mut g = setup();
        let a = body(&mut g, PlayerId::One, "CS2_200");
        let d = body(&mut g, PlayerId::One, card);
        g.pm(PlayerId::One).board[1].health_bonus = 20;
        secret(&mut g, PlayerId::Two, "EX1_533");
        chosen_seed(&mut g, 2, 1);
        strike(&mut g, InternalTarget::Minion(a));
        if card == "EX1_170" {
            assert!(g.locate(a).is_none());
        } else {
            let (p, i) = g.locate(a).unwrap();
            assert!(g.p(p).board[i].frozen);
        }
        assert!(g.locate(d).is_some());
    }
}
#[test]
fn v43_immune_hero_is_candidate_damage_blocked_and_longbow_rattle_window() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "CS2_120");
    g.pm(PlayerId::One).immune = true;
    secret(&mut g, PlayerId::Two, "EX1_533");
    strike(&mut g, InternalTarget::Minion(a));
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert!(g.p(PlayerId::Two).secrets.is_empty());
    let mut g = setup();
    equip(&mut g, PlayerId::One, "DS1_188");
    body(&mut g, PlayerId::One, "EX1_097");
    secret(&mut g, PlayerId::Two, "EX1_533");
    strike(&mut g, InternalTarget::Hero(PlayerId::One));
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert_eq!(g.p(PlayerId::Two).health, 28);
    assert_eq!(g.state.longbow_attack_window, None);
}
#[test]
fn v43_explosive_lethal_or_outcome_cancels_pending_misdirection() {
    for hero_health in [30, 2] {
        let mut g = setup();
        let a = body(&mut g, PlayerId::One, "EX1_008");
        g.pm(PlayerId::One).board[0].divine_shield = false;
        g.pm(PlayerId::One).health = hero_health;
        secret(&mut g, PlayerId::Two, "EX1_610");
        secret(&mut g, PlayerId::Two, "EX1_533");
        let rng = g.state.rng.clone();
        strike(&mut g, InternalTarget::Minion(a));
        assert_eq!(g.state.rng, rng);
        assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
        assert_eq!(g.p(PlayerId::Two).health, 30);
        assert!(g.locate(a).is_none());
    }
}

use super::*;
#[test]
fn v43_redirect_public_snapshots_survive_return_and_death_for_both_viewers() {
    for returned in [true, false] {
        let mut g = setup();
        let a = body(&mut g, PlayerId::One, "CS2_120");
        let d = body(&mut g, PlayerId::Two, "CS2_120");
        secret(&mut g, PlayerId::Two, "EX1_533");
        if returned {
            secret(&mut g, PlayerId::Two, "EX1_611");
        }
        chosen_seed(&mut g, 2, 1);
        let (_, events) = queue(
            &mut g,
            InternalTarget::Minion(a),
            InternalTarget::Hero(PlayerId::Two),
        );
        if !returned {
            g.pm(PlayerId::One).board[0].damage = 999;
            g.pm(PlayerId::Two).board[0].damage = 999;
            g.checkpoint(&mut vec![]);
        }
        assert!(g.locate(a).is_none());
        let event = events
            .iter()
            .find(|e| matches!(e, Event::AttackRedirected { .. }))
            .unwrap();
        for viewer in PlayerId::ALL {
            let projected = g.project_event(
                event,
                viewer,
                &g.state.handles,
                &mut BTreeMap::new(),
                &mut 1000,
            );
            match projected {
                PlayerEvent::AttackRedirected {
                    attacker_card,
                    defender_card,
                    attacker_owner,
                    defender_owner,
                    ..
                } => {
                    assert_eq!(attacker_card, Some("CS2_120".into()));
                    assert_eq!(defender_card, Some("CS2_120".into()));
                    assert_eq!(attacker_owner, PlayerId::One);
                    assert_eq!(defender_owner, PlayerId::Two);
                }
                _ => panic!("expected Redirect"),
            }
        }
        if !returned {
            assert!(g.locate(d).is_none());
        }
    }
}

fn setup() -> Game {
    let classes = [Class::Hunter; 2];
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v43().unwrap()),
        GameConfig {
            seed: 43,
            classes,
            decks: classes
                .map(|c| game_content::fixed_deck_for("classic-4944-classes-v43", c).unwrap()),
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn body(g: &mut Game, p: PlayerId, card: &str) -> EntityId {
    let id = g
        .summon_token(p, &card.into(), g.p(p).board.len(), &mut vec![])
        .unwrap();
    let i = g.locate(id).unwrap().1;
    g.pm(p).board[i].summoned_turn = 0;
    g.refresh_handles();
    id
}
fn secret(g: &mut Game, p: PlayerId, card: &str) {
    let id = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.state.next_play_order += 1;
    let play_order = g.state.next_play_order;
    g.pm(p).secrets.push(Secret {
        card: CardInstance {
            id,
            card: card.into(),
            cost_reduction: 0,
            cost_increase: 0,
        },
        play_order,
    });
    g.refresh_handles();
}
fn equip(g: &mut Game, p: PlayerId, card: &str) {
    let id = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(p).weapon = Some(Weapon {
        card: CardInstance {
            id,
            card: card.into(),
            cost_reduction: 0,
            cost_increase: 0,
        },
        durability: 2,
        upgrades: 0,
        attack_loss: 0,
        play_order: 1,
    });
}
fn strike(g: &mut Game, attacker: InternalTarget) -> Transition {
    let from = match attacker {
        InternalTarget::Hero(p) => Target::Hero(p),
        InternalTarget::Minion(id) => Target::Minion(g.handle(PlayerId::One, id)),
    };
    apply(
        g,
        PlayerId::One,
        Action::Attack {
            attacker: from,
            defender: Target::Hero(PlayerId::Two),
        },
    )
}
fn chosen_seed(g: &mut Game, n: usize, wanted: usize) {
    let seed = (0..10000)
        .find(|s| rng::Rng::new(*s).below(n) == wanted)
        .unwrap();
    g.state.rng = rng::Rng::new(seed);
}
fn queue(g: &mut Game, a: InternalTarget, d: InternalTarget) -> (InternalTarget, Vec<Event>) {
    let mut ev = vec![];
    let d = g.resolve_attack_secrets(PlayerId::One, PlayerId::Two, Some(a), d, &mut ev);
    (d, ev)
}
#[test]
fn v43_minion_redirects_to_own_active_hero_and_retaliates_without_wear() {
    for weapon in [None, Some("DS1_188"), Some("EX1_536")] {
        let mut g = setup();
        let a = body(&mut g, PlayerId::One, "CS2_120");
        if let Some(w) = weapon {
            equip(&mut g, PlayerId::One, w);
        }
        g.pm(PlayerId::One).hero_attack_bonus = 1;
        secret(&mut g, PlayerId::Two, "EX1_533");
        let before = g.state.rng.clone();
        let mut expected = before;
        expected.below(1);
        let t = strike(&mut g, InternalTarget::Minion(a));
        assert_eq!(g.p(PlayerId::Two).health, 30);
        assert_eq!(g.p(PlayerId::One).health, 28);
        assert_eq!(g.state.rng, expected);
        assert_eq!(g.p(PlayerId::One).hero_attacks, 0);
        assert_eq!(g.state.longbow_attack_window, None);
        if let Some(w) = &g.p(PlayerId::One).weapon {
            assert_eq!(w.durability, if weapon == Some("EX1_536") { 3 } else { 2 });
        }
        assert_eq!(
            t.events
                .iter()
                .filter(|e| matches!(e, PlayerEvent::Attacked { .. }))
                .count(),
            1
        );
        assert!(t.events.iter().any(|e| matches!(
            e,
            PlayerEvent::AttackRedirected {
                defender: Target::Hero(PlayerId::One),
                ..
            }
        )));
        if weapon.is_some() {
            assert!(g.locate(a).is_none());
        } else {
            assert_eq!(g.p(PlayerId::One).board[0].damage, 1);
            assert_eq!(g.p(PlayerId::One).board[0].attacks, 1);
        }
    }
}
#[test]
fn v43_hero_no_candidates_retains_secret_no_rng() {
    let mut g = setup();
    equip(&mut g, PlayerId::One, "DS1_188");
    secret(&mut g, PlayerId::Two, "EX1_533");
    let rng = g.state.rng.clone();
    strike(&mut g, InternalTarget::Hero(PlayerId::One));
    assert_eq!(g.p(PlayerId::Two).health, 25);
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
    assert_eq!(g.state.rng, rng);
    assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().durability, 1);
}
#[test]
fn v43_pool_stable_all_sides_ignores_stealth_taunt_and_mortally_wounded() {
    for pick in 0..4 {
        let mut g = setup();
        let a = body(&mut g, PlayerId::One, "CS2_120");
        let x = body(&mut g, PlayerId::One, "CS2_120");
        let y = body(&mut g, PlayerId::Two, "CS2_120");
        let z = body(&mut g, PlayerId::Two, "CS2_120");
        let dead = body(&mut g, PlayerId::Two, "CS2_120");
        g.pm(PlayerId::Two).board[2].damage = 999;
        g.pm(PlayerId::One).board[1].stealth = true;
        g.pm(PlayerId::Two).board[0].granted_taunt = true;
        secret(&mut g, PlayerId::Two, "EX1_533");
        chosen_seed(&mut g, 4, pick);
        let mut expected = g.state.rng.clone();
        expected.below(4);
        let (d, events) = queue(
            &mut g,
            InternalTarget::Minion(a),
            InternalTarget::Hero(PlayerId::Two),
        );
        assert_eq!(
            d,
            [
                InternalTarget::Hero(PlayerId::One),
                InternalTarget::Minion(x),
                InternalTarget::Minion(y),
                InternalTarget::Minion(z)
            ][pick]
        );
        assert_ne!(d, InternalTarget::Minion(dead));
        assert_eq!(g.state.rng, expected);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::AttackRedirected { .. }))
                .count(),
            1
        );
    }
}
#[test]
fn v43_no_own_turn_secret_or_minion_target_trigger() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "CS2_120");
    let d = body(&mut g, PlayerId::Two, "CS2_120");
    secret(&mut g, PlayerId::Two, "EX1_533");
    let rng = g.state.rng.clone();
    queue(&mut g, InternalTarget::Minion(a), InternalTarget::Minion(d));
    assert_eq!(g.state.rng, rng);
    let mut ev = vec![];
    g.resolve_attack_secrets(
        PlayerId::Two,
        PlayerId::Two,
        Some(InternalTarget::Minion(a)),
        InternalTarget::Hero(PlayerId::Two),
        &mut ev,
    );
    assert!(ev.is_empty());
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
}
#[test]
fn v43_freezing_both_orders_cancel_without_second_attack() {
    for first in [true, false] {
        let mut g = setup();
        let a = body(&mut g, PlayerId::One, "CS2_120");
        for id in if first {
            ["EX1_533", "EX1_611"]
        } else {
            ["EX1_611", "EX1_533"]
        } {
            secret(&mut g, PlayerId::Two, id);
        }
        let rng = g.state.rng.clone();
        strike(&mut g, InternalTarget::Minion(a));
        assert!(g.locate(a).is_none());
        assert_eq!(g.p(PlayerId::One).health, 30);
        assert_eq!(g.p(PlayerId::Two).health, 30);
        let returned = g.p(PlayerId::One).hand.iter().find(|c| c.id == a).unwrap();
        assert_eq!(returned.cost_increase, 2);
        assert_eq!(g.p(PlayerId::Two).secrets.len(), usize::from(!first));
        if !first {
            assert_eq!(g.state.rng, rng);
        }
    }
}
#[test]
fn v43_snake_queue_both_orders_and_target_owner_only() {
    for snake_first in [true, false] {
        for friendly in [true, false] {
            let mut g = setup();
            let a = body(&mut g, PlayerId::One, "CS2_120");
            let p = if friendly {
                PlayerId::One
            } else {
                PlayerId::Two
            };
            let d = body(&mut g, p, "CS2_120");
            for id in if snake_first {
                ["EX1_554", "EX1_533"]
            } else {
                ["EX1_533", "EX1_554"]
            } {
                secret(&mut g, PlayerId::Two, id);
            }
            chosen_seed(&mut g, 2, 1);
            let (target, _) = queue(
                &mut g,
                InternalTarget::Minion(a),
                InternalTarget::Hero(PlayerId::Two),
            );
            assert_eq!(target, InternalTarget::Minion(d));
            let count = g
                .p(PlayerId::Two)
                .board
                .iter()
                .filter(|m| m.card.card.0 == "EX1_554t")
                .count();
            assert_eq!(count, if !snake_first && !friendly { 3 } else { 0 });
        }
    }
}
#[test]
fn v43_hero_secrets_both_orders_do_not_trigger_on_wrong_hero() {
    for card in ["EX1_289", "EX1_610", "EX1_594"] {
        for first in [true, false] {
            let mut g = setup();
            let a = body(&mut g, PlayerId::One, "CS2_120");
            for id in if first {
                [card, "EX1_533"]
            } else {
                ["EX1_533", card]
            } {
                secret(&mut g, PlayerId::Two, id);
            }
            let (_, events) = queue(
                &mut g,
                InternalTarget::Minion(a),
                InternalTarget::Hero(PlayerId::Two),
            );
            let reveals = events
                .iter()
                .filter(|e| matches!(e, Event::SecretRevealed(..)))
                .count();
            assert_eq!(reveals, if first && card != "EX1_594" { 2 } else { 1 });
            if !first {
                assert!(g
                    .p(PlayerId::Two)
                    .secrets
                    .iter()
                    .any(|s| s.card.card.0 == card));
            }
            if first && card == "EX1_594" {
                assert!(g.locate(a).is_none());
                assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
            }
        }
    }
}
#[test]
fn v43_hero_redirect_gorehowl_and_longbow_use_final_target_once() {
    for weapon in ["EX1_411", "DS1_188"] {
        let mut g = setup();
        equip(&mut g, PlayerId::One, weapon);
        let d = body(&mut g, PlayerId::One, "CS2_200");
        g.pm(PlayerId::One).board[0].health_bonus = 20;
        secret(&mut g, PlayerId::Two, "EX1_533");
        strike(&mut g, InternalTarget::Hero(PlayerId::One));
        let w = g.p(PlayerId::One).weapon.as_ref().unwrap();
        assert_eq!(w.durability, if weapon == "EX1_411" { 2 } else { 1 });
        assert_eq!(w.attack_loss, u32::from(weapon == "EX1_411"));
        assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
        assert_eq!(g.p(PlayerId::Two).health, 30);
        assert_eq!(
            g.p(PlayerId::One).health,
            if weapon == "DS1_188" { 30 } else { 24 }
        );
        assert_eq!(g.state.longbow_attack_window, None);
        assert!(g.locate(d).is_some());
    }
}
#[test]
fn v43_both_bows_gain_only_actual_reveal_hidden_observation_safe() {
    let mut g = setup();
    for p in PlayerId::ALL {
        equip(&mut g, p, "EX1_536");
    }
    let a = body(&mut g, PlayerId::One, "CS2_120");
    secret(&mut g, PlayerId::Two, "EX1_533");
    let before = serde_json::to_string(&g.observe(PlayerId::One)).unwrap();
    assert!(!before.contains("RedirectHeroAttack"));
    assert!(!before.contains("EX1_533"));
    strike(&mut g, InternalTarget::Minion(a));
    for p in PlayerId::ALL {
        assert_eq!(g.p(p).weapon.as_ref().unwrap().durability, 3);
    }
}
