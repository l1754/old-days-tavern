//! All decision fixtures use legal constructed decks and a replayable public Action prefix.
//! No private Game mutation and no filtered/fabricated legal-action list.
use super::*;
use game_engine::{FullReplay, GameConfig};

const ONE: PlayerId = PlayerId::One;
const TWO: PlayerId = PlayerId::Two;
#[derive(Clone)]
struct Fixture {
    catalog: Arc<ContentCatalog>,
    game: Game,
    replay: FullReplay,
}
impl Fixture {
    fn trace(&self, stage: &str) {
        let view = self.view();
        let players: Vec<_> = view
            .players
            .iter()
            .map(|p| (p.health, p.mana, p.deck_count, p.fatigue))
            .collect();
        eprintln!("SHAMAN_STATE {stage} seed={} turn={} active={:?} outcome={:?} hp_mana_deck_fatigue={players:?}", self.replay.config.seed, view.turn, view.active_player, self.game.outcome());
    }
    fn apply_as(&mut self, actor: PlayerId, action: Action) {
        let attempted = action.clone();
        self.replay.apply_and_record(&mut self.game, actor, action).unwrap_or_else(|error| {
            self.trace("prefix-rejected");
            panic!("SHAMAN_LEGAL_PREFIX {error:?} actor={actor:?} attempted={attempted:?} prefix={:?}", self.replay.steps)
        });
    }
    fn apply(&mut self, action: Action) {
        self.apply_as(self.game.active_player(), action);
    }
    fn pass(&mut self) {
        self.apply(Action::EndTurn);
    }
    fn cycle(&mut self) {
        self.pass();
        self.pass();
    }
    fn view(&self) -> PlayerObservation {
        self.game.observe(self.game.active_player())
    }
    fn play_at(&mut self, id: &str, target: Option<Target>, position: Option<u8>) {
        let view = self.view();
        let handle = view
            .hand
            .iter()
            .find(|c| c.card_id.0 == id)
            .expect("held fixture card")
            .handle;
        let action = view.legal_actions.iter().find(|a| matches!(&a.action, Action::PlayCard { card, target: t, position: p, .. } if *card == handle && *t == target && position.is_none_or(|wanted| *p == Some(wanted)))).unwrap_or_else(|| panic!("no legal {id}/{target:?}/{position:?} prefix={:?}", self.replay.steps)).action.clone();
        self.apply(action);
    }
    fn play(&mut self, id: &str, target: Option<Target>) {
        self.play_at(id, target, None);
    }
    fn target(&self, owner: PlayerId, id: &str) -> Target {
        Target::Minion(
            self.view().players[owner.index()]
                .board
                .iter()
                .find(|m| m.card_id.0 == id)
                .expect("fixture minion")
                .handle,
        )
    }
    fn face(&mut self, id: &str) {
        self.apply(Action::Attack {
            attacker: self.target(self.game.active_player(), id),
            defender: Target::Hero(self.game.active_player().other()),
        });
    }
    fn power(&mut self) {
        self.apply(Action::UseHeroPower { target: None });
    }
}
fn ready(own: &[&str], enemy: &[&str]) -> Fixture {
    ready_classes([Class::Shaman; 2], own, enemy)
}
fn ready_classes(classes: [Class; 2], own: &[&str], enemy: &[&str]) -> Fixture {
    ready_classes_with_coin(classes, own, enemy, false)
}
fn ready_classes_with_coin(
    classes: [Class; 2],
    own: &[&str],
    enemy: &[&str],
    require_coin: bool,
) -> Fixture {
    let catalog = Arc::new(if classes.contains(&Class::Rogue) {
        game_content::classic_classes_v48().unwrap()
    } else {
        game_content::classic_classes_v47().unwrap()
    });
    ready_in_catalog(catalog, classes, own, enemy, require_coin)
}
fn ready_in_catalog(
    catalog: Arc<ContentCatalog>,
    classes: [Class; 2],
    own: &[&str],
    enemy: &[&str],
    require_coin: bool,
) -> Fixture {
    let deck = |wanted: &[&str]| {
        let mut result: Vec<CardId> = wanted.iter().map(|id| CardId::from(*id)).collect();
        for id in wanted {
            let def = catalog.card(&CardId::from(*id)).unwrap();
            if def.rarity != Some(Rarity::Legendary)
                && result.iter().filter(|c| c.0 == *id).count() == 1
            {
                result.push((*id).into());
            }
        }
        for id in [
            "CS1_069", "CS2_155", "CS2_161", "CS2_162", "CS2_186", "CS2_187", "CS2_200", "CS2_201",
            "EX1_028", "EX1_032", "EX1_033", "EX1_095", "EX1_399", "CS2_227", "CS2_221",
        ] {
            while result.len() < 30 && result.iter().filter(|c| c.0 == id).count() < 2 {
                result.push(id.into());
            }
        }
        assert_eq!(result.len(), 30);
        result
    };
    let decks = [deck(own), deck(enemy)];
    for p in PlayerId::ALL {
        assert!(
            game_engine::inspect_deck(&catalog, classes[p.index()], &decks[p.index()]).is_empty()
        );
    }
    for seed in 0..4096 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let game = Game::new(catalog.clone(), config.clone()).unwrap();
        let replay = FullReplay::new(&game, config).unwrap();
        let mut f = Fixture {
            catalog: catalog.clone(),
            game,
            replay,
        };
        for p in PlayerId::ALL {
            f.apply_as(p, Action::Mulligan { cards: vec![] });
        }
        if require_coin
            && !f
                .game
                .observe(ONE)
                .hand
                .iter()
                .any(|c| c.card_id.0 == "GAME_005")
        {
            continue;
        }
        for _ in 0..24 {
            let holds = |p: PlayerId, wanted: &[&str]| {
                wanted.iter().all(|id| {
                    f.game
                        .observe(p)
                        .hand
                        .iter()
                        .filter(|c| c.card_id.0 == *id)
                        .count()
                        >= wanted.iter().filter(|other| *other == id).count()
                })
            };
            if f.game.active_player() == ONE
                && f.view().players[0].mana == 10
                && holds(ONE, own)
                && holds(TWO, enemy)
            {
                return f;
            }
            f.pass();
        }
    }
    panic!("no deterministic legal prefix for {own:?}/{enemy:?}");
}

