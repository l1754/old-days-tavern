use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::classic_battle_rage().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = ["EX1_392", "EX1_392", "CS2_200", "CS2_200", "EX1_032"]
            .into_iter()
            .map(Into::into)
            .collect();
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
fn rage(g: &mut Game, card: EntityHandle) -> Transition {
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    )
}
fn two_damaged(g: &mut Game) {
    minion(g, PlayerId::One, "CS2_200");
    minion(g, PlayerId::One, "CS2_200");
    for m in &mut g.pm(PlayerId::One).board {
        m.damage = 1;
    }
}
#[test]
fn counts_only_damaged_friendly_characters_and_does_not_use_armor_as_damage() {
    let mut g = setup();
    two_damaged(&mut g);
    minion(&mut g, PlayerId::One, "EX1_032");
    g.pm(PlayerId::One).board[2].divine_shield = false;
    minion(&mut g, PlayerId::Two, "CS2_200");
    g.pm(PlayerId::Two).board[0].damage = 1;
    g.pm(PlayerId::One).armor = 4;
    let card = hand(&mut g, PlayerId::One, "EX1_392");
    let deck = g.p(PlayerId::One).deck.len();
    let rng = g.state.rng.clone();
    let result = rage(&mut g, card);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 2);
    assert_eq!(g.state.rng, rng);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(
                e,
                PlayerEvent::Drawn {
                    player: PlayerId::One,
                    ..
                }
            ))
            .count(),
        2
    );
    let mut g = setup();
    two_damaged(&mut g);
    g.pm(PlayerId::One).health = 29;
    let card = hand(&mut g, PlayerId::One, "EX1_392");
    let deck = g.p(PlayerId::One).deck.len();
    rage(&mut g, card);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 3);
}
#[test]
fn undamaged_board_allows_zero_draw_cast_but_invalid_target_fails_atomically() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "EX1_392");
    let before = g.full_information_digest();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::Two)),
                    position: None,
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    let deck = g.p(PlayerId::One).deck.len();
    let hand_before = g.p(PlayerId::One).hand.len();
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
    assert_eq!(g.p(PlayerId::One).deck.len(), deck);
    assert_eq!(g.p(PlayerId::One).hand.len(), hand_before - 1);
    assert_eq!(g.p(PlayerId::One).mana, 8);
}
#[test]
fn draw_count_is_snapshotted_and_fatal_fatigue_does_not_cancel_remaining_draws() {
    for health in [30, 1] {
        let mut g = setup();
        two_damaged(&mut g);
        let card = hand(&mut g, PlayerId::One, "EX1_392");
        g.pm(PlayerId::One).health = health;
        let remaining = std::mem::take(&mut g.pm(PlayerId::One).deck);
        g.pm(PlayerId::One).graveyard.extend(remaining);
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
        let count = if health == 30 { 2 } else { 3 };
        assert_eq!(g.p(PlayerId::One).fatigue, count);
        assert_eq!(
            g.p(PlayerId::One).health,
            health - (count * (count + 1) / 2) as i32
        );
        if health == 1 {
            assert_eq!(
                g.observe(PlayerId::One).outcome,
                Some(Outcome::Winner(PlayerId::Two))
            );
        }
    }
}
#[test]
fn a_full_hand_burns_excess_draws_without_changing_the_snapshotted_count() {
    let mut g = setup();
    two_damaged(&mut g);
    g.pm(PlayerId::One).health = 29;
    hand(&mut g, PlayerId::One, "EX1_392");
    while g.p(PlayerId::One).hand.len() < 10 {
        let next = g.pm(PlayerId::One).deck.pop().unwrap();
        g.pm(PlayerId::One).hand.push(next);
    }
    g.refresh_handles();
    let card_id = g
        .p(PlayerId::One)
        .hand
        .iter()
        .find(|c| c.card.0 == "EX1_392")
        .unwrap()
        .id;
    let card = g.handle(PlayerId::One, card_id);
    let deck = g.p(PlayerId::One).deck.len();
    let result = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 3);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| matches!(
                e,
                PlayerEvent::Burned {
                    player: PlayerId::One,
                    ..
                }
            ))
            .count(),
        2
    );
}
#[test]
fn public_hypothesis_rebuilds_draw_eligibility_and_old_profiles_reject_the_effect() {
    let mut g = setup();
    two_damaged(&mut g);
    hand(&mut g, PlayerId::One, "EX1_392");
    g.pm(PlayerId::One).health = 29;
    let view = g.observe(PlayerId::One);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        simulation_seed: 1,
    };
    let rebuilt = Game::from_hypothesis(g.content.clone(), &view, hidden).unwrap();
    assert_eq!(rebuilt.observe(PlayerId::One), view);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v24".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}
