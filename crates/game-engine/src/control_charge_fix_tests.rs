use super::tests::{apply, begin, set_active};
use super::*;
fn setup(fixed: bool) -> Game {
    let content = Arc::new(if fixed {
        game_content::tgt_control_charge_fix().unwrap()
    } else {
        game_content::tgt_self_damage_decks().unwrap()
    });
    let classes = [Class::Mage, Class::Warrior];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 4,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::Two);
    g
}
fn body(g: &mut Game, owner: PlayerId, id: &str) -> EntityId {
    g.summon_token(owner, &id.into(), 0, &mut vec![]);
    g.refresh_handles();
    g.p(owner).board[0].card.id
}
fn attack(g: &mut Game, owner: PlayerId, id: EntityId) {
    let attacker = Target::Minion(g.handle(owner, id));
    apply(
        g,
        owner,
        Action::Attack {
            attacker,
            defender: Target::Hero(owner.other()),
        },
    );
}
fn user_replay() -> FullReplay {
    let data: serde_json::Value = serde_json::from_str(include_str!(
        "../../game-storage/tests/fixtures/desktop-user-0.53-charge-transfer-save.json"
    ))
    .unwrap();
    serde_json::from_value(data["payload"]["replay"].clone()).unwrap()
}
#[test]
fn user_legacy_65_steps_keep_digests_and_new_profile_fixes_same_opening_at_step46() {
    let original = user_replay();
    assert_eq!(original.steps.len(), 65);
    let legacy = Arc::new(game_content::tgt_self_damage_decks().unwrap());
    original.replay(legacy.clone()).unwrap();
    let mut prefix = original.clone();
    prefix.steps.truncate(46);
    let old = prefix.replay(legacy).unwrap();
    let old_grom = old.observe(PlayerId::One).players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_414")
        .unwrap()
        .clone();
    assert_eq!(old_grom.attacks_used, 1);
    assert!(!old_grom.can_attack);
    let content = Arc::new(game_content::tgt_control_charge_fix().unwrap());
    let mut g = Game::new(content, original.config.clone()).unwrap();
    for step in original.steps.iter().take(46) {
        g.apply(step.actor, step.request.clone()).unwrap();
    }
    let view = g.observe(PlayerId::One);
    let grom = view.players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_414")
        .unwrap();
    assert_eq!(
        (grom.attack, grom.health, grom.max_health),
        (old_grom.attack, old_grom.health, old_grom.max_health)
    );
    assert_eq!(grom.attacks_used, 0);
    assert!(grom.control_changed_this_turn);
    assert!(!grom.summoned_this_turn);
    assert!(!grom.summoning_sick);
    assert!(grom.can_attack);
    let action = view
        .legal_actions
        .iter()
        .find(|a| matches!(a.action,Action::Attack{attacker:Target::Minion(h),..}if h==grom.handle))
        .unwrap()
        .action
        .clone();
    apply(&mut g, PlayerId::One, action);
}
#[test]
fn cross_turn_attacks_reset_both_boards_but_same_turn_control_never_refreshes() {
    let mut g = setup(true);
    let id = body(&mut g, PlayerId::Two, "EX1_414");
    attack(&mut g, PlayerId::Two, id);
    assert_eq!(g.p(PlayerId::Two).board[0].attacks, 1);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert_eq!(g.p(PlayerId::Two).board[0].attacks, 0);
    g.take_control(PlayerId::One, &mut vec![]);
    g.refresh_handles();
    assert!(g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    attack(&mut g, PlayerId::One, id);
    g.take_control(PlayerId::Two, &mut vec![]);
    g.take_control(PlayerId::One, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).board[0].attacks, 1);
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
}
#[test]
fn ordinary_transferred_body_waits_and_freeze_or_silence_still_blocks_charge() {
    for id in ["EX1_399", "EX1_414"] {
        let mut g = setup(true);
        let entity = body(&mut g, PlayerId::Two, id);
        g.pm(PlayerId::Two).board[0].summoned_turn = 0;
        apply(&mut g, PlayerId::Two, Action::EndTurn);
        g.take_control(PlayerId::One, &mut vec![]);
        g.refresh_handles();
        let v = g.observe(PlayerId::One);
        assert!(v.players[0].board[0].control_changed_this_turn);
        assert_eq!(v.players[0].board[0].summoning_sick, id == "EX1_399");
        assert_eq!(
            g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]),
            id == "EX1_414"
        );
        if id == "EX1_414" {
            g.pm(PlayerId::One).board[0].frozen = true;
            assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
            g.pm(PlayerId::One).board[0].frozen = false;
            g.effects(
                PlayerId::One,
                &[EffectOp::Silence],
                Some(InternalTarget::Minion(entity)),
                false,
                None,
                &mut vec![],
            );
            assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
        }
        apply(&mut g, PlayerId::One, Action::EndTurn);
        apply(&mut g, PlayerId::Two, Action::EndTurn);
        assert!(!g.p(PlayerId::One).board[0].control_changed_this_turn);
        assert!(g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    }
}

