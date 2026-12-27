use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
const FILLER: [&str; 13] = [
    "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120", "CS2_125", "CS2_124",
    "CS2_182", "CS2_179", "CS2_200", "CS2_189", "EX1_011",
];
fn setup() -> Game {
    let mut d: Vec<CardId> = FILLER
        .iter()
        .flat_map(|s| [CardId::from(*s), CardId::from(*s)])
        .collect();
    d.extend(["EX1_165", "EX1_165", "EX1_178", "EX1_178"].map(CardId::from));
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v29().unwrap()),
        GameConfig {
            seed: 29,
            classes: [Class::Druid, Class::Warrior],
            decks: [
                d,
                game_content::fixed_deck_for("classic-4944-classes-v29", Class::Warrior).unwrap(),
            ],
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(card: EntityHandle, branch: Option<&str>, position: u8) -> Action {
    Action::PlayCard {
        card,
        target: None,
        position: Some(position),
        choice: branch.map(CardId::from),
    }
}
fn offered(g: &Game, card: EntityHandle) -> Vec<Action> {
    g.legal_actions(PlayerId::One)
        .into_iter()
        .map(|a| a.action)
        .filter(|a| matches!(a,Action::PlayCard {card:c,..} if *c==card))
        .collect()
}
#[test]
fn both_mothers_offer_exact_targetless_branches_at_every_open_slot_and_reject_forgery_atomically() {
    for (mother, branches) in [
        ("EX1_165", ["EX1_165a", "EX1_165b"]),
        ("EX1_178", ["EX1_178a", "EX1_178b"]),
    ] {
        for slots in [0, 3, 6, 7] {
            let mut g = setup();
            for id in [
                "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120", "CS2_125",
            ]
            .into_iter()
            .take(slots)
            {
                minion(&mut g, PlayerId::One, id);
            }
            let c = hand(&mut g, PlayerId::One, mother);
            let offered = offered(&g, c);
            assert_eq!(offered.len(), if slots == 7 { 0 } else { 2 * (slots + 1) });
            for slot in 0..=slots {
                for b in branches {
                    if slots < 7 {
                        assert!(offered.contains(&play(c, Some(b), slot as u8)));
                    }
                }
            }
            for bad in [None, Some("EX1_160a"), Some("EX1_165t1"), Some("EX1_178z")] {
                let before = g.full_information_digest();
                let action = play(c, bad, 0);
                assert_eq!(
                    g.validate_action(PlayerId::One, &action),
                    Err(RuleError::InvalidAction)
                );
                assert!(g
                    .apply(
                        PlayerId::One,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action
                        }
                    )
                    .is_err());
                assert_eq!(before, g.full_information_digest());
            }
        }
    }
}
#[test]
fn claw_forms_keep_original_entity_position_age_charge_and_silence_body() {
    for (branch, form, hp, charge, taunt) in [
        ("EX1_165a", "EX1_165t1", 4, true, false),
        ("EX1_165b", "EX1_165t2", 6, false, true),
    ] {
        let mut g = setup();
        minion(&mut g, PlayerId::One, "CS2_231");
        let c = hand(&mut g, PlayerId::One, "EX1_165");
        let entity = g.resolve(PlayerId::One, c).unwrap();
        let age = g.state.turn;
        let transition = apply(&mut g, PlayerId::One, play(c, Some(branch), 0));
        assert!(transition
            .events
            .iter()
            .any(|e| matches!(e,PlayerEvent::Played{card,..} if card.0=="EX1_165")));
        let m = &g.p(PlayerId::One).board[0];
        assert_eq!(m.card.id, entity);
        assert_eq!(m.summoned_turn, age);
        assert_eq!(m.card.card.0, form);
        assert_eq!(g.minion_max_health(m), hp);
        let v = g.observe(PlayerId::One);
        let body = &v.players[0].board[0];
        assert_eq!(body.card_id.0, form);
        assert_eq!(body.can_attack, charge);
        assert_eq!(body.taunt, taunt);
        let id = m.card.id;
        g.effects(
            PlayerId::One,
            &[EffectOp::Silence],
            Some(InternalTarget::Minion(id)),
            false,
            None,
            &mut vec![],
        );
        let m = &g.p(PlayerId::One).board[0];
        assert_eq!((g.minion_attack(m), g.minion_max_health(m)), (4, hp));
        assert!(!g.minion_taunt(m));
        assert!(!g.minion_charge(PlayerId::One, m));
    }
}
#[test]
fn charge_cat_attacks_once_immediately_without_resetting_age() {
    let mut g = setup();
    let c = hand(&mut g, PlayerId::One, "EX1_165");
    apply(&mut g, PlayerId::One, play(c, Some("EX1_165a"), 0));
    let entity = g.p(PlayerId::One).board[0].card.id;
    let attack = Action::Attack {
        attacker: Target::Minion(g.handle(PlayerId::One, entity)),
        defender: Target::Hero(PlayerId::Two),
    };
    assert!(g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == attack));
    apply(&mut g, PlayerId::One, attack.clone());
    assert_eq!(g.p(PlayerId::One).board[0].attacks, 1);
    assert!(!g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == attack));
    assert_eq!(
        g.validate_action(PlayerId::One, &attack),
        Err(RuleError::InvalidAction)
    );
}
#[test]
fn ancient_branches_preserve_mother_and_are_silenceable() {
    for (branch, attack, hp, taunt) in [("EX1_178a", 5, 10, true), ("EX1_178b", 10, 5, false)] {
        let mut g = setup();
        let card = hand(&mut g, PlayerId::One, "EX1_178");
        let entity = g.resolve(PlayerId::One, card).unwrap();
        apply(&mut g, PlayerId::One, play(card, Some(branch), 0));
        let m = &g.p(PlayerId::One).board[0];
        assert_eq!(m.card.id, entity);
        assert_eq!(m.card.card.0, "EX1_178");
        assert_eq!(
            (
                g.minion_attack(m),
                g.minion_max_health(m),
                g.minion_taunt(m)
            ),
            (attack, hp, taunt)
        );
        let id = m.card.id;
        g.effects(
            PlayerId::One,
            &[EffectOp::Silence],
            Some(InternalTarget::Minion(id)),
            false,
            None,
            &mut vec![],
        );
        let m = &g.p(PlayerId::One).board[0];
        assert_eq!(
            (
                g.minion_attack(m),
                g.minion_max_health(m),
                g.minion_taunt(m)
            ),
            (5, 5, false)
        );
    }
}
#[test]
fn copying_and_transforming_chosen_bodies_respect_form_identity() {
    for (branch, expected) in [
        ("EX1_165a", "EX1_165t1"),
        ("EX1_165b", "EX1_165t2"),
        ("EX1_178a", "EX1_178"),
        ("EX1_178b", "EX1_178"),
    ] {
        let mut g = setup();
        let mother = if branch.starts_with("EX1_165") {
            "EX1_165"
        } else {
            "EX1_178"
        };
        let c = hand(&mut g, PlayerId::One, mother);
        apply(&mut g, PlayerId::One, play(c, Some(branch), 0));
        let target = g.p(PlayerId::One).board[0].card.id;
        let copy = minion(&mut g, PlayerId::One, "CS2_231");
        g.copy_minion_state(copy, target, &mut vec![]);
        assert_eq!(g.p(PlayerId::One).board[1].card.id, copy);
        assert_eq!(g.p(PlayerId::One).board[1].card.card.0, expected);
        assert_eq!(
            g.minion_attack(&g.p(PlayerId::One).board[1]),
            g.minion_attack(&g.p(PlayerId::One).board[0])
        );
        assert_eq!(
            g.minion_max_health(&g.p(PlayerId::One).board[1]),
            g.minion_max_health(&g.p(PlayerId::One).board[0])
        );
        g.transform_minion(
            InternalTarget::Minion(target),
            &"CS2_231".into(),
            &mut vec![],
        );
        assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "CS2_231");
        assert_eq!(
            (
                g.minion_attack(&g.p(PlayerId::One).board[0]),
                g.minion_max_health(&g.p(PlayerId::One).board[0])
            ),
            (1, 1)
        );
    }
}
#[test]
fn control_transfer_keeps_form_but_obeys_new_controllers_attack_age() {
    for (branch, form) in [("EX1_165a", "EX1_165t1"), ("EX1_165b", "EX1_165t2")] {
        let mut g = setup();
        let c = hand(&mut g, PlayerId::One, "EX1_165");
        apply(&mut g, PlayerId::One, play(c, Some(branch), 0));
        let entity = g.p(PlayerId::One).board[0].card.id;
        g.take_control(PlayerId::Two, &mut vec![]);
        assert!(g.p(PlayerId::One).board.is_empty());
        let body = &g.p(PlayerId::Two).board[0];
        assert_eq!(body.card.id, entity);
        assert_eq!(body.card.card.0, form);
        assert!(body.control_changed_this_turn);
        set_active(&mut g, PlayerId::Two);
        assert_eq!(
            g.ready(PlayerId::Two, &g.p(PlayerId::Two).board[0]),
            branch == "EX1_165a"
        );
    }
}
#[test]
fn older_ruleset_refuses_new_forms_and_branch_shapes() {
    let v28 = game_content::classic_classes_v28().unwrap();
    let v29 = game_content::classic_classes_v29().unwrap();
    assert_eq!(semantics_for(&v28), Some("engine-slice-v91"));
    assert_eq!(semantics_for(&v29), Some("engine-slice-v92"));
    let mut old = v29.manifest().clone();
    old.ruleset_id = "classic-slice-rules-v91".into();
    assert_eq!(
        ContentCatalog::checked_parts(old, v29.cards().clone(), "test".into()).unwrap_err(),
        "invalid Choose One branch metadata"
    );
    for id in ["EX1_165a", "EX1_165b", "EX1_178a", "EX1_178b"] {
        assert!(v29.card(&id.into()).is_none());
    }
    for id in ["EX1_165t1", "EX1_165t2"] {
        assert!(inspect_deck(&v29, Class::Druid, &vec![id.into(); 30])
            .iter()
            .any(|issue| matches!(issue, DeckIssue::UnavailableCard { .. })));
    }
}
