// A2 lifecycle fixtures below are prepared states except the explicitly named
// initial-config Cho replay: that test mutates Game only through real Actions.
fn a2_hidden(g: &Game, viewer: PlayerId) -> HiddenHypothesis {
    HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g
            .p(viewer.other())
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        opponent_secrets: g
            .p(viewer.other())
            .secrets
            .iter()
            .map(|s| s.card.card.clone())
            .collect(),
        simulation_seed: 29,
    }
}
fn a2_rebuild(g: &Game) -> Game {
    let viewer = g.active_player();
    let wire = serde_json::to_vec(&g.observe(viewer)).unwrap();
    let view: PlayerObservation = serde_json::from_slice(&wire).unwrap();
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, a2_hidden(g, viewer)).unwrap();
    assert_eq!(rebuilt.observe(viewer), view);
    rebuilt
}
fn a2_save_checkpoint(g: &Game) {
    let saved = serde_json::to_vec(&g.state).unwrap();
    let restored = Game {
        content: g.content.clone(),
        state: serde_json::from_slice(&saved).unwrap(),
    };
    assert_eq!(
        g.full_information_digest(),
        restored.full_information_digest()
    );
    for viewer in PlayerId::ALL {
        assert_eq!(
            serde_json::to_vec(&g.observe(viewer)).unwrap(),
            serde_json::to_vec(&restored.observe(viewer)).unwrap()
        );
    }
}
fn a2_own_yeti(g: &Game) -> EntityId {
    g.p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "CS2_182")
        .unwrap()
        .card
        .id
}
fn a2_step(g: &mut Game, operation: u8) -> Vec<PlayerEvent> {
    let viewer = g.active_player();
    let old = g.state.handles.clone();
    let id = a2_own_yeti(g);
    let source = LogSource::HeroPower { owner: viewer };
    let mut ev = vec![];
    match operation {
        0 => {
            g.damage(InternalTarget::Minion(id), 1, Some(&source), &mut ev);
        }
        1 => g.heal(InternalTarget::Minion(id), 2, Some(&source), &mut ev),
        2 => ev = cast(g, viewer, "CS2_236", Some(InternalTarget::Minion(id))),
        3 => {
            if let Some(champion) = g
                .p(PlayerId::One)
                .board
                .iter()
                .find(|m| m.card.card.0 == "CS2_222")
            {
                let c = champion.card.id;
                ev = cast(g, viewer, "EX1_332", Some(InternalTarget::Minion(c)));
            }
        }
        4 => ev = cast(g, viewer, "EX1_623", Some(InternalTarget::Minion(id))),
        5 => ev = cast(g, viewer, "EX1_332", Some(InternalTarget::Minion(id))),
        _ => unreachable!(),
    };
    g.checkpoint(&mut ev);
    g.refresh_handles();
    let mut synthetic = BTreeMap::new();
    let mut next = 1_000_000;
    ev.iter()
        .map(|e| g.project_event(e, viewer, &old, &mut synthetic, &mut next))
        .collect()
}
fn a2_successors(mut actual: Game) {
    let mut simulated = a2_rebuild(&actual);
    let viewer = actual.active_player();
    for operation in [0, 1, 2, 3, 4, 2, 5] {
        let real = a2_step(&mut actual, operation);
        let sample = a2_step(&mut simulated, operation);
        assert_eq!(
            serde_json::to_vec(&real).unwrap(),
            serde_json::to_vec(&sample).unwrap(),
            "event successor {operation}"
        );
        assert_eq!(
            actual.observe(viewer),
            simulated.observe(viewer),
            "view/legal successor {operation}"
        );
        a2_save_checkpoint(&actual);
    }
}
#[test]
fn v45_a2_generic_health_growth_updates_setter_and_remains_reconstructable() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_182");
    g.paladin_set_health_one(id);
    g.effects(
        PlayerId::One,
        &[EffectOp::BuffAnyMinion {
            attack: 1,
            health: 1,
        }],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut vec![],
    );
    assert_eq!(stats(&g, id).1, 2);
    a2_rebuild(&g);
    body(&mut g, PlayerId::One, "EX1_004");
    g.end_of_turn_triggers(PlayerId::One, &mut vec![]);
    assert_eq!(stats(&g, id).1, 3);
    a2_save_checkpoint(&g);
    a2_successors(g);
}
#[test]
fn v45_a2_cap_raw_markers_aura_removal_and_successors() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_182");
    let (p, i) = g.locate(id).unwrap();
    g.pm(p).board[i].health_bonus = PRIEST_MAX_HEALTH - 5;
    body(&mut g, PlayerId::One, "CS2_222");
    g.recompute_auras();
    assert_eq!(stats(&g, id).1, PRIEST_MAX_HEALTH);
    assert_eq!(
        g.observe(PlayerId::One).players[0].board[0].marked_health_bonus,
        Some(PRIEST_MAX_HEALTH - 5)
    );
    a2_successors(g);
}
#[test]
fn v45_a2_spirit_clamps_gain_preserves_damage_and_setter() {
    for setter in [false, true] {
        let mut g = setup();
        let id = body(&mut g, PlayerId::One, "CS2_182");
        let (p, i) = g.locate(id).unwrap();
        if setter {
            g.pm(p).board[i].set_max_health = Some(PRIEST_MAX_HEALTH - 7);
        } else {
            g.pm(p).board[i].health_bonus = PRIEST_MAX_HEALTH - 12;
        }
        damage_mark(&mut g, id, 10);
        let ev = cast(
            &mut g,
            PlayerId::One,
            "CS2_236",
            Some(InternalTarget::Minion(id)),
        );
        assert_eq!(stats(&g, id).1, PRIEST_MAX_HEALTH);
        assert_eq!(stats(&g, id).2, 10);
        assert!(!ev.iter().any(|e| matches!(e, Event::Heal { .. })));
        let components = (g.p(p).board[i].health_bonus, g.p(p).board[i].set_max_health);
        cast(
            &mut g,
            PlayerId::One,
            "CS2_236",
            Some(InternalTarget::Minion(id)),
        );
        assert_eq!(
            components,
            (g.p(p).board[i].health_bonus, g.p(p).board[i].set_max_health)
        );
        a2_successors(g);
    }
}
#[test]
fn v45_a2_health_markers_are_required_paired_and_consistent_only_in_new_profile() {
    let mut g = setup();
    body(&mut g, PlayerId::One, "CS2_182");
    let view = g.observe(PlayerId::One);
    assert_eq!(view.players[0].board[0].marked_health_bonus, Some(0));
    assert_eq!(view.players[0].board[0].marked_health_reduction, Some(0));
    for mode in 0..3 {
        let mut v = view.clone();
        match mode {
            0 => v.players[0].board[0].marked_health_bonus = None,
            1 => v.players[0].board[0].max_health = PRIEST_MAX_HEALTH + 1,
            _ => v.players[0].board[0].marked_health_bonus = Some(1),
        }
        assert!(
            Game::from_hypothesis(g.content.clone(), &v, a2_hidden(&g, PlayerId::One)).is_err()
        );
    }
    g.content = Arc::new(game_content::classic_classes_v44().unwrap());
    let legacy = g.observe(PlayerId::One);
    assert_eq!(legacy.players[0].board[0].marked_health_bonus, None);
    assert_eq!(legacy.players[0].board[0].marked_health_reduction, None);
    let wire = serde_json::to_string(&legacy.players[0].board[0]).unwrap();
    assert!(!wire.contains("marked_health_bonus"));
    assert!(!wire.contains("marked_health_reduction"));
}
#[test]
fn v45_a2_buff_swap_copy_setter_and_silence_keep_capped_state_reconstructable() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_182");
    let (p, i) = g.locate(id).unwrap();
    g.pm(p).board[i].health_bonus = PRIEST_MAX_HEALTH + 17;
    body(&mut g, PlayerId::One, "CS2_222");
    g.recompute_auras();
    let mut rebuilt = a2_rebuild(&g);
    for a in [&mut g, &mut rebuilt] {
        let id = a2_own_yeti(a);
        a.effects(
            PlayerId::One,
            &[EffectOp::SwapMinionAttackHealth],
            Some(InternalTarget::Minion(id)),
            false,
            None,
            &mut vec![],
        );
        a.checkpoint(&mut vec![]);
        a.refresh_handles();
    }
    assert_eq!(g.observe(PlayerId::One), rebuilt.observe(PlayerId::One));
    assert_eq!(stats(&g, id).1, 5);
    a2_save_checkpoint(&g);
    let copied = body(&mut g, PlayerId::One, "EX1_564");
    g.copy_minion_state(copied, id, &mut vec![]);
    g.refresh_handles();
    a2_rebuild(&g);
    g.paladin_set_health_one(id);
    cast(
        &mut g,
        PlayerId::One,
        "CS2_236",
        Some(InternalTarget::Minion(id)),
    );
    a2_successors(g);
}
fn a2_record(g: &mut Game, replay: &mut FullReplay, action: Action) {
    let p = if g.phase() == Phase::Mulligan {
        PlayerId::ALL
            .into_iter()
            .find(|p| !g.p(*p).mulligan_done)
            .unwrap()
    } else {
        g.active_player()
    };
    replay.apply_and_record(g, p, action).unwrap();
}
#[test]
fn v45_a2_twenty_nine_cho_spirits_from_legal_initial_config_full_replay() {
    let content = Arc::new(game_content::classic_classes_v45().unwrap());
    let allowed = [
        "id",
        "revision",
        "name",
        "class",
        "kind",
        "cost",
        "attack",
        "health",
        "durability",
        "collectible",
        "keywords",
        "effects",
        "race",
        "rarity",
    ];
    let fillers: Vec<_> = content
        .cards()
        .values()
        .filter(|c| {
            c.collectible
                && c.class == Class::Neutral
                && c.kind == CardKind::Minion
                && c.cost <= 3
                && c.attack > 0
                && !c.keywords.contains(&Keyword::Stealth)
        })
        .filter(|c| {
            serde_json::to_value(c)
                .unwrap()
                .as_object()
                .unwrap()
                .keys()
                .all(|k| allowed.contains(&k.as_str()))
        })
        .map(|c| c.id.clone())
        .collect();
    assert!(
        fillers.len() >= 15,
        "not enough safe fillers: {}",
        fillers.len()
    );
    let mut decks = [
        vec![
            "EX1_100".into(),
            "CS2_182".into(),
            "CS2_236".into(),
            "CS2_236".into(),
        ],
        vec![],
    ];
    for deck in &mut decks {
        for id in &fillers {
            for _ in 0..2 {
                if deck.len() < 30 {
                    deck.push(id.clone());
                }
            }
        }
        assert_eq!(deck.len(), 30);
        assert!(inspect_deck(&content, Class::Priest, deck).is_empty());
    }
    let (mut g, config) = (0..65536)
        .find_map(|seed| {
            let config = GameConfig {
                seed,
                classes: [Class::Priest; 2],
                decks: decks.clone(),
            };
            let g = Game::new(content.clone(), config.clone()).unwrap();
            ["EX1_100", "CS2_182", "CS2_236"]
                .iter()
                .all(|id| g.p(PlayerId::One).hand.iter().any(|c| c.card.0 == *id))
                .then_some((g, config))
        })
        .expect("seed with three legal setup cards");
    let seed = config.seed;
    let mut replay = FullReplay::new(&g, config).unwrap();
    a2_record(&mut g, &mut replay, Action::Mulligan { cards: vec![] });
    a2_record(&mut g, &mut replay, Action::Mulligan { cards: vec![] });
    let mut count = 0;
    for _ in 0..160 {
        if count == 29 {
            break;
        }
        assert!(g.outcome().is_none());
        let actor = g.active_player();
        if actor == PlayerId::One {
            for special in ["EX1_100", "CS2_182"] {
                if !g.p(actor).board.iter().any(|m| m.card.card.0 == special) {
                    let v = g.observe(actor);
                    let a=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0==special))).map(|a|a.action.clone());
                    if let Some(action) = a {
                        a2_record(&mut g, &mut replay, action);
                    }
                }
            }
        }
        for _ in 0..30 {
            let v = g.observe(actor);
            let is_filler = |t: Target| match t {
                Target::Minion(h) => v
                    .players
                    .iter()
                    .flat_map(|p| &p.board)
                    .find(|m| m.handle == h)
                    .is_some_and(|m| fillers.contains(&m.card_id)),
                _ => false,
            };
            let attack=v.legal_actions.iter().find(|a|matches!(a.action,Action::Attack{attacker,defender}if is_filler(attacker)&&is_filler(defender))).map(|a|a.action.clone());
            if let Some(a) = attack {
                a2_record(&mut g, &mut replay, a);
                continue;
            }
            let ready = g
                .p(PlayerId::One)
                .board
                .iter()
                .any(|m| m.card.card.0 == "EX1_100")
                && g.p(PlayerId::One)
                    .board
                    .iter()
                    .any(|m| m.card.card.0 == "CS2_182")
                && g.p(actor).hand.iter().any(|c| c.card.0 == "CS2_236");
            let reserve = if ready { 2 } else { 0 };
            let play=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&fillers.contains(&c.card_id)&&c.cost<=g.p(actor).mana.saturating_sub(reserve)))).map(|a|a.action.clone());
            if let Some(a) = play {
                a2_record(&mut g, &mut replay, a);
                continue;
            }
            break;
        }
        let v = g.observe(actor);
        if let Some(yeti) = v.players[0].board.iter().find(|m| m.card_id.0 == "CS2_182") {
            let h = yeti.handle;
            let action=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:Some(Target::Minion(t)),..}if t==h&&v.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS2_236"))).map(|a|a.action.clone());
            if let Some(a) = action {
                a2_record(&mut g, &mut replay, a);
                count += 1;
                let id = a2_own_yeti(&g);
                assert_eq!(
                    stats(&g, id).1,
                    (5u64 * 2u64.pow(count)).min(u64::from(PRIEST_MAX_HEALTH)) as u32
                );
                assert_eq!(stats(&g, id).2, 0);
                for viewer in PlayerId::ALL {
                    assert!(g
                        .observe(viewer)
                        .players
                        .iter()
                        .flat_map(|p| &p.board)
                        .all(|m| m.health > 0 && m.max_health <= PRIEST_MAX_HEALTH));
                }
            }
        }
        if count < 29 {
            a2_record(&mut g, &mut replay, Action::EndTurn);
        }
    }
    assert_eq!(count, 29, "Cho cycle stopped, seed {seed}");
    assert_eq!(stats(&g, a2_own_yeti(&g)).1, PRIEST_MAX_HEALTH);
    a2_save_checkpoint(&g);
    a2_successors(g.clone());
    a2_record(&mut g, &mut replay, Action::EndTurn);
    a2_save_checkpoint(&g);
    a2_successors(g.clone());
    let encoded = serde_json::to_vec(&replay).unwrap();
    let decoded: FullReplay = serde_json::from_slice(&encoded).unwrap();
    let restored = decoded.replay(content.clone()).unwrap();
    assert_eq!(
        g.full_information_digest(),
        restored.full_information_digest()
    );
    for viewer in PlayerId::ALL {
        assert_eq!(g.observe(viewer), restored.observe(viewer));
    }
    let out =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tools/priest-next/core");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("cho-spirit-29-full-replay.json"), encoded).unwrap();
    std::fs::write(out.join("cho-spirit-29-both-observations.json"),serde_json::to_vec_pretty(&serde_json::json!({"classification":"offline synthetic only; not normal IPC","seed":seed,"casts":count,"players":PlayerId::ALL.map(|p|g.observe(p))})).unwrap()).unwrap();
    eprintln!(
        "A2 legal initial trace seed={seed}, 29 spells, turn={}, replay frames={}",
        g.state.turn,
        replay.steps.len()
    );
}
