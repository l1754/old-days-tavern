use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_alexstrasza().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = ["EX1_561", "EX1_563", "EX1_020"]
            .into_iter()
            .map(Into::into)
            .collect();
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
fn play(g: &mut Game, target: Target) -> Transition {
    let card = hand(g, PlayerId::One, "EX1_561");
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: Some(0),
            choice: None,
        },
    )
}
#[test]
fn remaining_health_sets_both_heroes_up_or_down_without_touching_armor_or_maximum() {
    for target in PlayerId::ALL {
        for initial in [1, 15, 30] {
            let mut g = setup(1);
            g.pm(target).health = initial;
            g.pm(target).armor = 22;
            minion(&mut g, PlayerId::One, "EX1_563");
            let t = play(&mut g, Target::Hero(target));
            assert_eq!((g.p(target).health, g.p(target).armor), (15, 22));
            assert_eq!(g.p(target.other()).health, 30);
            assert_eq!(t.events.iter().filter(|e|matches!(e,PlayerEvent::HeroHealthSet{player,health:15}if *player==target)).count(),usize::from(initial!=15));
            assert!(!t
                .events
                .iter()
                .any(|e| matches!(e, PlayerEvent::Damaged { .. } | PlayerEvent::Healed { .. })));
            for viewer in PlayerId::ALL {
                assert_eq!(g.observe(viewer).players[target.index()].health, 15);
            }
            assert_eq!(g.p(PlayerId::One).mana, 1);
        }
    }
}
#[test]
fn only_both_heroes_are_legal_and_invalid_targets_are_atomic() {
    let mut g = setup(2);
    let id = minion(&mut g, PlayerId::One, "EX1_020");
    let card = hand(&mut g, PlayerId::One, "EX1_561");
    let choices = g
        .legal_actions(PlayerId::One)
        .into_iter()
        .filter(|a| matches!(a.action,Action::PlayCard{card:c,..}if c==card))
        .collect::<Vec<_>>();
    assert_eq!(choices.len(), 4); // Two hero targets at each of two board positions.
    assert!(choices.iter().all(|a| matches!(
        a.action,
        Action::PlayCard {
            target: Some(Target::Hero(_)),
            ..
        }
    )));
    for target in [None, Some(Target::Minion(g.handle(PlayerId::One, id)))] {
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
}
#[test]
fn random_summoning_alexstrasza_only_creates_body_without_battlecry() {
    let mut g = setup(3);
    g.pm(PlayerId::One).health = 7;
    let mut events = vec![];
    g.summon_random(PlayerId::One, Some(9), None, 0, &mut events);
    assert_eq!(g.p(PlayerId::One).board[0].card.card.0, "EX1_561");
    assert_eq!(
        (g.p(PlayerId::One).health, g.p(PlayerId::Two).health),
        (7, 30)
    );
    assert!(!events.iter().any(|e| matches!(e, Event::HeroHealthSet(..))));
}
#[test]
fn old_rules_reject_new_hero_health_primitive_and_repeated_runs_match() {
    let a = setup(9);
    let mut manifest = a.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v38".into();
    let bad = Arc::new(
        ContentCatalog::checked_parts(manifest, a.content.cards().clone(), "bad".into()).unwrap(),
    );
    assert!(matches!(
        Game::new(
            bad,
            GameConfig {
                seed: 1,
                classes: [Class::Mage, Class::Warrior],
                decks: [vec![], vec![]]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut a = setup(11);
    let mut b = setup(11);
    let ta = play(&mut a, Target::Hero(PlayerId::Two));
    let tb = play(&mut b, Target::Hero(PlayerId::Two));
    assert_eq!(ta.events, tb.events);
    assert_eq!(a.full_information_digest(), b.full_information_digest());
}
