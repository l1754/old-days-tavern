use super::shaman_tests::{attack, body, give, play, prepared_with, roundtrip, stats};
use super::*;
const A: PlayerId = PlayerId::One;
const B: PlayerId = PlayerId::Two;

fn setup() -> Game {
    prepared_with(
        Arc::new(game_content::naxx_classes_v1().unwrap()),
        [Class::Hunter; 2],
        6284,
    )
}

#[test]
fn naxx_tokens() {
    for (source, token, count, expected, taunt) in [
        ("FP1_002", "FP1_002t", 2, (1, 1), false),
        ("FP1_007", "FP1_007t", 1, (4, 4), false),
        ("FP1_012", "FP1_012t", 1, (1, 2), true),
    ] {
        for (full, silence) in [(false, false), (true, false), (false, true)] {
            let mut g = setup();
            let source_id = body(&mut g, B, source);
            if full {
                for _ in 0..6 {
                    body(&mut g, B, "CS2_182");
                }
            }
            if silence {
                play(&mut g, "EX1_332", Some(InternalTarget::Minion(source_id)));
            }
            let attacker = body(&mut g, A, "CS2_200");
            attack(&mut g, Some(attacker), InternalTarget::Minion(source_id));
            assert!(g.locate(source_id).is_none());
            let tokens: Vec<_> = g
                .p(B)
                .board
                .iter()
                .filter(|m| m.card.card.0 == token)
                .collect();
            assert_eq!(
                tokens.len(),
                if silence {
                    0
                } else if full {
                    1
                } else {
                    count
                }
            );
            for m in tokens {
                assert_eq!(stats(&g, m.card.id), expected);
                assert_eq!(
                    g.def(&m.card.card).keywords.contains(&Keyword::Taunt),
                    taunt
                );
            }
            roundtrip(&g);
        }
    }
}

#[test]
fn naxx_all_minions() {
    let mut g = setup();
    let ghoul = body(&mut g, B, "FP1_024");
    let egg = body(&mut g, B, "FP1_007");
    let spider = body(&mut g, A, "FP1_002");
    let attacker = body(&mut g, A, "CS2_182");
    attack(&mut g, Some(attacker), InternalTarget::Minion(ghoul));
    assert_eq!((stats(&g, egg).1, stats(&g, spider).1), (1, 1));
    assert_eq!((g.p(A).health, g.p(B).health), (30, 30));
    roundtrip(&g);
}

#[test]
fn naxx_poison() {
    let mut g = setup();
    let poison = body(&mut g, A, "FP1_010");
    let target = body(&mut g, B, "CS2_200");
    attack(&mut g, Some(poison), InternalTarget::Minion(target));
    assert!(g.locate(target).is_none());
    assert_eq!(stats(&g, poison).1, 2);
    roundtrip(&g);
}

#[test]
fn naxx_elusive() {
    let mut g = setup();
    let knight = body(&mut g, B, "FP1_008");
    let other = body(&mut g, B, "CS2_182");
    let spell = give(&mut g, A, "CS2_029");
    let targets: Vec<_> = g
        .legal_actions(A)
        .into_iter()
        .filter_map(|l| match l.action {
            Action::PlayCard { card, target, .. } if card == g.handle(A, spell) => target,
            _ => None,
        })
        .collect();
    assert!(targets.contains(&Target::Minion(g.handle(A, other))));
    assert!(!targets.contains(&Target::Minion(g.handle(A, knight))));
    assert!(!serde_json::to_string(&g.observe(B))
        .unwrap()
        .contains("CS2_029"));
    let attacker = body(&mut g, A, "CS2_182");
    attack(&mut g, Some(attacker), InternalTarget::Minion(knight));
    assert_eq!(stats(&g, knight).1, 2);
}

#[test]
fn naxx_preserves_classic_cost_and_secret_semantics() {
    for (catalog, cost, durability) in [
        (game_content::classic_classes_v48().unwrap(), 2, 3),
        (game_content::naxx_classes_v1().unwrap(), 3, 2),
    ] {
        let mut g = prepared_with(Arc::new(catalog), [Class::Hunter; 2], 6284);
        assert_eq!(g.def(&"EX1_538".into()).cost, cost);
        play(&mut g, "EX1_536", None);
        play(&mut g, "EX1_610", None);
        let secret = g.pm(A).secrets.pop().unwrap();
        g.pm(B).secrets.push(secret);
        g.reveal_secret(B, 0, &mut vec![]);
        assert_eq!(g.p(A).weapon.as_ref().unwrap().durability, durability);
        play(&mut g, "EX1_610", None);
        g.reveal_secret(A, 0, &mut vec![]);
        assert_eq!(g.p(A).weapon.as_ref().unwrap().durability, durability + 1);
    }
}

