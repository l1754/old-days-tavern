use super::tests::{apply, begin, set_active};
use super::*;
fn setup() -> Game {
    let classes = [Class::Hunter; 2];
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v42().unwrap()),
        GameConfig {
            seed: 42,
            classes,
            decks: classes.map(|class| {
                game_content::fixed_deck_for("classic-4944-classes-v42", class).unwrap()
            }),
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn give(g: &mut Game, owner: PlayerId, id: &str) -> EntityHandle {
    if !g.p(owner).hand.iter().any(|c| c.card.0 == id) {
        let entity = EntityId(g.state.next_entity);
        g.state.next_entity += 1;
        g.pm(owner).hand.push(CardInstance {
            id: entity,
            card: id.into(),
            cost_reduction: 0,
            cost_increase: 0,
        });
    }
    let entity = g.p(owner).hand.iter().find(|c| c.card.0 == id).unwrap().id;
    g.refresh_handles();
    g.handle(owner, entity)
}
fn play(g: &mut Game, owner: PlayerId, id: &str) -> Transition {
    set_active(g, owner);
    let card = give(g, owner, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion).then_some(0);
    apply(
        g,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    )
}

fn body(g: &mut Game, owner: PlayerId, id: &str) -> EntityId {
    let entity = g
        .summon_token(owner, &id.into(), g.p(owner).board.len(), &mut vec![])
        .unwrap();
    let i = g.locate(entity).unwrap().1;
    g.pm(owner).board[i].summoned_turn = 0;
    g.refresh_handles();
    entity
}
fn secret(g: &mut Game, owner: PlayerId, id: &str) {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.state.next_play_order += 1;
    let order = g.state.next_play_order;
    g.pm(owner).secrets.push(Secret {
        card: CardInstance {
            id: entity,
            card: id.into(),
            cost_reduction: 0,
            cost_increase: 0,
        },
        play_order: order,
    });
    g.refresh_handles();
}
fn durability(g: &Game, p: PlayerId) -> u8 {
    g.p(p).weapon.as_ref().unwrap().durability
}
fn swing(g: &mut Game, p: PlayerId, defender: Target) {
    set_active(g, p);
    g.pm(p).hero_attacks = 0;
    apply(
        g,
        p,
        Action::Attack {
            attacker: Target::Hero(p),
            defender,
        },
    );
}
#[test]
fn flare_removes_only_stealth_both_boards_and_enemy_secrets_without_reveal() {
    let mut g = setup();
    for p in PlayerId::ALL {
        play(&mut g, p, "EX1_536");
    }
    let mut ids = vec![];
    for p in PlayerId::ALL {
        let id = body(&mut g, p, "EX1_010");
        let i = g.locate(id).unwrap().1;
        let m = &mut g.pm(p).board[i];
        m.stealth = true;
        m.granted_taunt = true;
        m.divine_shield = true;
        m.attack_bonus = 2;
        m.card.cost_increase = 2;
        ids.push(id);
        secret(&mut g, p, "EX1_610");
        secret(&mut g, p, "EX1_611");
    }
    let deck = g.p(PlayerId::One).deck.len();
    play(&mut g, PlayerId::One, "EX1_544");
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 1);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 2);
    assert!(g.p(PlayerId::Two).secrets.is_empty());
    assert_eq!(
        (durability(&g, PlayerId::One), durability(&g, PlayerId::Two)),
        (2, 2)
    );
    for id in ids {
        let (p, i) = g.locate(id).unwrap();
        let m = &g.p(p).board[i];
        assert!(!m.stealth);
        assert!(!m.silenced);
        assert!(m.granted_taunt && m.divine_shield);
        assert_eq!((m.attack_bonus, m.card.cost_increase), (2, 2));
    }
}
#[test]
fn counterspell_cancels_all_flare_effects_but_reveal_buffs_both_bows() {
    let mut g = setup();
    for p in PlayerId::ALL {
        play(&mut g, p, "EX1_536");
    }
    let id = body(&mut g, PlayerId::Two, "EX1_010");
    let i = g.locate(id).unwrap().1;
    g.pm(PlayerId::Two).board[i].stealth = true;
    secret(&mut g, PlayerId::Two, "EX1_287");
    secret(&mut g, PlayerId::Two, "EX1_610");
    secret(&mut g, PlayerId::One, "EX1_611");
    let deck = g.p(PlayerId::One).deck.len();
    play(&mut g, PlayerId::One, "EX1_544");
    assert_eq!(g.p(PlayerId::One).deck.len(), deck);
    assert!(g.p(PlayerId::Two).board[i].stealth);
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    assert_eq!(
        (durability(&g, PlayerId::One), durability(&g, PlayerId::Two)),
        (3, 3)
    );
}
#[test]
fn flare_empty_board_empty_deck_full_hand_and_fatigue() {
    let mut g = setup();
    g.pm(PlayerId::One).deck.clear();
    let hp = g.p(PlayerId::One).health;
    play(&mut g, PlayerId::One, "EX1_544");
    assert_eq!(g.p(PlayerId::One).health, hp - 1);
    let mut g = setup();
    g.pm(PlayerId::One).hand.clear();
    for _ in 0..10 {
        let e = EntityId(g.state.next_entity);
        g.state.next_entity += 1;
        g.pm(PlayerId::One).hand.push(CardInstance {
            id: e,
            card: "EX1_544".into(),
            cost_reduction: 0,
            cost_increase: 0,
        });
    }
    let n = g.p(PlayerId::One).deck.len();
    play(&mut g, PlayerId::One, "EX1_544");
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert_eq!(g.p(PlayerId::One).deck.len(), n - 1);
}
#[test]
fn bow_playing_secret_does_not_trigger_and_real_multisecret_attack_does() {
    let mut g = setup();
    for p in PlayerId::ALL {
        play(&mut g, p, "EX1_536");
    }
    play(&mut g, PlayerId::Two, "EX1_289");
    play(&mut g, PlayerId::Two, "EX1_610");
    assert_eq!(durability(&g, PlayerId::Two), 2);
    swing(&mut g, PlayerId::One, Target::Hero(PlayerId::Two));
    assert!(g.p(PlayerId::Two).secrets.is_empty());
    assert_eq!(
        (durability(&g, PlayerId::One), durability(&g, PlayerId::Two)),
        (3, 4)
    );
}
#[test]
fn bow_replacement_break_and_reveal_saturation() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_536");
    play(&mut g, PlayerId::One, "DS1_188");
    secret(&mut g, PlayerId::Two, "EX1_289");
    swing(&mut g, PlayerId::One, Target::Hero(PlayerId::Two));
    assert_eq!(durability(&g, PlayerId::One), 1);
    swing(&mut g, PlayerId::One, Target::Hero(PlayerId::Two));
    assert!(g.p(PlayerId::One).weapon.is_none());
    secret(&mut g, PlayerId::Two, "EX1_287");
    play(&mut g, PlayerId::One, "EX1_544");
    assert!(g.p(PlayerId::One).weapon.is_none());
    play(&mut g, PlayerId::One, "EX1_536");
    g.pm(PlayerId::One).weapon.as_mut().unwrap().durability = u8::MAX;
    secret(&mut g, PlayerId::Two, "EX1_287");
    play(&mut g, PlayerId::One, "EX1_544");
    assert_eq!(durability(&g, PlayerId::One), u8::MAX);
}
#[test]
fn every_existing_secret_reveal_hook_buffs_both_holders_once() {
    for id in [
        "EX1_287", "EX1_289", "EX1_294", "EX1_295", "EX1_594", "tt_010", "EX1_609", "EX1_610",
        "EX1_554", "EX1_611",
    ] {
        let mut g = setup();
        for p in PlayerId::ALL {
            play(&mut g, p, "EX1_536");
        }
        secret(&mut g, PlayerId::Two, id);
        let mut events = vec![];
        let s = g.reveal_secret(PlayerId::Two, 0, &mut events);
        g.pm(PlayerId::Two).graveyard.push(s.card);
        assert_eq!(
            (durability(&g, PlayerId::One), durability(&g, PlayerId::Two)),
            (3, 3),
            "{id}"
        );
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::SecretRevealed(..)))
                .count(),
            1
        );
    }
}

