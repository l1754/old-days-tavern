use super::tests::{begin, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_enrage_bodies().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = [
            "EX1_007", "EX1_007", "EX1_402", "EX1_402", "EX1_604", "EX1_604", "EX1_400", "CS2_114",
            "CS2_231", "CS2_231", "EX1_008",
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
fn tauren_enrage_combines_with_taunt_and_full_heal_and_silence() {
    let mut g = setup();
    let mut e = Vec::new();
    g.summon_token(PlayerId::One, &"EX1_390".into(), 0, &mut e);
    let id = g.p(PlayerId::One).board[0].card.id;
    assert!(g.minion_taunt(&g.p(PlayerId::One).board[0]));
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 2);
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 5);
    g.heal(InternalTarget::Minion(id), 1, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 2);
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 2);
    assert!(!g.minion_taunt(&g.p(PlayerId::One).board[0]));
}
#[test]
fn chicken_needs_health_buff_to_survive_and_full_heal_disables_enrage() {
    let mut g = setup();
    let mut e = Vec::new();
    g.summon_token(PlayerId::One, &"EX1_009".into(), 0, &mut e);
    let id = g.p(PlayerId::One).board[0].card.id;
    g.effects(
        PlayerId::One,
        &[EffectOp::BuffFriendlyMinion {
            attack: 1,
            health: 1,
        }],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 2);
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 7);
    g.heal(InternalTarget::Minion(id), 1, None, &mut e);
    assert_eq!(g.attack_value(InternalTarget::Minion(id)), 2);
    g.summon_token(PlayerId::Two, &"EX1_009".into(), 0, &mut e);
    let other = g.p(PlayerId::Two).board[0].card.id;
    g.damage(InternalTarget::Minion(other), 1, None, &mut e);
    g.checkpoint(&mut e);
    assert!(g.locate(other).is_none());
    g.damage(InternalTarget::Minion(id), 1, None, &mut e);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    assert!(g.locate(id).is_some());
    let m = &g.p(PlayerId::One).board[0];
    assert_eq!(
        (g.minion_attack(m), g.minion_max_health(m), m.damage),
        (1, 1, 0)
    );
}