fn played(view: &PlayerObservation, action: &Action) -> Option<String> {
    let Action::PlayCard { card, .. } = action else {
        return None;
    };
    view.hand
        .iter()
        .find(|c| c.handle == *card)
        .map(|c| c.card_id.0.clone())
}
fn restore(f: &Fixture) {
    let replayed = f.replay.replay(f.catalog.clone()).unwrap();
    assert_eq!(
        replayed.full_information_digest(),
        f.game.full_information_digest()
    );
    for p in PlayerId::ALL {
        let view = f.game.observe(p);
        assert_eq!(replayed.observe(p), view);
        for sample in 0..3 {
            let hidden = hypothesis(&view, &f.catalog, sample)
                .expect("public sampler must produce hypothesis");
            let result = Game::from_hypothesis(f.catalog.clone(), &view, hidden);
            if p == view.active_player {
                let rebuilt = result.unwrap_or_else(|e| {
                    panic!(
                        "SHAMAN_REBUILD {e:?} viewer={p:?} sample={sample} config={:?} prefix={:?}",
                        f.replay.config, f.replay.steps
                    )
                });
                assert_eq!(rebuilt.observe(p), view);
            } else {
                // Simulation import is active-viewer-only, not an arbitrary save-state API.
                assert!(
                    matches!(result, Err(game_engine::RuleError::InvalidAction)),
                    "inactive viewer must be rejected: viewer={p:?} sample={sample}"
                );
            }
        }
    }
}
fn choose(f: &Fixture, searching: bool) -> Action {
    let view = f.view();
    let cancelled = AtomicBool::new(false);
    let budget = SearchBudget {
        max_candidates: 1024,
        cancelled: &cancelled,
    };
    let mut search = SearchAgent::default();
    let id = if searching {
        search.choose(&view, &f.catalog, &budget)
    } else {
        HeuristicAgent.choose(&view, &f.catalog, &budget)
    };
    if searching {
        let report = search.last_report();
        assert!(
            !report.used_fallback,
            "SHAMAN_CHOOSE {report:?} config={:?} prefix={:?}",
            f.replay.config, f.replay.steps
        );
        assert!(report.nodes > 0 && report.nodes <= 1024 && report.samples > 0);
        let d = &report.diagnostics;
        assert_eq!(
            (
                d.hypothesis_unavailable,
                d.reconstruction_failures,
                d.root_rejections,
                d.descendant_rejections
            ),
            (0, 0, 0, 0),
            "{report:?}"
        );
    }
    let action = view
        .legal_actions
        .iter()
        .find(|a| Some(a.action_id) == id)
        .expect("listed choice")
        .action
        .clone();
    assert!(!matches!(action, Action::Concede));
    action
}
fn both(f: &Fixture, check: impl Fn(&PlayerObservation, &Action)) {
    for searching in [false, true] {
        let mut branch = f.clone();
        let action = choose(&branch, searching);
        check(&branch.view(), &action);
        branch.apply(action);
        restore(&branch);
    }
}

