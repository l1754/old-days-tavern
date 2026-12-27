use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

const FILLER: [&str; 15] = [
    "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120", "CS2_125", "CS2_124",
    "CS2_182", "CS2_179", "CS2_200", "CS2_189", "EX1_011", "CS2_131", "CS2_150",
];
fn deck(extra: &[&str]) -> Vec<CardId> {
    let mut cards: Vec<CardId> = FILLER[..(30 - extra.len()) / 2]
        .iter()
        .flat_map(|id| [CardId::from(*id), CardId::from(*id)])
        .collect();
    cards.extend(extra.iter().map(|s| CardId::from(*s)));
    cards
}
fn setup() -> Game {
    let catalog = Arc::new(game_content::classic_classes_v28().unwrap());
    let mut g = Game::new(
        catalog,
        GameConfig {
            seed: 28,
            classes: [Class::Druid, Class::Warrior],
            decks: [
                deck(&[
                    "EX1_160", "EX1_160", "EX1_155", "EX1_155", "NEW1_008", "NEW1_008",
                ]),
                deck(&["NEW1_023", "EX1_110"]),
            ],
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(
    card: EntityHandle,
    branch: Option<&str>,
    target: Option<Target>,
    position: Option<u8>,
) -> Action {
    Action::PlayCard {
        card,
        target,
        position,
        choice: branch.map(CardId::from),
    }
}
fn offered(g: &Game, card: EntityHandle) -> Vec<Action> {
    g.legal_actions(PlayerId::One)
        .into_iter()
        .map(|a| a.action)
        .filter(|a| matches!(a, Action::PlayCard { card: c, .. } if *c == card))
        .collect()
}
#[test]
fn power_of_wild_panther_empty_and_full_board_branch_capacity() {
    let mut g = setup();
    let first = hand(&mut g, PlayerId::One, "EX1_160");
    assert_eq!(
        offered(&g, first),
        vec![
            play(first, Some("EX1_160a"), None, None),
            play(first, Some("EX1_160b"), None, None)
        ]
    );
    apply(
        &mut g,
        PlayerId::One,
        play(first, Some("EX1_160a"), None, None),
    );
    let panther = &g.p(PlayerId::One).board[0];
    assert_eq!(
        (
            panther.card.card.0.as_str(),
            g.minion_attack(panther),
            g.minion_max_health(panther)
        ),
        ("EX1_160t", 3, 2)
    );
    let second = hand(&mut g, PlayerId::One, "EX1_160");
    for id in [
        "CS2_231", "CS2_168", "CS1_042", "CS2_171", "CS2_172", "CS2_120",
    ] {
        minion(&mut g, PlayerId::One, id);
    }
    assert_eq!(g.p(PlayerId::One).board.len(), 7);
    assert_eq!(
        offered(&g, second),
        vec![play(second, Some("EX1_160b"), None, None)]
    );
    let digest = g.full_information_digest();
    assert!(matches!(
        g.validate_action(PlayerId::One, &play(second, Some("EX1_160a"), None, None)),
        Err(RuleError::InvalidAction)
    ));
    assert_eq!(digest, g.full_information_digest());
    apply(
        &mut g,
        PlayerId::One,
        play(second, Some("EX1_160b"), None, None),
    );
    assert_eq!(g.p(PlayerId::One).board[0].attack_bonus, 1);
    assert!(g.p(PlayerId::One).board.iter().all(|m| m.health_bonus == 1));
}
#[test]
fn power_of_wild_only_buffs_current_friendly_minions_and_silence_removes_it() {
    let mut g = setup();
    let friend = minion(&mut g, PlayerId::One, "CS2_231");
    let enemy = minion(&mut g, PlayerId::Two, "CS2_120");
    let card = hand(&mut g, PlayerId::One, "EX1_160");
    apply(
        &mut g,
        PlayerId::One,
        play(card, Some("EX1_160b"), None, None),
    );
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 1);
    assert_eq!(g.p(PlayerId::Two).board[0].health_bonus, 0);
    let later = minion(&mut g, PlayerId::One, "CS2_168");
    assert_eq!(
        g.locate(later).map(|(p, i)| g.p(p).board[i].health_bonus),
        Some(0)
    );
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(friend)),
        true,
        None,
        &mut vec![],
    );
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 0);
    assert!(g.locate(enemy).is_some());
}
#[test]
fn mark_of_nature_both_sides_targeting_and_damage_preservation() {
    let mut g = setup();
    let enemy = minion(&mut g, PlayerId::Two, "CS2_120");
    let friend = minion(&mut g, PlayerId::One, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "EX1_155");
    let et = Some(Target::Minion(g.handle(PlayerId::One, enemy)));
    let ft = Some(Target::Minion(g.handle(PlayerId::One, friend)));
    for branch in ["EX1_155a", "EX1_155b"] {
        for target in [et, ft] {
            assert!(offered(&g, card).contains(&play(card, Some(branch), target, None)));
        }
    }
    assert!(g
        .validate_action(
            PlayerId::One,
            &play(
                card,
                Some("EX1_155a"),
                Some(Target::Hero(PlayerId::One)),
                None
            )
        )
        .is_err());
    apply(
        &mut g,
        PlayerId::One,
        play(card, Some("EX1_155a"), et, None),
    );
    assert_eq!(g.p(PlayerId::Two).board[0].attack_bonus, 4);
    let second = hand(&mut g, PlayerId::One, "EX1_155");
    g.pm(PlayerId::One).board[0].damage = 1;
    apply(
        &mut g,
        PlayerId::One,
        play(second, Some("EX1_155b"), ft, None),
    );
    let body = &g.p(PlayerId::One).board[0];
    assert_eq!(
        (body.damage, body.health_bonus, body.granted_taunt),
        (1, 4, true)
    );
}
#[test]
fn ancient_draw_two_and_heal_character_with_placement() {
    let mut g = setup();
    let first = hand(&mut g, PlayerId::One, "NEW1_008");
    g.pm(PlayerId::One).health = 22;
    let actions = offered(&g, first);
    assert!(actions.contains(&play(first, Some("NEW1_008a"), None, Some(0))));
    for hero in PlayerId::ALL {
        assert!(actions.contains(&play(
            first,
            Some("NEW1_008b"),
            Some(Target::Hero(hero)),
            Some(0)
        )));
    }
    let hand_before = g.p(PlayerId::One).hand.len();
    apply(
        &mut g,
        PlayerId::One,
        play(first, Some("NEW1_008a"), None, Some(0)),
    );
    assert_eq!(g.p(PlayerId::One).hand.len(), hand_before + 1);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "NEW1_008");
    g.pm(PlayerId::One).mana = 10;
    let second = hand(&mut g, PlayerId::One, "NEW1_008");
    apply(
        &mut g,
        PlayerId::One,
        play(
            second,
            Some("NEW1_008b"),
            Some(Target::Hero(PlayerId::One)),
            Some(1),
        ),
    );
    assert_eq!(g.p(PlayerId::One).health, 27);
    assert_eq!(g.p(PlayerId::One).board.len(), 2);
}
#[test]
fn mark_and_lore_respect_stealth_elusive_and_heal_enemy_hero() {
    let mut g = setup();
    let elusive = minion(&mut g, PlayerId::Two, "NEW1_023");
    let stealth = minion(&mut g, PlayerId::Two, "EX1_110");
    g.pm(PlayerId::Two).board[1].stealth = true;
    let own = minion(&mut g, PlayerId::One, "CS2_231");
    let mark = hand(&mut g, PlayerId::One, "EX1_155");
    let lore = hand(&mut g, PlayerId::One, "NEW1_008");
    for card in [mark, lore] {
        let branches = if card == mark {
            ["EX1_155a", "EX1_155b"]
        } else {
            ["NEW1_008b", "NEW1_008b"]
        };
        let position = (card == lore).then_some(1);
        let actions = offered(&g, card);
        for id in [elusive, stealth] {
            assert!(!actions.contains(&play(
                card,
                Some(branches[0]),
                Some(Target::Minion(g.handle(PlayerId::One, id))),
                position
            )));
        }
        assert!(actions.contains(&play(
            card,
            Some(branches[1]),
            Some(Target::Minion(g.handle(PlayerId::One, own))),
            position
        )));
    }
    g.pm(PlayerId::Two).health = 19;
    apply(
        &mut g,
        PlayerId::One,
        play(
            lore,
            Some("NEW1_008b"),
            Some(Target::Hero(PlayerId::Two)),
            Some(1),
        ),
    );
    assert_eq!(g.p(PlayerId::Two).health, 24);
}

