#[test]
fn v44_real_action_applies_blessing_and_shield() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_120");
    for name in ["CS2_087", "EX1_371", "EX1_363"] {
        let c = card(&mut g, name);
        g.pm(PlayerId::One).hand.push(c);
        g.pm(PlayerId::One).mana = 10;
        g.refresh_handles();
        let action=g.observe(PlayerId::One).legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:Some(Target::Minion(h)),..}if g.resolve(PlayerId::One,card).is_some_and(|eid|g.p(PlayerId::One).hand.iter().any(|c|c.id==eid&&c.card.0==name))&&h==g.handle(PlayerId::One,id))).unwrap().action.clone();
        apply(&mut g, PlayerId::One, action);
    }
    assert_eq!(value(&g, id).0, 5);
    assert!(g.p(PlayerId::One).board[0].divine_shield);
    assert_eq!(
        g.p(PlayerId::One).board[0].wisdom_casters,
        vec![PlayerId::One]
    );
    roundtrip(&g);
}
#[test]
fn v44_real_actions_full_replay_and_four_secret_play_coverage() {
    let content = Arc::new(game_content::classic_classes_v44().unwrap());
    let mut deck: Vec<_> = content
        .cards()
        .values()
        .filter(|c| c.class == Class::Paladin && c.collectible)
        .map(|c| c.id.clone())
        .collect();
    for id in ["CS2_120", "CS2_120", "CS2_200", "CS2_200", "EX1_008"] {
        deck.push(id.into());
    }
    let mut played = std::collections::BTreeSet::new();
    for seed in 0..8 {
        let config = GameConfig {
            seed,
            classes: [Class::Paladin; 2],
            decks: [deck.clone(), deck.clone()],
        };
        let mut g = Game::new(content.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&g, config).unwrap();
        for _ in 0..1000 {
            if g.outcome().is_some() {
                break;
            }
            let p = if g.phase() == Phase::Mulligan {
                PlayerId::ALL
                    .into_iter()
                    .find(|p| !g.p(*p).mulligan_done)
                    .unwrap()
            } else {
                g.active_player()
            };
            let view = g.observe(p);
            let action = if g.phase() == Phase::Mulligan {
                Action::Mulligan { cards: vec![] }
            } else {
                view.legal_actions
                    .iter()
                    .find(|a| matches!(a.action, Action::PlayCard { .. }))
                    .or_else(|| {
                        view.legal_actions
                            .iter()
                            .find(|a| matches!(a.action, Action::Attack { .. }))
                    })
                    .or_else(|| {
                        view.legal_actions
                            .iter()
                            .find(|a| matches!(a.action, Action::UseHeroPower { .. }))
                    })
                    .map_or(Action::EndTurn, |a| a.action.clone())
            };
            if let Action::PlayCard { card, .. } = &action {
                if let Some(v) = view.hand.iter().find(|c| c.handle == *card) {
                    played.insert(v.card_id.0.clone());
                }
            }
            replay.apply_and_record(&mut g, p, action).unwrap();
        }
        assert!(g.outcome().is_some(), "unfinished seed {seed}");
        let restored = replay.replay(content.clone()).unwrap();
        assert_eq!(restored.state, g.state);
        let wire = serde_json::to_string(&replay).unwrap();
        let decoded: FullReplay = serde_json::from_str(&wire).unwrap();
        assert_eq!(
            decoded
                .replay(content.clone())
                .unwrap()
                .full_information_digest(),
            g.full_information_digest()
        );
    }
    for id in ["EX1_130", "EX1_132", "EX1_136", "EX1_379"] {
        assert!(played.contains(id), "secret not exercised: {id}");
    }
}
// Additional interaction acceptance tests. Prepared fixtures are not full initial replays.
fn interaction_setup(classes: [Class; 2]) -> Game {
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v44().unwrap()),
        GameConfig {
            seed: 44,
            classes,
            decks: classes
                .map(|c| game_content::fixed_deck_for("classic-4944-classes-v44", c).unwrap()),
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn interaction_target(g: &Game, p: PlayerId, t: InternalTarget) -> Target {
    match t {
        InternalTarget::Hero(owner) => Target::Hero(owner),
        InternalTarget::Minion(id) => Target::Minion(g.handle(p, id)),
    }
}
// Give a known legal card to the hand as a fixture, but resolve its actual PlayCard Action.
fn interaction_play(
    g: &mut Game,
    p: PlayerId,
    name: &str,
    target: Option<InternalTarget>,
) -> (EntityId, Transition) {
    assert_eq!(g.active_player(), p);
    let c = card(g, name);
    let id = c.id;
    g.pm(p).hand.push(c);
    g.pm(p).mana = 10;
    g.refresh_handles();
    let handle = g.handle(p, id);
    let chosen = target.map(|t| interaction_target(g, p, t));
    let action = g
        .observe(p)
        .legal_actions
        .iter()
        .find(
            |a| matches!(a.action,Action::PlayCard{card,target,..}if card==handle&&target==chosen),
        )
        .expect("fixture card must have a legal PlayCard Action")
        .action
        .clone();
    (id, apply(g, p, action))
}
fn interaction_attack(
    g: &mut Game,
    p: PlayerId,
    a: InternalTarget,
    d: InternalTarget,
) -> Transition {
    let action = Action::Attack {
        attacker: interaction_target(g, p, a),
        defender: interaction_target(g, p, d),
    };
    assert!(g
        .observe(p)
        .legal_actions
        .iter()
        .any(|candidate| candidate.action == action));
    apply(g, p, action)
}
fn interaction_revealed(t: &Transition) -> Vec<&str> {
    t.events
        .iter()
        .filter_map(|e| {
            if let PlayerEvent::SecretRevealed { card, .. } = e {
                Some(card.0.as_str())
            } else {
                None
            }
        })
        .collect()
}
#[test]
fn v44_interaction_wisdom_real_mind_control_tech_transfer_draws_original_caster() {
    let mut g = setup();
    let enchanted = body(&mut g, PlayerId::One, "CS2_120");
    for _ in 0..3 {
        body(&mut g, PlayerId::One, "CS2_101t");
    }
    interaction_play(
        &mut g,
        PlayerId::One,
        "EX1_363",
        Some(InternalTarget::Minion(enchanted)),
    );
    set_active(&mut g, PlayerId::Two);
    let seed = (0..1024u64)
        .find(|seed| {
            let mut rng = Rng::new(*seed);
            rng.below(4) == 0
        })
        .unwrap();
    g.state.rng = Rng::new(seed);
    let (_, transfer) = interaction_play(&mut g, PlayerId::Two, "EX1_085", None);
    assert_eq!(g.locate(enchanted).unwrap().0, PlayerId::Two);
    assert!(transfer.events.iter().any(|e|matches!(e,PlayerEvent::ControlChanged{card,from:PlayerId::One,to:PlayerId::Two}if card.0=="CS2_120")));
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.active_player(), PlayerId::Two);
    let before = [g.p(PlayerId::One).hand.len(), g.p(PlayerId::Two).hand.len()];
    let attack = interaction_attack(
        &mut g,
        PlayerId::Two,
        InternalTarget::Minion(enchanted),
        InternalTarget::Hero(PlayerId::One),
    );
    assert_eq!(g.p(PlayerId::One).hand.len(), before[0] + 1);
    assert_eq!(g.p(PlayerId::Two).hand.len(), before[1]);
    assert_eq!(g.p(PlayerId::One).health, 28);
    assert_eq!(
        attack
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Attacked { .. }))
            .count(),
        1
    );
    roundtrip(&g);
}
#[test]
fn v44_interaction_real_polymorph_clears_granted_shield_and_wisdom() {
    let mut g = interaction_setup([Class::Mage, Class::Paladin]);
    let enchanted = body(&mut g, PlayerId::Two, "CS2_120");
    set_active(&mut g, PlayerId::Two);
    interaction_play(
        &mut g,
        PlayerId::Two,
        "EX1_371",
        Some(InternalTarget::Minion(enchanted)),
    );
    interaction_play(
        &mut g,
        PlayerId::Two,
        "EX1_363",
        Some(InternalTarget::Minion(enchanted)),
    );
    let (_, i) = g.locate(enchanted).unwrap();
    assert!(g.p(PlayerId::Two).board[i].granted_divine_shield);
    assert_eq!(
        g.p(PlayerId::Two).board[i].wisdom_casters,
        vec![PlayerId::Two]
    );
    set_active(&mut g, PlayerId::One);
    let (_, transformed) = interaction_play(
        &mut g,
        PlayerId::One,
        "CS2_022",
        Some(InternalTarget::Minion(enchanted)),
    );
    assert!(
        g.locate(enchanted).is_none(),
        "transform replaces the entity"
    );
    let sheep = &g.p(PlayerId::Two).board[0];
    assert_ne!(sheep.card.id, enchanted);
    assert_eq!(sheep.card.card.0, "CS2_tk1");
    assert_eq!(value(&g, sheep.card.id), (1, 1, 0));
    assert!(!sheep.divine_shield);
    assert!(!sheep.granted_divine_shield);
    assert!(sheep.wisdom_casters.is_empty());
    assert!(transformed.events.iter().any(
        |e| matches!(e,PlayerEvent::Transformed{from,to,..}if from.0=="CS2_120"&&to.0=="CS2_tk1")
    ));
    roundtrip(&g);
}
#[test]
fn v44_interaction_noble_misdirection_both_orders_one_declaration_one_wisdom_draw() {
    for noble_first in [true, false] {
        let mut g = setup();
        let attacker = body(&mut g, PlayerId::One, "CS2_120");
        interaction_play(
            &mut g,
            PlayerId::One,
            "EX1_363",
            Some(InternalTarget::Minion(attacker)),
        );
        // Cross-class secrets are a prepared secret-zone fixture, not an illegal deck.
        let order = if noble_first {
            ["EX1_130", "EX1_533"]
        } else {
            ["EX1_533", "EX1_130"]
        };
        for name in order {
            secret(&mut g, PlayerId::Two, name);
        }
        let before = g.p(PlayerId::One).hand.len();
        let transition = interaction_attack(
            &mut g,
            PlayerId::One,
            InternalTarget::Minion(attacker),
            InternalTarget::Hero(PlayerId::Two),
        );
        assert_eq!(g.p(PlayerId::One).hand.len(), before + 1);
        assert_eq!(
            transition
                .events
                .iter()
                .filter(|e| matches!(e, PlayerEvent::Attacked { .. }))
                .count(),
            1
        );
        assert_eq!(
            transition
                .events
                .iter()
                .filter(|e| matches!(e, PlayerEvent::AttackRedirected { .. }))
                .count(),
            if noble_first { 1 } else { 2 }
        );
        assert_eq!(
            interaction_revealed(&transition),
            if noble_first {
                vec!["EX1_130"]
            } else {
                vec!["EX1_533", "EX1_130"]
            }
        );
        assert_eq!(g.p(PlayerId::Two).secrets.len(), usize::from(noble_first));
        if noble_first {
            assert_eq!(g.p(PlayerId::Two).secrets[0].card.card.0, "EX1_533");
        }
        assert_eq!(g.p(PlayerId::One).health, 30);
        assert_eq!(g.p(PlayerId::Two).health, 30);
        assert_eq!(value(&g, attacker), (2, 3, 2));
        assert!(g.p(PlayerId::Two).board.is_empty());
        // Noble-first changes the current target away from the hero, so Misdirection waits.
        // Misdirection-first has only our hero as a candidate; Noble then intercepts that attack.
    }
}
#[test]
fn v44_interaction_repentance_snipe_both_orders_with_and_without_health_aura() {
    for aura in [false, true] {
        for repentance_first in [true, false] {
            let mut g = interaction_setup([Class::Mage, Class::Paladin]);
            let champion = if aura {
                Some(body(&mut g, PlayerId::One, "CS2_222"))
            } else {
                None
            };
            let order = if repentance_first {
                ["EX1_379", "EX1_609"]
            } else {
                ["EX1_609", "EX1_379"]
            };
            for name in order {
                secret(&mut g, PlayerId::Two, name);
            }
            let (played, transition) = interaction_play(&mut g, PlayerId::One, "CS2_200", None);
            assert_eq!(interaction_revealed(&transition), order.to_vec());
            assert!(g.p(PlayerId::Two).secrets.is_empty());
            if repentance_first {
                assert!(
                    g.locate(played).is_none(),
                    "set to one plus aura, then Snipe four kills"
                );
            } else {
                let expected = 1 + u32::from(aura);
                assert_eq!(value(&g, played).1, expected);
                assert_eq!(value(&g, played).2, 0);
                roundtrip(&g);
                if let Some(champion) = champion {
                    interaction_play(
                        &mut g,
                        PlayerId::One,
                        "CS2_022",
                        Some(InternalTarget::Minion(champion)),
                    );
                    assert_eq!(value(&g, played).1, 1);
                    assert_eq!(value(&g, played).2, 0);
                    roundtrip(&g);
                }
            }
        }
    }
}
#[test]
fn v44_interaction_sword_buffs_noble_defender_and_redemption_current_health_once() {
    let mut g = setup();
    let attacker = body(&mut g, PlayerId::One, "CS2_101t");
    set_active(&mut g, PlayerId::Two);
    interaction_play(&mut g, PlayerId::Two, "EX1_366", None);
    interaction_play(&mut g, PlayerId::Two, "EX1_130", None);
    assert_eq!(g.p(PlayerId::Two).weapon.as_ref().unwrap().durability, 5);
    set_active(&mut g, PlayerId::One);
    let transition = interaction_attack(
        &mut g,
        PlayerId::One,
        InternalTarget::Minion(attacker),
        InternalTarget::Hero(PlayerId::Two),
    );
    assert_eq!(interaction_revealed(&transition), vec!["EX1_130"]);
    assert!(g.locate(attacker).is_none());
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
    let defender = &g.p(PlayerId::Two).board[0];
    assert_eq!(defender.card.card.0, "EX1_130a");
    assert_eq!(value(&g, defender.card.id), (3, 2, 1));
    assert_eq!(g.p(PlayerId::Two).weapon.as_ref().unwrap().durability, 4);
    roundtrip(&g);
    let mut g = setup();
    let attacker = body(&mut g, PlayerId::One, "CS2_200");
    let original = body(&mut g, PlayerId::Two, "CS2_120");
    set_active(&mut g, PlayerId::Two);
    interaction_play(&mut g, PlayerId::Two, "EX1_366", None);
    interaction_play(&mut g, PlayerId::Two, "EX1_136", None);
    set_active(&mut g, PlayerId::One);
    let transition = interaction_attack(
        &mut g,
        PlayerId::One,
        InternalTarget::Minion(attacker),
        InternalTarget::Minion(original),
    );
    assert_eq!(interaction_revealed(&transition), vec!["EX1_136"]);
    assert!(g.locate(original).is_none());
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
    let revived = &g.p(PlayerId::Two).board[0];
    assert_eq!(revived.card.card.0, "CS2_120");
    assert_ne!(revived.card.id, original);
    assert_eq!(value(&g, revived.card.id), (3, 4, 2));
    assert_eq!(g.minion_max_health(revived) - revived.damage, 2);
    assert_eq!(g.p(PlayerId::Two).weapon.as_ref().unwrap().durability, 4);
    roundtrip(&g);
}
#[test]
fn v44_interaction_eye_zero_damage_and_ice_block_prevention_do_not_reflect() {
    let mut g = setup();
    secret(&mut g, PlayerId::Two, "EX1_132");
    let mut events = vec![];
    g.damage(InternalTarget::Hero(PlayerId::Two), 0, None, &mut events);
    assert!(events.is_empty());
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert_eq!(g.p(PlayerId::Two).health, 30);
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
    assert_eq!(g.p(PlayerId::Two).secrets[0].card.card.0, "EX1_132");
    let mut g = setup();
    let attacker = body(&mut g, PlayerId::One, "CS2_200");
    g.pm(PlayerId::Two).health = 1;
    secret(&mut g, PlayerId::Two, "EX1_132");
    secret(&mut g, PlayerId::Two, "EX1_295");
    let transition = interaction_attack(
        &mut g,
        PlayerId::One,
        InternalTarget::Minion(attacker),
        InternalTarget::Hero(PlayerId::Two),
    );
    assert_eq!(g.p(PlayerId::Two).health, 1);
    assert!(g.p(PlayerId::Two).immune);
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert_eq!(interaction_revealed(&transition), vec!["EX1_295"]);
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
    assert_eq!(g.p(PlayerId::Two).secrets[0].card.card.0, "EX1_132");
    assert!(transition.events.iter().any(|e| matches!(
        e,
        PlayerEvent::DamagePrevented {
            target: Target::Hero(PlayerId::Two),
            amount: 6,
            ..
        }
    )));
    assert!(g.outcome().is_none());
}

