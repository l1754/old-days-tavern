use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_shield_bodies().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 7,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(g: &mut Game, id: &str) -> EntityHandle {
    let card = hand(g, PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    g.observe(PlayerId::One).players[0].board[0].handle
}
#[test]
fn commander_immediate_attack_breaks_both_shields_without_damage_or_extra_attack() {
    let mut g = setup();
    let enemy = minion(&mut g, PlayerId::Two, "EX1_020");
    let actor = play(&mut g, "EX1_067");
    let target = Target::Minion(g.handle(PlayerId::One, enemy));
    assert!(g.observe(PlayerId::One).players[0].board[0].can_attack);
    apply(
        &mut g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Minion(actor),
            defender: target,
        },
    );
    for side in [0, 1] {
        let m = &g.observe(PlayerId::One).players[side].board[0];
        assert!(!m.divine_shield);
        assert_eq!(m.health, if side == 0 { 2 } else { 1 });
    }
    let digest = g.full_information_digest();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::Attack {
                    attacker: Target::Minion(actor),
                    defender: target
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), digest);
}
#[test]
fn silence_removes_native_charge_and_shield_without_removing_summoning_sickness() {
    let mut g = setup();
    let h = play(&mut g, "EX1_067");
    let id = g.p(PlayerId::One).board[0].card.id;
    let mut events = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut events,
    );
    let view = g.observe(PlayerId::One);
    let m = &view.players[0].board[0];
    assert_eq!(m.handle, h);
    assert!(!m.divine_shield);
    assert!(!m.can_attack);
    assert!(m.summoning_sick);
}
#[test]
fn crusader_is_sick_and_second_positive_damage_kills_after_shield_is_spent() {
    let mut g = setup();
    let h = play(&mut g, "EX1_020");
    assert!(!g.observe(PlayerId::One).players[0].board[0].can_attack);
    let target = Some(Target::Minion(h));
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target });
    let m = &g.observe(PlayerId::One).players[0].board[0];
    assert_eq!(m.health, 1);
    assert!(!m.divine_shield);
    set_active(&mut g, PlayerId::One);
    g.pm(PlayerId::One).power_used = false;
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target });
    assert!(g.p(PlayerId::One).board.is_empty());
}