#[test]
fn v47_windfury_after_first_attack_chooses_lethal_extension_not_refresh() {
    let mut f = ready(&["CS2_039", "CS2_200"], &[]);
    f.play("CS2_200", None);
    for _ in 0..4 {
        f.cycle();
        f.face("CS2_200");
    }
    assert_eq!(f.view().players[1].health, 6);
    let m = &f.view().players[0].board[0];
    assert_eq!(m.attacks_used, 1);
    both(&f, |view, action| {
        assert_eq!(played(view, action).as_deref(), Some("CS2_039"));
        assert!(matches!(
            action,
            Action::PlayCard {
                target: Some(Target::Minion(_)),
                ..
            }
        ));
    });
    f.play("CS2_039", Some(f.target(ONE, "CS2_200")));
    assert_eq!(f.view().players[0].board[0].attacks_used, 1);
    f.face("CS2_200");
    assert_eq!(f.game.outcome(), Some(Outcome::Winner(ONE)));
    // Terminal replay is checked without pretending search can act after finish.
    let replayed = f.replay.replay(f.catalog.clone()).unwrap();
    assert_eq!(
        replayed.full_information_digest(),
        f.game.full_information_digest()
    );
}

#[test]
fn v47_earth_shock_chooses_silence_before_shielded_one_health_damage() {
    let mut f = ready(&["EX1_245", "EX1_572"], &["EX1_008"]);
    f.pass();
    f.play("EX1_008", None);
    f.pass();
    f.play("EX1_572", None);
    assert_eq!(f.view().players[0].mana, 1);
    both(&f, |view, action| {
        assert_eq!(played(view, action).as_deref(), Some("EX1_245"));
        assert!(
            matches!(action, Action::PlayCard { target: Some(Target::Minion(h)), .. } if view.players[1].board.iter().any(|m| m.handle == *h))
        );
    });
}

#[test]
fn v47_overload_unbound_and_locked_mana_survive_choose_and_hypothesis() {
    let mut f = ready(&["EX1_258", "EX1_238"], &[]);
    f.play("EX1_258", None);
    f.play("EX1_238", Some(Target::Hero(TWO)));
    assert_eq!(f.view().players[0].overload_pending, 1);
    let m = &f.view().players[0].board[0];
    assert_eq!((m.attack, m.max_health), (3, 5));
    restore(&f);
    both(&f, |_, _| {});
    f.cycle();
    assert_eq!(f.view().players[0].overload_locked, 1);
    assert_eq!(f.view().players[0].mana, 9);
    both(&f, |_, _| {});
}

#[test]
fn v47_ancestral_generated_excess_constructed_copies_rebuild_and_choose() {
    let mut f = ready_classes(
        [Class::Shaman, Class::Warlock],
        &["CS2_038", "CS2_038", "CS2_200", "CS2_200"],
        &["EX1_309"],
    );
    assert!(game_engine::ancestral_spirit_source_is_reachable(&f.catalog, &f.view()).unwrap());
    f.play("CS2_200", None);
    f.cycle();
    let target = f.target(ONE, "CS2_200");
    f.play("CS2_038", Some(target));
    f.play("CS2_038", Some(target));
    assert_eq!(f.view().players[0].board[0].ancestral_spirits, 2);
    restore(&f);
    f.pass();
    f.play("EX1_309", Some(f.target(ONE, "CS2_200")));
    f.pass();
    assert_eq!(
        f.view().players[0]
            .board
            .iter()
            .filter(|m| m.card_id.0 == "CS2_200")
            .count(),
        2
    );
    assert!(f.view().players[0]
        .board
        .iter()
        .all(|m| m.ancestral_spirits == 0));
    assert!(
        f.view()
            .hand
            .iter()
            .filter(|c| c.card_id.0 == "CS2_200")
            .count()
            + f.view().players[0].board.len()
            > 2
    );
    restore(&f);
    both(&f, |_, _| {});
}

