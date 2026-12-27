use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::gvg_slice().unwrap());
    let classes = [Class::Mage, Class::Mage];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 7234,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

#[test]
fn gilblin_stalker_is_protected_from_enemy_targets_and_reveals_on_attack() {
    let mut g = setup();
    let owner = PlayerId::One;
    let card = hand(&mut g, owner, "GVG_081");
    apply(
        &mut g,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    let entity = g.p(owner).board[0].card.id;
    let m = &g.observe(owner).players[0].board[0];
    assert_eq!((m.attack, m.health), (2, 3));
    assert!(m.stealth && m.summoning_sick && !m.can_attack);
    let enemy_target = Target::Minion(g.handle(owner.other(), entity));
    assert!(!g.targets(owner.other()).contains(&enemy_target));
    assert!(g
        .targets(owner)
        .contains(&Target::Minion(g.handle(owner, entity))));
    set_active(&mut g, owner.other());
    assert!(g.legal_actions(owner.other()).iter().any(|a| a.action
        == Action::UseHeroPower {
            target: Some(Target::Hero(owner))
        }));
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            owner.other(),
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::UseHeroPower {
                    target: Some(enemy_target)
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.state.rng, rng);
    set_active(&mut g, owner);
    g.state.turn += 1;
    let attacker = Target::Minion(g.handle(owner, entity));
    let result = apply(
        &mut g,
        owner,
        Action::Attack {
            attacker,
            defender: Target::Hero(owner.other()),
        },
    );
    assert!(!g.p(owner).board[0].stealth);
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Revealed { .. })));
    assert!(g.targets(owner.other()).contains(&enemy_target));
}

#[test]
fn gvg_vanilla_minions_keep_historical_stats_through_silence() {
    for (id, attack, health) in [("GVG_044", 3, 4), ("GVG_070", 7, 4), ("GVG_071", 5, 4)] {
        let mut g = setup();
        let entity = minion(&mut g, PlayerId::Two, id);
        let target = Target::Minion(g.handle(PlayerId::One, entity));
        let owl = hand(&mut g, PlayerId::One, "CS2_203");
        apply(
            &mut g,
            PlayerId::One,
            Action::PlayCard {
                card: owl,
                target: Some(target),
                position: Some(0),
                choice: None,
            },
        );
        let m = &g.observe(PlayerId::One).players[1].board[0];
        assert_eq!(
            (m.attack, m.health, m.max_health),
            (attack, i32::try_from(health).unwrap(), health)
        );
        assert!(m.silenced && !m.stealth && !m.divine_shield);
    }
}
