//! Cross-pool rule fixtures. The board is prepared, then every tested
//! interaction goes through legal actions, not the individual effect handler.
use super::shaman_tests::{attack, body, end, give, play, prepared_with, stats};
use super::*;
const A: PlayerId = PlayerId::One;
const B: PlayerId = PlayerId::Two;
use InternalTarget::{Hero, Minion};

fn each(class: Class, check: impl Fn(&mut Game)) {
    for content in [
        game_content::classic_classes_v48().unwrap(),
        game_content::naxx_classes_v2().unwrap(),
        game_content::gvg_classes_v1().unwrap(),
    ] {
        let mut g = prepared_with(Arc::new(content), [class, Class::Mage], 7234);
        eprintln!("checking {:?}", g.content.identity());
        check(&mut g);
    }
}

#[test]
fn deathrattle_replaces_the_middle_body() {
    each(Class::Mage, |g| {
        let left = body(g, B, "CS1_042");
        let golem = body(g, B, "EX1_556");
        let right = body(g, B, "CS2_172");
        play(g, "CS2_029", Some(Minion(golem)));
        let board = &g.p(B).board;
        assert_eq!(board.len(), 3);
        assert_eq!((board[0].card.id, board[2].card.id), (left, right));
        assert_eq!(board[1].card.card.0, "skele21");
    });
}
#[test]
fn silence_removes_deathrattle() {
    each(Class::Priest, |g| {
        let golem = body(g, B, "EX1_556");
        let attacker = body(g, A, "CS2_172");
        play(g, "EX1_332", Some(Minion(golem)));
        attack(g, Some(attacker), Minion(golem));
        assert!(g.p(B).board.is_empty());
    });
}
#[test]
fn copying_then_transforming_keeps_the_original_independent() {
    each(Class::Mage, |g| {
        let original = body(g, B, "EX1_556");
        play(g, "EX1_564", Some(Minion(original)));
        assert_eq!(g.p(A).board[0].card.card.0, "EX1_556");
        play(g, "CS2_022", Some(Minion(original)));
        assert_eq!(g.p(B).board[0].card.card.0, "CS2_tk1");
        assert_eq!(g.p(A).board[0].card.card.0, "EX1_556");
        assert_eq!(g.p(B).board.len(), 1);
    });
}
#[test]
fn changed_control_requires_a_turn_before_attacking() {
    each(Class::Priest, |g| {
        let id = body(g, B, "CS2_172");
        play(g, "CS1_113", Some(Minion(id)));
        assert!(g.p(B).board.is_empty());
        assert_eq!(g.p(A).board[0].card.id, id);
        assert!(!g
            .legal_actions(A)
            .iter()
            .any(|a| matches!(a.action, Action::Attack { .. })));
        end(g);
        end(g);
        attack(g, Some(id), Hero(B));
        assert_eq!(g.p(B).health, 27);
    });
}
#[test]
fn random_missiles_conserve_damage_and_repeat_the_seed() {
    each(Class::Mage, |g| {
        let id = body(g, B, "EX1_007");
        let mut other = g.clone();
        for instance in [&mut *g, &mut other] {
            play(instance, "EX1_277", None);
            let health = instance.locate(id).map_or(0, |_| stats(instance, id).1);
            assert_eq!(instance.p(B).health as u32 + health, 30);
        }
        assert_eq!(g.full_information_digest(), other.full_information_digest());
    });
}
#[test]
fn adjacent_aura_disappears_when_the_source_leaves() {
    each(Class::Mage, |g| {
        let far = body(g, A, "CS2_172");
        let left = body(g, A, "CS2_172");
        let wolf = body(g, A, "EX1_162");
        let right = body(g, A, "CS2_172");
        let attacks = |g: &Game| [far, left, right].map(|id| stats(g, id).0);
        assert_eq!(attacks(g), [3, 4, 4]);
        play(g, "CS2_029", Some(Minion(wolf)));
        assert_eq!(attacks(g), [3, 3, 3]);
    });
}
#[test]
fn weapon_uses_durability_and_armor_absorbs_retaliation() {
    each(Class::Warrior, |g| {
        let id = body(g, B, "CS2_172");
        play(g, "EX1_606", None);
        play(g, "CS2_106", None);
        attack(g, None, Minion(id));
        assert_eq!((g.p(A).health, g.p(A).armor), (30, 2));
        assert_eq!(g.p(A).weapon.as_ref().unwrap().durability, 1);
    });
}
#[test]
fn secret_stops_only_the_first_spell() {
    each(Class::Mage, |g| {
        play(g, "EX1_287", None);
        end(g);
        super::tests::set_active(g, B);
        for hp in [30, 24] {
            let id = give(g, B, "CS2_029");
            let card = g.handle(B, id);
            super::tests::apply(
                g,
                B,
                Action::PlayCard {
                    card,
                    target: Some(Target::Hero(A)),
                    position: None,
                    choice: None,
                },
            );
            assert_eq!(g.p(A).health, hp);
            assert!(g.p(A).secrets.is_empty());
        }
    });
}
#[test]
fn hand_limit_then_fatigue() {
    each(Class::Mage, |g| {
        for _ in 0..9 {
            give(g, A, "CS2_172");
        }
        play(g, "CS2_023", None);
        assert_eq!(g.p(A).hand.len(), 10);
        assert!(g.p(A).deck.is_empty());
        end(g);
        end(g);
        assert_eq!(g.p(A).health, 29);
    });
}

