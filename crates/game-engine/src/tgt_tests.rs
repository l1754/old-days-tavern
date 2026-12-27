use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_slice().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 9786,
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
fn argent_horserider_combines_immediate_attack_shield_and_silence() {
    for silence in [false, true] {
        let mut g = setup();
        let p = PlayerId::One;
        let card = hand(&mut g, p, "AT_087");
        apply(
            &mut g,
            p,
            Action::PlayCard {
                card,
                target: None,
                position: Some(0),
                choice: None,
            },
        );
        let entity = g.p(p).board[0].card.id;
        assert!(g.observe(p).players[0].board[0].can_attack);
        if silence {
            let owl = hand(&mut g, p, "CS2_203");
            let target = Target::Minion(g.handle(p, entity));
            apply(
                &mut g,
                p,
                Action::PlayCard {
                    card: owl,
                    target: Some(target),
                    position: Some(0),
                    choice: None,
                },
            );
            let m = &g.observe(p).players[0].board[1];
            assert!(m.silenced && m.summoning_sick && !m.can_attack && !m.divine_shield);
        } else {
            let enemy = minion(&mut g, p.other(), "CS2_120");
            let action = Action::Attack {
                attacker: Target::Minion(g.handle(p, entity)),
                defender: Target::Minion(g.handle(p, enemy)),
            };
            apply(&mut g, p, action);
            assert_eq!(g.p(p).board[0].damage, 0);
            assert!(!g.p(p).board[0].divine_shield);
            assert_eq!(g.p(p.other()).board[0].damage, 2);
        }
    }
}
#[test]
fn silent_knight_keeps_stealth_when_shield_absorbs_own_power_then_reveals_on_attack() {
    let mut g = setup();
    let p = PlayerId::One;
    let entity = minion(&mut g, p, "AT_095");
    let target = Target::Minion(g.handle(p, entity));
    apply(
        &mut g,
        p,
        Action::UseHeroPower {
            target: Some(target),
        },
    );
    assert!(g.p(p).board[0].stealth && !g.p(p).board[0].divine_shield);
    assert!(!g
        .targets(p.other())
        .contains(&Target::Minion(g.handle(p.other(), entity))));
    apply(
        &mut g,
        p,
        Action::Attack {
            attacker: target,
            defender: Target::Hero(p.other()),
        },
    );
    assert!(!g.p(p).board[0].stealth);
    assert!(g
        .targets(p.other())
        .contains(&Target::Minion(g.handle(p.other(), entity))));
}