#[test]
fn flare_preserves_control_silence_and_native_stealth_stays_removed() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "EX1_010");
    let i = g.locate(id).unwrap().1;
    g.pm(PlayerId::One).board[i].card.cost_increase = 2;
    g.take_control(PlayerId::Two, &mut vec![]);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut vec![],
    );
    let i = g.locate(id).unwrap().1;
    g.pm(PlayerId::Two).board[i].stealth = true;
    let native = body(&mut g, PlayerId::One, "EX1_029");
    play(&mut g, PlayerId::One, "EX1_544");
    g.recompute_auras();
    let (p, i) = g.locate(id).unwrap();
    let m = &g.p(p).board[i];
    assert_eq!(p, PlayerId::Two);
    assert!(m.silenced);
    assert!(!m.stealth);
    assert_eq!(m.original_owner, Some(PlayerId::One));
    assert_eq!(m.card.cost_increase, 2);
    let (p, i) = g.locate(native).unwrap();
    assert!(!g.p(p).board[i].stealth);
}
#[test]
fn flare_draw_order_full_hand_precast_draw_and_counterspell_no_fatigue() {
    let mut g = setup();
    g.pm(PlayerId::One).hand.clear();
    body(&mut g, PlayerId::One, "EX1_095");
    for _ in 0..10 {
        let entity = EntityId(g.state.next_entity);
        g.state.next_entity += 1;
        g.pm(PlayerId::One).hand.push(CardInstance {
            id: entity,
            card: "EX1_544".into(),
            cost_reduction: 0,
            cost_increase: 0,
        });
    }
    let n = g.p(PlayerId::One).deck.len();
    play(&mut g, PlayerId::One, "EX1_544");
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert_eq!(g.p(PlayerId::One).deck.len(), n - 2);
    let mut g = setup();
    g.pm(PlayerId::One).deck.clear();
    secret(&mut g, PlayerId::Two, "EX1_287");
    let hp = g.p(PlayerId::One).health;
    play(&mut g, PlayerId::One, "EX1_544");
    assert_eq!(g.p(PlayerId::One).health, hp);
    assert_eq!(g.p(PlayerId::One).fatigue, 0);
    assert_eq!(g.p(PlayerId::One).mana, 9);
}
#[test]
fn flare_destroy_events_are_not_reveal_events_and_precede_fatigue() {
    let mut g = setup();
    secret(&mut g, PlayerId::Two, "EX1_610");
    secret(&mut g, PlayerId::Two, "EX1_611");
    g.pm(PlayerId::One).deck.clear();
    let mut events = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Flare],
        None,
        false,
        None,
        &mut events,
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::SecretDestroyed(..)))
            .count(),
        2
    );
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::SecretRevealed(..))));
    assert!(matches!(events.first(), Some(Event::SecretDestroyed(..))));
}

