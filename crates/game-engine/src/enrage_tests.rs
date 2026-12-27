use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::tgt_enrage().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Warrior {
            &[
                "EX1_414", "EX1_393", "EX1_393", "EX1_607", "EX1_607", "EX1_011", "CS2_231",
            ]
        } else {
            &["EX1_393", "CS2_231", "CS2_200"]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
        for option in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == option.card_id).count()
                    < usize::from(option.max_copies)
            {
                deck.push(option.card_id.clone());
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
fn chosen(g: &Game, id: EntityId) -> Option<Target> {
    Some(Target::Minion(g.handle(PlayerId::One, id)))
}
fn play(g: &mut Game, id: &str, target: Option<Target>) -> Transition {
    let card = hand(g, PlayerId::One, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion).then_some(0);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    )
}
fn hidden(view: &PlayerObservation) -> HiddenHypothesis {
    HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 5,
    }
}

#[test]
fn amani_combat_snapshots_both_base_attacks_then_enrage_and_heal_toggle() {
    let mut g = setup();
    let a = minion(&mut g, PlayerId::One, "EX1_393");
    let b = minion(&mut g, PlayerId::Two, "EX1_393");
    let attacker = Target::Minion(g.handle(PlayerId::One, a));
    let defender = Target::Minion(g.handle(PlayerId::One, b));
    apply(&mut g, PlayerId::One, Action::Attack { attacker, defender });
    for owner in PlayerId::ALL {
        let body = &g.p(owner).board[0];
        assert_eq!(body.damage, 2);
        assert_eq!(body.attack_bonus, 0);
        assert_eq!(g.minion_attack(body), 5);
    }
    g.heal(InternalTarget::Minion(a), 1, None, &mut Vec::new());
    assert_eq!(g.attack_value(InternalTarget::Minion(a)), 5);
    g.heal(InternalTarget::Minion(a), 1, None, &mut Vec::new());
    assert_eq!(g.attack_value(InternalTarget::Minion(a)), 2);
    g.damage(InternalTarget::Minion(a), 1, None, &mut Vec::new());
    assert_eq!(g.attack_value(InternalTarget::Minion(a)), 5);
}

#[test]
fn grommash_charge_attack_uses_four_before_retaliation_then_ten_and_heals_back_to_four() {
    let mut g = setup();
    let wisp = minion(&mut g, PlayerId::Two, "CS2_231");
    play(&mut g, "EX1_414", None);
    let grommash = g.p(PlayerId::One).board[0].card.id;
    let attacker = Target::Minion(g.handle(PlayerId::One, grommash));
    let defender = Target::Minion(g.handle(PlayerId::One, wisp));
    let transition = apply(&mut g, PlayerId::One, Action::Attack { attacker, defender });
    assert!(transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { amount: 4, .. })));
    assert_eq!(g.attack_value(InternalTarget::Minion(grommash)), 10);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 1);
    let target = chosen(&g, grommash);
    play(&mut g, "EX1_011", target);
    let (_, index) = g.locate(grommash).unwrap();
    assert_eq!(g.p(PlayerId::One).board[index].damage, 0);
    assert_eq!(g.attack_value(InternalTarget::Minion(grommash)), 4);
    assert_eq!(g.p(PlayerId::One).board[index].attacks, 1);
    assert!(!g.legal_actions(PlayerId::One).iter().any(|a| matches!(a.action, Action::Attack {attacker: Target::Minion(h), ..} if h == g.handle(PlayerId::One, grommash))));
}

