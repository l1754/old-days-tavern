use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::tgt_rage_buff().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Warrior {
            &[
                "EX1_607", "EX1_607", "EX1_603", "EX1_603", "EX1_402", "EX1_604", "CS2_142",
                "CS2_200", "EX1_008", "FP1_007",
            ]
        } else {
            &["CS2_200", "EX1_008", "EX1_110", "FP1_008"]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
        for option in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == option.card_id).count()
                    < usize::from(option.max_copies)
            {
                deck.push(option.card_id.clone());
            }
        }
        deck
    });
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 9,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}
fn play(g: &mut Game, id: &str, target: Option<EntityId>) -> Transition {
    let card = hand(g, PlayerId::One, id);
    let target = target.map(|id| Target::Minion(g.handle(PlayerId::One, id)));
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: (id == "EX1_603").then_some(0),
            choice: None,
        },
    )
}
fn hidden(view: &PlayerObservation) -> HiddenHypothesis {
    HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 3,
    }
}

#[test]
fn zero_cost_inner_rage_grants_attack_before_damage_then_existing_triggers() {
    let mut g = setup();
    minion(&mut g, PlayerId::One, "EX1_402");
    let berserker = minion(&mut g, PlayerId::One, "EX1_604");
    g.pm(PlayerId::One).mana = 0;
    let rng = g.state.rng.clone();
    let transition = play(&mut g, "EX1_607", Some(berserker));
    assert_eq!(g.p(PlayerId::One).mana, 0);
    assert_eq!(g.attack_value(InternalTarget::Minion(berserker)), 5);
    assert_eq!(g.p(PlayerId::One).armor, 1);
    let buff = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::AttackGained { amount: 2, .. }))
        .unwrap();
    let hit = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    let triggered = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::AttackGained { amount: 1, .. }))
        .unwrap();
    assert!(buff < hit && hit < triggered);
    assert_eq!(g.state.rng, rng);
}

#[test]
fn shield_still_gets_buff_and_only_spell_source_uses_spell_damage() {
    let mut g = setup();
    let shield = minion(&mut g, PlayerId::Two, "EX1_008");
    let transition = play(&mut g, "EX1_607", Some(shield));
    assert_eq!(g.attack_value(InternalTarget::Minion(shield)), 3);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 0);
    assert!(!transition
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    minion(&mut g, PlayerId::One, "CS2_142");
    let ogre = minion(&mut g, PlayerId::Two, "CS2_200");
    play(&mut g, "EX1_607", Some(ogre));
    assert_eq!(g.p(PlayerId::Two).board[1].damage, 2);
    play(&mut g, "EX1_603", Some(ogre));
    assert_eq!(
        g.p(PlayerId::Two).board[1].damage,
        3,
        "battlecry ignores spell damage"
    );
    assert_eq!(g.attack_value(InternalTarget::Minion(ogre)), 10);
}

#[test]
fn empty_board_battlecry_can_be_targetless_but_never_targets_itself() {
    let mut g = setup();
    let first = play(&mut g, "EX1_603", None);
    assert!(!first.events.iter().any(|e| matches!(
        e,
        PlayerEvent::Damaged { .. } | PlayerEvent::AttackGained { .. }
    )));
    let card = hand(&mut g, PlayerId::One, "EX1_603");
    for target in [None, Some(Target::Minion(card))] {
        let before = g.state.clone();
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::PlayCard {
                        card,
                        target,
                        position: Some(0),
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(g.state, before);
    }
    let target = Target::Minion(g.handle(PlayerId::One, g.p(PlayerId::One).board[0].card.id));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[1]), 4);
    assert_eq!(g.p(PlayerId::One).board[1].damage, 1);
}

#[test]
fn battlecry_can_target_elusive_but_spell_rejection_is_atomic() {
    let mut g = setup();
    let elusive = minion(&mut g, PlayerId::Two, "FP1_008");
    let card = hand(&mut g, PlayerId::One, "EX1_607");
    let target = Target::Minion(g.handle(PlayerId::One, elusive));
    let before = g.state.clone();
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
    assert_eq!(g.state, before);
    play(&mut g, "EX1_603", Some(elusive));
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 1);
    assert_eq!(
        g.attack_value(InternalTarget::Minion(elusive)),
        u32::from(g.def(&"FP1_008".into()).attack) + 2
    );
}

