use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_watcher().unwrap());
    let classes = [Class::Mage; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_045", "EX1_045", "EX1_058", "EX1_058", "CS2_203", "CS2_203",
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
fn play(g: &mut Game, id: &str, position: u8) {
    let card = hand(g, PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(position),
            choice: None,
        },
    );
}
#[test]
fn watcher_aged_body_and_granted_charge_still_cannot_attack_and_illegal_attack_is_atomic() {
    let mut g = setup(8);
    play(&mut g, "EX1_045", 0);
    g.pm(PlayerId::One).board[0].summoned_turn = 0;
    let id = g.p(PlayerId::One).board[0].card.id;
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    g.effects(
        PlayerId::One,
        &[EffectOp::GainAttackAndCharge { attack: 2 }],
        Some(InternalTarget::Minion(id)),
        true,
        None,
        &mut vec![],
    );
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 6);
    assert!(g.p(PlayerId::One).board[0].granted_charge);
    assert!(!g.observe(PlayerId::One).players[0].board[0].can_attack);
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    let target = Target::Minion(g.handle(PlayerId::One, id));
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::Attack {
                    attacker: target,
                    defender: Target::Hero(PlayerId::Two)
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.state.rng, rng);
}
#[test]
fn watcher_with_granted_taunt_remains_unable_to_attack_but_retaliates_for_four() {
    let mut g = setup(8);
    play(&mut g, "EX1_045", 0);
    play(&mut g, "EX1_058", 1);
    let id = g.p(PlayerId::One).board[0].card.id;
    assert!(g.minion_taunt(&g.p(PlayerId::One).board[0]));
    g.pm(PlayerId::One).board[0].summoned_turn = 0;
    assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
    g.summon_token(PlayerId::Two, &"CS2_124".into(), 0, &mut vec![]);
    g.refresh_handles();
    set_active(&mut g, PlayerId::Two);
    let attacker = Target::Minion(g.handle(PlayerId::Two, g.p(PlayerId::Two).board[0].card.id));
    let defender = Target::Minion(g.handle(PlayerId::Two, id));
    assert!(!g.legal_actions(PlayerId::Two).iter().any(|a| matches!(
        a.action,
        Action::Attack {
            defender: Target::Hero(PlayerId::One),
            ..
        }
    )));
    let result = apply(&mut g, PlayerId::Two, Action::Attack { attacker, defender });
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert_eq!(g.p(PlayerId::One).board[0].damage, 3);
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { amount: 4, .. })));
}
#[test]
fn watcher_silence_removes_restriction_but_keeps_birth_age_frozen_and_attack_count_checks() {
    for (aged, spent, frozen, expected) in [
        (true, 0, false, true),
        (false, 0, false, false),
        (true, 1, false, false),
        (true, 0, true, false),
    ] {
        let mut g = setup(8);
        play(&mut g, "EX1_045", 0);
        let id = g.p(PlayerId::One).board[0].card.id;
        if aged {
            g.pm(PlayerId::One).board[0].summoned_turn = 0;
        }
        g.pm(PlayerId::One).board[0].attacks = spent;
        g.effects(
            PlayerId::One,
            &[EffectOp::Silence],
            Some(InternalTarget::Minion(id)),
            false,
            None,
            &mut vec![],
        );
        g.pm(PlayerId::One).board[0].frozen = frozen;
        assert_eq!(
            g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]),
            expected
        );
        assert_eq!(
            g.observe(PlayerId::One).players[0].board[0].can_attack,
            expected
        );
        assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 4);
        assert_eq!(g.p(PlayerId::One).board[0].attacks, spent);
    }
}
#[test]
fn watcher_generated_body_is_restricted_transform_clears_and_old_profile_rejects() {
    let mut found = false;
    for seed in 0..256 {
        let mut g = setup(seed);
        g.summon_random(PlayerId::One, Some(2), None, 0, &mut vec![]);
        if g.p(PlayerId::One).board[0].card.card.0 != "EX1_045" {
            continue;
        }
        found = true;
        g.refresh_handles();
        g.pm(PlayerId::One).board[0].summoned_turn = 0;
        let id = g.p(PlayerId::One).board[0].card.id;
        assert!(!g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
        g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut vec![]);
        assert!(g.ready(PlayerId::One, &g.p(PlayerId::One).board[0]));
        let mut m = g.content.manifest().clone();
        m.ruleset_id = "tgt-slice-rules-v59".into();
        let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
        assert!(semantics_for(&c).is_none());
        break;
    }
    assert!(found);
}
