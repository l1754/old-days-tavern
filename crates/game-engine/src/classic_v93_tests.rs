use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game() -> Game {
    let content = Arc::new(game_content::classic_classes_v30().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v30", Class::Druid).unwrap();
    let enemy = game_content::fixed_deck_for("classic-4944-classes-v30", Class::Warrior).unwrap();
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 30,
            classes: [Class::Druid, Class::Warrior],
            decks: [deck, enemy],
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn stock(g: &mut Game, p: PlayerId, id: &str) {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(p).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
}
fn body(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    stock(g, p, id);
    let entity = minion(g, p, id);
    g.state.next_play_order += 1;
    let order = g.state.next_play_order;
    g.pm(p)
        .board
        .iter_mut()
        .find(|m| m.card.id == entity)
        .unwrap()
        .play_order = order;
    entity
}
fn play(g: &mut Game, id: &str, target: Option<Target>) {
    stock(g, PlayerId::One, id);
    let card = hand(g, PlayerId::One, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion)
        .then_some(g.p(PlayerId::One).board.len() as u8);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    );
}
fn on(g: &Game, id: EntityId) -> Option<Target> {
    Some(Target::Minion(g.handle(PlayerId::One, id)))
}

#[test]
fn soul_grants_current_instances_stacks_and_same_batch_respects_capacity() {
    let mut g = game();
    let a = body(&mut g, PlayerId::One, "CS2_231");
    let b = body(&mut g, PlayerId::One, "CS2_168");
    play(&mut g, "EX1_158", None);
    play(&mut g, "EX1_158", None);
    assert!(g.observe(PlayerId::Two).players[0]
        .board
        .iter()
        .all(|m| m.forest_deathrattles == 2));
    let c = body(&mut g, PlayerId::One, "CS1_042");
    assert_eq!(
        g.p(PlayerId::One)
            .board
            .iter()
            .find(|m| m.card.id == c)
            .unwrap()
            .forest_deathrattles,
        0
    );
    g.checkpoint_with_destroyed(&mut vec![], &[a, b]);
    let board = &g.p(PlayerId::One).board;
    assert_eq!(
        board.iter().filter(|m| m.card.card.0 == "EX1_158t").count(),
        4
    );
    assert_eq!(board.len(), 5);
    let mut capped = game();
    let doomed = body(&mut capped, PlayerId::One, "CS2_231");
    for id in ["CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120"] {
        body(&mut capped, PlayerId::One, id);
    }
    play(&mut capped, "EX1_158", None);
    let rng = capped.state.rng.calls;
    capped.checkpoint_with_destroyed(&mut vec![], &[doomed]);
    assert_eq!(capped.p(PlayerId::One).board.len(), 6);
    assert_eq!(capped.state.rng.calls, rng);
}

#[test]
fn soul_silence_copy_transform_control_and_public_hypothesis() {
    let mut g = game();
    let a = body(&mut g, PlayerId::One, "CS2_231");
    let b = body(&mut g, PlayerId::One, "CS2_168");
    play(&mut g, "EX1_158", None);
    let view = g.observe(PlayerId::One);
    assert_eq!(view.players[0].board[0].forest_deathrattles, 1);
    let guessed = HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g
            .p(PlayerId::Two)
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        opponent_secrets: vec![],
        simulation_seed: 30,
    };
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &view, guessed)
            .unwrap()
            .observe(PlayerId::One),
        view
    );
    g.copy_minion_state(b, a, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).board[1].forest_deathrattles, 1);
    g.transform_minion(InternalTarget::Minion(a), &"CS2_231".into(), &mut vec![]);
    assert_eq!(g.p(PlayerId::One).board[0].forest_deathrattles, 0);
    let id = g.p(PlayerId::One).board[1].card.id;
    let silence_target = on(&g, id);
    play(&mut g, "CS2_203", silence_target);
    assert_eq!(g.p(PlayerId::One).board[1].forest_deathrattles, 0);
    g.checkpoint_with_destroyed(&mut vec![], &[id]);
    assert!(!g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_158t"));
}

#[test]
fn force_requires_one_slot_summons_only_capacity_and_charge() {
    for open in 0..=3 {
        let mut g = game();
        for id in [
            "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120", "CS2_125",
        ]
        .iter()
        .take(7 - open)
        {
            body(&mut g, PlayerId::One, id);
        }
        stock(&mut g, PlayerId::One, "EX1_571");
        let card = hand(&mut g, PlayerId::One, "EX1_571");
        let action = Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        };
        assert_eq!(
            g.legal_actions(PlayerId::One)
                .iter()
                .any(|a| a.action == action),
            open > 0
        );
        if open == 0 {
            assert!(g.validate_action(PlayerId::One, &action).is_err());
            continue;
        }
        let rng = g.state.rng.calls;
        apply(&mut g, PlayerId::One, action);
        assert_eq!(g.state.rng.calls, rng);
        let spawned: Vec<_> = g
            .p(PlayerId::One)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "EX1_tk9")
            .collect();
        assert_eq!(spawned.len(), open);
        assert!(spawned.iter().all(|m| m.expires_this_turn));
        let id = spawned[0].card.id;
        assert!(g.legal_actions(PlayerId::One).iter().any(|a| matches!(a.action,Action::Attack{attacker:Target::Minion(h),defender:Target::Hero(PlayerId::Two)} if h==g.handle(PlayerId::One,id))));
    }
}

