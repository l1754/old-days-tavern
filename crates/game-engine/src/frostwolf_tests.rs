use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::classic_frostwolf().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = vec!["CS2_226".into(), "CS2_226".into()];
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
            seed: 4,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(g: &mut Game, position: u8) -> EntityId {
    let card = hand(g, PlayerId::One, "CS2_226");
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
    g.p(PlayerId::One).board[usize::from(position)].card.id
}
#[test]
fn frostwolf_counts_other_friendlies_once_at_every_position_ignoring_enemies() {
    for count in [0, 1, 6] {
        for position in 0..=count {
            let mut g = setup();
            let mut events = vec![];
            for _ in 0..count {
                g.summon_token(PlayerId::One, &"CS2_120".into(), 0, &mut events);
            }
            for _ in 0..3 {
                g.summon_token(PlayerId::Two, &"CS2_120".into(), 0, &mut events);
            }
            let rng = g.state.rng.clone();
            let id = play(&mut g, position as u8);
            let (_, i) = g.locate(id).unwrap();
            let m = &g.p(PlayerId::One).board[i];
            assert_eq!(
                (g.minion_attack(m), g.minion_max_health(m), m.damage),
                (4 + count as u32, 4 + count as u32, 0)
            );
            assert_eq!(g.state.rng, rng);
            let others: Vec<_> = g
                .p(PlayerId::One)
                .board
                .iter()
                .filter(|m| m.card.id != id)
                .map(|m| m.card.id)
                .collect();
            g.checkpoint_with_destroyed(&mut events, &others);
            let m = &g.p(PlayerId::One).board[0];
            assert_eq!(
                (g.minion_attack(m), g.minion_max_health(m)),
                (4 + count as u32, 4 + count as u32)
            );
        }
    }
}
#[test]
fn frostwolf_silence_obeys_existing_health_clamp_and_control_preserves_bonuses() {
    for (damage, remaining) in [(2, 4), (7, 3)] {
        let mut g = setup();
        let mut e = vec![];
        for _ in 0..6 {
            g.summon_token(PlayerId::One, &"CS2_120".into(), 0, &mut e);
        }
        let id = play(&mut g, 0);
        let others: Vec<_> = g
            .p(PlayerId::One)
            .board
            .iter()
            .filter(|m| m.card.id != id)
            .map(|m| m.card.id)
            .collect();
        g.checkpoint_with_destroyed(&mut e, &others);
        g.take_control(PlayerId::Two, &mut e);
        let m = &g.p(PlayerId::Two).board[0];
        assert_eq!((g.minion_attack(m), g.minion_max_health(m)), (10, 10));
        g.damage(InternalTarget::Minion(id), damage, None, &mut e);
        g.effects(
            PlayerId::One,
            &[EffectOp::Silence],
            Some(InternalTarget::Minion(id)),
            false,
            None,
            &mut e,
        );
        let m = &g.p(PlayerId::Two).board[0];
        assert_eq!(
            (
                g.minion_attack(m),
                g.minion_max_health(m),
                g.minion_max_health(m) - m.damage
            ),
            (4, 4, remaining)
        );
    }
}
#[test]
fn frostwolf_summon_transform_do_not_run_battlecry_and_invalid_target_is_atomic() {
    let mut g = setup();
    let mut e = vec![];
    g.summon_token(PlayerId::One, &"CS2_120".into(), 0, &mut e);
    g.summon_token(PlayerId::One, &"CS2_226".into(), 0, &mut e);
    let id = g.p(PlayerId::One).board[0].card.id;
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 0);
    g.effects_from(
        PlayerId::One,
        &[EffectOp::BuffSelfForOtherFriendlyMinions],
        None,
        false,
        Some(id),
        None,
        &mut e,
    );
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 1);
    assert!(!e
        .iter()
        .any(|e| matches!(e, Event::Damage { .. } | Event::Heal { .. })));
    g.transform_minion(InternalTarget::Minion(id), &"CS2_226".into(), &mut e);
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 0);
    let card = hand(&mut g, PlayerId::One, "CS2_226");
    let before = g.full_information_digest();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::Two)),
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "classic-slice-rules-v48".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
}
