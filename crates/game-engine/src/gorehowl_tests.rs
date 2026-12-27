use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_gorehowl().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Warrior {
            &["EX1_411", "EX1_411", "CS2_106", "FP1_021"]
        } else {
            &[
                "CS2_231", "CS2_231", "EX1_008", "CS2_033", "EX1_066", "EX1_066", "EX1_558",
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
            seed: 11,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn equip(g: &mut Game, id: &str) {
    let card = hand(g, PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
}
fn attack(g: &mut Game, target: Target) -> Transition {
    apply(
        g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: target,
        },
    )
}
fn hidden(view: &PlayerObservation) -> HiddenHypothesis {
    HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 3,
    }
}
#[test]
fn first_minion_hit_is_seven_then_public_weapon_is_six_one_without_refresh() {
    let mut g = setup();
    equip(&mut g, "EX1_411");
    let id = minion(&mut g, PlayerId::Two, "CS2_231");
    let target = Target::Minion(g.handle(PlayerId::One, id));
    let order = g.p(PlayerId::One).weapon.as_ref().unwrap().play_order;
    let t = attack(&mut g, target);
    assert!(g.locate(id).is_none());
    let view = g.observe(PlayerId::One);
    let w = view.players[0].weapon.as_ref().unwrap();
    assert_eq!((w.attack, w.durability, w.play_order), (6, 1, order));
    assert_eq!(view.players[0].hero_attacks_used, 1);
    assert!(!view.legal_actions.iter().any(|a| matches!(
        a.action,
        Action::Attack {
            attacker: Target::Hero(_),
            ..
        }
    )));
    assert!(t
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { amount: 7, .. })));
}
#[test]
fn shield_still_costs_attack_and_face_costs_durability_with_remaining_attack() {
    let mut g = setup();
    equip(&mut g, "EX1_411");
    let id = minion(&mut g, PlayerId::Two, "EX1_008");
    let target = Target::Minion(g.handle(PlayerId::One, id));
    attack(&mut g, target);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 0);
    assert!(!g.p(PlayerId::Two).board[0].divine_shield);
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().durability, 1);
    g.pm(PlayerId::One).hero_attacks = 0;
    attack(&mut g, Target::Hero(PlayerId::Two));
    assert_eq!(g.p(PlayerId::Two).health, 24);
    assert!(g.p(PlayerId::One).weapon.is_none());
}
#[test]
fn seven_minion_hits_reach_zero_without_destroying_weapon_or_allowing_zero_attack() {
    let mut g = setup();
    equip(&mut g, "EX1_411");
    for remaining in (0..7).rev() {
        g.summon_token(PlayerId::Two, &"CS2_231".into(), 0, &mut vec![]);
        g.refresh_handles();
        let id = g.p(PlayerId::Two).board[0].card.id;
        g.pm(PlayerId::One).hero_attacks = 0;
        let target = Target::Minion(g.handle(PlayerId::One, id));
        attack(&mut g, target);
        let w = g.observe(PlayerId::One).players[0].weapon.clone().unwrap();
        assert_eq!((w.attack, w.durability), (remaining, 1));
    }
    g.pm(PlayerId::One).hero_attacks = 0;
    let view = g.observe(PlayerId::One);
    assert!(!view.legal_actions.iter().any(|a| matches!(
        a.action,
        Action::Attack {
            attacker: Target::Hero(_),
            ..
        }
    )));
    let before = g.state.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::Attack {
                    attacker: Target::Hero(PlayerId::One),
                    defender: Target::Hero(PlayerId::Two)
                }
            }
        )
        .is_err());
    assert_eq!(g.state, before);
}
#[test]
fn public_reduced_and_zero_attack_rebuild_exactly_and_forged_weapon_stats_are_rejected() {
    let mut g = setup();
    equip(&mut g, "EX1_411");
    g.pm(PlayerId::One).weapon.as_mut().unwrap().attack_loss = 1;
    for loss in [1, 7] {
        g.pm(PlayerId::One).weapon.as_mut().unwrap().attack_loss = loss;
        let view = g.observe(PlayerId::One);
        let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden(&view)).unwrap();
        assert_eq!(rebuilt.observe(PlayerId::One), view);
        assert_eq!(
            rebuilt
                .p(PlayerId::One)
                .weapon
                .as_ref()
                .unwrap()
                .attack_loss,
            loss
        );
    }
    let mut view = g.observe(PlayerId::One);
    view.players[0].weapon.as_mut().unwrap().attack = 8;
    assert!(Game::from_hypothesis(g.content.clone(), &view, hidden(&view)).is_err());
    view.players[0].weapon.as_mut().unwrap().attack = 7;
    view.players[0].weapon.as_mut().unwrap().durability = 2;
    assert!(Game::from_hypothesis(g.content.clone(), &view, hidden(&view)).is_err());
}
#[test]
fn replacement_resets_loss_but_not_attack_counter_and_normal_weapon_still_loses_durability() {
    let mut g = setup();
    equip(&mut g, "EX1_411");
    g.pm(PlayerId::One).weapon.as_mut().unwrap().attack_loss = 6;
    g.pm(PlayerId::One).hero_attacks = 1;
    g.pm(PlayerId::One).mana = 10;
    equip(&mut g, "EX1_411");
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().attack_loss, 0);
    assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
    g.pm(PlayerId::One).mana = 10;
    equip(&mut g, "CS2_106");
    g.pm(PlayerId::One).hero_attacks = 0;
    let id = minion(&mut g, PlayerId::Two, "CS2_231");
    let target = Target::Minion(g.handle(PlayerId::One, id));
    attack(&mut g, target);
    let w = g.observe(PlayerId::One).players[0].weapon.clone().unwrap();
    assert_eq!((w.attack, w.durability), (3, 1));
}
#[test]
fn taking_an_attack_as_defender_does_not_spend_attack_or_durability() {
    let mut g = setup();
    equip(&mut g, "EX1_411");
    let id = minion(&mut g, PlayerId::Two, "CS2_231");
    set_active(&mut g, PlayerId::Two);
    g.pm(PlayerId::Two).board[0].summoned_turn = 0;
    let attacker = Target::Minion(g.handle(PlayerId::Two, id));
    apply(
        &mut g,
        PlayerId::Two,
        Action::Attack {
            attacker,
            defender: Target::Hero(PlayerId::One),
        },
    );
    let w = g.observe(PlayerId::Two).players[0].weapon.clone().unwrap();
    assert_eq!((w.attack, w.durability), (7, 1));
    assert_eq!(g.p(PlayerId::One).health, 29);
    assert!(g.locate(id).is_some());
}
#[test]
fn freeze_retaliation_and_weapon_destruction_reuse_existing_paths() {
    let mut g = setup();
    equip(&mut g, "EX1_411");
    let id = minion(&mut g, PlayerId::Two, "CS2_033");
    let target = Target::Minion(g.handle(PlayerId::One, id));
    attack(&mut g, target);
    assert!(g.p(PlayerId::One).frozen);
    assert_eq!(
        g.observe(PlayerId::One).players[0]
            .weapon
            .as_ref()
            .unwrap()
            .attack,
        6
    );
    let deaths = g.state.minions_died_this_turn;
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "EX1_066");
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert!(g.p(PlayerId::One).weapon.is_none());
    assert_eq!(g.state.minions_died_this_turn, deaths);
}
#[test]
fn older_profile_rejects_ability_and_unmodified_old_weapon_state_omits_loss() {
    let mut g = setup();
    equip(&mut g, "CS2_106");
    assert!(
        !serde_json::to_string(g.p(PlayerId::One).weapon.as_ref().unwrap())
            .unwrap()
            .contains("attack_loss")
    );
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v33".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}

#[test]
fn harrison_draws_actual_one_durability_not_remaining_attack_or_future_swings() {
    let mut g = setup();
    equip(&mut g, "EX1_411");
    g.pm(PlayerId::One).weapon.as_mut().unwrap().attack_loss = 4;
    set_active(&mut g, PlayerId::Two);
    let card = hand(&mut g, PlayerId::Two, "EX1_558");
    let before_deck = g.p(PlayerId::Two).deck.len();
    let before_hand = g.p(PlayerId::Two).hand.len();
    apply(
        &mut g,
        PlayerId::Two,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert!(g.p(PlayerId::One).weapon.is_none());
    assert_eq!(g.p(PlayerId::Two).deck.len(), before_deck - 1);
    assert_eq!(g.p(PlayerId::Two).hand.len(), before_hand);
}
#[test]
fn replacing_deathbite_resolves_its_rattle_without_spending_new_gorehowl_attack() {
    let mut g = setup();
    equip(&mut g, "FP1_021");
    let id = minion(&mut g, PlayerId::Two, "CS2_231");
    g.pm(PlayerId::One).hero_attacks = 1;
    g.pm(PlayerId::One).mana = 10;
    equip(&mut g, "EX1_411");
    assert!(g.locate(id).is_none());
    let w = g.observe(PlayerId::One).players[0].weapon.clone().unwrap();
    assert_eq!((w.attack, w.durability), (7, 1));
    assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
}
#[test]
fn ordinary_weapon_cannot_claim_reduced_attack_in_a_hypothesis() {
    let mut g = setup();
    equip(&mut g, "CS2_106");
    let mut view = g.observe(PlayerId::One);
    view.players[0].weapon.as_mut().unwrap().attack = 2;
    assert!(Game::from_hypothesis(g.content.clone(), &view, hidden(&view)).is_err());
    assert!(
        !serde_json::to_string(g.content.card(&"CS2_106".into()).unwrap())
            .unwrap()
            .contains("minion_attack_reduces_attack")
    );
}
