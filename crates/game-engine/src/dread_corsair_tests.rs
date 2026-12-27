use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_dread_corsair().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = ["NEW1_022", "NEW1_022", "EX1_411", "CS2_106", "CS2_112"]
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
            seed: 8,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(g: &mut Game, id: &str, position: Option<u8>) {
    let card = hand(g, PlayerId::One, id);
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
#[test]
fn dread_corsair_uses_current_weapon_attack_for_view_legal_actions_and_payment_to_zero() {
    for attack in [0, 1, 3, 4, 7] {
        let mut g = setup();
        play(&mut g, "EX1_411", None);
        g.pm(PlayerId::One).weapon.as_mut().unwrap().attack_loss = 7 - attack;
        g.state.minions_died_this_turn = 50;
        g.summon_token(PlayerId::One, &"EX1_608".into(), 0, &mut vec![]);
        let card = hand(&mut g, PlayerId::One, "NEW1_022");
        let expected = 4u8.saturating_sub(attack as u8);
        g.pm(PlayerId::One).mana = expected;
        assert_eq!(
            g.card_cost(PlayerId::One, g.def(&"NEW1_022".into())),
            expected
        );
        let view = g.observe(PlayerId::One);
        assert_eq!(
            view.hand.iter().find(|c| c.handle == card).unwrap().cost,
            expected
        );
        let action = Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        };
        assert!(view.legal_actions.iter().any(|a| a.action == action));
        apply(&mut g, PlayerId::One, action);
        assert_eq!(g.p(PlayerId::One).mana, 0);
        assert!(g.minion_taunt(&g.p(PlayerId::One).board[0]));
    }
}
#[test]
fn dread_corsair_reprices_after_weapon_loss_and_old_discounted_action_is_atomic_failure() {
    let mut g = setup();
    play(&mut g, "EX1_411", None);
    let card = hand(&mut g, PlayerId::One, "NEW1_022");
    g.pm(PlayerId::One).mana = 0;
    assert_eq!(
        g.observe(PlayerId::One)
            .hand
            .iter()
            .find(|c| c.handle == card)
            .unwrap()
            .cost,
        0
    );
    g.destroy_weapon(PlayerId::One, &mut vec![]);
    let before = g.full_information_digest();
    assert_eq!(g.card_cost(PlayerId::One, g.def(&"NEW1_022".into())), 4);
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
}
#[test]
fn dread_corsair_replacement_does_not_recharge_paid_card_and_death_cost_ignores_weapon() {
    let mut g = setup();
    play(&mut g, "EX1_411", None);
    play(&mut g, "NEW1_022", Some(0));
    assert_eq!(g.p(PlayerId::One).mana, 3);
    play(&mut g, "CS2_106", None);
    assert_eq!(g.card_cost(PlayerId::One, g.def(&"NEW1_022".into())), 1);
    play(&mut g, "NEW1_022", Some(0));
    assert_eq!(g.p(PlayerId::One).mana, 0);
    assert_eq!(g.p(PlayerId::One).board.len(), 2);
    let def = g.def(&"BRM_003".into());
    assert_eq!(effective_cost(def, 0, 7, 0, 0, 0), def.cost);
    assert_eq!(
        effective_cost(g.def(&"NEW1_022".into()), u32::MAX, 3, 0, 0, 0),
        1
    );
}
#[test]
fn dread_corsair_full_board_and_old_profile_are_rejected() {
    let mut g = setup();
    play(&mut g, "EX1_411", None);
    for _ in 0..7 {
        g.summon_token(PlayerId::One, &"CS2_120".into(), 0, &mut vec![]);
    }
    let card = hand(&mut g, PlayerId::One, "NEW1_022");
    assert!(!g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action,Action::PlayCard{card:c,..}if c==card)));
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "tgt-slice-rules-v52".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
}

#[test]
fn dread_corsair_ignores_opposing_weapon_and_death_count_without_own_weapon() {
    let mut g = setup();
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "EX1_411");
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    set_active(&mut g, PlayerId::One);
    g.state.minions_died_this_turn = 100;
    let card = hand(&mut g, PlayerId::One, "NEW1_022");
    assert_eq!(
        g.observe(PlayerId::One)
            .hand
            .iter()
            .find(|c| c.handle == card)
            .unwrap()
            .cost,
        4
    );
}