#[test]
fn forged_branches_are_atomic_and_old_v90_refuses_new_shapes() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "EX1_160");
    for branch in [None, Some("EX1_160z"), Some("NEW1_008a"), Some("EX1_160t")] {
        let action = play(card, branch, None, None);
        let before = g.full_information_digest();
        assert!(g.validate_action(PlayerId::One, &action).is_err());
        assert!(g
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action
                }
            )
            .is_err());
        assert_eq!(g.full_information_digest(), before);
    }
    let v27 = game_content::classic_classes_v27().unwrap();
    let v28 = game_content::classic_classes_v28().unwrap();
    assert_eq!(semantics_for(&v27), Some("engine-slice-v90"));
    assert_eq!(semantics_for(&v28), Some("engine-slice-v91"));
    let mut old = v28.manifest().clone();
    old.ruleset_id = "classic-slice-rules-v90".into();
    assert_eq!(
        ContentCatalog::checked_parts(old, v28.cards().clone(), "test".into()).unwrap_err(),
        "invalid Choose One branch metadata"
    );
    for branch in [
        "EX1_160a",
        "EX1_160b",
        "EX1_155a",
        "EX1_155b",
        "NEW1_008a",
        "NEW1_008b",
    ] {
        assert!(v28.card(&branch.into()).is_none());
        let deck = vec![CardId::from(branch); 30];
        assert!(inspect_deck(&v28, Class::Druid, &deck)
            .iter()
            .any(|issue| matches!(issue, DeckIssue::UnknownCard { .. })));
    }
    assert!(
        inspect_deck(&v28, Class::Druid, &vec!["EX1_160t".into(); 30])
            .iter()
            .any(|issue| matches!(issue, DeckIssue::UnavailableCard { .. }))
    );
}
