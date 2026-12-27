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
        eprintln!("WARLOCK_STATE {stage} seed={} turn={} active={:?} outcome={:?} hp_mana_deck_fatigue={players:?}", self.replay.config.seed, view.turn, view.active_player, self.game.outcome());
    }
    fn apply_as(&mut self, actor: PlayerId, action: Action) {
        let attempted = action.clone();
        self.replay.apply_and_record(&mut self.game, actor, action).unwrap_or_else(|error| {
            self.trace("prefix-rejected");
            panic!("WARLOCK_LEGAL_PREFIX {error:?} actor={actor:?} attempted={attempted:?} prefix={:?}", self.replay.steps)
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
    ready_classes([Class::Warlock; 2], own, enemy)
}
fn ready_classes(classes: [Class; 2], own: &[&str], enemy: &[&str]) -> Fixture {
    ready_classes_with_coin(classes, own, enemy, false)
}
fn ready_with_coin(own: &[&str], enemy: &[&str]) -> Fixture {
    ready_classes_with_coin([Class::Warlock; 2], own, enemy, true)
}
fn ready_classes_with_coin(
    classes: [Class; 2],
    own: &[&str],
    enemy: &[&str],
    require_coin: bool,
) -> Fixture {
    let catalog = Arc::new(
        game_content::classic_classes_v46()
            .expect("integrate v46 content before warlock decision tests"),
    );
    assert_eq!(catalog.identity().ruleset_id, "classic-slice-rules-v108");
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
    if let Action::PlayCard { card, .. } = action {
        view.hand
            .iter()
            .find(|c| c.handle == *card)
            .map(|c| c.card_id.0.clone())
    } else {
        None
    }
}
fn choose(f: &Fixture, searching: bool) -> Action {
    let view = f.view();
    let cancelled = AtomicBool::new(false);
    let budget = SearchBudget {
        max_candidates: 1024,
        cancelled: &cancelled,
    };
    let mut search = SearchAgent::new(SearchConfig {
        depth: 3,
        beam: 6,
        samples: 2,
    });
    let id = if searching {
        search.choose(&view, &f.catalog, &budget)
    } else {
        HeuristicAgent.choose(&view, &f.catalog, &budget)
    };
    if searching {
        eprintln!(
            "WARLOCK_CHOOSE {:?} report={:?}",
            std::thread::current().name(),
            search.last_report()
        );
        assert!(
            !search.last_report().used_fallback,
            "report={:?} config={:?} prefix={:?}",
            search.last_report(),
            f.replay.config,
            f.replay.steps
        );
        assert!(
            search.last_report().samples > 0
                && search.last_report().nodes > 0
                && search.last_report().nodes <= 1024
        );
    }
    let action = view
        .legal_actions
        .iter()
        .find(|a| Some(a.action_id) == id)
        .expect("choose must return listed action")
        .action
        .clone();
    f.trace("choose");
    eprintln!("WARLOCK_DECISION searching={searching} action={action:?} played={:?} score={} hand_costs={:?}", played(&view, &action), score(&view, &f.catalog, &action), view.hand.iter().map(|c| (&c.card_id, c.cost)).collect::<Vec<_>>());
    action
}
fn both_branches(f: &Fixture, check: impl Fn(&mut Fixture, bool)) {
    for searching in [false, true] {
        let mut branch = f.clone();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            check(&mut branch, searching);
            let restored = branch.replay.replay(branch.catalog.clone()).unwrap();
            assert_eq!(
                restored.full_information_digest(),
                branch.game.full_information_digest()
            );
            for p in PlayerId::ALL {
                assert_eq!(restored.observe(p), branch.game.observe(p));
            }
        }));
        if let Err(error) = result {
            eprintln!(
                "WARLOCK_CHOOSE_FAILURE searching={searching} config={:?} prefix={:?}",
                branch.replay.config, branch.replay.steps
            );
            std::panic::resume_unwind(error);
        }
    }
}
fn both(f: &Fixture, before: impl Fn(&PlayerObservation, &Action), after: impl Fn(&Game)) {
    both_branches(f, |branch, searching| {
        let action = choose(branch, searching);
        before(&branch.view(), &action);
        branch.apply(action);
        after(&branch.game);
    });
}
fn require_play(view: &PlayerObservation, action: &Action, id: &str) {
    assert_eq!(played(view, action).as_deref(), Some(id), "{action:?}");
}
fn not_self_defeat(game: &Game) {
    assert_ne!(game.outcome(), Some(Outcome::Winner(TWO)));
}

