use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_shattered_sun().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Warrior {
            &[
                "EX1_019", "EX1_019", "CS2_104", "CS2_182", "GVG_091", "EX1_010", "CS2_231",
                "FP1_013",
            ]
        } else {
            &["EX1_019", "EX1_019", "CS2_182", "CS2_231"]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while deck.len() < 30
                && deck.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                deck.push(c.card_id.clone());
            }
        }
        deck
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(g: &mut Game, target: Option<EntityId>, position: u8) -> Transition {
    let card = hand(g, PlayerId::One, "EX1_019");
    let target = target.map(|id| Target::Minion(g.handle(PlayerId::One, id)));
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: Some(position),
            choice: None,
        },
    )
}
fn hidden(v: &PlayerObservation) -> HiddenHypothesis {
    HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); v.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); v.players[v.viewer.other().index()].hand_count],
        simulation_seed: 1,
    }
}
#[test]
fn empty_board_battlecry_has_no_self_target_and_second_cleric_buffs_the_first() {
    let mut g = setup(1);
    let card = hand(&mut g, PlayerId::One, "EX1_019");
    let before = g.full_information_digest();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Minion(card)),
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    let first = g.p(PlayerId::One).board[0].card.id;
    let v = g.observe(PlayerId::One);
    assert_eq!(
        (v.players[0].board[0].attack, v.players[0].board[0].health),
        (3, 2)
    );
    assert!(!v.players[0].board[0].can_attack);
    play(&mut g, Some(first), 1);
    let v = g.observe(PlayerId::One);
    assert_eq!(
        (v.players[0].board[0].attack, v.players[0].board[0].health),
        (4, 3)
    );
}
#[test]
fn existing_friendly_requires_target_and_battlecry_ignores_magic_protection_and_own_stealth() {
    let mut g = setup(2);
    let shield = minion(&mut g, PlayerId::One, "GVG_091");
    let stealth = minion(&mut g, PlayerId::One, "EX1_010");
    let enemy = minion(&mut g, PlayerId::Two, "CS2_182");
    let card = hand(&mut g, PlayerId::One, "EX1_019");
    let choices = g.effect_target_choices(g.def(&"EX1_019".into()), PlayerId::One);
    assert_eq!(choices.len(), 2);
    for id in [shield, stealth] {
        assert!(choices.contains(&Some(Target::Minion(g.handle(PlayerId::One, id)))));
    }
    for target in [
        None,
        Some(Target::Hero(PlayerId::One)),
        Some(Target::Minion(g.handle(PlayerId::One, enemy))),
    ] {
        let before = g.full_information_digest();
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
        assert_eq!(g.full_information_digest(), before);
    }
    play(&mut g, Some(shield), 0);
    let (_, i) = g.locate(shield).unwrap();
    assert_eq!(g.p(PlayerId::One).board[i].health_bonus, 1);
}
#[test]
fn every_placement_keeps_the_original_target_and_empty_battlecry_never_invents_a_target() {
    for position in 0..3 {
        let mut g = setup(3);
        let id = minion(&mut g, PlayerId::One, "CS2_182");
        minion(&mut g, PlayerId::One, "GVG_091");
        play(&mut g, Some(id), position);
        assert_eq!(
            g.p(PlayerId::One).board[position as usize].card.card.0,
            "EX1_019"
        );
        let (_, i) = g.locate(id).unwrap();
        assert_eq!(g.p(PlayerId::One).board[i].health_bonus, 1);
    }
}
#[test]
fn full_board_cannot_play_cleric_and_summoning_or_revival_does_not_execute_battlecry() {
    let mut g = setup(4);
    let mut e = vec![];
    for _ in 0..7 {
        g.summon_token(PlayerId::One, &"CS2_231".into(), 7, &mut e);
    }
    g.refresh_handles();
    let card = hand(&mut g, PlayerId::One, "EX1_019");
    assert!(!g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action,Action::PlayCard{card:c,..}if c==card)));
    let mut g = setup(5);
    minion(&mut g, PlayerId::One, "CS2_182");
    g.summon_token(PlayerId::One, &"EX1_019".into(), 1, &mut e);
    let cleric = g.p(PlayerId::One).board[1].card.id;
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 0);
    minion(&mut g, PlayerId::One, "FP1_013");
    g.checkpoint_with_destroyed(&mut e, &[cleric]);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .all(|m| m.health_bonus == 0 && m.attack_bonus == 0));
}
#[test]
fn rampage_three_plus_battlecry_one_rebuilds_and_silences_with_exact_health_clamp() {
    let mut g = setup(6);
    let id = minion(&mut g, PlayerId::One, "CS2_182");
    g.pm(PlayerId::One).board[0].damage = 1;
    let card = hand(&mut g, PlayerId::One, "CS2_104");
    let target = Some(Target::Minion(g.handle(PlayerId::One, id)));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    );
    play(&mut g, Some(id), 1);
    let v = g.observe(PlayerId::One);
    assert_eq!(
        (
            v.players[0].board[0].attack,
            v.players[0].board[0].health,
            v.players[0].board[0].max_health
        ),
        (8, 8, 9)
    );
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &v, hidden(&v))
            .unwrap()
            .observe(PlayerId::One),
        v
    );
    let mut e = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    let v = g.observe(PlayerId::One);
    assert_eq!(
        (
            v.players[0].board[0].attack,
            v.players[0].board[0].health,
            v.players[0].board[0].max_health
        ),
        (4, 5, 5)
    );
}
#[test]
fn older_health_profile_rejects_friendly_battlecry() {
    let g = setup(7);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v37".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}

#[test]
fn enemy_only_board_does_not_force_a_target_or_buff_the_enemy() {
    let mut g = setup(8);
    minion(&mut g, PlayerId::Two, "CS2_182");
    play(&mut g, None, 0);
    assert_eq!(g.p(PlayerId::Two).board[0].health_bonus, 0);
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 0);
}
