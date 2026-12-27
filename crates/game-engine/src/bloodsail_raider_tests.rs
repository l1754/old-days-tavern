use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::classic_bloodsail_raider().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut deck: Vec<CardId> = ["NEW1_018", "NEW1_018", "EX1_411", "CS2_106"]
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
            seed: 5,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(g: &mut Game, id: &str, position: Option<u8>) -> Transition {
    let card = hand(g, PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    )
}
#[test]
fn raider_snapshots_effective_gorehowl_attack_at_each_position_and_never_changes_weapon() {
    for loss in [0, 1, 5, 7] {
        for position in 0..=4 {
            let mut g = setup();
            let mut e = vec![];
            for _ in 0..4 {
                g.summon_token(PlayerId::One, &"CS2_120".into(), 0, &mut e);
            }
            play(&mut g, "EX1_411", None);
            g.pm(PlayerId::One).weapon.as_mut().unwrap().attack_loss = loss;
            let weapon = g.p(PlayerId::One).weapon.clone();
            let rng = g.state.rng.clone();
            play(&mut g, "NEW1_018", Some(position));
            let m = &g.p(PlayerId::One).board[usize::from(position)];
            assert_eq!(
                (g.minion_attack(m), g.minion_max_health(m), m.damage),
                (2 + 7 - loss, 3, 0)
            );
            assert_eq!(g.p(PlayerId::One).weapon, weapon);
            assert_eq!(g.state.rng, rng);
        }
    }
}
#[test]
fn raider_no_weapon_ignores_enemy_weapon_and_summoning_does_not_trigger() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::Two, "CS2_106");
    let id = g.resolve(PlayerId::Two, card).unwrap();
    let index = g
        .p(PlayerId::Two)
        .hand
        .iter()
        .position(|c| c.id == id)
        .unwrap();
    let weapon = g.pm(PlayerId::Two).hand.remove(index);
    g.equip_weapon(PlayerId::Two, weapon, &mut vec![]);
    play(&mut g, "NEW1_018", Some(0));
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 2);
    g.summon_token(PlayerId::One, &"NEW1_018".into(), 0, &mut vec![]);
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 2);
}
#[test]
fn raider_bonus_survives_weapon_removal_and_control_but_silence_and_transform_reset() {
    let mut g = setup();
    play(&mut g, "CS2_106", None);
    play(&mut g, "NEW1_018", Some(0));
    let id = g.p(PlayerId::One).board[0].card.id;
    let mut e = vec![];
    g.destroy_weapon(PlayerId::One, &mut e);
    assert_eq!(g.minion_attack(&g.p(PlayerId::One).board[0]), 5);
    g.take_control(PlayerId::Two, &mut e);
    assert_eq!(g.minion_attack(&g.p(PlayerId::Two).board[0]), 5);
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    assert_eq!(g.minion_attack(&g.p(PlayerId::Two).board[0]), 2);
    g.transform_minion(InternalTarget::Minion(id), &"NEW1_018".into(), &mut e);
    assert_eq!(g.minion_attack(&g.p(PlayerId::Two).board[0]), 2);
}
#[test]
fn raider_invalid_target_is_atomic_and_old_profile_rejects_new_effect() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "NEW1_018");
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
    m.ruleset_id = "classic-slice-rules-v49".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
}