fn public_rebuild(g: &Game) {
    let v = g.observe(g.state.active);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g
            .p(v.viewer.other())
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        simulation_seed: 99,
    };
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &v, hidden)
            .unwrap()
            .observe(v.viewer),
        v
    );
}
#[test]
fn windfury_remaining_attacks_survive_repeated_control_and_losing_windfury() {
    for conditional in [false, true] {
        let base = game_content::tgt_control_charge_fix().unwrap();
        let mut cards = base.cards().clone();
        let id = if conditional { "EX1_412" } else { "EX1_414" };
        cards.get_mut(&id.into()).unwrap().keywords = if conditional {
            vec![Keyword::Charge]
        } else {
            vec![Keyword::Charge, Keyword::Windfury]
        };
        let content = Arc::new(
            ContentCatalog::checked_parts(
                base.manifest().clone(),
                cards,
                "synthetic-windfury-control".into(),
            )
            .unwrap(),
        );
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
        let mut g = Game::new(
            content,
            GameConfig {
                seed: 5,
                classes,
                decks,
            },
        )
        .unwrap();
        begin(&mut g);
        set_active(&mut g, PlayerId::One);
        let entity = body(&mut g, PlayerId::One, id);
        g.pm(PlayerId::One).board[0].summoned_turn = 0;
        if conditional {
            g.damage(InternalTarget::Minion(entity), 1, None, &mut vec![]);
        }
        attack(&mut g, PlayerId::One, entity);
        g.take_control(PlayerId::Two, &mut vec![]);
        g.take_control(PlayerId::One, &mut vec![]);
        g.refresh_handles();
        assert_eq!(g.p(PlayerId::One).board[0].attacks, 1);
        assert!(g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
        attack(&mut g, PlayerId::One, entity);
        assert_eq!(g.p(PlayerId::One).board[0].attacks, 2);
        if conditional {
            g.effects(
                PlayerId::One,
                &[EffectOp::Heal {
                    amount: 3,
                    target: EffectTarget::Chosen,
                }],
                Some(InternalTarget::Minion(entity)),
                false,
                None,
                &mut vec![],
            );
        } else {
            g.effects(
                PlayerId::One,
                &[EffectOp::Silence],
                Some(InternalTarget::Minion(entity)),
                false,
                None,
                &mut vec![],
            );
            g.effects(
                PlayerId::One,
                &[EffectOp::GainAttackAndCharge { attack: 2 }],
                Some(InternalTarget::Minion(entity)),
                true,
                None,
                &mut vec![],
            );
        }
        assert!(!g.minion_windfury(&g.p(PlayerId::One).board[0]));
        assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
        public_rebuild(&g);
        g.transform_minion(
            InternalTarget::Minion(entity),
            &"CS2_124".into(),
            &mut vec![],
        );
        g.refresh_handles();
        assert_eq!(g.p(PlayerId::One).board[0].attacks, 2);
        assert!(g.p(PlayerId::One).board[0].control_changed_this_turn);
        assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
        public_rebuild(&g);
    }
}
#[test]
fn transform_preserves_control_wait_and_old_profile_rejects_new_public_marker() {
    let mut g = setup(true);
    let id = body(&mut g, PlayerId::Two, "EX1_414");
    g.pm(PlayerId::Two).board[0].summoned_turn = 0;
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    g.take_control(PlayerId::One, &mut vec![]);
    g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut vec![]);
    g.refresh_handles();
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    assert_eq!(g.p(PlayerId::One).board[0].attacks, 0);
    public_rebuild(&g);
    let mut old = setup(false);
    body(&mut old, PlayerId::Two, "EX1_414");
    let mut view = old.observe(PlayerId::Two);
    view.players[1].board[0].control_changed_this_turn = true;
    let h = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| {
            old.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: old
            .p(PlayerId::One)
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        simulation_seed: 1,
    };
    assert!(Game::from_hypothesis(old.content.clone(), &view, h).is_err());
}