#[test]
fn v47_far_sight_instance_discount_survives_public_roundtrip_and_choose() {
    let mut f = ready(&["CS2_053"], &[]);
    f.play("CS2_053", None);
    assert!(f.view().hand.iter().any(|c| c.cost_reduction == 3));
    restore(&f);
    both(&f, |_, _| {});
    let own = serde_json::to_value(f.game.observe(ONE)).unwrap();
    let opponent = serde_json::to_value(f.game.observe(TWO)).unwrap();
    assert!(own["hand"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["cost_reduction"] == 3));
    assert!(!opponent["hand"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["cost_reduction"] == 3));
    for view in [own, opponent] {
        for field in ["seed", "rng", "rng_state", "opponent_hand", "deck_order"] {
            assert!(view.get(field).is_none(), "private field {field}");
        }
    }
}

#[test]
fn v47_silenced_printed_totem_health_buff_and_granted_windfury_roundtrip() {
    let mut f = ready(&["EX1_565", "EX1_245", "EX1_244", "CS2_039"], &[]);
    f.play("EX1_565", None);
    let target = Some(f.target(ONE, "EX1_565"));
    f.play("EX1_245", target);
    assert!(f.view().players[0].board[0].silenced);
    f.play("EX1_244", None);
    f.play("CS2_039", target);
    let m = &f.view().players[0].board[0];
    assert_eq!(m.max_health, 5);
    assert!(m.granted_windfury && m.windfury);
    restore(&f);
    f.power();
    both(&f, |_, _| {});
}

#[test]
fn v47_storm_forked_frost_and_healing_normal_boundary_choices_are_legal() {
    let mut f = ready(
        &["EX1_259", "EX1_251", "CS2_037", "CS2_041"],
        &["CS2_200", "EX1_008"],
    );
    f.pass();
    f.play("CS2_200", None);
    f.play("EX1_008", None);
    f.pass();
    both(&f, |view, action| {
        // Do not knowingly heal and taunt a healthy hostile body.
        if played(view, action).as_deref() == Some("CS2_041") {
            assert!(
                matches!(action, Action::PlayCard { target: Some(Target::Minion(h)), .. } if view.players[0].board.iter().any(|m| m.handle == *h))
            );
        }
    });
    f.play("EX1_259", None);
    assert_eq!(f.view().players[0].overload_pending, 2);
    restore(&f);
    both(&f, |_, _| {});
}

#[test]
fn v47_bloodlust_and_doomhammer_public_ready_attack_values_choose_legally() {
    let mut f = ready(&["CS2_046", "EX1_567", "CS2_045", "CS2_200"], &[]);
    f.play("CS2_200", None);
    f.cycle();
    f.play("EX1_567", None);
    restore(&f);
    both(&f, |_, _| {});
    f.cycle();
    both(&f, |_, _| {});
}

#[test]
fn v47_bloodlust_chooses_available_two_attacker_lethal() {
    let mut f = ready(&["CS2_046", "CS2_200", "CS2_200"], &[]);
    f.play("CS2_200", None);
    f.cycle();
    f.play("CS2_200", None);
    f.cycle();
    // Both unbuffed attacks leave 18 health; next turn Bloodlust permits exactly 18.
    let attacks: Vec<_> = f
        .view()
        .legal_actions
        .iter()
        .filter(|a| {
            matches!(
                a.action,
                Action::Attack {
                    defender: Target::Hero(TWO),
                    ..
                }
            )
        })
        .map(|a| a.action.clone())
        .collect();
    assert_eq!(attacks.len(), 2);
    for action in attacks {
        f.apply(action);
    }
    f.cycle();
    assert_eq!(f.view().players[1].health, 18);
    both(&f, |view, action| {
        assert_eq!(played(view, action).as_deref(), Some("CS2_046"))
    });
}

#[test]
fn v47_existing_windfury_does_not_receive_redundant_grant_choice() {
    let mut f = ready(&["CS2_039", "NEW1_010"], &[]);
    f.play("NEW1_010", None);
    let view = f.view();
    let def = f.catalog.card(&"CS2_039".into()).unwrap();
    assert_eq!(
        shaman::card_value(
            &view,
            &f.catalog,
            def,
            &def.effects[0],
            Some(f.target(ONE, "NEW1_010"))
        ),
        Some(0.)
    );
    both(&f, |view, action| {
        assert_ne!(played(view, action).as_deref(), Some("CS2_039"))
    });
}

