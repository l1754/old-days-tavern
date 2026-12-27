use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_warsong().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_084", "EX1_084", "CS2_231", "CS2_231", "NEW1_018", "CS2_226", "CS2_106",
            "EX1_556", "EX1_409", "CS2_196",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                d.push(c.card_id.clone());
            }
        }
        d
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
    g
}
fn play(g: &mut Game, id: &str) {
    let card = hand(g, PlayerId::One, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion)
        .then_some(g.p(PlayerId::One).board.len() as u8);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    );
}
fn spawn(g: &mut Game, owner: PlayerId, id: &str) -> EntityId {
    g.summon_token(owner, &id.into(), g.p(owner).board.len(), &mut vec![]);
    g.refresh_handles();
    g.p(owner).board.last().unwrap().card.id
}
#[test]
fn warsong_excludes_itself_and_old_bodies_but_an_existing_commander_grants_new_ones() {
    let mut g = setup();
    play(&mut g, "CS2_231");
    play(&mut g, "EX1_084");
    assert!(!g.p(PlayerId::One).board[0].granted_charge);
    assert!(!g.p(PlayerId::One).board[1].granted_charge);
    play(&mut g, "EX1_084");
    assert!(g.p(PlayerId::One).board[2].granted_charge);
    play(&mut g, "CS2_231");
    let v = g.observe(PlayerId::One);
    assert!(v.players[0].board[3].granted_charge && v.players[0].board[3].can_attack);
    assert_eq!(v.players[0].board[3].attack, 1);
}
#[test]
fn warsong_checks_current_attack_after_raider_and_frostwolf_battlecries() {
    for weapon in [0, 1, 3] {
        let mut g = setup();
        play(&mut g, "EX1_084");
        if weapon == 3 {
            play(&mut g, "CS2_106");
        } else if weapon == 1 {
            play(&mut g, "EX1_409");
        }
        play(&mut g, "NEW1_018");
        let m = g.p(PlayerId::One).board.last().unwrap();
        assert_eq!(g.minion_attack(m), 2 + weapon);
        assert_eq!(m.granted_charge, weapon <= 1);
    }
    for extra in [false, true] {
        let mut g = setup();
        play(&mut g, "EX1_084");
        if extra {
            play(&mut g, "CS2_231");
        }
        play(&mut g, "CS2_226");
        let m = g.p(PlayerId::One).board.last().unwrap();
        assert_eq!(g.minion_attack(m), if extra { 6 } else { 5 });
        assert!(!m.granted_charge);
    }
    let mut g = setup();
    play(&mut g, "EX1_084");
    let card = hand(&mut g, PlayerId::One, "CS2_196");
    let transition = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(1),
            choice: None,
        },
    );
    let targets: Vec<_> = transition
        .events
        .iter()
        .filter_map(|event| {
            if let PlayerEvent::ChargeGained { target, .. } = event {
                Some(*target)
            } else {
                None
            }
        })
        .collect();
    let view = g.observe(PlayerId::One);
    assert_eq!(
        targets,
        vec![
            Target::Minion(view.players[0].board[2].handle),
            Target::Minion(view.players[0].board[1].handle)
        ]
    );
}
#[test]
fn warsong_charge_is_permanent_after_growth_or_source_loss_but_target_silence_removes_it() {
    let mut g = setup();
    play(&mut g, "EX1_084");
    play(&mut g, "CS2_231");
    let source = g.p(PlayerId::One).board[0].card.id;
    let target = g.p(PlayerId::One).board[1].card.id;
    for _ in 0..3 {
        g.effects(
            PlayerId::One,
            &[EffectOp::BuffFriendlyMinion {
                attack: 1,
                health: 1,
            }],
            Some(InternalTarget::Minion(target)),
            false,
            None,
            &mut vec![],
        );
    }
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[1]), 4);
    assert!(g.p(PlayerId::One).board[1].granted_charge);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(source)),
        false,
        None,
        &mut vec![],
    );
    spawn(&mut g, PlayerId::One, "CS2_231");
    assert!(!g.p(PlayerId::One).board[2].granted_charge);
    assert!(g.p(PlayerId::One).board[1].granted_charge);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(target)),
        false,
        None,
        &mut vec![],
    );
    assert!(!g.p(PlayerId::One).board[1].granted_charge);
    assert!(!g.observe(PlayerId::One).players[0].board[1].can_attack);
}
#[test]
fn warsong_deathrattle_body_gets_charge_only_if_source_survives_the_death_batch() {
    for source_dies in [false, true] {
        let mut g = setup();
        play(&mut g, "EX1_084");
        play(&mut g, "EX1_556");
        g.pm(PlayerId::One).board[1].damage = 3;
        if source_dies {
            g.pm(PlayerId::One).board[0].damage = 3;
        }
        g.checkpoint(&mut vec![]);
        let token = g
            .p(PlayerId::One)
            .board
            .iter()
            .find(|m| m.card.card.0 == "skele21")
            .unwrap();
        assert_eq!(token.granted_charge, !source_dies);
    }
}
#[test]
fn warsong_revival_grants_only_to_bodies_summoned_after_the_revived_source() {
    for source_first in [false, true] {
        let mut g = setup();
        if source_first {
            play(&mut g, "EX1_084");
            play(&mut g, "CS2_231");
        } else {
            play(&mut g, "CS2_231");
            play(&mut g, "EX1_084");
        }
        spawn(&mut g, PlayerId::One, "FP1_013");
        for m in &mut g.pm(PlayerId::One).board {
            if m.card.card.0 == "EX1_084" {
                m.damage = 3;
            } else if m.card.card.0 == "CS2_231" {
                m.damage = 1;
            }
        }
        g.checkpoint(&mut vec![]);
        g.end_of_turn_triggers(PlayerId::One, &mut vec![]);
        let b = &g.p(PlayerId::One).board;
        let wisp = b.iter().find(|m| m.card.card.0 == "CS2_231").unwrap();
        assert_eq!(wisp.granted_charge, source_first);
        let source = b.iter().find(|m| m.card.card.0 == "EX1_084").unwrap();
        assert!(!source.granted_charge);
    }
}
#[test]
fn warsong_control_and_transform_do_not_trigger_and_full_board_rejects_atomically() {
    let mut g = setup();
    play(&mut g, "EX1_084");
    let enemy = spawn(&mut g, PlayerId::Two, "CS2_231");
    g.take_control(PlayerId::One, &mut vec![]);
    assert!(g.locate(enemy).is_some_and(|(p, _)| p == PlayerId::One));
    assert!(!g.p(PlayerId::One).board[1].granted_charge);
    let target = spawn(&mut g, PlayerId::One, "CS2_231");
    assert!(g.p(PlayerId::One).board[2].granted_charge);
    g.transform_minion(
        InternalTarget::Minion(target),
        &"CS2_tk1".into(),
        &mut vec![],
    );
    assert!(!g.p(PlayerId::One).board[2].granted_charge);
    while g.p(PlayerId::One).board.len() < 7 {
        spawn(&mut g, PlayerId::One, "CS2_231");
    }
    let card = hand(&mut g, PlayerId::One, "EX1_084");
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: None,
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    let mut events = vec![];
    g.summon_token(PlayerId::One, &"CS2_231".into(), 0, &mut events);
    assert!(events.is_empty());
    assert_eq!(g.state.rng, rng);
    assert_eq!(g.full_information_digest(), before);
}
