//! Private rule-unit fixtures only: not legal prefixes, AI, replay or disk evidence.
//! Every tested card/power goes through a currently legal Action (or an explicit
//! rejected request). Synthetic control/buff setup is local to this test module.
use super::tests::{begin, set_active};
use super::*;

const ONE: PlayerId = PlayerId::One;
const TWO: PlayerId = PlayerId::Two;

fn fixture(current: bool, classes: [Class; 2]) -> Game {
    let content = Arc::new(if current {
        game_content::classic_classes_v46().unwrap()
    } else {
        game_content::classic_classes_v45().unwrap()
    });
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 117,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, ONE);
    for p in PlayerId::ALL {
        g.pm(p).hand.clear();
        g.pm(p).board.clear();
    }
    g.refresh_handles();
    g
}
fn body(g: &mut Game, owner: PlayerId) -> EntityId {
    let at = g.p(owner).board.len();
    let id = g
        .summon_token(owner, &"CS2_120".into(), at, &mut vec![])
        .unwrap();
    g.refresh_handles();
    id
}
fn play_entity(g: &mut Game, owner: PlayerId, id: EntityId, target: Option<EntityId>) {
    // Fixture-only mana/active setup, never represented as an initial prefix.
    set_active(g, owner);
    g.refresh_handles();
    let handle = g.handle(owner, id);
    let target = target.map(|id| Target::Minion(g.handle(owner, id)));
    let action = g.legal_actions(owner).iter().find(|a| {
        matches!(a.action, Action::PlayCard { card, target: t, .. } if card == handle && t == target)
    }).unwrap().action.clone();
    g.apply(
        owner,
        ActionRequest {
            expected_revision: g.revision(),
            action,
        },
    )
    .unwrap();
}
fn play(g: &mut Game, owner: PlayerId, id: &str, target: Option<EntityId>) {
    g.create_hand_card(owner, id.into(), &mut vec![]);
    let entity = g.p(owner).hand.last().unwrap().id;
    play_entity(g, owner, entity, target);
}
fn controlled_brewmaster(current: bool) {
    for brew in ["EX1_049", "EX1_057"] {
        let mut g = fixture(current, [Class::Priest, Class::Mage]);
        assert_eq!(
            g.def(&brew.into()).effects,
            [EffectOp::ReturnOtherFriendlyMinionToHand]
        );
        let target = body(&mut g, TWO);
        assert!(g.priest_transfer(target, ONE, true, false, &mut vec![]));
        let (_, i) = g.locate(target).unwrap();
        assert_eq!(g.p(ONE).board[i].original_owner, Some(TWO));
        if current {
            let m = &mut g.pm(ONE).board[i];
            m.corruption_casters = vec![TWO];
            m.expires_this_turn = true;
            m.attack_bonus = 4;
            m.health_bonus = 4;
            m.damage = 1;
        }
        play(&mut g, ONE, brew, Some(target));
        assert!(g.locate(target).is_none());
        assert!(
            g.p(ONE).hand.iter().any(|c| c.id == target),
            "{brew} must return to controller One"
        );
        assert!(!g.p(TWO).hand.iter().any(|c| c.id == target));
        play_entity(&mut g, ONE, target, None);
        let (owner, i) = g.locate(target).unwrap();
        let m = &g.p(owner).board[i];
        assert_eq!(owner, ONE);
        assert_eq!(m.original_owner, None);
        assert!(m.corruption_casters.is_empty());
        assert!(!m.expires_this_turn);
        assert_eq!((m.attack_bonus, m.health_bonus, m.damage), (0, 0, 0));
        assert_eq!(g.minion_attack(m), u32::from(g.def(&m.card.card).attack));
        assert_eq!(
            g.minion_max_health(m),
            u32::from(g.def(&m.card.card).health)
        );
    }
}

#[test]
fn wbfix_v108_both_brewmasters_return_controlled_minion_to_controller_clean() {
    controlled_brewmaster(true);
}

#[test]
fn wbfix_v107_both_brewmasters_keep_existing_controller_return() {
    controlled_brewmaster(false);
}

#[test]
fn wbfix_v108_single_and_mass_silence_clear_then_allow_fresh_corruption_po() {
    for silence in ["EX1_332", "EX1_626"] {
        let mut g = fixture(true, [Class::Priest, Class::Warlock]);
        let target = body(&mut g, TWO);
        let i = g.locate(target).unwrap().1;
        let m = &mut g.pm(TWO).board[i];
        m.corruption_casters = vec![ONE];
        m.expires_this_turn = true;
        m.attack_bonus = 4;
        m.health_bonus = 4;
        play(
            &mut g,
            ONE,
            silence,
            (silence == "EX1_332").then_some(target),
        );
        let i = g.locate(target).unwrap().1;
        let m = &g.p(TWO).board[i];
        assert!(m.silenced);
        assert!(
            m.corruption_casters.is_empty(),
            "{silence} must clear Corruption"
        );
        assert!(!m.expires_this_turn);
        assert_eq!((m.attack_bonus, m.health_bonus), (0, 0));
        // A silenced body can acquire a new enchantment via real spell Actions.
        play(&mut g, ONE, "CS2_063", Some(target));
        play(&mut g, TWO, "EX1_316", Some(target));
        let i = g.locate(target).unwrap().1;
        let m = &g.p(TWO).board[i];
        assert!(m.silenced);
        assert_eq!(m.corruption_casters, [ONE]);
        assert!(m.expires_this_turn);
        assert_eq!((m.attack_bonus, m.health_bonus), (4, 4));
    }
}

#[test]
fn wbfix_v108_full_board_inferno_uses_actual_nonwarlock_power_and_is_atomic() {
    let mut g = fixture(true, [Class::Priest, Class::Mage]);
    play(&mut g, ONE, "EX1_323", None);
    assert_eq!(g.p(ONE).class, Class::Priest);
    assert_eq!(
        g.observe(ONE).players[0].hero_power_card_id,
        Some("EX1_tk33".into())
    );
    for _ in 0..7 {
        body(&mut g, ONE);
    }
    set_active(&mut g, ONE);
    let before = g.full_information_digest();
    assert!(!g
        .legal_actions(ONE)
        .iter()
        .any(|a| matches!(a.action, Action::UseHeroPower { .. })));
    assert!(g
        .apply(
            ONE,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::UseHeroPower { target: None },
            }
        )
        .is_err());
    // Includes mana, power_used, revision and private RNG state.
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.p(ONE).mana, 10);
    assert!(!g.p(ONE).power_used);
}

#[test]
fn wbfix_old_and_new_original_lifetap_remains_legal_on_full_board() {
    for current in [false, true] {
        let mut g = fixture(current, [Class::Warlock, Class::Mage]);
        for _ in 0..7 {
            body(&mut g, ONE);
        }
        assert_eq!(g.power(ONE).id.0, "CS2_056");
        let action = Action::UseHeroPower { target: None };
        assert!(g.legal_actions(ONE).iter().any(|a| a.action == action));
        let health = g.p(ONE).health;
        let hand = g.p(ONE).hand.len();
        g.apply(
            ONE,
            ActionRequest {
                expected_revision: g.revision(),
                action,
            },
        )
        .unwrap();
        assert_eq!(g.p(ONE).health, health - 2);
        assert_eq!(g.p(ONE).hand.len(), hand + 1);
    }
}