#[test]
fn v47_overload_cost_is_marginal_and_existing_class_profiles_remain_enabled() {
    let f = ready(&["EX1_238"], &[]);
    let def = f.catalog.card(&"EX1_238".into()).unwrap();
    let view = f.view();
    assert!(shaman::action_value(&view, &f.catalog, def) < 0.);
    let mut capped = view.clone();
    capped.players[0].overload_pending = 10;
    assert_eq!(shaman::action_value(&capped, &f.catalog, def), 0.);
    assert!(warlock::enabled(&f.catalog) && priest::enabled(&f.catalog));
    for old in [
        game_content::classic_classes_v46().unwrap(),
        game_content::classic_classes_v45().unwrap(),
    ] {
        assert!(!shaman::enabled(&old));
        assert_eq!(shaman::pending_value(&old, &capped.players[0]), 0.);
    }
    let legacy = game_content::classic_classes_v46().unwrap();
    assert!(warlock::enabled(&legacy) && priest::enabled(&legacy));
}

#[test]
fn v47_ancestral_sampler_source_gate_does_not_relax_malformed_observations() {
    let mut f = ready_classes([Class::Warrior, Class::Hunter], &["CS2_200"], &[]);
    f.play("CS2_200", None);
    f.cycle();
    let view = f.view();
    assert_eq!(view.players[0].board.len(), 1);
    let mut rules = game_engine::deck_rules(&f.catalog, Class::Warrior).unwrap();
    rules.choices.retain(|choice| choice.card_id.0 == "CS2_200");
    assert_eq!(rules.choices.len(), 1);
    // This profile has a conservative generated-hand graph: Priest copy effects
    // admit every collectible as a candidate (engine/deck.rs). Class names alone
    // therefore do not prove that Ancestral Spirit is absent from the AI closure.
    let ancestral = |op: &EffectOp| matches!(op, EffectOp::AncestralSpirit);
    let old_copy_or_control = |op: &EffectOp| {
        matches!(
            op,
            EffectOp::SummonCopyEnemyDeckMinion { .. } | EffectOp::ControlChosenEnemyMinion { .. }
        )
    };
    assert!(priest_source_reachable(&view, &f.catalog, ancestral));
    assert!(priest_source_reachable(
        &view,
        &f.catalog,
        old_copy_or_control
    ));
    let ogre = f.catalog.card(&"CS2_200".into()).unwrap();
    assert!(ogre.deathrattle.is_empty() && ogre.end_of_turn.is_empty());
    let prior_baseline = view.players[0]
        .board
        .iter()
        .filter(|m| {
            rules
                .choices
                .iter()
                .any(|choice| choice.card_id == m.card_id)
        })
        .count();
    assert!(prior_baseline > 0);
    // The pre-Ancestral copy/control branch already explains these public slots.
    assert_eq!(
        generated_slack(&f.catalog, &rules, &view, 0),
        prior_baseline
    );

    // Keep the actual complete v47 catalog. The ordinary for_view generator
    // query defaults to true for CS2_038, so only the dedicated authority proves
    // Ancestral Spirit source reachability; the legacy copy graph is unchanged.
    let actual_ancestral_source =
        game_engine::ancestral_spirit_source_is_reachable(&f.catalog, &view).unwrap();
    assert!(
        !actual_ancestral_source,
        "real Warrior/Hunter sources do not include Ancestral Spirit"
    );
    let current = generated_slack(&f.catalog, &rules, &view, 0);
    assert_eq!(
        current, prior_baseline,
        "old copy/control baseline remains separate"
    );
    assert_eq!(
        current - prior_baseline,
        0,
        "no newly contributed public board slots"
    );
    let valid_hidden =
        hypothesis(&view, &f.catalog, 0).expect("unmarked actual-v47 control candidate");
    let control = Game::from_hypothesis(f.catalog.clone(), &view, valid_hidden)
        .expect("unmarked actual-v47 candidate remains legal");
    assert_eq!(control.observe(view.viewer), view);
    let mut impossible_marker = view.clone();
    impossible_marker.players[0].board[0].ancestral_spirits = 1;
    let bad_hidden = hypothesis(&impossible_marker, &f.catalog, 0).expect("marker probe candidate");
    assert!(matches!(
        Game::from_hypothesis(f.catalog.clone(), &impossible_marker, bad_hidden),
        Err(game_engine::RuleError::InvalidAction)
    ));
    let mut malformed = view.clone();
    malformed.players[0].hand_count += 1;
    assert!(hypothesis(&malformed, &f.catalog, 0).is_none());
    // Actual engine-state candidates in the legal ancestral fixture above remain reconstructible.
    restore(&f);
    both(&f, |_, _| {});

    let mut warriors = ready_classes([Class::Warrior; 2], &["CS2_200"], &[]);
    warriors.play("CS2_200", None);
    warriors.cycle();
    let warrior_view = warriors.view();
    assert!(
        !game_engine::ancestral_spirit_source_is_reachable(&warriors.catalog, &warrior_view)
            .unwrap()
    );
    assert!(priest_source_reachable(
        &warrior_view,
        &warriors.catalog,
        old_copy_or_control
    ));
    let mut warrior_rules = game_engine::deck_rules(&warriors.catalog, Class::Warrior).unwrap();
    warrior_rules
        .choices
        .retain(|choice| choice.card_id.0 == "CS2_200");
    let warrior_baseline = warrior_view.players[0]
        .board
        .iter()
        .filter(|m| {
            warrior_rules
                .choices
                .iter()
                .any(|choice| choice.card_id == m.card_id)
        })
        .count();
    assert!(warrior_baseline > 0);
    assert_eq!(
        generated_slack(&warriors.catalog, &warrior_rules, &warrior_view, 0),
        warrior_baseline
    );
    restore(&warriors);
    let mut warrior_bad_marker = warrior_view.clone();
    warrior_bad_marker.players[0].board[0].ancestral_spirits = 1;
    let warrior_hidden = hypothesis(&warrior_bad_marker, &warriors.catalog, 0)
        .expect("two-Warrior marker candidate");
    assert!(matches!(
        Game::from_hypothesis(
            warriors.catalog.clone(),
            &warrior_bad_marker,
            warrior_hidden
        ),
        Err(game_engine::RuleError::InvalidAction)
    ));
}

