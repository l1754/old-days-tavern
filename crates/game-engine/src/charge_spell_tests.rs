use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_charge_spell().unwrap());
    let classes = [Class::Warrior, Class::Warrior];
    let decks = classes.map(|class| {
        let wanted: &[&str] = &[
            "CS2_103", "CS2_103", "CS2_231", "CS2_231", "EX1_405", "EX1_414", "EX1_393", "EX1_008",
            "NEW1_011", "EX1_010", "GVG_091", "EX1_556", "FP1_007", "FP1_013",
        ];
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
            seed,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn cast(g: &mut Game, target: EntityId) -> Transition {
    let card = hand(g, PlayerId::One, "CS2_103");
    let target = Some(Target::Minion(g.handle(PlayerId::One, target)));
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    )
}
fn hidden(view: &PlayerObservation) -> HiddenHypothesis {
    HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 1,
    }
}
#[test]
fn sick_zero_attack_body_gains_two_and_can_hit_hero_without_refreshing_attacks() {
    let mut g = setup(1);
    let id = minion(&mut g, PlayerId::One, "EX1_405");
    g.pm(PlayerId::One).board[0].summoned_turn = g.state.turn;
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    cast(&mut g, id);
    let view = g.observe(PlayerId::One);
    let body = &view.players[0].board[0];
    assert_eq!(body.attack, 2);
    assert!(body.granted_charge && body.can_attack && !body.summoning_sick);
    let attack = Action::Attack {
        attacker: Target::Minion(body.handle),
        defender: Target::Hero(PlayerId::Two),
    };
    apply(&mut g, PlayerId::One, attack);
    assert_eq!(g.p(PlayerId::Two).health, 28);
    cast(&mut g, id);
    assert_eq!(g.p(PlayerId::One).board[0].attacks, 1);
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
}
#[test]
fn target_generation_only_friendly_minions_and_illegal_choices_are_atomic() {
    let mut g = setup(2);
    let friendly = minion(&mut g, PlayerId::One, "CS2_231");
    let protected = minion(&mut g, PlayerId::One, "GVG_091");
    let enemy = minion(&mut g, PlayerId::Two, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "CS2_103");
    let actions = g.legal_actions(PlayerId::One);
    let choices: Vec<_> = actions
        .iter()
        .filter(|a| matches!(a.action,Action::PlayCard{card:c,..}if c==card))
        .collect();
    assert_eq!(choices.len(), 1);
    assert!(
        matches!(choices[0].action,Action::PlayCard{target:Some(Target::Minion(h)),..}if h==g.handle(PlayerId::One,friendly))
    );
    for target in [
        Target::Hero(PlayerId::One),
        Target::Hero(PlayerId::Two),
        Target::Minion(g.handle(PlayerId::One, enemy)),
        Target::Minion(g.handle(PlayerId::One, protected)),
    ] {
        let before = g.full_information_digest();
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::PlayCard {
                        card,
                        target: Some(target),
                        position: None,
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(g.full_information_digest(), before);
    }
}
#[test]
fn freeze_blocks_charge_and_new_charge_after_silence_works_until_silenced_again() {
    let mut g = setup(3);
    let id = minion(&mut g, PlayerId::One, "CS2_231");
    g.pm(PlayerId::One).board[0].summoned_turn = g.state.turn;
    g.pm(PlayerId::One).board[0].silenced = true;
    cast(&mut g, id);
    assert!(g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    g.pm(PlayerId::One).board[0].frozen = true;
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    let mut events = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut events,
    );
    let body = &g.p(PlayerId::One).board[0];
    assert!(!body.granted_charge);
    assert_eq!(g.minion_attack(body), 1);
    assert!(!g.ready(PlayerId::One, body));
}
#[test]
fn granted_charge_rebuilds_after_turn_and_rejects_missing_bonus_or_old_profile() {
    let mut g = setup(4);
    let id = minion(&mut g, PlayerId::One, "CS2_231");
    cast(&mut g, id);
    g.state.turn += 2;
    let view = g.observe(PlayerId::One);
    assert!(!view.players[0].board[0].summoned_this_turn);
    assert!(view.players[0].board[0].granted_charge);
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &view, hidden(&view))
            .unwrap()
            .observe(PlayerId::One),
        view
    );
    let mut forged = view.clone();
    forged.players[0].board[0].attack = 1;
    assert!(Game::from_hypothesis(g.content.clone(), &forged, hidden(&forged)).is_err());
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v35".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}

#[test]
fn control_preserves_grant_and_transform_removes_it_without_refreshing_attacks() {
    let mut g = setup(5);
    let id = minion(&mut g, PlayerId::One, "CS2_231");
    cast(&mut g, id);
    g.pm(PlayerId::One).board[0].attacks = 1;
    let mut events = vec![];
    g.take_control(PlayerId::Two, &mut events);
    let (owner, index) = g.locate(id).unwrap();
    assert_eq!(owner, PlayerId::Two);
    assert!(g.p(owner).board[index].granted_charge);
    assert_eq!(g.p(owner).board[index].attacks, 1);
    g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut events);
    let body = &g.p(owner).board[index];
    assert!(!body.granted_charge);
    assert_eq!(body.attack_bonus, 0);
    assert_eq!(body.attacks, 1);
}
#[test]
fn resurrection_creates_clean_body_and_innate_charge_never_refreshes_attack_count() {
    let mut g = setup(6);
    let id = minion(&mut g, PlayerId::One, "CS2_231");
    cast(&mut g, id);
    minion(&mut g, PlayerId::One, "FP1_013");
    let mut events = vec![];
    g.checkpoint_with_destroyed(&mut events, &[id]);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let body = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "CS2_231")
        .unwrap();
    assert_ne!(body.card.id, id);
    assert!(!body.granted_charge);
    assert_eq!(body.attack_bonus, 0);
    let mut g = setup(7);
    let id = minion(&mut g, PlayerId::One, "EX1_414");
    g.pm(PlayerId::One).board[0].attacks = 1;
    cast(&mut g, id);
    assert_eq!(g.p(PlayerId::One).board[0].attacks, 1);
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
}
#[test]
fn empty_friendly_board_has_no_charge_action_and_false_fields_stay_omitted() {
    let mut g = setup(8);
    minion(&mut g, PlayerId::Two, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "CS2_103");
    assert!(!g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action,Action::PlayCard{card:c,..}if c==card)));
    assert!(!serde_json::to_string(&g.state)
        .unwrap()
        .contains("granted_charge"));
    assert!(!serde_json::to_string(&g.observe(PlayerId::One))
        .unwrap()
        .contains("granted_charge"));
}
