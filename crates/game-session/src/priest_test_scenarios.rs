//! Shared test-only legal-action fixtures. No engine state injection or real user IO.
use game_engine::{FullReplay, Game, GameConfig, ReplayStep};
use game_model::*;
use std::sync::Arc;

pub const CASES: [&str; 12] = [
    "mulligan",
    "copy_cross_class",
    "copy_third",
    "madness_return",
    "madness_silence",
    "permanent_control",
    "velen_auchenai",
    "spirit_inner_silence",
    "northshire_chain",
    "shadowform_upgrade",
    "mindgames_fallback",
    "mindgames_random",
];

pub struct Checkpoint {
    pub name: String,
    pub replay: FullReplay,
    pub witness: [Vec<PlayerEvent>; 2],
}
pub struct Rig {
    pub content: Arc<ContentCatalog>,
    pub game: Game,
    pub replay: FullReplay,
    pub checkpoints: Vec<Checkpoint>,
}
impl Rig {
    pub fn mark(&mut self, name: &str, witness: [Vec<PlayerEvent>; 2]) {
        self.checkpoints.push(Checkpoint {
            name: name.into(),
            replay: self.replay.clone(),
            witness,
        });
    }
    pub fn step(&mut self, actor: PlayerId, action: Action, name: &str) -> [Vec<PlayerEvent>; 2] {
        assert!(
            self.game
                .legal_actions(actor)
                .iter()
                .any(|a| a.action == action),
            "{name}: action must be legal"
        );
        self.mark(&format!("{name}-before"), [vec![], vec![]]);
        let request = ActionRequest {
            expected_revision: self.game.revision(),
            action,
        };
        let transitions = self.game.apply_for_both(actor, request.clone()).unwrap();
        self.replay.steps.push(ReplayStep {
            actor,
            request,
            digest: self.game.full_information_digest(),
        });
        let events = transitions.map(|t| t.events);
        self.mark(&format!("{name}-after"), events.clone());
        events
    }
    pub fn end(&mut self) {
        self.step(self.game.active_player(), Action::EndTurn, "advance");
    }
    pub fn turn(&mut self, actor: PlayerId) {
        if self.game.active_player() != actor {
            self.end();
        }
    }
    pub fn refresh(&mut self, actor: PlayerId) {
        self.turn(actor);
        self.end();
        self.end();
    }
    pub fn target(&self, actor: PlayerId, owner: PlayerId, id: &str) -> Target {
        Target::Minion(
            self.game.observe(actor).players[owner.index()]
                .board
                .iter()
                .find(|m| m.card_id.0 == id)
                .expect(id)
                .handle,
        )
    }
    pub fn play(
        &mut self,
        actor: PlayerId,
        id: &str,
        target: Option<Target>,
    ) -> [Vec<PlayerEvent>; 2] {
        self.turn(actor);
        let v = self.game.observe(actor);
        let action = v
            .legal_actions
            .iter()
            .find_map(|a| match &a.action {
                Action::PlayCard {
                    card, target: t, ..
                } if *t == target
                    && v.hand
                        .iter()
                        .any(|c| c.handle == *card && c.card_id.0 == id) =>
                {
                    Some(a.action.clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing legal {id}, seed {}", self.replay.config.seed));
        self.step(actor, action, id)
    }
}

fn deck(
    content: &ContentCatalog,
    class: Class,
    required: &[&str],
    spells_only: bool,
) -> Vec<CardId> {
    let mut result: Vec<CardId> = Vec::new();
    for id in required {
        if !result.iter().any(|c| c.0 == *id) {
            let def = content.card(&CardId::from(*id)).expect(id);
            result.push((*id).into());
            if def.rarity != Some(Rarity::Legendary) {
                result.push((*id).into());
            }
        }
    }
    for c in content.cards().values().filter(|c| {
        c.collectible
            && c.rarity != Some(Rarity::Legendary)
            && if spells_only {
                c.class == class && c.kind == CardKind::Spell
            } else {
                c.class == Class::Neutral
                    && c.kind == CardKind::Minion
                    && c.effects.is_empty()
                    && c.deathrattle.is_empty()
                    && c.start_of_turn.is_empty()
                    && c.end_of_turn.is_empty()
            }
    }) {
        if result.contains(&c.id) {
            continue;
        }
        for _ in 0..2 {
            if result.len() < 30 {
                result.push(c.id.clone());
            }
        }
    }
    assert_eq!(result.len(), 30);
    result
}

fn prepared(name: &str, one: &[&str], two: &[&str], mage_spells: bool) -> Rig {
    let content = Arc::new(game_content::classic_classes_v45().unwrap());
    let classes = [
        Class::Priest,
        if mage_spells {
            Class::Mage
        } else {
            Class::Priest
        },
    ];
    let decks = [
        deck(&content, classes[0], one, false),
        deck(&content, classes[1], two, mage_spells),
    ];
    for seed in 0..512 {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let game = Game::new(content.clone(), config.clone()).unwrap();
        let replay = FullReplay::new(&game, config).unwrap();
        let mut rig = Rig {
            content: content.clone(),
            game,
            replay,
            checkpoints: vec![],
        };
        for p in PlayerId::ALL {
            let cards = if name == "mulligan" {
                vec![rig.game.observe(p).hand[0].handle]
            } else {
                vec![]
            };
            rig.step(p, Action::Mulligan { cards }, "mulligan");
        }
        if name == "mulligan" {
            return rig;
        }
        for _ in 0..22 {
            let v = rig.game.observe(rig.game.active_player());
            if v.players.iter().all(|p| p.max_mana == 10) {
                break;
            }
            rig.end();
        }
        let ready = PlayerId::ALL.into_iter().zip([one, two]).all(|(p, ids)| {
            let hand = rig.game.observe(p).hand;
            ids.iter().all(|id| {
                hand.iter().filter(|c| c.card_id.0 == *id).count()
                    >= ids.iter().filter(|other| *other == id).count()
            })
        });
        if ready {
            if name == "copy_third" {
                rig.turn(PlayerId::One);
                let view = rig.game.observe(PlayerId::One);
                let action = view.legal_actions.iter().find(|a| matches!(&a.action, Action::PlayCard { card, .. } if view.hand.iter().any(|c| c.handle == *card && c.card_id.0 == "EX1_339"))).unwrap().action.clone();
                let mut probe = rig.game.clone();
                let events = probe
                    .apply(
                        PlayerId::One,
                        ActionRequest {
                            expected_revision: probe.revision(),
                            action,
                        },
                    )
                    .unwrap()
                    .events;
                if !events.iter().any(|e| matches!(e, PlayerEvent::Created { card: Some(id), .. } if view.hand.iter().filter(|c| c.card_id == *id).count() == 2)) { continue; }
            }
            // Keep ramp actions in replay, but only mechanism checkpoints in the evidence.
            rig.checkpoints.clear();
            return rig;
        }
    }
    panic!("{name}: synthetic seed search exhausted; no coverage claimed");
}

pub fn scenario(name: &str) -> Rig {
    let (one, two, mage): (&[&str], &[&str], bool) = match name {
        "mulligan" => (&[], &[], false),
        "copy_cross_class" => (&["CS2_003", "EX1_339"], &[], true),
        "copy_third" => (&["EX1_339"], &["EX1_339"], false),
        "madness_return" | "madness_silence" => (&["EX1_334", "EX1_332"], &["CS2_120"], false),
        "permanent_control" => (&["CS1_113"], &["CS2_120"], false),
        "velen_auchenai" => (&["EX1_350", "EX1_591", "CS2_181"], &[], false),
        "spirit_inner_silence" => (&["CS2_181", "CS2_236", "CS1_129", "EX1_332"], &[], false),
        "northshire_chain" => (&["CS2_235", "CS2_181", "EX1_621"], &[], false),
        "shadowform_upgrade" => (&["EX1_625", "EX1_625"], &[], false),
        "mindgames_fallback" => (&["EX1_345"], &[], true),
        "mindgames_random" => (&["EX1_345"], &[], false),
        _ => panic!("unknown scenario {name}"),
    };
    let mut r = prepared(name, one, two, mage);
    let p = PlayerId::One;
    let q = PlayerId::Two;
    r.turn(p);
    match name {
        "mulligan" => {}
        "copy_cross_class" | "copy_third" => {
            let source_hand = r.game.observe(q).hand;
            let source_deck_count = r.game.observe(q).players[1].deck_count;
            if name == "copy_cross_class" {
                let events = r.play(p, "CS2_003", None);
                assert!(events[0].iter().any(|e| matches!(e, PlayerEvent::Created { card: Some(id), .. } if r.content.card(id).unwrap().class == Class::Mage)));
            }
            // At full hand, normal creation semantics may discard the second choice.
            let events = r.play(p, "EX1_339", None);
            let created: Vec<_> = events[0]
                .iter()
                .filter_map(|e| {
                    if let PlayerEvent::Created { card: Some(id), .. } = e {
                        Some(id)
                    } else {
                        None
                    }
                })
                .collect();
            assert!(!created.is_empty(), "copy must actually create a card");
            assert_eq!(r.game.observe(q).hand, source_hand);
            assert_eq!(r.game.observe(q).players[1].deck_count, source_deck_count);
            for id in &created {
                assert!(r
                    .game
                    .observe(p)
                    .hand
                    .iter()
                    .any(|c| c.card_id == **id && c.cost_increase == 0));
            }
            if name == "copy_third" {
                assert!(
                    created.iter().any(|id| r.replay.config.decks[0]
                        .iter()
                        .filter(|c| *c == *id)
                        .count()
                        == 2),
                    "generated third copy beyond two legal starting copies"
                );
                assert!(
                    created.iter().any(|id| r
                        .game
                        .observe(p)
                        .hand
                        .iter()
                        .filter(|c| c.card_id == **id)
                        .count()
                        >= 3),
                    "three actual same-name cards must coexist in hand"
                );
            }
        }
        "madness_return" | "madness_silence" | "permanent_control" => {
            r.play(q, "CS2_120", None);
            r.turn(p);
            let t = r.target(p, q, "CS2_120");
            let spell = if name == "permanent_control" {
                "CS1_113"
            } else {
                "EX1_334"
            };
            let e = r.play(p, spell, Some(t));
            assert!(e[0].iter().any(|e| matches!(
                e,
                PlayerEvent::ControlChanged {
                    from: PlayerId::Two,
                    to: PlayerId::One,
                    ..
                }
            )));
            if name != "permanent_control" {
                let v = r.game.observe(p);
                let m = v.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "CS2_120")
                    .unwrap();
                assert_eq!(m.temporary_control.len(), 1);
                assert_eq!(m.temporary_control[0].return_to, q);
                assert!(m.can_attack);
            } else {
                assert!(r.game.observe(p).players[0].board[0]
                    .temporary_control
                    .is_empty());
            }
            if name == "madness_silence" {
                let t = r.target(p, p, "CS2_120");
                let e = r.play(p, "EX1_332", Some(t));
                assert_eq!(
                    e[0].iter()
                        .filter(|e| matches!(
                            e,
                            PlayerEvent::ControlChanged {
                                from: PlayerId::One,
                                to: PlayerId::Two,
                                ..
                            }
                        ))
                        .count(),
                    1
                );
                let v = r.game.observe(p);
                assert!(v.players[1]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "CS2_120" && m.temporary_control.is_empty()));
            }
            let e = r.step(p, Action::EndTurn, "control-end-turn");
            let returns = e[0]
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        PlayerEvent::ControlChanged {
                            from: PlayerId::One,
                            to: PlayerId::Two,
                            ..
                        }
                    )
                })
                .count();
            assert_eq!(returns, usize::from(name == "madness_return"));
            let v = r.game.observe(p);
            let owner = if name == "permanent_control" { p } else { q };
            assert!(v.players[owner.index()]
                .board
                .iter()
                .any(|m| m.card_id.0 == "CS2_120"));
            assert!(v
                .players
                .iter()
                .flat_map(|p| &p.board)
                .all(|m| m.temporary_control.is_empty()));
            r.mark("control-final-witness", [vec![], vec![]]);
        }
        "velen_auchenai" => {
            r.play(p, "EX1_350", None);
            r.refresh(p);
            r.play(p, "CS2_181", None);
            let t = r.target(p, p, "CS2_181");
            let e = r.step(p, Action::UseHeroPower { target: Some(t) }, "velen-heal");
            assert!(e[0]
                .iter()
                .any(|e| matches!(e, PlayerEvent::Healed { amount: 4, .. })));
            r.refresh(p);
            r.play(p, "EX1_591", None);
            let before = r.game.observe(p).players[1].health;
            let e = r.step(
                p,
                Action::UseHeroPower {
                    target: Some(Target::Hero(q)),
                },
                "converted-velen-power",
            );
            assert_eq!(r.game.observe(p).players[1].health, before - 4);
            assert!(!e[0].iter().any(|e| matches!(e, PlayerEvent::Healed { .. })));
        }
        "spirit_inner_silence" => {
            r.play(p, "CS2_181", None);
            let t = r.target(p, p, "CS2_181");
            r.play(p, "CS2_236", Some(t));
            let v = r.game.observe(p);
            let m = &v.players[0].board[0];
            assert_eq!((m.health, m.max_health), (6, 10));
            let t = r.target(p, p, "CS2_181");
            r.play(p, "CS1_129", Some(t));
            assert_eq!(r.game.observe(p).players[0].board[0].attack, 6);
            let t = r.target(p, p, "CS2_181");
            r.play(p, "EX1_332", Some(t));
            let v = r.game.observe(p);
            let m = &v.players[0].board[0];
            assert!(m.silenced);
            assert_eq!((m.attack, m.max_health), (4, 7));
        }
        "northshire_chain" => {
            r.play(p, "CS2_235", None);
            r.play(p, "CS2_181", None);
            let e = r.play(p, "EX1_621", None);
            assert!(e[0]
                .iter()
                .any(|e| matches!(e, PlayerEvent::Healed { amount: 4, .. })));
            assert!(e[0].iter().any(|e| matches!(
                e,
                PlayerEvent::Drawn {
                    player: PlayerId::One,
                    card: Some(_),
                    ..
                }
            )));
        }
        "shadowform_upgrade" => {
            r.step(
                p,
                Action::UseHeroPower {
                    target: Some(Target::Hero(p)),
                },
                "original-power",
            );
            r.play(p, "EX1_625", None);
            assert_eq!(
                r.game.observe(p).players[0].hero_power_card_id,
                Some("EX1_625t".into())
            );
            assert!(!r.game.observe(p).players[0].power_used);
            let before = r.game.observe(p).players[1].health;
            r.step(
                p,
                Action::UseHeroPower {
                    target: Some(Target::Hero(q)),
                },
                "mind-spike",
            );
            assert_eq!(r.game.observe(p).players[1].health, before - 2);
            r.refresh(p);
            r.step(
                p,
                Action::UseHeroPower {
                    target: Some(Target::Hero(q)),
                },
                "spike-before-upgrade",
            );
            assert!(r.game.observe(p).players[0].power_used);
            r.play(p, "EX1_625", None);
            assert_eq!(
                r.game.observe(p).players[0].hero_power_card_id,
                Some("EX1_625t2".into())
            );
            assert!(!r.game.observe(p).players[0].power_used);
            let before = r.game.observe(p).players[1].health;
            r.step(
                p,
                Action::UseHeroPower {
                    target: Some(Target::Hero(q)),
                },
                "mind-shatter",
            );
            assert_eq!(r.game.observe(p).players[1].health, before - 3);
        }
        "mindgames_fallback" | "mindgames_random" => {
            let before = r.game.observe(q).players[1].deck_count;
            r.play(p, "EX1_345", None);
            let v = r.game.observe(p);
            assert_eq!(v.players[0].board.len(), 1);
            let m = &v.players[0].board[0];
            if name == "mindgames_fallback" {
                assert_eq!(m.card_id.0, "EX1_345t");
            } else {
                assert_ne!(m.card_id.0, "EX1_345t");
                assert!(r.replay.config.decks[1].contains(&m.card_id));
            }
            assert_eq!(m.health as u32, m.max_health);
            assert_eq!(v.players[1].deck_count, before);
        }
        _ => unreachable!(),
    }
    r
}