#[test]
fn v48_rogue_combo_lethal_from_public_prefix() {
    let mut f = ready_classes(
        [Class::Rogue, Class::Shaman],
        &["CS2_200", "CS2_075", "EX1_124"],
        &[],
    );
    f.play("CS2_200", None);
    for _ in 0..4 {
        f.cycle();
        f.face("CS2_200");
    }
    f.play("CS2_075", None);
    assert_eq!(f.view().players[1].health, 3);
    restore(&f);
    for searching in [false, true] {
        let mut branch = f.clone();
        let action = choose(&branch, searching);
        assert!(matches!(
            action,
            Action::PlayCard {
                target: Some(Target::Hero(TWO)),
                ..
            }
        ));
        branch.apply(action);
        assert_eq!(branch.game.outcome(), Some(Outcome::Winner(ONE)));
        let replayed = branch.replay.replay(branch.catalog.clone()).unwrap();
        for player in PlayerId::ALL {
            assert_eq!(replayed.observe(player), branch.game.observe(player));
        }
    }
}

#[test]
fn workshop_darkbomb_has_a_legal_lethal_prefix() {
    let mut f = ready_in_catalog(
        Arc::new(game_content::gvg_classes_v1().unwrap()),
        [Class::Warlock, Class::Druid],
        &["GVG_015", "CS2_201", "GVG_006", "GVG_082"],
        &[],
        false,
    );
    f.play("CS2_201", None);
    for _ in 0..3 {
        f.cycle();
        f.face("CS2_201");
    }
    assert_eq!(f.view().players[1].health, 3);
    f.play("GVG_006", None);
    assert_eq!(
        f.view()
            .hand
            .iter()
            .find(|c| c.card_id.0 == "GVG_082")
            .unwrap()
            .cost,
        0
    );
    restore(&f);
    for searching in [false, true] {
        let action = choose(&f, searching);
        assert_eq!(played(&f.view(), &action).as_deref(), Some("GVG_015"));
        assert!(matches!(
            action,
            Action::PlayCard {
                target: Some(Target::Hero(TWO)),
                ..
            }
        ));
        let mut finished = f.clone();
        finished.apply(action);
        assert_eq!(finished.game.outcome(), Some(Outcome::Winner(ONE)));
        let replayed = finished.replay.replay(finished.catalog.clone()).unwrap();
        assert_eq!(
            replayed.full_information_digest(),
            finished.game.full_information_digest()
        );
    }
}