#[test]
fn battlecry_lethal_resolves_deathrattle_for_the_owner() {
    each(Class::Mage, |g| {
        let loot = body(g, B, "EX1_096");
        play(g, "CS2_189", Some(Minion(loot)));
        assert!(g.p(B).board.is_empty());
        assert_eq!(g.p(B).hand.len(), 1);
        assert_eq!(g.p(B).deck.len(), 1);
        assert!(g.p(A).hand.is_empty());
        assert_eq!(g.p(A).board[0].card.card.0, "CS2_189");
    });
}
#[test]
fn battlecry_never_displaces_existing_bodies_on_a_full_board() {
    each(Class::Mage, |g| {
        for _ in 0..6 {
            body(g, A, "CS2_172");
        }
        play(g, "EX1_506", None);
        assert_eq!(g.p(A).board.len(), 7);
        assert!(g.p(A).board[..6].iter().all(|m| m.card.card.0 == "CS2_172"));
        assert_eq!(g.p(A).board[6].card.card.0, "EX1_506");
    });
}
#[test]
fn ice_block_prevents_fatal_damage_until_the_turn_ends() {
    each(Class::Mage, |g| {
        play(g, "EX1_295", None);
        g.pm(A).health = 6;
        end(g);
        super::tests::set_active(g, B);
        for _ in 0..2 {
            let id = give(g, B, "CS2_029");
            let card = g.handle(B, id);
            super::tests::apply(
                g,
                B,
                Action::PlayCard {
                    card,
                    target: Some(Target::Hero(A)),
                    position: None,
                    choice: None,
                },
            );
            assert_eq!(g.p(A).health, 6);
            assert!(g.p(A).immune);
        }
        end(g);
        assert!(!g.p(A).immune);
    });
}

#[test]
fn wild_growth_at_cap_creates_a_playable_draw_spell() {
    use super::shaman_tests::play_id;
    each(Class::Druid, |g| {
        g.pm(A).mana = 2;
        for _ in 0..9 {
            give(g, A, "CS2_182");
        }
        let n = g.p(A).deck.len();
        let growth = give(g, A, "CS2_013");
        let [mine, theirs] = play_id(g, A, growth, None);
        assert_eq!(
            (
                g.p(A).max_mana,
                g.p(A).mana,
                g.p(A).hand.len(),
                g.p(A).deck.len()
            ),
            (10, 0, 10, n)
        );
        assert!(mine
            .events
            .iter()
            .any(|e| matches!(e,PlayerEvent::Created{card:Some(c),..} if c.0=="CS2_013t")));
        assert!(theirs
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::Created { card: None, .. })));
        let spell = g.p(A).hand.last().unwrap();
        assert_eq!(spell.card.0, "CS2_013t");
        let id = spell.id;
        play_id(g, A, id, None);
        assert_eq!(
            (g.p(A).mana, g.p(A).hand.len(), g.p(A).deck.len()),
            (0, 10, n - 1)
        );
    });
}
#[test]
fn wild_growth_ninth_crystal_and_previous_rules_do_not_generate() {
    each(Class::Druid, |g| {
        g.pm(A).max_mana = 9;
        play(g, "CS2_013", None);
        assert_eq!(g.p(A).max_mana, 10);
        assert!(g.p(A).hand.is_empty());
    });
    for content in game_content::archived_catalogs().unwrap() {
        let mut g = prepared_with(Arc::new(content), [Class::Druid, Class::Mage], 7234);
        play(&mut g, "CS2_013", None);
        assert!(g.p(A).hand.is_empty());
    }
}
