use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::tgt_commanding_shout().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "NEW1_036", "NEW1_036", "CS2_231", "EX1_007", "CS2_181", "CS2_196",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                d.push(c.card_id.clone());
            }
        }
        d
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 1,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn spawn(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    g.summon_token(p, &id.into(), g.p(p).board.len(), &mut vec![]);
    g.refresh_handles();
    g.p(p).board.last().unwrap().card.id
}
fn shout(g: &mut Game) {
    g.effects(
        PlayerId::One,
        &[EffectOp::CommandingShout],
        None,
        true,
        None,
        &mut vec![],
    );
}
fn play(g: &mut Game, id: &str) {
    let card = hand(g, PlayerId::One, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion)
        .then_some(g.p(PlayerId::One).board.len() as u8);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    );
}
#[test]
fn commanding_shout_draws_on_empty_board_and_prevents_only_actual_damage() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "NEW1_036");
    let deck = g.p(PlayerId::One).deck.len();
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 1);
    assert!(g.p(PlayerId::One).commanding_shout);
    let id = spawn(&mut g, PlayerId::One, "EX1_007");
    assert!(!g.p(PlayerId::One).board[0].minimum_health_one);
    g.checkpoint(&mut vec![]);
    assert!(g.p(PlayerId::One).board[0].minimum_health_one);
    let mut events = vec![];
    let deck = g.p(PlayerId::One).deck.len();
    assert!(g.damage(InternalTarget::Minion(id), 10, None, &mut events));
    assert_eq!(g.p(PlayerId::One).board[0].damage, 2);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 1);
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Damage { amount: 2, .. })));
    events.clear();
    assert!(!g.damage(InternalTarget::Minion(id), 10, None, &mut events));
    assert!(events.is_empty());
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 1);
}
#[test]
fn commanding_shout_played_self_damage_is_protected_before_battlecry_and_tokens_defer() {
    let mut g = setup();
    shout(&mut g);
    play(&mut g, "CS2_181");
    let m = &g.p(PlayerId::One).board[0];
    assert!(m.minimum_health_one);
    assert_eq!(m.damage, 4);
    play(&mut g, "CS2_196");
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .all(|m| m.minimum_health_one));
    assert!(g.state.pending_shout_summons.is_empty());
    // A child created inside an unfinished phase is unprotected until its checkpoint.
    let token = spawn(&mut g, PlayerId::One, "CS2_231");
    assert!(!g.p(PlayerId::One).board.last().unwrap().minimum_health_one);
    g.damage(InternalTarget::Minion(token), 1, None, &mut vec![]);
    g.checkpoint(&mut vec![]);
    assert!(g.locate(token).is_none()); // applying the later enchantment cannot heal a lethal hit
}
#[test]
fn commanding_shout_silence_control_transform_and_second_cast() {
    let mut g = setup();
    let id = spawn(&mut g, PlayerId::One, "CS2_231");
    shout(&mut g);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut vec![],
    );
    assert!(!g.p(PlayerId::One).board[0].minimum_health_one);
    assert!(g.p(PlayerId::One).commanding_shout);
    shout(&mut g);
    assert!(g.p(PlayerId::One).board[0].minimum_health_one);
    g.take_control(PlayerId::Two, &mut vec![]);
    assert!(g.p(PlayerId::Two).board[0].minimum_health_one);
    let stolen = spawn(&mut g, PlayerId::Two, "CS2_231");
    g.checkpoint(&mut vec![]);
    assert!(!g.p(PlayerId::Two).board[1].minimum_health_one);
    g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut vec![]);
    assert!(!g.p(PlayerId::Two).board[0].minimum_health_one);
    assert!(g.locate(stolen).is_some_and(|(p, _)| p == PlayerId::Two));
    // Golem dies first, its enemy token is stolen by the later Sylvanas
    // deathrattle, then the delayed summon event reads its latest controller.
    let mut g = setup();
    let golem = spawn(&mut g, PlayerId::Two, "EX1_556");
    let sylvanas = spawn(&mut g, PlayerId::One, "EX1_016");
    shout(&mut g);
    g.checkpoint_with_destroyed(&mut vec![], &[golem, sylvanas]);
    assert_eq!(g.p(PlayerId::One).board.len(), 1);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "skele21");
    assert!(g.p(PlayerId::One).board[0].minimum_health_one);
}
#[test]
fn commanding_shout_deathrattle_revival_and_expiration_clear_both_boards() {
    let mut g = setup();
    let golem = spawn(&mut g, PlayerId::One, "EX1_556");
    spawn(&mut g, PlayerId::One, "FP1_013");
    shout(&mut g);
    g.checkpoint_with_destroyed(&mut vec![], &[golem]);
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "skele21" && m.minimum_health_one));
    g.end_of_turn_triggers(PlayerId::One, &mut vec![]);
    g.resolve_shout_summons();
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_556" && m.minimum_health_one));
    g.refresh_handles();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert!(g.state.pending_shout_summons.is_empty());
    assert!(g
        .state
        .players
        .iter()
        .all(|p| !p.commanding_shout && p.board.iter().all(|m| !m.minimum_health_one)));
}
#[test]
fn commanding_shout_shield_then_floor_prevents_zero_hit_poison_and_freeze() {
    for source in ["EX1_170", "CS2_033"] {
        for health in [1, 2] {
            let mut g = setup();
            let target = spawn(&mut g, PlayerId::One, "EX1_007");
            shout(&mut g);
            g.pm(PlayerId::One).board[0].damage = 3 - health;
            let attacker = spawn(&mut g, PlayerId::Two, source);
            g.pm(PlayerId::One).board[0].summoned_turn = 0;
            g.refresh_handles();
            let a = g.handle(PlayerId::One, target);
            let d = g.handle(PlayerId::One, attacker);
            apply(
                &mut g,
                PlayerId::One,
                Action::Attack {
                    attacker: Target::Minion(a),
                    defender: Target::Minion(d),
                },
            );
            assert_eq!(
                g.locate(target).is_none(),
                source == "EX1_170" && health == 2
            );
            if let Some((p, i)) = g.locate(target) {
                assert_eq!(g.p(p).board[i].frozen, source == "CS2_033" && health == 2);
            }
        }
    }
    let mut g = setup();
    let id = spawn(&mut g, PlayerId::One, "CS2_231");
    shout(&mut g);
    g.pm(PlayerId::One).board[0].divine_shield = true;
    let mut events = vec![];
    assert!(!g.damage(InternalTarget::Minion(id), 5, None, &mut events));
    assert!(matches!(events.as_slice(), [Event::ShieldLost(..)]));
    assert!(!g.damage(InternalTarget::Minion(id), 5, None, &mut vec![]));
}
#[test]
fn commanding_shout_illegal_target_is_atomic_old_rules_reject_and_fatigue_still_kills_hero() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "NEW1_036");
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::One)),
                    position: None,
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.state.rng, rng);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v63".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
    g.pm(PlayerId::One).deck.clear();
    g.pm(PlayerId::One).health = 1;
    shout(&mut g);
    assert_eq!(g.state.outcome, Some(Outcome::Winner(PlayerId::Two)));
}

#[test]
fn commanding_shout_group_damage_counts_positive_hits_and_slam_still_draws_on_survival() {
    let mut g = setup();
    let acolyte = spawn(&mut g, PlayerId::One, "EX1_007");
    let smith = spawn(&mut g, PlayerId::One, "EX1_402");
    let berserker = spawn(&mut g, PlayerId::One, "EX1_604");
    shout(&mut g);
    g.pm(PlayerId::One).board[0].damage = 2;
    let targets = [acolyte, smith, berserker].map(InternalTarget::Minion);
    let deck = g.p(PlayerId::One).deck.len();
    let mut events = vec![];
    g.damage_batch(&targets, 2, None, &mut events);
    assert_eq!(g.p(PlayerId::One).armor, 2);
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[2]), 4);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck); // blocked Acolyte hit did not draw
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Damage { .. }))
            .count(),
        2
    );
    g.effects(
        PlayerId::One,
        &[EffectOp::DamageAndDrawIfSurvives { amount: 2 }],
        Some(InternalTarget::Minion(acolyte)),
        true,
        None,
        &mut vec![],
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 1); // Slam draws for a surviving target even when damage is prevented
    assert_eq!(g.p(PlayerId::One).armor, 2);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 2);
}