use super::shaman_tests::end;
fn full() -> Game {
    prepared_with(
        Arc::new(game_content::naxx_classes_v2().unwrap()),
        [Class::Hunter; 2],
        6284,
    )
}
fn kill(g: &mut Game, id: EntityId) {
    g.checkpoint_with_destroyed(&mut vec![], &[id]);
    g.refresh_handles();
}
#[test]
fn drawbacks() {
    let mut g = full();
    g.pm(B).health = 22;
    for c in ["FP1_001", "FP1_009", "FP1_029"] {
        let id = body(&mut g, A, c);
        kill(&mut g, id);
    }
    assert_eq!(
        (g.p(B).health, g.p(B).board.len(), g.p(B).hand.len()),
        (27, 1, 1)
    );
    roundtrip(&g);
}
#[test]
fn echo() {
    for cancel in [false, true] {
        let mut g = full();
        let id = play(&mut g, "FP1_003", None);
        g.grow_body(id, 2, 2);
        roundtrip(&g);
        if cancel {
            g.priest_silence(id, &mut vec![]);
        }
        end(&mut g);
        assert_eq!(g.p(A).board.len(), if cancel { 1 } else { 2 });
        if !cancel {
            let twin = g.p(A).board[1].card.id;
            assert_ne!(id, twin);
            assert_eq!(stats(&g, twin), (3, 4));
        }
        end(&mut g);
        end(&mut g);
        assert!(g.p(A).board.iter().all(|m| !m.copy_at_end));
        assert!(g.p(A).board.len() <= 2);
    }
}
#[test]
fn scientist() {
    let mut g = full();
    for _ in 0..2 {
        give(&mut g, A, "EX1_610");
        let c = g.pm(A).hand.pop().unwrap();
        g.pm(A).deck.push(c);
        let id = body(&mut g, A, "FP1_004");
        kill(&mut g, id);
        assert_eq!(g.p(A).secrets.len(), 1);
        assert!(!format!("{:?}", g.observe(B)).contains("EX1_610"));
    }
    assert_eq!(g.p(A).deck.len(), 3);
    roundtrip(&g);
}
#[test]
fn turn_bodies() {
    let mut g = full();
    let shade = body(&mut g, A, "FP1_005");
    let stone = body(&mut g, A, "FP1_027");
    g.pm(A).board[1].damage = 3;
    end(&mut g);
    assert_eq!(stats(&g, stone), (1, 1));
    end(&mut g);
    assert_eq!(stats(&g, stone), (1, 4));
    assert_eq!(stats(&g, shade), (3, 3));
    roundtrip(&g);
}
#[test]
fn beast() {
    let mut g = full();
    let id = body(&mut g, A, "FP1_011");
    let mut other = g.clone();
    kill(&mut g, id);
    kill(&mut other, id);
    assert_eq!(g.observe(A), other.observe(A));
    let c = &g.p(A).hand[0].card;
    assert_eq!(g.def(c).race, Some(Race::Beast));
    assert!(g.def(c).collectible);
    assert!(!format!("{:?}", g.observe(B)).contains(&c.0));
    roundtrip(&g);
}
#[test]
fn return_dead() {
    let mut g = full();
    body(&mut g, A, "FP1_013");
    let id = body(&mut g, A, "FP1_001");
    kill(&mut g, id);
    end(&mut g);
    assert_eq!(g.p(A).board[1].card.card.0, "FP1_001");
    end(&mut g);
    assert_eq!(g.p(A).board.len(), 2);
}
#[test]
fn pair() {
    let mut g = full();
    for (i, c) in ["FP1_014", "FP1_015"].into_iter().enumerate() {
        let id = body(&mut g, A, c);
        kill(&mut g, id);
        assert_eq!(g.p(A).board.len(), i);
    }
    assert_eq!(g.p(A).board[0].card.card.0, "FP1_014t");
}
#[test]
fn silence_others() {
    let mut g = full();
    body(&mut g, A, "FP1_007");
    body(&mut g, B, "FP1_007");
    play(&mut g, "FP1_016", None);
    assert!(g.p(A).board[0].silenced);
    assert!(!g.p(A).board[1].silenced);
    assert!(!g.p(B).board[0].silenced);
}
#[test]
fn costs() {
    let mut g = full();
    body(&mut g, A, "FP1_017");
    for p in PlayerId::ALL {
        assert_eq!(g.card_cost(p, g.def(&"FP1_030".into())), 7);
        assert_eq!(g.card_cost(p, g.def(&"FP1_001".into())), 1);
    }
    play(&mut g, "FP1_030", None);
    end(&mut g);
    assert_eq!(g.card_cost(B, g.def(&"CS2_029".into())), 9);
    roundtrip(&g);
    end(&mut g);
    assert_eq!(g.card_cost(B, g.def(&"CS2_029".into())), 4);
}
#[test]
fn secret_death() {
    let mut g = full();
    play(&mut g, "FP1_018", None);
    play(&mut g, "FP1_020", None);
    let id = body(&mut g, A, "FP1_001");
    kill(&mut g, id);
    assert_eq!(g.p(A).secrets.len(), 2);
    end(&mut g);
    let id = body(&mut g, A, "FP1_001");
    kill(&mut g, id);
    assert_eq!(g.p(A).secrets.len(), 1);
    assert_eq!(
        g.p(A).hand.iter().filter(|c| c.card.0 == "FP1_001").count(),
        2
    );
    let id = body(&mut g, A, "FP1_001");
    let survivor = body(&mut g, A, "FP1_001");
    kill(&mut g, id);
    assert_eq!(stats(&g, survivor), (5, 5));
    assert!(g.p(A).secrets.is_empty());
}
#[test]
fn seeds() {
    let mut g = full();
    body(&mut g, A, "FP1_007");
    body(&mut g, B, "FP1_001");
    play(&mut g, "FP1_019", None);
    assert_eq!(g.p(A).board.len(), 2);
    for p in PlayerId::ALL {
        assert!(g.p(p).board.iter().any(|m| m.card.card.0 == "FP1_019t"));
    }
}
#[test]
fn weapon() {
    let mut g = full();
    let id = body(&mut g, B, "FP1_001");
    play(&mut g, "FP1_021", None);
    play(&mut g, "CS2_106", None);
    assert_eq!(stats(&g, id), (2, 2));
}
#[test]
fn from_hand() {
    let mut g = full();
    let id = body(&mut g, A, "FP1_022");
    let imp = give(&mut g, A, "EX1_319");
    kill(&mut g, id);
    assert_eq!(g.p(A).health, 30);
    assert_eq!(g.p(A).board[0].card.id, imp);
    assert!(g.p(A).hand.is_empty());
}
#[test]
fn friends() {
    let mut g = full();
    let friend = body(&mut g, A, "FP1_001");
    let id = body(&mut g, A, "FP1_023");
    kill(&mut g, id);
    assert_eq!(stats(&g, friend), (2, 6));
    let id = body(&mut g, A, "FP1_026");
    kill(&mut g, id);
    assert_eq!(g.p(A).hand[0].id, friend);
}
#[test]
fn rebirth() {
    let mut g = full();
    let id = body(&mut g, B, "FP1_007");
    g.grow_body(id, 1, 2);
    play(&mut g, "FP1_025", Some(InternalTarget::Minion(id)));
    assert_eq!(g.p(B).board.len(), 2);
    assert!(g.locate(id).is_none());
    assert_eq!(stats(&g, g.p(B).board[0].card.id), (0, 2));
}
#[test]
fn rattles() {
    let mut g = full();
    let watcher = body(&mut g, A, "FP1_028");
    body(&mut g, A, "FP1_031");
    body(&mut g, A, "FP1_031");
    let egg = body(&mut g, A, "FP1_007");
    assert_eq!(stats(&g, watcher), (2, 3));
    kill(&mut g, egg);
    assert_eq!(
        g.p(A)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "FP1_007t")
            .count(),
        2
    );
}
