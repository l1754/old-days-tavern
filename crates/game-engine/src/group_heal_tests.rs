use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_group_heal().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "DS1_055", "EX1_007", "EX1_007", "EX1_402", "EX1_402", "EX1_604", "EX1_604", "EX1_400",
            "CS2_114", "CS2_231", "CS2_231", "EX1_008",
        ]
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

#[test]
fn group_heal_battlecry_uses_dynamic_health_and_friendly_only_and_no_spell_power() {
    let mut g = setup();
    let mut e = Vec::new();
    for (owner, id) in [
        (PlayerId::One, "EX1_393"),
        (PlayerId::One, "EX1_399"),
        (PlayerId::One, "EX1_563"),
        (PlayerId::One, "EX1_412"),
        (PlayerId::Two, "EX1_393"),
    ] {
        g.summon_token(owner, &id.into(), 0, &mut e);
    }
    let a = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "EX1_393")
        .unwrap()
        .card
        .id;
    let b = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "EX1_399")
        .unwrap()
        .card
        .id;
    let w = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "EX1_412")
        .unwrap()
        .card
        .id;
    g.damage(InternalTarget::Minion(w), 1, None, &mut e);
    let (p, i) = g.locate(w).unwrap();
    g.pm(p).board[i].attacks = 2;
    let enemy = g.p(PlayerId::Two).board[0].card.id;
    g.damage(InternalTarget::Minion(a), 1, None, &mut e);
    g.damage(InternalTarget::Minion(b), 2, None, &mut e);
    g.damage(InternalTarget::Minion(enemy), 1, None, &mut e);
    g.pm(PlayerId::One).health = 27;
    g.pm(PlayerId::One).armor = 5;
    g.pm(PlayerId::Two).health = 20;
    let card = hand(&mut g, PlayerId::One, "DS1_055");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(3),
            choice: None,
        },
    );
    assert_eq!(
        (g.p(PlayerId::One).health, g.p(PlayerId::One).armor),
        (29, 5)
    );
    assert_eq!(g.p(PlayerId::Two).health, 20);
    assert_eq!(g.attack_value(InternalTarget::Minion(a)), 2);
    assert_eq!(g.attack_value(InternalTarget::Minion(b)), 5);
    let (p, i) = g.locate(w).unwrap();
    assert!(!g.minion_windfury(&g.p(p).board[i]));
    assert_eq!(g.p(p).board[i].attacks, 2);
    let (p, i) = g.locate(enemy).unwrap();
    assert_eq!(g.p(p).board[i].damage, 1);
}
#[test]
fn group_heal_full_health_no_events_and_summon_is_not_battlecry() {
    let mut g = setup();
    let mut e = Vec::new();
    g.pm(PlayerId::One).armor = 4;
    g.effects(
        PlayerId::One,
        &[EffectOp::HealFriendlyCharacters { amount: 2 }],
        None,
        false,
        None,
        &mut e,
    );
    assert!(!e.iter().any(|e| matches!(e, Event::Heal { .. })));
    g.pm(PlayerId::One).health = 10;
    g.summon_token(PlayerId::One, &"DS1_055".into(), 0, &mut e);
    assert_eq!(g.p(PlayerId::One).health, 10);
    let id = g.p(PlayerId::One).board[0].card.id;
    g.pm(PlayerId::One).board[0].health_bonus = 3;
    g.damage(InternalTarget::Minion(id), 4, None, &mut e);
    g.effects(
        PlayerId::One,
        &[EffectOp::HealFriendlyCharacters { amount: 2 }],
        None,
        false,
        None,
        &mut e,
    );
    assert_eq!(g.p(PlayerId::One).board[0].damage, 2);
    assert_eq!(g.minion_max_health(&g.p(PlayerId::One).board[0]), 8);
    assert_eq!(g.p(PlayerId::One).health, 12);
}
#[test]
fn group_heal_rejects_target_without_side_effects() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "DS1_055");
    let before = g.state.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::One)),
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.state, before);
}