#[test]
fn force_expiry_tracks_entities_not_card_id_and_silence_or_transform_clears() {
    let mut g = game();
    play(&mut g, "EX1_571", None);
    let ids: Vec<_> = g.p(PlayerId::One).board.iter().map(|m| m.card.id).collect();
    let ordinary = g
        .summon_token(PlayerId::One, &"EX1_tk9".into(), 4, &mut vec![])
        .unwrap();
    g.pm(PlayerId::One)
        .board
        .iter_mut()
        .find(|m| m.card.id == ids[0])
        .unwrap()
        .expires_this_turn = false;
    g.transform_minion(
        InternalTarget::Minion(ids[1]),
        &"CS2_231".into(),
        &mut vec![],
    );
    g.refresh_handles();
    let silence_target = on(&g, ids[2]);
    play(&mut g, "CS2_203", silence_target);
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).board.len(), 5);
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.id == ordinary));
}

#[test]
fn predecessor_rejects_forested_effects_and_digest_stays_frozen() {
    let old = game_content::classic_classes_v29().unwrap();
    let new = game_content::classic_classes_v30().unwrap();
    assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v92");
    assert_eq!(new.identity().ruleset_id, "classic-slice-rules-v93");
    let mut manifest = new.manifest().clone();
    manifest.ruleset_id = old.identity().ruleset_id.clone();
    let mismatched =
        ContentCatalog::checked_parts(manifest, new.cards().clone(), "test".into()).unwrap();
    assert!(semantics_for(&mismatched).is_none());
    assert!(old.card(&"EX1_158".into()).is_none());
    assert_ne!(new.identity().content_digest, old.identity().content_digest);
}
#[test]
fn soul_after_silence_control_transfer_and_state_roundtrip() {
    let mut g = game();
    let id = body(&mut g, PlayerId::One, "CS2_231");
    let silence_target = on(&g, id);
    play(&mut g, "CS2_203", silence_target);
    play(&mut g, "EX1_158", None);
    assert_eq!(g.p(PlayerId::One).board[0].forest_deathrattles, 1);
    let bytes = serde_json::to_vec(&g.state).unwrap();
    let decoded: State = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(decoded, g.state);
    let moved = g.pm(PlayerId::One).board.remove(0);
    g.pm(PlayerId::Two).board.push(moved);
    g.checkpoint_with_destroyed(&mut vec![], &[id]);
    assert!(g
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_158t"));
    assert!(!g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_158t"));
}

#[test]
fn publicly_visible_force_expiry_rebuilds_and_forged_grants_are_rejected() {
    let mut g = game();
    play(&mut g, "EX1_571", None);
    let view = g.observe(PlayerId::One);
    assert_eq!(
        view.players[0]
            .board
            .iter()
            .filter(|m| m.expires_this_turn)
            .count(),
        3
    );
    let guessed = || HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g
            .p(PlayerId::Two)
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        opponent_secrets: vec![],
        simulation_seed: 30,
    };
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &view, guessed())
            .unwrap()
            .observe(PlayerId::One),
        view
    );
    let mut forged = view.clone();
    forged.players[0].board[0].forest_deathrattles = 31;
    assert!(Game::from_hypothesis(g.content.clone(), &forged, guessed()).is_err());
    let mut forged = view.clone();
    forged.players[0].board[0].silenced = true;
    assert!(Game::from_hypothesis(g.content.clone(), &forged, guessed()).is_err());
}

#[test]
fn force_control_transfer_and_copy_keep_entity_expiry_until_turn_end() {
    let mut g = game();
    play(&mut g, "EX1_571", None);
    let spawned = g.p(PlayerId::One).board[0].card.id;
    let other = body(&mut g, PlayerId::One, "CS2_231");
    g.copy_minion_state(other, spawned, &mut vec![]);
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.id == other && m.expires_this_turn));
    let moved = g.pm(PlayerId::One).board.remove(0);
    g.pm(PlayerId::Two).board.push(moved);
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert!(!g.p(PlayerId::One).board.iter().any(|m| m.card.id == other));
    assert!(!g
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.id == spawned));
}