#[test]
fn silence_clears_old_bonus_but_allows_new_enchantment_and_hypothesis_rebuild() {
    let mut g = setup();
    let berserker = minion(&mut g, PlayerId::One, "EX1_604");
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(berserker)),
        false,
        None,
        &mut Vec::new(),
    );
    play(&mut g, "EX1_607", Some(berserker));
    assert!(g.p(PlayerId::One).board[0].silenced);
    assert_eq!(
        g.attack_value(InternalTarget::Minion(berserker)),
        4,
        "new buff works but silenced damage trigger does not"
    );
    let view = g.observe(PlayerId::One);
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden(&view)).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(berserker)),
        false,
        None,
        &mut Vec::new(),
    );
    assert_eq!(g.attack_value(InternalTarget::Minion(berserker)), 2);
}

#[test]
fn buff_can_enable_zero_attack_without_resetting_swing_or_freeze_state() {
    let mut g = setup();
    let egg = minion(&mut g, PlayerId::One, "FP1_007");
    let handle = g.handle(PlayerId::One, egg);
    assert!(!g.legal_actions(PlayerId::One).iter().any(
        |a| matches!(a.action, Action::Attack {attacker: Target::Minion(h), ..} if h == handle)
    ));
    play(&mut g, "EX1_607", Some(egg));
    assert!(g.legal_actions(PlayerId::One).iter().any(
        |a| matches!(a.action, Action::Attack {attacker: Target::Minion(h), ..} if h == handle)
    ));
    let ogre = minion(&mut g, PlayerId::One, "CS2_200");
    g.pm(PlayerId::One).board[1].attacks = 1;
    g.pm(PlayerId::One).board[1].frozen = true;
    play(&mut g, "EX1_607", Some(ogre));
    assert_eq!(g.p(PlayerId::One).board[1].attacks, 1);
    assert!(g.p(PlayerId::One).board[1].frozen);
    assert_eq!(g.attack_value(InternalTarget::Minion(ogre)), 8);
}

#[test]
fn lethal_target_gains_buff_before_death_and_replacement_has_base_stats() {
    let mut g = setup();
    let cairne = minion(&mut g, PlayerId::Two, "EX1_110");
    g.pm(PlayerId::Two).board[0].damage = 4;
    let transition = play(&mut g, "EX1_607", Some(cairne));
    assert!(g.locate(cairne).is_none());
    let replacement = &g.p(PlayerId::Two).board[0];
    assert_eq!(replacement.card.card.0, "EX1_110t");
    assert_eq!(g.minion_attack(replacement), 4);
    let gain = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::AttackGained { .. }))
        .unwrap();
    let hit = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    let death = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    assert!(gain < hit && hit < death);
}

#[test]
fn direct_summon_has_no_battlecry_and_control_preserves_buff_transform_resets_it() {
    let mut g = setup();
    let ogre = minion(&mut g, PlayerId::Two, "CS2_200");
    play(&mut g, "EX1_607", Some(ogre));
    let moved = g.pm(PlayerId::Two).board.remove(0);
    g.pm(PlayerId::One).board.push(moved);
    assert_eq!(g.attack_value(InternalTarget::Minion(ogre)), 8);
    let mut events = Vec::new();
    g.summon_token(PlayerId::One, &"EX1_603".into(), 0, &mut events);
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::AttackGained(..) | Event::Damage { .. })));
    g.transform_minion(InternalTarget::Minion(ogre), &"CS2_tk1".into(), &mut events);
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[1]), 1);
}

#[test]
fn old_profiles_and_unsupported_damage_source_keywords_are_rejected() {
    let g = setup();
    for keyword in [Keyword::Poisonous, Keyword::FreezeOnDamage] {
        let mut cards = g.content.cards().clone();
        cards
            .get_mut(&"EX1_603".into())
            .unwrap()
            .keywords
            .push(keyword);
        let content =
            ContentCatalog::checked_parts(g.content.manifest().clone(), cards, "bad-source".into())
                .unwrap();
        assert!(semantics_for(&content).is_none());
    }
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v28".into();
    let content =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&content).is_none());
    let mut old = g.clone();
    let body = minion(&mut old, PlayerId::One, "EX1_604");
    old.pm(PlayerId::One).board[0].silenced = true;
    old.pm(PlayerId::One).board[0].attack_bonus = 2;
    old.content = Arc::new(game_content::tgt_slam().unwrap());
    assert_eq!(
        old.attack_value(InternalTarget::Minion(body)),
        2,
        "legacy silence reading is retained"
    );
}

#[test]
fn old_hypothesis_still_rejects_forged_attack_on_a_silenced_body() {
    let catalog = Arc::new(game_content::tgt_slam().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
    let mut g = Game::new(
        catalog.clone(),
        GameConfig {
            seed: 2,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    minion(&mut g, PlayerId::One, "EX1_604");
    g.pm(PlayerId::One).board[0].silenced = true;
    let mut view = g.observe(PlayerId::One);
    view.players[0].board[0].attack += 2;
    assert!(Game::from_hypothesis(catalog, &view, hidden(&view)).is_err());
}
