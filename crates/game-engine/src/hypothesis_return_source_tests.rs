//! Source-bounded visible returns. Raw captures preserve all u64 hypothesis seeds.
use super::*;
fn without_sources(ids: &[&str]) -> ContentCatalog {
    let c = game_content::classic_classes_v44().unwrap();
    let mut cards = c.cards().clone();
    cards.retain(|id, _| !ids.contains(&id.0.as_str()));
    let mut manifest = c.manifest().clone();
    manifest.card_ids.retain(|id| !ids.contains(&id.0.as_str()));
    ContentCatalog::checked_parts(manifest, cards, "source-negative-fixture".into()).unwrap()
}
fn attack_hero(g: &mut Game, id: EntityId) {
    let p = g.active_player();
    let action = Action::Attack {
        attacker: Target::Minion(g.handle(p, id)),
        defender: Target::Hero(p.other()),
    };
    assert!(g
        .observe(p)
        .legal_actions
        .iter()
        .any(|a| a.action == action));
    apply(g, p, action);
}
fn assert_returned(g: &Game, id: &str, cost: u8) {
    let v = g.observe(g.active_player());
    let card = v.hand.iter().find(|c| c.card_id.0 == id).unwrap();
    assert_eq!(card.cost_increase, 2);
    assert_eq!(card.cost, cost);
    exact(g);
}
#[test]
fn return_source_real_mirror_entity_hyena_then_freezing() {
    let mut g = fixture(
        without_sources(&["EX1_564"]),
        [Class::Mage, Class::Hunter],
        [&["EX1_294"], &["EX1_531", "EX1_611"]],
    );
    play(&mut g, PlayerId::One, "EX1_294", None);
    set_active(&mut g, PlayerId::Two);
    play(&mut g, PlayerId::Two, "EX1_611", None);
    play(&mut g, PlayerId::Two, "EX1_531", None);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_531");
    assert!(g.p(PlayerId::One).board[0].original_owner.is_none());
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    let copy = g.p(PlayerId::One).board[0].card.id;
    attack_hero(&mut g, copy);
    assert_returned(&g, "EX1_531", 4);
    assert!(
        !generated_hand_choices(&g.content, Class::Mage)
            .unwrap()
            .contains(&"EX1_531".into()),
        "copy returns must not make arbitrary collectible minions free sampler options"
    );
}
#[test]
fn return_source_real_faceless_hyena_then_freezing() {
    let mut g = fixture(
        without_sources(&["EX1_294"]),
        [Class::Druid, Class::Hunter],
        [&["EX1_564"], &["EX1_531", "EX1_611"]],
    );
    set_active(&mut g, PlayerId::Two);
    play(&mut g, PlayerId::Two, "EX1_611", None);
    play(&mut g, PlayerId::Two, "EX1_531", None);
    let target = g.p(PlayerId::Two).board[0].card.id;
    set_active(&mut g, PlayerId::One);
    play(
        &mut g,
        PlayerId::One,
        "EX1_564",
        Some(InternalTarget::Minion(target)),
    );
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_531");
    apply(&mut g, PlayerId::One, Action::EndTurn);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    let copy = g.p(PlayerId::One).board[0].card.id;
    attack_hero(&mut g, copy);
    assert_returned(&g, "EX1_531", 4);
}
#[test]
fn return_source_both_real_claw_forms_then_freezing_keep_cost_seven() {
    for (branch, form) in [("EX1_165a", "EX1_165t1"), ("EX1_165b", "EX1_165t2")] {
        let mut g = fixture(
            game_content::classic_classes_v44().unwrap(),
            [Class::Druid, Class::Hunter],
            [&["EX1_165"], &["EX1_611"]],
        );
        set_active(&mut g, PlayerId::Two);
        play(&mut g, PlayerId::Two, "EX1_611", None);
        set_active(&mut g, PlayerId::One);
        let handle = hand(&mut g, PlayerId::One, "EX1_165");
        let action=g.observe(PlayerId::One).legal_actions.into_iter().find(|a|matches!(&a.action,Action::PlayCard{card,choice:Some(c),..} if *card==handle&&c.0==branch)).unwrap().action;
        apply(&mut g, PlayerId::One, action);
        assert_eq!(g.p(PlayerId::One).board[0].card.card.0, form);
        apply(&mut g, PlayerId::One, Action::EndTurn);
        apply(&mut g, PlayerId::Two, Action::EndTurn);
        let id = g.p(PlayerId::One).board[0].card.id;
        attack_hero(&mut g, id);
        assert_returned(&g, form, 7);
    }
}
fn add_hand(g: &mut Game, id: &str) {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(PlayerId::One).hand.push(CardInstance {
        id: entity,
        card: id.into(),
        cost_reduction: 0,
        cost_increase: 2,
    });
    g.refresh_handles();
}
#[test]
fn return_source_missing_copy_or_form_producer_and_constructed_cards_reject() {
    let mut g = fixture(
        without_sources(&["EX1_294", "EX1_564"]),
        [Class::Mage, Class::Hunter],
        [&[], &[]],
    );
    add_hand(&mut g, "EX1_531");
    assert!(matches!(rebuild(&g), Err(RuleError::InvalidDeck)));
    let mut unrelated = fixture(
        game_content::classic_classes_v44().unwrap(),
        [Class::Mage, Class::Druid],
        [&[], &[]],
    );
    add_hand(&mut unrelated, "EX1_531");
    assert!(matches!(rebuild(&unrelated), Err(RuleError::InvalidDeck)));
    let c = without_sources(&["EX1_165"]);
    for form in ["EX1_165t1", "EX1_165t2"] {
        assert!(c.card(&form.into()).is_some());
        assert!(!generated_hand_choices(&c, Class::Druid)
            .unwrap()
            .contains(&form.into()));
        let mut g = fixture(c.clone(), [Class::Druid, Class::Hunter], [&[], &[]]);
        add_hand(&mut g, form);
        assert!(matches!(rebuild(&g), Err(RuleError::InvalidDeck)));
    }
    for (class, id) in [
        (Class::Mage, "EX1_531"),
        (Class::Druid, "EX1_165t1"),
        (Class::Druid, "EX1_165t2"),
    ] {
        let g = fixture(
            game_content::classic_classes_v44().unwrap(),
            [class, Class::Hunter],
            [&[], &[]],
        );
        let mut h = known_fixture_hypothesis(&g);
        h.decks[0][0] = id.into();
        assert!(matches!(
            Game::from_hypothesis(g.content.clone(), &g.observe(PlayerId::One), h),
            Err(RuleError::InvalidDeck)
        ));
        let mut bad = deck(&g.content, class, &[]);
        bad[0] = id.into();
        assert!(!inspect_deck(&g.content, class, &bad).is_empty());
        assert!(Game::new(
            g.content.clone(),
            GameConfig {
                seed: 0,
                classes: [class, Class::Hunter],
                decks: [bad, deck(&g.content, Class::Hunter, &[])]
            }
        )
        .is_err());
    }
}
#[test]
fn return_source_all_ten_legal_prefixes_rebuild_thirty_original_guesses() {
    let capture: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/v44-return-source-capture.json"
    ))
    .unwrap();
    let rows = capture["witnesses"].as_array().unwrap();
    assert_eq!(rows.len(), 10);
    let catalog = Arc::new(game_content::classic_classes_v44().unwrap());
    let mut failures = Vec::new();
    let mut count = 0;
    for w in rows {
        let config: GameConfig = serde_json::from_value(w["config"].clone()).unwrap();
        let mut game = Game::new(catalog.clone(), config).unwrap();
        for (step_no, step) in w["action_prefix"].as_array().unwrap().iter().enumerate() {
            let actor: PlayerId = serde_json::from_value(step["actor"].clone()).unwrap();
            let action: Action = serde_json::from_value(step["action"].clone()).unwrap();
            game.apply(
                actor,
                ActionRequest {
                    expected_revision: game.revision(),
                    action,
                },
            )
            .unwrap_or_else(|error| {
                panic!(
                    "index={} revision={} step={step_no}: {error:?}",
                    w["index"], w["revision"]
                )
            });
        }
        let view = game.observe(game.active_player());
        let expected: PlayerObservation = serde_json::from_value(w["observation"].clone()).unwrap();
        assert_eq!(view, expected);
        let before = game.full_information_digest();
        assert_eq!(w["guesses"].as_array().unwrap().len(), 3);
        for (sample, g) in w["guesses"].as_array().unwrap().iter().enumerate() {
            let h = &g["hypothesis"];
            let seed = &h["simulation_seed"];
            let hidden = HiddenHypothesis {
                decks: serde_json::from_value(h["decks"].clone()).unwrap(),
                opponent_hand: serde_json::from_value(h["opponent_hand"].clone()).unwrap(),
                opponent_secrets: serde_json::from_value(h["opponent_secrets"].clone()).unwrap(),
                simulation_seed: seed
                    .as_u64()
                    .or_else(|| seed.as_str()?.parse().ok())
                    .unwrap(),
            };
            count += 1;
            match Game::from_hypothesis(catalog.clone(), &view, hidden) {
                Ok(rebuilt) => assert_eq!(rebuilt.observe(view.viewer), view),
                Err(e) => failures.push(format!(
                    "index={} rev={} sample={sample}: {e:?}",
                    w["index"], w["revision"]
                )),
            }
            assert_eq!(game.full_information_digest(), before);
        }
    }
    assert_eq!(count, 30);
    assert!(failures.is_empty(), "exact capture failures: {failures:?}");
}
