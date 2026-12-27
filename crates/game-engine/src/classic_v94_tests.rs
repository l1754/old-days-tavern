use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
const FILLER: [&str; 7] = [
    "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120", "CS2_125",
];
pub(super) fn setup() -> Game {
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v31().unwrap()),
        GameConfig {
            seed: 31,
            classes: [Class::Druid, Class::Warrior],
            decks: [
                game_content::fixed_deck_for("classic-4944-classes-v31", Class::Druid).unwrap(),
                game_content::fixed_deck_for("classic-4944-classes-v31", Class::Warrior).unwrap(),
            ],
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
pub(super) fn fixture(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(p).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
    minion(g, p, id)
}
pub(super) fn action(card: EntityHandle, choice: Option<&str>, position: u8) -> Action {
    Action::PlayCard {
        card,
        target: None,
        position: Some(position),
        choice: choice.map(CardId::from),
    }
}
#[test]
fn cenarius_requires_his_slot_and_strict_choices_are_atomic() {
    for occupied in [0, 4, 6, 7] {
        let mut g = setup();
        for id in FILLER.iter().take(occupied) {
            fixture(&mut g, PlayerId::One, id);
        }
        let card = hand(&mut g, PlayerId::One, "EX1_573");
        let actions: Vec<_> = g
            .legal_actions(PlayerId::One)
            .into_iter()
            .map(|a| a.action)
            .filter(|a| matches!(a, Action::PlayCard{card:c,..} if *c==card))
            .collect();
        assert_eq!(
            actions.len(),
            if occupied == 7 { 0 } else { 2 * (occupied + 1) }
        );
        for pos in 0..=occupied {
            for branch in ["EX1_573a", "EX1_573b"] {
                if occupied < 7 {
                    assert!(actions.contains(&action(card, Some(branch), pos as u8)));
                }
            }
        }
        for invalid in [None, Some("EX1_160a"), Some("EX1_573t"), Some("EX1_573z")] {
            let before = g.full_information_digest();
            let forged = action(card, invalid, 0);
            assert_eq!(
                g.validate_action(PlayerId::One, &forged),
                Err(RuleError::InvalidAction)
            );
            assert!(g
                .apply(
                    PlayerId::One,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: forged
                    }
                )
                .is_err());
            assert_eq!(g.full_information_digest(), before);
        }
    }
}
#[test]
fn cenarius_buffs_only_existing_friendlies_not_self_enemy_or_future_summons() {
    let mut g = setup();
    let a = fixture(&mut g, PlayerId::One, "CS2_231");
    let enemy = fixture(&mut g, PlayerId::Two, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "EX1_573");
    let played = g.resolve(PlayerId::One, card).unwrap();
    apply(&mut g, PlayerId::One, action(card, Some("EX1_573a"), 0));
    let own = &g.p(PlayerId::One).board;
    assert_eq!(own[0].card.id, played);
    assert_eq!(
        (g.minion_attack(&own[0]), g.minion_max_health(&own[0])),
        (5, 8)
    );
    let friend = own.iter().find(|m| m.card.id == a).unwrap();
    assert_eq!(
        (g.minion_attack(friend), g.minion_max_health(friend)),
        (3, 3)
    );
    let foe = g
        .p(PlayerId::Two)
        .board
        .iter()
        .find(|m| m.card.id == enemy)
        .unwrap();
    assert_eq!((g.minion_attack(foe), g.minion_max_health(foe)), (1, 1));
    let late = fixture(&mut g, PlayerId::One, "CS2_168");
    let new = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.id == late)
        .unwrap();
    assert_eq!((g.minion_attack(new), g.minion_max_health(new)), (2, 1));
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(a)),
        false,
        None,
        &mut vec![],
    );
    let friend = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.id == a)
        .unwrap();
    assert_eq!(
        (g.minion_attack(friend), g.minion_max_health(friend)),
        (1, 1)
    );
}
#[test]
fn cenarius_summons_up_to_two_taunts_immediately_right_without_charge() {
    for open_after_parent in [0, 1, 2] {
        let mut g = setup();
        for id in FILLER.iter().take(6 - open_after_parent) {
            fixture(&mut g, PlayerId::One, id);
        }
        let card = hand(&mut g, PlayerId::One, "EX1_573");
        apply(&mut g, PlayerId::One, action(card, Some("EX1_573b"), 0));
        let board = &g.p(PlayerId::One).board;
        assert_eq!(board[0].card.card.0, "EX1_573");
        assert_eq!(
            board.iter().filter(|m| m.card.card.0 == "EX1_573t").count(),
            open_after_parent
        );
        for m in board.iter().skip(1).take(open_after_parent) {
            assert_eq!(m.card.card.0, "EX1_573t");
            assert!(g.minion_taunt(m));
            assert!(!g.minion_charge(PlayerId::One, m));
            assert!(!m.expires_this_turn);
        }
        assert!(!board
            .iter()
            .any(|m| ["EX1_158t", "EX1_tk9"].contains(&m.card.card.0.as_str())));
    }
}
