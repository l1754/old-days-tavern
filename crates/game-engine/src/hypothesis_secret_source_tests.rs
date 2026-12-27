//! Exact legal-prefix and synthetic source-boundary regressions. Captured
//! hypotheses are sampler guesses, not privileged opponent state.
use super::*;
fn without_source(id: &str) -> ContentCatalog {
    let c = game_content::classic_classes_v43().unwrap();
    let mut cards = c.cards().clone();
    cards.remove(&CardId::from(id));
    let mut manifest = c.manifest().clone();
    manifest.card_ids.retain(|card| card.0 != id);
    ContentCatalog::checked_parts(manifest, cards, format!("without-{id}")).unwrap()
}
#[test]
fn secret_source_mage_real_cho_copied_hunter_snipe_roundtrip() {
    let mut g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Mage, Class::Hunter],
        [&["EX1_100"], &["EX1_609"]],
    );
    play(&mut g, PlayerId::One, "EX1_100", None);
    set_active(&mut g, PlayerId::Two);
    play(&mut g, PlayerId::Two, "EX1_609", None);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    play(&mut g, PlayerId::One, "EX1_609", None);
    assert_eq!(
        g.observe(PlayerId::One).players[0].secrets[0].card_id,
        Some("EX1_609".into())
    );
    assert!(g.observe(PlayerId::Two).players[0].secrets[0]
        .card_id
        .is_none());
    exact(&g);
}
#[test]
fn secret_source_real_snake_trap_then_freezing_returns_cost_two_snake() {
    let mut g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Hunter; 2],
        [&["CS2_120", "EX1_554"], &["EX1_611", "CS2_171"]],
    );
    play(&mut g, PlayerId::One, "CS2_120", None);
    let croc = g.p(PlayerId::One).board[0].card.id;
    play(&mut g, PlayerId::One, "EX1_554", None);
    set_active(&mut g, PlayerId::Two);
    play(&mut g, PlayerId::Two, "EX1_611", None);
    play(&mut g, PlayerId::Two, "CS2_171", None);
    let boar = g.p(PlayerId::Two).board[0].card.id;
    let attack = Action::Attack {
        attacker: Target::Minion(g.handle(PlayerId::Two, boar)),
        defender: Target::Minion(g.handle(PlayerId::Two, croc)),
    };
    apply(&mut g, PlayerId::Two, attack);
    assert_eq!(
        g.p(PlayerId::One)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "EX1_554t")
            .count(),
        3
    );
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    let snake = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "EX1_554t")
        .unwrap()
        .card
        .id;
    let attack = Action::Attack {
        attacker: Target::Minion(g.handle(PlayerId::One, snake)),
        defender: Target::Hero(PlayerId::Two),
    };
    apply(&mut g, PlayerId::One, attack);
    assert!(g.p(PlayerId::Two).secrets.is_empty());
    let returned = g
        .p(PlayerId::One)
        .hand
        .iter()
        .find(|c| c.card.0 == "EX1_554t")
        .unwrap();
    assert_eq!(returned.cost_increase, 2);
    assert_eq!(
        g.observe(PlayerId::One)
            .hand
            .iter()
            .find(|c| c.card_id.0 == "EX1_554t")
            .unwrap()
            .cost,
        2
    );
    exact(&g);
}
#[test]
fn secret_source_absent_producers_and_constructed_snake_are_rejected() {
    let mut g = fixture(
        without_source("EX1_100"),
        [Class::Mage, Class::Hunter],
        [&[], &[]],
    );
    let id = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(PlayerId::One).secrets.push(Secret {
        card: CardInstance {
            id,
            card: "EX1_609".into(),
            cost_reduction: 0,
            cost_increase: 0,
        },
        play_order: 1,
    });
    g.refresh_handles();
    assert!(matches!(rebuild(&g), Err(RuleError::InvalidDeck)));
    let c = without_source("EX1_554");
    assert!(c.card(&"EX1_554t".into()).is_some());
    assert!(!generated_hand_choices(&c, Class::Hunter)
        .unwrap()
        .contains(&"EX1_554t".into()));
    let mut g = fixture(c, [Class::Hunter; 2], [&[], &[]]);
    let id = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(PlayerId::One).hand.push(CardInstance {
        id,
        card: "EX1_554t".into(),
        cost_reduction: 0,
        cost_increase: 2,
    });
    g.refresh_handles();
    assert!(matches!(rebuild(&g), Err(RuleError::InvalidDeck)));
    let g = fixture(
        game_content::classic_classes_v43().unwrap(),
        [Class::Hunter; 2],
        [&[], &[]],
    );
    let mut hidden = known_fixture_hypothesis(&g);
    hidden.decks[0][0] = "EX1_554t".into();
    assert!(matches!(
        Game::from_hypothesis(g.content.clone(), &g.observe(PlayerId::One), hidden),
        Err(RuleError::InvalidDeck)
    ));
    let good = deck(&g.content, Class::Hunter, &[]);
    let mut bad = good.clone();
    bad[0] = "EX1_554t".into();
    assert!(!inspect_deck(&g.content, Class::Hunter, &bad).is_empty());
    assert!(Game::new(
        g.content.clone(),
        GameConfig {
            seed: 0,
            classes: [Class::Hunter; 2],
            decks: [bad, good]
        }
    )
    .is_err());
}
#[test]
fn secret_source_three_legal_prefixes_rebuild_all_nine_sampled_worlds() {
    let rows: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/v43-secret-source-prefixes.json"
    ))
    .unwrap();
    let samples: serde_json::Value = serde_json::from_str(include_str!(
        "../tests/fixtures/v43-secret-source-samples.json"
    ))
    .unwrap();
    let catalog = Arc::new(game_content::classic_classes_v43().unwrap());
    let mut failures = Vec::new();
    let mut count = 0;
    let witnesses = rows["witnesses"].as_array().unwrap();
    assert_eq!(witnesses.len(), 3);
    for w in witnesses {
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
                panic!("prefix index={} step={step_no}: {error:?}", w["index"])
            });
        }
        let expected: PlayerObservation = serde_json::from_value(w["observation"].clone()).unwrap();
        let view = game.observe(game.active_player());
        assert_eq!(
            view, expected,
            "legal prefix must reproduce exact public observation"
        );
        let before = game.full_information_digest();
        let matches: Vec<_> = samples
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| {
                s["context"]["index"] == w["index"]
                    && s["context"]["observation"]["revision"] == w["observation"]["revision"]
            })
            .collect();
        assert_eq!(matches.len(), 3);
        for (sample_no, s) in matches.into_iter().enumerate() {
            let context = &s["context"];
            let observed: PlayerObservation =
                serde_json::from_value(context["observation"].clone()).unwrap();
            assert_eq!(observed, view);
            let h = &context["hypothesis"];
            let hidden = HiddenHypothesis {
                decks: serde_json::from_value(h["decks"].clone()).unwrap(),
                opponent_hand: serde_json::from_value(h["opponent_hand"].clone()).unwrap(),
                opponent_secrets: serde_json::from_value(h["opponent_secrets"].clone()).unwrap(),
                simulation_seed: h["simulation_seed"].as_u64().unwrap(),
            };
            count += 1;
            match Game::from_hypothesis(catalog.clone(), &view, hidden) {
                Ok(rebuilt) => assert_eq!(rebuilt.observe(view.viewer), view),
                Err(error) => failures.push(format!(
                    "index={} revision={} sample={sample_no}: {error:?}",
                    w["index"], w["revision"]
                )),
            }
            assert_eq!(game.full_information_digest(), before);
        }
    }
    assert_eq!(count, 9);
    assert!(
        failures.is_empty(),
        "exact sampled world reconstruction: {failures:?}"
    );
}