use super::tests::{apply, begin, set_active};
#[test]
fn v44_humility_after_alchemist_temporary_enrage_aura_and_silence_contract() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_200");
    let t = Some(InternalTarget::Minion(id));
    g.effects(
        PlayerId::One,
        &[EffectOp::SwapMinionAttackHealth],
        t,
        false,
        None,
        &mut vec![],
    );
    assert_eq!(value(&g, id).0, 7);
    cast(&mut g, PlayerId::One, "EX1_360", t);
    assert_eq!(value(&g, id).0, 1);
    g.refresh_handles();
    roundtrip(&g);
    cast(&mut g, PlayerId::One, "CS2_087", t);
    cast(&mut g, PlayerId::One, "EX1_355", t);
    assert_eq!(value(&g, id).0, 8);
    g.refresh_handles();
    roundtrip(&g);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        t,
        false,
        None,
        &mut vec![],
    );
    assert_eq!(value(&g, id).0, 6);
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "EX1_412");
    let t = Some(InternalTarget::Minion(id));
    g.pm(PlayerId::One).board[0].damage = 1;
    g.pm(PlayerId::One).board[0].temporary_attack_bonus = 3;
    cast(&mut g, PlayerId::One, "EX1_360", t);
    assert_eq!(value(&g, id).0, 1);
    g.refresh_handles();
    roundtrip(&g);
    g.pm(PlayerId::One).board[0].temporary_attack_bonus = 0;
    assert_eq!(value(&g, id).0, 0);
    g.refresh_handles();
    roundtrip(&g);
    cast(&mut g, PlayerId::One, "EX1_360", t);
    assert_eq!(value(&g, id).0, 1);
    roundtrip(&g);
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_120");
    let aura = body(&mut g, PlayerId::One, "CS2_122");
    g.recompute_auras();
    cast(
        &mut g,
        PlayerId::One,
        "EX1_360",
        Some(InternalTarget::Minion(id)),
    );
    assert_eq!(value(&g, id).0, 2);
    g.refresh_handles();
    roundtrip(&g);
    let (_, i) = g.locate(aura).unwrap();
    g.pm(PlayerId::One).board.remove(i);
    g.recompute_auras();
    assert_eq!(value(&g, id).0, 1);
    g.refresh_handles();
    roundtrip(&g);
}
#[test]
fn v44_equality_and_repentance_keep_external_health_aura_contract() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_120");
    let aura = body(&mut g, PlayerId::One, "CS2_222");
    g.recompute_auras();
    cast(&mut g, PlayerId::One, "EX1_619", None);
    assert_eq!(value(&g, id).1, 2);
    g.refresh_handles();
    roundtrip(&g);
    let (_, i) = g.locate(aura).unwrap();
    g.pm(PlayerId::One).board.remove(i);
    g.recompute_auras();
    assert_eq!(value(&g, id).1, 1);
    g.refresh_handles();
    roundtrip(&g);
}
#[test]
fn v44_redemption_deathrattle_fills_last_slot_before_secret_contract() {
    let mut g = setup();
    for _ in 0..6 {
        body(&mut g, PlayerId::Two, "CS2_101t");
    }
    body(&mut g, PlayerId::Two, "EX1_556");
    secret(&mut g, PlayerId::Two, "EX1_136");
    g.pm(PlayerId::Two).board[6].damage = 999;
    g.checkpoint(&mut vec![]);
    assert_eq!(g.p(PlayerId::Two).board.len(), 7);
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
    assert!(g
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.card.0 == "skele21"));
}
use super::*;
fn setup() -> Game {
    let classes = [Class::Paladin; 2];
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v44().unwrap()),
        GameConfig {
            seed: 44,
            classes,
            decks: classes
                .map(|c| game_content::fixed_deck_for("classic-4944-classes-v44", c).unwrap()),
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn body(g: &mut Game, p: PlayerId, card: &str) -> EntityId {
    let id = g
        .summon_token(p, &card.into(), g.p(p).board.len(), &mut vec![])
        .unwrap();
    let i = g.locate(id).unwrap().1;
    g.pm(p).board[i].summoned_turn = 0;
    g.refresh_handles();
    id
}
fn card(g: &mut Game, id: &str) -> CardInstance {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    }
}
fn equip(g: &mut Game, p: PlayerId, id: &str) {
    let c = card(g, id);
    g.equip_weapon(p, c, &mut vec![]);
}
fn secret(g: &mut Game, p: PlayerId, id: &str) {
    let c = card(g, id);
    g.state.next_play_order += 1;
    let order = g.state.next_play_order;
    g.pm(p).secrets.push(Secret {
        card: c,
        play_order: order,
    });
    g.refresh_handles();
}
fn cast(g: &mut Game, p: PlayerId, id: &str, target: Option<InternalTarget>) -> Vec<Event> {
    let d = g.def(&id.into()).clone();
    let mut ev = vec![];
    g.effects(
        p,
        &d.effects,
        target,
        d.kind == CardKind::Spell,
        Some(LogSource::Card {
            owner: p,
            card: id.into(),
        }),
        &mut ev,
    );
    g.checkpoint(&mut ev);
    g.refresh_handles();
    ev
}
fn value(g: &Game, id: EntityId) -> (u32, u32, u32) {
    let (p, i) = g.locate(id).unwrap();
    let m = &g.p(p).board[i];
    (g.minion_attack(m), g.minion_max_health(m), m.damage)
}
fn roundtrip(g: &Game) {
    for viewer in PlayerId::ALL {
        let mut snapshot = Game {
            content: g.content.clone(),
            state: g.state.clone(),
        };
        snapshot.state.active = viewer;
        snapshot.refresh_handles();
        let g = &snapshot;
        let view = g.observe(viewer);
        let hidden = HiddenHypothesis {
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
            simulation_seed: 13,
        };
        let simulated = Game::from_hypothesis(g.content.clone(), &view, hidden).unwrap();
        assert_eq!(simulated.observe(viewer), view);
    }
}
#[test]
fn v44_complete_27_card_closed_shapes_and_old_gate() {
    let c = game_content::classic_classes_v44().unwrap();
    assert_eq!(
        c.cards()
            .values()
            .filter(|d| d.class == Class::Paladin && d.collectible)
            .count(),
        25
    );
    for id in [
        "CS2_097", "EX1_366", "EX1_383", "EX1_130", "EX1_132", "EX1_136", "EX1_379", "CS2_087",
    ] {
        let mut cards = c.cards().clone();
        let d = cards.get_mut(&id.into()).unwrap();
        d.effects.clear();
        d.secret = None;
        d.hero_attack_heal = 0;
        d.friendly_summon_stats = 0;
        d.deathrattle.clear();
        assert!(
            ContentCatalog::checked_parts(c.manifest().clone(), cards, "test".into()).is_err(),
            "{id}"
        );
    }
    let mut manifest = c.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v105".into();
    assert!(ContentCatalog::checked_parts(manifest, c.cards().clone(), "test".into()).is_err());
}
#[test]
fn v44_buff_shield_attack_enchantments_and_silence() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_120");
    let target = Some(InternalTarget::Minion(id));
    cast(&mut g, PlayerId::One, "CS2_087", target);
    cast(&mut g, PlayerId::One, "CS2_092", target);
    assert_eq!(value(&g, id).0, 9);
    assert_eq!(value(&g, id).1, 7);
    cast(&mut g, PlayerId::One, "EX1_371", target);
    let (p, i) = g.locate(id).unwrap();
    assert!(g.p(p).board[i].divine_shield);
    cast(&mut g, PlayerId::One, "EX1_360", target);
    assert_eq!(value(&g, id).0, 1);
    cast(&mut g, PlayerId::One, "EX1_355", target);
    assert_eq!(value(&g, id).0, 2);
    g.refresh_handles();
    roundtrip(&g);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        target,
        false,
        None,
        &mut vec![],
    );
    assert_eq!(value(&g, id).0, 2);
    assert!(!g.p(p).board[i].divine_shield);
    assert!(!g.p(p).board[i].granted_divine_shield);
    g.refresh_handles();
    roundtrip(&g);
}
#[test]
fn v44_targeting_other_friendly_enemy_and_empty_battlecries() {
    let mut g = setup();
    let defender = body(&mut g, PlayerId::One, "CS2_120");
    let enemy = body(&mut g, PlayerId::Two, "CS2_120");
    let shield = g.def(&"EX1_362".into());
    assert_eq!(
        g.effect_target_choices(shield, PlayerId::One),
        vec![Some(Target::Minion(g.handle(PlayerId::One, defender)))]
    );
    let aldor = g.def(&"EX1_382".into()).clone();
    assert_eq!(
        g.effect_target_choices(&aldor, PlayerId::One),
        vec![Some(Target::Minion(g.handle(PlayerId::One, enemy)))]
    );
    g.pm(PlayerId::Two).board.clear();
    assert_eq!(g.effect_target_choices(&aldor, PlayerId::One), vec![None]);
}
#[test]
fn v44_blessings_copy_transform_and_return_lifecycle() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_120");
    cast(
        &mut g,
        PlayerId::One,
        "EX1_371",
        Some(InternalTarget::Minion(id)),
    );
    cast(
        &mut g,
        PlayerId::Two,
        "EX1_363",
        Some(InternalTarget::Minion(id)),
    );
    let copy = body(&mut g, PlayerId::One, "EX1_564");
    g.copy_minion_state(copy, id, &mut vec![]);
    let (p, i) = g.locate(copy).unwrap();
    assert!(g.p(p).board[i].granted_divine_shield);
    assert_eq!(g.p(p).board[i].wisdom_casters, vec![PlayerId::Two]);
    g.refresh_handles();
    roundtrip(&g);
    g.effects(
        PlayerId::One,
        &[EffectOp::ReturnChosenMinionToOwnerHand],
        Some(InternalTarget::Minion(copy)),
        false,
        None,
        &mut vec![],
    );
    assert!(g.locate(copy).is_none());
}
#[test]
fn v44_equality_resets_damage_does_not_break_shield_and_consecration_hits_hero() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "CS2_200");
    let b = body(&mut g, PlayerId::Two, "CS2_200");
    g.pm(PlayerId::Two).board[0].damage = 4;
    cast(
        &mut g,
        PlayerId::One,
        "EX1_371",
        Some(InternalTarget::Minion(a)),
    );
    cast(&mut g, PlayerId::One, "EX1_619", None);
    assert_eq!(value(&g, a).1, 1);
    assert_eq!(value(&g, b).2, 0);
    assert!(g.p(PlayerId::One).board[0].divine_shield);
    g.refresh_handles();
    roundtrip(&g);
    cast(&mut g, PlayerId::One, "CS2_093", None);
    assert!(g.locate(b).is_none());
    assert!(g.locate(a).is_some());
    assert_eq!(g.p(PlayerId::Two).health, 28);
}
#[test]
fn v44_heal_draw_and_hammer_event_order() {
    let mut g = setup();
    g.pm(PlayerId::One).health = 10;
    cast(&mut g, PlayerId::One, "CS2_088", None);
    assert_eq!(g.p(PlayerId::One).health, 16);
    cast(
        &mut g,
        PlayerId::One,
        "CS2_089",
        Some(InternalTarget::Hero(PlayerId::One)),
    );
    assert_eq!(g.p(PlayerId::One).health, 22);
    let ev = cast(
        &mut g,
        PlayerId::One,
        "EX1_354",
        Some(InternalTarget::Hero(PlayerId::One)),
    );
    assert_eq!(g.p(PlayerId::One).health, 30);
    let heal = ev
        .iter()
        .position(|e| matches!(e, Event::Heal { .. }))
        .unwrap();
    let draw = ev
        .iter()
        .position(|e| matches!(e, Event::Drawn(..)))
        .unwrap();
    assert!(heal < draw);
    let ev = cast(
        &mut g,
        PlayerId::One,
        "CS2_094",
        Some(InternalTarget::Hero(PlayerId::Two)),
    );
    assert_eq!(g.p(PlayerId::Two).health, 27);
    let hit = ev
        .iter()
        .position(|e| matches!(e, Event::Damage { .. }))
        .unwrap();
    let draw = ev
        .iter()
        .position(|e| matches!(e, Event::Drawn(..)))
        .unwrap();
    assert!(hit < draw);
}
#[test]
fn v44_divine_favor_finite_fatigue_and_no_negative_draw() {
    let mut g = setup();
    g.pm(PlayerId::One).hand.clear();
    g.pm(PlayerId::Two).hand.truncate(3);
    g.pm(PlayerId::One).deck.clear();
    let count = g.p(PlayerId::Two).hand.len() as u32;
    cast(&mut g, PlayerId::One, "EX1_349", None);
    assert_eq!(g.p(PlayerId::One).fatigue, count);
    assert_eq!(
        g.p(PlayerId::One).health,
        30 - (count * (count + 1) / 2) as i32
    );
    g.pm(PlayerId::Two).hand.clear();
    let fatigue = g.p(PlayerId::One).fatigue;
    cast(&mut g, PlayerId::One, "EX1_349", None);
    assert_eq!(g.p(PlayerId::One).fatigue, fatigue);
}
#[test]
fn v44_holy_wrath_draw_burn_empty_and_lethal_fatigue() {
    for burn in [false, true] {
        let mut g = setup();
        g.pm(PlayerId::One).deck.clear();
        let c = card(&mut g, "EX1_383");
        g.pm(PlayerId::One).deck.push(c);
        if burn {
            while g.p(PlayerId::One).hand.len() < 10 {
                let c = card(&mut g, "CS2_120");
                g.pm(PlayerId::One).hand.push(c);
            }
        }
        let ev = cast(
            &mut g,
            PlayerId::One,
            "EX1_365",
            Some(InternalTarget::Hero(PlayerId::Two)),
        );
        assert_eq!(g.p(PlayerId::Two).health, 22);
        assert!(matches!(ev[0], Event::Drawn(..) | Event::Burned(..)));
    }
    let mut g = setup();
    g.pm(PlayerId::One).deck.clear();
    g.pm(PlayerId::One).health = 1;
    cast(
        &mut g,
        PlayerId::One,
        "EX1_365",
        Some(InternalTarget::Hero(PlayerId::Two)),
    );
    assert_eq!(g.p(PlayerId::Two).health, 30);
    assert_eq!(g.state.outcome, Some(Outcome::Winner(PlayerId::Two)));
}
#[test]
fn v44_avenging_wrath_eight_missiles_and_spell_damage() {
    let mut g = setup();
    let ev = cast(&mut g, PlayerId::One, "EX1_384", None);
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e, Event::Damage { .. }))
            .count(),
        8
    );
    assert_eq!(g.p(PlayerId::Two).health, 22);
}
#[test]
fn v44_wisdom_multiple_casters_control_change_and_silence() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_120");
    let t = Some(InternalTarget::Minion(id));
    cast(&mut g, PlayerId::One, "EX1_363", t);
    cast(&mut g, PlayerId::Two, "EX1_363", t);
    cast(&mut g, PlayerId::Two, "EX1_363", t);
    let before = [g.p(PlayerId::One).hand.len(), g.p(PlayerId::Two).hand.len()];
    g.paladin_attack_triggers(PlayerId::One, InternalTarget::Minion(id), &mut vec![]);
    assert_eq!(g.p(PlayerId::One).hand.len(), before[0] + 1);
    assert_eq!(g.p(PlayerId::Two).hand.len(), before[1] + 2);
    g.refresh_handles();
    roundtrip(&g);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        t,
        false,
        None,
        &mut vec![],
    );
    assert!(g.p(PlayerId::One).board[0].wisdom_casters.is_empty());
}
#[test]
fn v44_sword_of_justice_successful_summons_and_last_durability() {
    let mut g = setup();
    equip(&mut g, PlayerId::One, "EX1_366");
    g.pm(PlayerId::One).weapon.as_mut().unwrap().durability = 1;
    let a = body(&mut g, PlayerId::One, "CS2_101t");
    assert_eq!(value(&g, a), (2, 2, 0));
    assert!(g.p(PlayerId::One).weapon.is_none());
    let b = body(&mut g, PlayerId::One, "CS2_101t");
    assert_eq!(value(&g, b), (1, 1, 0));
    equip(&mut g, PlayerId::One, "EX1_366");
    for _ in 0..5 {
        body(&mut g, PlayerId::One, "CS2_101t");
    }
    let before = g.p(PlayerId::One).weapon.as_ref().map(|w| w.durability);
    assert!(g
        .summon_token(PlayerId::One, &"CS2_101t".into(), 7, &mut vec![])
        .is_none());
    assert_eq!(
        g.p(PlayerId::One).weapon.as_ref().map(|w| w.durability),
        before
    );
}
#[test]
fn v44_truesilver_heals_before_retaliation_and_tirion_equips_ashbringer() {
    let mut g = setup();
    equip(&mut g, PlayerId::One, "CS2_097");
    g.pm(PlayerId::One).health = 1;
    let d = body(&mut g, PlayerId::Two, "CS2_120");
    g.execute(
        PlayerId::One,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Minion(g.handle(PlayerId::One, d)),
        },
        &mut vec![],
    );
    g.checkpoint(&mut vec![]);
    assert_eq!(g.p(PlayerId::One).health, 1);
    let mut g = setup();
    body(&mut g, PlayerId::One, "EX1_383");
    g.pm(PlayerId::One).board[0].damage = 999;
    g.checkpoint(&mut vec![]);
    assert_eq!(
        g.p(PlayerId::One).weapon.as_ref().unwrap().card.card.0,
        "EX1_383t"
    );
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().durability, 3);
}
#[test]
fn v44_noble_sacrifice_redirect_and_full_board_keeps_secret() {
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "CS2_120");
    secret(&mut g, PlayerId::Two, "EX1_130");
    let d = g.resolve_attack_secrets(
        PlayerId::One,
        PlayerId::Two,
        Some(InternalTarget::Minion(a)),
        InternalTarget::Hero(PlayerId::Two),
        &mut vec![],
    );
    assert!(matches!(d, InternalTarget::Minion(_)));
    assert_eq!(g.p(PlayerId::Two).board[0].card.card.0, "EX1_130a");
    assert!(g.p(PlayerId::Two).secrets.is_empty());
    let mut g = setup();
    let a = body(&mut g, PlayerId::One, "CS2_120");
    for _ in 0..7 {
        body(&mut g, PlayerId::Two, "CS2_101t");
    }
    secret(&mut g, PlayerId::Two, "EX1_130");
    let d = g.resolve_attack_secrets(
        PlayerId::One,
        PlayerId::Two,
        Some(InternalTarget::Minion(a)),
        InternalTarget::Hero(PlayerId::Two),
        &mut vec![],
    );
    assert_eq!(d, InternalTarget::Hero(PlayerId::Two));
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
}
#[test]
fn v44_repentance_plays_not_summons_and_preserves_shield() {
    let mut g = setup();
    secret(&mut g, PlayerId::Two, "EX1_379");
    let id = body(&mut g, PlayerId::One, "EX1_383");
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
    g.activate_minion_played_secrets(PlayerId::One, id, &mut vec![]);
    assert_eq!(value(&g, id).1, 1);
    assert!(g.p(PlayerId::One).board[0].divine_shield);
    assert!(g.p(PlayerId::Two).secrets.is_empty());
    g.refresh_handles();
    roundtrip(&g);
}
#[test]
fn v44_eye_for_eye_actual_damage_armor_immunity_zero_and_lethal_draw() {
    for protected in [false, true] {
        let mut g = setup();
        secret(&mut g, PlayerId::Two, "EX1_132");
        g.pm(PlayerId::Two).armor = 3;
        g.pm(PlayerId::Two).immune = protected;
        g.damage(InternalTarget::Hero(PlayerId::Two), 3, None, &mut vec![]);
        assert_eq!(g.p(PlayerId::One).health, if protected { 30 } else { 27 });
        assert_eq!(g.p(PlayerId::Two).secrets.len(), usize::from(protected));
    }
    let mut g = setup();
    secret(&mut g, PlayerId::Two, "EX1_132");
    g.pm(PlayerId::One).health = 2;
    g.pm(PlayerId::Two).health = 2;
    g.damage(InternalTarget::Hero(PlayerId::Two), 2, None, &mut vec![]);
    g.checkpoint(&mut vec![]);
    assert_eq!(g.state.outcome, Some(Outcome::Draw));
}
#[test]
fn v44_redemption_multiple_deaths_shield_current_health_and_weapon() {
    let mut g = setup();
    let first = body(&mut g, PlayerId::Two, "EX1_383");
    let second = body(&mut g, PlayerId::Two, "CS2_120");
    secret(&mut g, PlayerId::Two, "EX1_136");
    g.pm(PlayerId::Two).board[0].damage = 999;
    g.pm(PlayerId::Two).board[1].damage = 999;
    g.checkpoint(&mut vec![]);
    assert!(g.locate(first).is_none());
    assert!(g.locate(second).is_none());
    assert_eq!(g.p(PlayerId::Two).board.len(), 1);
    let m = &g.p(PlayerId::Two).board[0];
    assert_eq!(m.card.card.0, "EX1_383");
    assert_eq!(g.minion_max_health(m) - m.damage, 1);
    assert!(m.divine_shield);
    assert!(m.wisdom_casters.is_empty());
    assert_eq!(
        g.p(PlayerId::Two).weapon.as_ref().unwrap().card.card.0,
        "EX1_383t"
    );
    g.refresh_handles();
    roundtrip(&g);
}
#[test]
fn v44_redemption_full_board_waits_and_private_secret_identity_hidden() {
    let mut g = setup();
    for _ in 0..7 {
        body(&mut g, PlayerId::Two, "CS2_101t");
    }
    secret(&mut g, PlayerId::Two, "EX1_136");
    g.paladin_redemption(PlayerId::Two, &"CS2_120".into(), 0, &mut vec![]);
    assert_eq!(g.p(PlayerId::Two).secrets.len(), 1);
    let before = g.observe(PlayerId::One);
    g.pm(PlayerId::Two).secrets[0].card.card = "EX1_132".into();
    assert_eq!(g.observe(PlayerId::One), before);
    assert!(!serde_json::to_string(&before.players[1].secrets)
        .unwrap()
        .contains("EX1_136"));
}
#[test]
fn v44_state_serialization_preserves_new_enchantments_and_old_observations_omit_them() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One, "CS2_120");
    for card in ["EX1_371", "EX1_363", "EX1_360"] {
        cast(
            &mut g,
            PlayerId::One,
            card,
            Some(InternalTarget::Minion(id)),
        );
    }
    let before = g.observe(PlayerId::One);
    let encoded = serde_json::to_string(&g.state).unwrap();
    g.state = serde_json::from_str(&encoded).unwrap();
    assert_eq!(g.observe(PlayerId::One), before);
    g.refresh_handles();
    roundtrip(&g);
    let classes = [Class::Hunter; 2];
    let mut old = Game::new(
        Arc::new(game_content::classic_classes_v43().unwrap()),
        GameConfig {
            seed: 43,
            classes,
            decks: classes
                .map(|c| game_content::fixed_deck_for("classic-4944-classes-v43", c).unwrap()),
        },
    )
    .unwrap();
    begin(&mut old);
    set_active(&mut old, PlayerId::One);
    body(&mut old, PlayerId::One, "CS2_120");
    let json = serde_json::to_string(&old.observe(PlayerId::One)).unwrap();
    for field in [
        "granted_divine_shield",
        "wisdom_casters",
        "marked_attack_bonus",
        "marked_attack_reduction",
    ] {
        assert!(!json.contains(field));
    }
}