#[test]
fn warlock_choose_flame_imp_at_one_mana_is_real_and_applied() {
    let mut f = ready(&["EX1_319", "CS2_186"], &[]);
    f.play("CS2_186", None);
    f.power();
    assert_eq!(f.view().players[0].mana, 1);
    both(
        &f,
        |v, a| require_play(v, a, "EX1_319"),
        |g| {
            assert_eq!(g.observe(ONE).players[0].health, 25);
        },
    );
}
#[test]
fn warlock_choose_avoids_lethal_flame_imp_and_pit_lord() {
    let mut f = ready(&["EX1_319", "EX1_313"], &["CS2_200"]);
    f.pass();
    f.play("CS2_200", None);
    f.pass();
    for _ in 0..4 {
        f.pass();
        f.face("CS2_200");
        f.pass();
    }
    f.play("EX1_319", None);
    assert_eq!(f.view().players[0].health, 3);
    both(
        &f,
        |v, a| {
            assert!(!matches!(
                played(v, a).as_deref(),
                Some("EX1_319" | "EX1_313")
            ));
        },
        not_self_defeat,
    );
}
#[test]
fn warlock_choose_full_hand_and_empty_deck_do_not_waste_life_tap() {
    let mut f = ready(&[], &[]);
    assert_eq!(f.view().players[0].hand_count, 10);
    both(
        &f,
        |_, a| assert!(!matches!(a, Action::UseHeroPower { .. })),
        not_self_defeat,
    );
    for _ in 0..50 {
        if f.view().players[0].deck_count == 0 {
            break;
        }
        f.cycle();
    }
    assert_eq!(f.view().players[0].deck_count, 0);
    both(
        &f,
        |_, a| assert!(!matches!(a, Action::UseHeroPower { .. })),
        not_self_defeat,
    );
}
#[test]
fn warlock_choose_succubus_accounts_for_paid_card_and_one_discard() {
    let mut f = ready(&["EX1_306", "CS2_182", "CS2_119"], &[]);
    f.play("CS2_182", None);
    f.play("CS2_119", None);
    let count = f.view().players[0].hand_count;
    both(
        &f,
        |v, a| require_play(v, a, "EX1_306"),
        |g| {
            assert_eq!(g.observe(ONE).players[0].hand_count, count - 2);
        },
    );
}
#[test]
fn warlock_choose_soulfire_lethal_is_worth_discarding_resources() {
    let mut f = ready(&["EX1_308", "CS2_200", "CS2_120"], &[]);
    f.play("CS2_200", None);
    f.play("CS2_120", None);
    f.cycle();
    for i in 0..4 {
        f.face("CS2_200");
        if i == 3 {
            f.face("CS2_120");
        } else {
            f.cycle();
        }
    }
    assert_eq!(f.view().players[1].health, 4);
    both(
        &f,
        |v, a| {
            require_play(v, a, "EX1_308");
            assert!(matches!(
                a,
                Action::PlayCard {
                    target: Some(Target::Hero(TWO)),
                    ..
                }
            ));
        },
        |g| assert_eq!(g.outcome(), Some(Outcome::Winner(ONE))),
    );
}
#[test]
fn warlock_choose_doomguard_charge_lethal_accepts_discard_cost() {
    let mut f = ready(&["EX1_310", "CS2_186", "CS2_120"], &[]);
    f.play("CS2_186", None);
    f.play("CS2_120", None);
    f.cycle();
    for i in 0..3 {
        f.face("CS2_186");
        if i > 0 {
            f.face("CS2_120");
        }
        if i < 2 {
            f.cycle();
        }
    }
    assert_eq!(f.view().players[1].health, 5);
    both(
        &f,
        |v, a| require_play(v, a, "EX1_310"),
        |g| {
            assert!(g.observe(ONE).players[0]
                .board
                .iter()
                .any(|m| m.card_id.0 == "EX1_310" && m.can_attack));
        },
    );
}
#[test]
fn warlock_choose_drain_life_fixed_heal_even_when_shield_absorbs_damage() {
    let mut f = ready(&["CS2_061", "CS2_186"], &["EX1_067"]);
    f.power();
    f.pass();
    f.play("EX1_067", None);
    f.pass();
    f.play("CS2_186", None);
    let shield = f.target(TWO, "EX1_067");
    both(
        &f,
        |v, a| {
            require_play(v, a, "CS2_061");
            assert!(matches!(a, Action::PlayCard { target: Some(t), .. } if *t == shield));
        },
        |g| {
            assert_eq!(g.observe(ONE).players[0].health, 30);
            assert!(!g.observe(ONE).players[1].board[0].divine_shield);
            assert_eq!(g.observe(ONE).players[1].board[0].health, 2);
        },
    );
}
#[test]
fn warlock_choose_auchenai_fixed_heal_is_not_a_self_rescue() {
    let mut f = ready_classes(
        [Class::Warlock, Class::Priest],
        &["CS2_061", "EX1_564"],
        &["EX1_591", "CS2_200"],
    );
    f.pass();
    f.play("EX1_591", None);
    f.play("CS2_200", None);
    f.pass();
    for _ in 0..4 {
        f.pass();
        f.face("CS2_200");
        f.pass();
    }
    f.play("EX1_564", Some(f.target(TWO, "EX1_591")));
    f.power();
    f.cycle();
    f.power();
    assert_eq!(f.view().players[0].health, 2);
    both(
        &f,
        |v, a| assert_ne!(played(v, a).as_deref(), Some("CS2_061")),
        not_self_defeat,
    );
}
#[test]
fn warlock_choose_pact_never_destroys_own_jaraxxus() {
    let mut f = ready(&["NEW1_003", "EX1_323"], &[]);
    f.play("EX1_323", None);
    assert_eq!(f.view().players[0].hero_max_health, Some(15));
    both(
        &f,
        |_, a| {
            assert!(!matches!(
                a,
                Action::PlayCard {
                    target: Some(Target::Hero(ONE)),
                    ..
                }
            ))
        },
        not_self_defeat,
    );
}
#[test]
fn warlock_choose_pact_destroys_enemy_jaraxxus_for_real_victory() {
    let mut f = ready(&["NEW1_003"], &["EX1_323"]);
    f.pass();
    f.play("EX1_323", None);
    f.pass();
    both(
        &f,
        |v, a| {
            require_play(v, a, "NEW1_003");
            assert!(matches!(
                a,
                Action::PlayCard {
                    target: Some(Target::Hero(TWO)),
                    ..
                }
            ));
        },
        |g| assert_eq!(g.outcome(), Some(Outcome::Winner(ONE))),
    );
}
#[test]
fn warlock_choose_coil_kill_draw_not_shield_pop() {
    let mut f = ready(&["EX1_302", "CS2_186"], &["CS2_168", "EX1_067"]);
    f.pass();
    f.play("CS2_168", None);
    f.play("EX1_067", None);
    f.pass();
    f.play("CS2_186", None);
    f.power();
    let target = f.target(TWO, "CS2_168");
    let deck = f.view().players[0].deck_count;
    both(
        &f,
        |v, a| {
            require_play(v, a, "EX1_302");
            assert!(matches!(a, Action::PlayCard { target: Some(t), .. } if *t == target));
        },
        |g| {
            assert_eq!(g.observe(ONE).players[0].deck_count, deck - 1);
            assert_eq!(g.observe(ONE).players[1].board.len(), 1);
            assert!(g.observe(ONE).players[1].board[0].divine_shield);
        },
    );
}
#[test]
fn warlock_choose_demonfire_enemy_branch_kills_nonfriendly_minion() {
    let mut f = ready_with_coin(&["EX1_596", "CS2_182", "CS2_125"], &["CS2_168"]);
    f.pass();
    f.play("CS2_168", None);
    f.pass();
    f.play("CS2_182", None);
    f.power();
    let mana = f.view().players[0].mana;
    f.play("GAME_005", None);
    assert_eq!(f.view().players[0].mana, mana + 1);
    f.play("CS2_125", None);
    assert_eq!(f.view().players[0].mana, 2);
    assert!(!f
        .view()
        .legal_actions
        .iter()
        .any(|a| matches!(a.action, Action::UseHeroPower { .. })));
    let target = f.target(TWO, "CS2_168");
    both(
        &f,
        |v, a| {
            require_play(v, a, "EX1_596");
            assert!(matches!(a, Action::PlayCard { target: Some(t), .. } if *t == target));
        },
        |g| assert!(g.observe(ONE).players[1].board.is_empty()),
    );
}
#[test]
fn warlock_choose_demonfire_friendly_demon_can_enable_lethal() {
    let mut f = ready(&["EX1_596", "EX1_319", "CS2_065"], &[]);
    f.play("EX1_319", None);
    f.play("CS2_065", None);
    f.cycle();
    for i in 0..7 {
        f.face("EX1_319");
        if i < 4 {
            f.face("CS2_065");
        }
        f.cycle();
    }
    // Spend the other ready attack legally: unbuffed Flame Imp alone cannot finish four health.
    f.face("CS2_065");
    let target = f.target(ONE, "EX1_319");
    let view = f.view();
    assert_eq!(view.players[1].health, 4);
    assert!(view.players[0]
        .board
        .iter()
        .any(|m| m.card_id.0 == "EX1_319" && m.can_attack && m.attack == 3));
    assert!(
        !view.players[0]
            .board
            .iter()
            .find(|m| m.card_id.0 == "CS2_065")
            .unwrap()
            .can_attack
    );
    both(
        &f,
        |v, a| {
            require_play(v, a, "EX1_596");
            assert!(matches!(a, Action::PlayCard { target: Some(t), .. } if *t == target));
        },
        |g| {
            let view = g.observe(ONE);
            let imp = view.players[0]
                .board
                .iter()
                .find(|m| m.card_id.0 == "EX1_319")
                .unwrap();
            assert!(imp.can_attack);
            assert_eq!((imp.attack, imp.health), (5, 4));
            assert_eq!(view.players[1].health, 4);
            not_self_defeat(g);
        },
    );
}
#[test]
fn warlock_choose_portal_at_four_mana_and_giant_public_zero_cost() {
    let mut f = ready_with_coin(
        &["EX1_315", "EX1_028", "EX1_620", "CS2_186", "CS2_186"],
        &["CS2_182"],
    );
    // Coin is spent productively; the power has already drawn a card before the four-mana choice.
    f.play("EX1_028", None);
    f.power();
    assert_eq!(f.view().players[0].mana, 3);
    f.play("GAME_005", None);
    assert_eq!(f.view().players[0].mana, 4);
    assert_eq!(f.view().players[0].health, 28);
    assert!(!f
        .view()
        .legal_actions
        .iter()
        .any(|a| matches!(a.action, Action::UseHeroPower { .. })));
    both(
        &f,
        |v, a| require_play(v, a, "EX1_315"),
        |g| {
            assert!(g.observe(ONE).players[0]
                .board
                .iter()
                .any(|m| m.card_id.0 == "EX1_315"))
        },
    );
    f.play("EX1_315", None);
    f.pass();
    f.play("CS2_182", None);
    f.pass();
    for _ in 0..4 {
        f.pass();
        f.face("CS2_182");
        f.pass();
    }
    assert_eq!(f.view().players[0].health, 12);
    assert_eq!(
        f.view()
            .hand
            .iter()
            .find(|c| c.card_id.0 == "EX1_620")
            .unwrap()
            .cost,
        0
    );
    // Portal makes the two seven-cost bodies cost five; exhaust mana and the ready Tiger legally.
    f.play("CS2_186", None);
    f.play("CS2_186", None);
    f.face("EX1_028");
    let count = f.view().players[0].board.len();
    assert_eq!(f.view().players[0].mana, 0);
    assert!(f.view().players[0].board.iter().all(|m| !m.can_attack));
    both(
        &f,
        |v, a| require_play(v, a, "EX1_620"),
        |g| {
            let view = g.observe(ONE);
            assert_eq!(view.players[0].mana, 0);
            assert_eq!(view.players[0].health, 12);
            assert_eq!(view.players[0].board.len(), count + 1);
            assert_eq!(
                view.players[0]
                    .board
                    .iter()
                    .filter(|m| m.card_id.0 == "EX1_620" && m.attack == 8 && m.health == 8)
                    .count(),
                1
            );
            not_self_defeat(g);
        },
    );
}
#[test]
fn warlock_choose_corruption_attaches_original_caster() {
    let mut f = ready(&["CS2_063", "CS2_186"], &["CS2_200"]);
    f.pass();
    f.play("CS2_200", None);
    f.pass();
    f.play("CS2_186", None);
    f.power();
    both(
        &f,
        |v, a| require_play(v, a, "CS2_063"),
        |g| {
            assert!(g.observe(ONE).players[1].board[0]
                .corruption_casters
                .contains(&ONE))
        },
    );
}
#[test]
fn warlock_choose_power_overwhelming_readies_lethal_not_permanent_health() {
    let mut f = ready(&["EX1_316", "CS2_120"], &[]);
    f.play("CS2_120", None);
    f.pass();
    for i in 0..7 {
        if i < 5 {
            f.power();
        }
        f.pass();
        f.face("CS2_120");
        f.pass();
    }
    f.pass();
    assert_eq!(f.view().players[1].health, 6);
    both(
        &f,
        |v, a| require_play(v, a, "EX1_316"),
        |g| {
            assert!(g.observe(ONE).players[0]
                .board
                .iter()
                .any(|m| m.card_id.0 == "CS2_120" && m.expires_this_turn && m.attack == 6))
        },
    );
}
#[test]
fn warlock_choose_void_terror_consumes_expiring_buff_with_current_health_snapshot() {
    let mut f = ready(&["EX1_304", "EX1_316", "CS2_120", "CS2_182"], &["CS2_120"]);
    f.play("CS2_120", None);
    f.play("CS2_182", None);
    f.pass();
    f.play("CS2_120", None);
    f.pass();
    f.pass();
    f.apply(Action::Attack {
        attacker: f.target(TWO, "CS2_120"),
        defender: f.target(ONE, "CS2_182"),
    });
    f.pass();
    f.face("CS2_120");
    f.face("CS2_182");
    f.play("EX1_316", Some(f.target(ONE, "CS2_120")));
    both(
        &f,
        |v, a| require_play(v, a, "EX1_304"),
        |g| {
            let view = g.observe(ONE);
            let terror = view.players[0]
                .board
                .iter()
                .find(|m| m.card_id.0 == "EX1_304")
                .unwrap();
            assert!(!view.players[0]
                .board
                .iter()
                .any(|m| m.card_id.0 == "CS2_120"));
            assert!(!terror.expires_this_turn);
            assert!(
                matches!(terror.max_health, 10 | 13),
                "must use remaining 3 health, not Yeti's maximum 5: {terror:?}"
            );
        },
    );
}
#[test]
fn warlock_choose_shadowflame_snapshots_sacrificed_spell_damage() {
    let mut f = ready(&["EX1_303", "EX1_012", "CS2_200"], &["CS2_168", "CS2_213"]);
    f.play("EX1_012", None);
    f.pass();
    f.play("CS2_168", None);
    f.play("CS2_213", None);
    f.pass();
    // Make clearing urgent through real attacks, not private health mutation.
    for _ in 0..3 {
        f.pass();
        f.face("CS2_168");
        f.face("CS2_213");
        f.pass();
    }
    f.power();
    f.cycle();
    f.play("CS2_200", None);
    f.face("EX1_012");
    assert_eq!(f.view().players[0].health, 7);
    assert_eq!(
        f.view().players[1]
            .board
            .iter()
            .map(|m| m.attack)
            .sum::<u32>(),
        7
    );
    let target = f.target(ONE, "EX1_012");
    let deck = f.view().players[0].deck_count;
    both(
        &f,
        |v, a| {
            require_play(v, a, "EX1_303");
            assert!(matches!(a, Action::PlayCard { target: Some(t), .. } if *t == target));
        },
        |g| {
            let view = g.observe(ONE);
            assert!(view.players[1].board.is_empty());
            assert_eq!(view.players[0].health, 7);
            assert_eq!(view.players[0].board.len(), 1);
            assert_eq!(view.players[0].board[0].card_id.0, "CS2_200");
            assert_eq!(view.players[0].deck_count, deck - 1);
        },
    );
}
#[test]
fn warlock_choose_nether_clears_losing_group_without_touching_heroes() {
    let mut f = ready(&["EX1_312"], &["CS2_200", "CS2_186", "CS2_161"]);
    for id in ["CS2_200", "CS2_186", "CS2_161"] {
        f.pass();
        f.play(id, None);
        f.pass();
    }
    both(
        &f,
        |v, a| require_play(v, a, "EX1_312"),
        |g| {
            assert!(g.observe(ONE).players.iter().all(|p| p.board.is_empty()));
            assert!(g.outcome().is_none());
        },
    );
}
#[test]
fn warlock_choose_hellfire_finishes_enemy_and_avoids_own_terminal() {
    let mut f = ready(&["CS2_062"], &["EX1_313", "EX1_319", "EX1_319"]);
    f.pass();
    f.play("EX1_313", None);
    f.play("EX1_319", None);
    f.play("EX1_319", None);
    // Eight taps leave three health and one deck card; a ninth would already win by fatigue.
    for i in 0..8 {
        f.power();
        f.pass();
        if i < 7 {
            f.pass();
        }
    }
    assert_eq!(f.view().players[1].health, 3);
    assert_eq!(f.view().players[1].deck_count, 1);
    assert_eq!(f.view().players[1].fatigue, 0);
    assert!(f.game.outcome().is_none());
    both(
        &f,
        |v, a| require_play(v, a, "CS2_062"),
        |g| assert_eq!(g.outcome(), Some(Outcome::Winner(ONE))),
    );
    let mut own = ready(&["CS2_062", "EX1_323"], &["CS2_200"]);
    own.play("EX1_323", None);
    own.pass();
    own.play("CS2_200", None);
    own.pass();
    for _ in 0..2 {
        own.pass();
        own.face("CS2_200");
        own.pass();
    }
    assert_eq!(own.view().players[0].health, 3);
    both(
        &own,
        |v, a| assert_ne!(played(v, a).as_deref(), Some("CS2_062")),
        not_self_defeat,
    );
}
#[test]
fn warlock_choose_sense_demons_adds_resources_without_fatigue_guess() {
    let mut f = ready(&["EX1_317", "CS2_186"], &[]);
    f.play("CS2_186", None);
    let count = f.view().players[0].hand_count;
    both(
        &f,
        |v, a| require_play(v, a, "EX1_317"),
        |g| assert_eq!(g.observe(ONE).players[0].hand_count, (count + 1).min(10)),
    );
}
#[test]
fn warlock_choose_bane_kill_summons_only_archived_six_without_battlecry() {
    let mut f = ready(&["EX1_320", "CS2_187"], &["CS2_213"]);
    f.pass();
    f.play("CS2_213", None);
    f.pass();
    f.play("CS2_187", None);
    let original = f.view().players[0].board.clone();
    let target = f.target(TWO, "CS2_213");
    both(
        &f,
        |v, a| {
            require_play(v, a, "EX1_320");
            assert!(matches!(a, Action::PlayCard { target: Some(t), .. } if *t == target));
        },
        |g| {
            let view = g.observe(ONE);
            assert!(view.players[1].board.is_empty());
            assert_eq!(view.players[0].board.len(), original.len() + 1);
            for old in &original {
                assert!(
                    view.players[0].board.contains(old),
                    "original minion must be unchanged"
                );
            }
            let summoned: Vec<_> = view.players[0]
                .board
                .iter()
                .filter(|m| !original.iter().any(|old| old.handle == m.handle))
                .collect();
            assert_eq!(summoned.len(), 1);
            assert!(
                ["EX1_306", "CS2_065", "EX1_319", "EX1_301", "CS2_059", "CS2_064"]
                    .contains(&summoned[0].card_id.0.as_str())
            );
            assert_eq!(view.players[0].health, 30);
            assert_eq!(view.players[0].max_mana, 10);
        },
    );
}
#[test]
fn warlock_choose_siphon_soul_and_felguard_are_real_legal_resource_actions() {
    let mut siphon = ready(&["EX1_309"], &["CS2_201"]);
    siphon.power();
    siphon.pass();
    siphon.play("CS2_201", None);
    siphon.pass();
    both(
        &siphon,
        |v, a| require_play(v, a, "EX1_309"),
        |g| {
            assert!(g.observe(ONE).players[1].board.is_empty());
            assert_eq!(g.observe(ONE).players[0].health, 30);
        },
    );
    let mut felguard = ready(&["EX1_301", "CS2_186"], &[]);
    felguard.play("CS2_186", None);
    both(
        &felguard,
        |v, a| require_play(v, a, "EX1_301"),
        |g| assert_eq!(g.observe(ONE).players[0].max_mana, 9),
    );
}
#[test]
fn warlock_inferno_values_actual_six_six_not_full_hand_life_tap() {
    let mut f = ready(&["EX1_323"], &[]);
    let power = Action::UseHeroPower { target: None };
    let before = f.view();
    assert_eq!(before.players[0].hand_count, 10);
    assert_eq!(
        before.players[0]
            .hero_power_card_id
            .as_ref()
            .map(|id| id.0.as_str()),
        Some("CS2_056")
    );
    assert!(before.legal_actions.iter().any(|a| a.action == power));
    assert!(score(&before, &f.catalog, &power) < 0.);
    f.play("EX1_323", None);
    f.cycle();
    let view = f.view();
    let own = &view.players[0];
    assert_eq!(own.class, Class::Warlock);
    assert_eq!(own.hero_max_health, Some(15));
    assert_eq!(own.hand_count, 10);
    assert!(own.board.is_empty());
    assert!(view.legal_actions.iter().any(|a| a.action == power));
    let def = f
        .catalog
        .card(own.hero_power_card_id.as_ref().unwrap())
        .unwrap();
    assert_eq!(def.id.0, "EX1_tk33");
    assert!(
        matches!(def.effects.as_slice(), [EffectOp::SummonToken { card, count: 1 }] if card.0 == "EX1_tk34")
    );
    let token = f.catalog.card(&CardId::from("EX1_tk34")).unwrap();
    assert_eq!((token.attack, token.health), (6, 6));
    let value = score(&view, &f.catalog, &power);
    assert!(
        (value - 14.7).abs() < 1e-9,
        "6*1.5 + 6 - 0.3, without a Life Tap penalty: {value}"
    );
    let restored = f.replay.replay(f.catalog.clone()).unwrap();
    assert_eq!(
        restored.full_information_digest(),
        f.game.full_information_digest()
    );
    for p in PlayerId::ALL {
        assert_eq!(restored.observe(p), f.game.observe(p));
    }
}
#[test]
fn warlock_choose_jaraxxus_replaces_then_inferno_and_public_max_fifteen() {
    let mut f = ready(
        &["EX1_323", "EX1_620", "CS2_200", "CS2_065", "EX1_319"],
        &["CS2_200"],
    );
    f.pass();
    f.play("CS2_200", None);
    f.pass();
    for _ in 0..4 {
        f.pass();
        f.face("CS2_200");
        f.pass();
    }
    both_branches(&f, |branch, searching| {
        let mut action = choose(branch, searching);
        // At six health a zero-cost 8/8 before healing is useful, but never enough by itself.
        for _ in 0..2 {
            if played(&branch.view(), &action).as_deref() != Some("EX1_620") {
                break;
            }
            let before = branch.view();
            let Action::PlayCard { card, .. } = &action else {
                unreachable!()
            };
            assert_eq!(
                before.hand.iter().find(|c| c.handle == *card).unwrap().cost,
                0
            );
            branch.apply(action);
            let after = branch.view();
            assert_eq!(after.players[0].mana, before.players[0].mana);
            assert_eq!(
                after.players[0].board.len(),
                before.players[0].board.len() + 1
            );
            assert_eq!(
                after.players[0]
                    .board
                    .iter()
                    .filter(|m| m.card_id.0 == "EX1_620" && m.attack == 8 && m.health == 8)
                    .count(),
                before.players[0].board.len() + 1
            );
            assert_eq!(
                after.players[0].hand_count + 1,
                before.players[0].hand_count
            );
            assert_eq!(after.players[0].health, 6);
            action = choose(branch, searching);
        }
        require_play(&branch.view(), &action, "EX1_323");
        branch.apply(action);
        let view = branch.view();
        assert_eq!(view.players[0].health, 15);
        assert_eq!(view.players[0].hero_max_health, Some(15));
        assert_eq!(view.players[0].hero_race, Some(Race::Demon));
    });
    f.play("EX1_323", None);
    f.cycle();
    assert_eq!(
        f.view()
            .hand
            .iter()
            .find(|c| c.card_id.0 == "EX1_620")
            .unwrap()
            .cost,
        20
    );
    f.play("CS2_200", None);
    f.play("CS2_065", None);
    f.play("EX1_319", None);
    assert_eq!(f.view().players[0].mana, 2);
    let own = f.view().players[0].clone();
    let enemy_health = f.view().players[1].health;
    assert!(own.board.iter().all(|m| !m.can_attack));
    assert_eq!(own.weapon.as_ref().unwrap().attack, 3);
    assert!(f.view().legal_actions.iter().any(|a| matches!(
        a.action,
        Action::Attack {
            attacker: Target::Hero(ONE),
            defender: Target::Hero(TWO)
        }
    )));
    both_branches(&f, |branch, searching| {
        let mut action = choose(branch, searching);
        let attacked_first = matches!(
            action,
            Action::Attack {
                attacker: Target::Hero(ONE),
                defender: Target::Hero(TWO)
            }
        );
        if attacked_first {
            // Blood Fury face damage is a reasonable ordering alternative, not a wildcard.
            branch.apply(action);
            assert_eq!(branch.view().players[1].health, enemy_health - 3);
            action = choose(branch, searching);
        }
        assert!(
            matches!(action, Action::UseHeroPower { target: None }),
            "{action:?}"
        );
        branch.apply(action);
        let v = branch.view();
        assert_eq!(
            v.players[0]
                .hero_power_card_id
                .as_ref()
                .map(|id| id.0.as_str()),
            Some("EX1_tk33")
        );
        assert_eq!(v.players[0].hero_max_health, Some(15));
        assert_eq!(v.players[0].health, own.health);
        assert_eq!(v.players[0].hand_count, own.hand_count);
        assert_eq!(v.players[0].deck_count, own.deck_count);
        assert_eq!(v.players[0].mana, 0);
        assert_eq!(v.players[0].board.len(), own.board.len() + 1);
        assert_eq!(
            v.players[1].health,
            enemy_health - if attacked_first { 3 } else { 0 }
        );
        assert_eq!(
            v.players[0]
                .board
                .iter()
                .filter(|m| m.card_id.0 == "EX1_tk34" && m.attack == 6 && m.health == 6)
                .count(),
            1
        );
        not_self_defeat(&branch.game);
    });
}
#[test]
fn warlock_public_hypothesis_preserves_priest_sources_and_rejects_hero_hand() {
    let f = ready_classes([Class::Priest, Class::Warlock], &["EX1_339"], &[]);
    assert!(priest::enabled(&f.catalog));
    assert!(priest_source_reachable(
        &f.view(),
        &f.catalog,
        |op| matches!(op, EffectOp::CopyEnemyDeckCards { .. })
    ));
    for sample in 0..3 {
        let view = f.view();
        let hidden = hypothesis(&view, &f.catalog, sample).unwrap();
        assert!(hidden
            .opponent_hand
            .iter()
            .chain(hidden.decks.iter().flatten())
            .all(|id| f
                .catalog
                .card(id)
                .is_none_or(|c| !matches!(c.kind, CardKind::Hero | CardKind::HeroPower))));
        let copy = Game::from_hypothesis(f.catalog.clone(), &view, hidden).unwrap();
        assert_eq!(copy.observe(view.viewer), view);
    }
    let mut forged = f.view();
    forged.hand[0].card_id = "EX1_323h".into();
    assert!(hypothesis(&forged, &f.catalog, 0).is_none());
    both(
        &f,
        |_, a| assert!(!matches!(a, Action::Concede)),
        not_self_defeat,
    );
}