#[test]
fn permanent_buff_is_separate_from_enrage_and_silence_disables_only_intrinsic_enrage() {
    let mut g = setup();
    let amani = minion(&mut g, PlayerId::One, "EX1_393");
    let target = chosen(&g, amani);
    let mut same = g.clone();
    play(&mut g, "EX1_607", target);
    play(&mut same, "EX1_607", target);
    assert_eq!(g.full_information_digest(), same.full_information_digest());
    assert_eq!(g.attack_value(InternalTarget::Minion(amani)), 7);
    assert_eq!(g.p(PlayerId::One).board[0].attack_bonus, 2);
    g.heal(InternalTarget::Minion(amani), 2, None, &mut Vec::new());
    assert_eq!(g.attack_value(InternalTarget::Minion(amani)), 4);
    g.damage(InternalTarget::Minion(amani), 1, None, &mut Vec::new());
    assert_eq!(g.attack_value(InternalTarget::Minion(amani)), 7);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(amani)),
        false,
        None,
        &mut Vec::new(),
    );
    assert_eq!(g.attack_value(InternalTarget::Minion(amani)), 2);
    let target = chosen(&g, amani);
    play(&mut g, "EX1_607", target);
    assert_eq!(g.attack_value(InternalTarget::Minion(amani)), 4);
    let view = g.observe(PlayerId::One);
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden(&view)).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
}

#[test]
fn hypothesis_subtracts_intrinsic_damage_bonus_and_rejects_below_intrinsic_attack() {
    let mut g = setup();
    let source = minion(&mut g, PlayerId::One, "EX1_414");
    g.damage(InternalTarget::Minion(source), 1, None, &mut Vec::new());
    let target = chosen(&g, source);
    play(&mut g, "EX1_607", target);
    let view = g.observe(PlayerId::One);
    assert_eq!(view.players[0].board[0].attack, 12);
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden(&view)).unwrap();
    assert_eq!(rebuilt.p(PlayerId::One).board[0].attack_bonus, 2);
    assert_eq!(rebuilt.observe(PlayerId::One), view);
    let mut forged = view.clone();
    forged.players[0].board[0].attack = 9;
    assert!(Game::from_hypothesis(g.content.clone(), &forged, hidden(&forged)).is_err());
}

#[test]
fn zero_and_shield_damage_do_not_enable_enrage_and_it_never_accumulates_per_hit() {
    let mut g = setup();
    let source = minion(&mut g, PlayerId::One, "EX1_414");
    let mut events = Vec::new();
    g.damage(InternalTarget::Minion(source), 0, None, &mut events);
    assert_eq!(g.attack_value(InternalTarget::Minion(source)), 4);
    g.pm(PlayerId::One).board[0].divine_shield = true;
    g.damage(InternalTarget::Minion(source), 1, None, &mut events);
    assert_eq!(g.attack_value(InternalTarget::Minion(source)), 4);
    for _ in 0..3 {
        g.damage(InternalTarget::Minion(source), 1, None, &mut events);
        assert_eq!(g.attack_value(InternalTarget::Minion(source)), 10);
    }
    assert_eq!(g.p(PlayerId::One).board[0].attack_bonus, 0);
    assert!(!events.iter().any(|e| matches!(e, Event::AttackGained(..))));
}

#[test]
fn control_retains_damage_modifier_transform_and_fresh_body_reset_it() {
    let mut g = setup();
    let amani = minion(&mut g, PlayerId::One, "EX1_393");
    g.damage(InternalTarget::Minion(amani), 1, None, &mut Vec::new());
    g.take_control(PlayerId::Two, &mut Vec::new());
    assert_eq!(g.locate(amani).unwrap().0, PlayerId::Two);
    assert_eq!(g.attack_value(InternalTarget::Minion(amani)), 5);
    g.transform_minion(
        InternalTarget::Minion(amani),
        &"CS2_tk1".into(),
        &mut Vec::new(),
    );
    assert_eq!(g.minion_attack(&g.p(PlayerId::Two).board[0]), 1);
    g.summon_token(PlayerId::One, &"EX1_414".into(), 0, &mut Vec::new());
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 4);
    assert_eq!(g.p(PlayerId::One).board[0].attack_bonus, 0);
}

#[test]
fn old_profiles_reject_modifier_and_legendary_copy_limit_remains_the_deck_rule() {
    let g = setup();
    let rules = deck_rules(&g.content, Class::Warrior).unwrap();
    assert_eq!(
        rules
            .choices
            .iter()
            .find(|c| c.card_id.0 == "EX1_414")
            .unwrap()
            .max_copies,
        1
    );
    assert_eq!(
        rules
            .choices
            .iter()
            .find(|c| c.card_id.0 == "EX1_393")
            .unwrap()
            .max_copies,
        2
    );
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v29".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}