#[test]
fn bow_last_durability_saved_by_reveal_and_attack_cancellation_multi_secret() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_536");
    g.pm(PlayerId::One).weapon.as_mut().unwrap().durability = 1;
    secret(&mut g, PlayerId::Two, "EX1_289");
    swing(&mut g, PlayerId::One, Target::Hero(PlayerId::Two));
    assert_eq!(durability(&g, PlayerId::One), 1);
    for reverse in [false, true] {
        let mut g = setup();
        for p in PlayerId::ALL {
            play(&mut g, p, "EX1_536");
        }
        let defender = body(&mut g, PlayerId::Two, "CS2_182");
        let attacker = body(&mut g, PlayerId::One, "CS2_182");
        for id in if reverse {
            ["EX1_611", "EX1_554"]
        } else {
            ["EX1_554", "EX1_611"]
        } {
            secret(&mut g, PlayerId::Two, id);
        }
        set_active(&mut g, PlayerId::One);
        let a = Target::Minion(g.handle(PlayerId::One, attacker));
        let d = Target::Minion(g.handle(PlayerId::One, defender));
        apply(
            &mut g,
            PlayerId::One,
            Action::Attack {
                attacker: a,
                defender: d,
            },
        );
        assert_eq!(
            (durability(&g, PlayerId::One), durability(&g, PlayerId::Two)),
            if reverse { (3, 3) } else { (4, 4) }
        );
        assert!(g.locate(attacker).is_none());
        assert_eq!(g.p(PlayerId::Two).secrets.len(), usize::from(reverse));
    }
}
