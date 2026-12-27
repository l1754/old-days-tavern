use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_upgrade().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_409", "EX1_409", "CS2_106", "CS2_106", "EX1_411", "CS2_105", "CS2_105",
            "NEW1_018", "NEW1_022", "CS2_146", "FP1_021", "EX1_558", "CS2_120",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        for c in deck_rules(&content, class).unwrap().choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                d.push(c.card_id.clone());
            }
        }
        d
    });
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
fn play(g: &mut Game, owner: PlayerId, id: &str) -> Transition {
    let card = hand(g, owner, id);
    let position =
        (g.def(&id.into()).kind == CardKind::Minion).then_some(g.p(owner).board.len() as u8);
    apply(
        g,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    )
}
fn atomic(g: &mut Game, a: Action) {
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: a
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.state.rng, rng);
}
#[test]
fn upgrade_empty_weapon_creates_heavy_axe_then_improves_without_refreshing_spent_attack() {
    let mut g = setup();
    let rng = g.state.rng.clone();
    let next = g.state.next_entity;
    let t = play(&mut g, PlayerId::One, "EX1_409");
    let w = g.p(PlayerId::One).weapon.as_ref().unwrap();
    assert_eq!(
        (
            w.card.card.0.as_str(),
            g.weapon_attack(PlayerId::One, w),
            w.durability,
            w.upgrades
        ),
        ("EX1_409t", 1, 3, 0)
    );
    assert_eq!(g.state.next_entity, next + 1);
    assert_eq!(g.state.rng, rng);
    assert!(t
        .events
        .iter()
        .any(|e| matches!(e,PlayerEvent::WeaponEquipped{card,..}if card.0=="EX1_409t")));
    apply(
        &mut g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
        },
    );
    assert_eq!(g.p(PlayerId::Two).health, 29);
    play(&mut g, PlayerId::One, "EX1_409");
    let w = g.p(PlayerId::One).weapon.as_ref().unwrap();
    assert_eq!(
        (g.weapon_attack(PlayerId::One, w), w.durability, w.upgrades),
        (2, 3, 1)
    );
    assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
    atomic(
        &mut g,
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
        },
    );
}
#[test]
fn upgrade_keeps_weapon_entity_order_and_hero_bonus_separate_and_updates_weapon_sensitive_cards() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "CS2_106");
    let original = g.p(PlayerId::One).weapon.as_ref().unwrap().clone();
    let rng = g.state.rng.clone();
    let t = play(&mut g, PlayerId::One, "EX1_409");
    play(&mut g, PlayerId::One, "EX1_409");
    let w = g.p(PlayerId::One).weapon.as_ref().unwrap();
    assert_eq!(
        (g.weapon_attack(PlayerId::One, w), w.durability, w.upgrades),
        (5, 4, 2)
    );
    assert_eq!(w.card.id, original.card.id);
    assert_eq!(w.play_order, original.play_order);
    assert_eq!(g.state.rng, rng);
    assert!(t
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::WeaponUpgraded { .. })));
    assert!(!t.events.iter().any(|e| matches!(
        e,
        PlayerEvent::WeaponBroken { .. } | PlayerEvent::WeaponEquipped { .. }
    )));
    play(&mut g, PlayerId::One, "CS2_105");
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 9);
    play(&mut g, PlayerId::One, "NEW1_018");
    assert_eq!(g.minion_attack(g.p(PlayerId::One).board.last().unwrap()), 7);
    let c = g.def(&"NEW1_022".into()).clone();
    assert_eq!(g.card_cost(PlayerId::One, &c), 0);
    play(&mut g, PlayerId::One, "CS2_106");
    let w = g.p(PlayerId::One).weapon.as_ref().unwrap();
    assert_eq!(
        (
            g.weapon_attack(PlayerId::One, w),
            w.durability,
            w.upgrades,
            w.attack_loss
        ),
        (3, 2, 0, 0)
    );
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 7);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 4);
}
#[test]
fn upgrade_pays_off_negative_gorehowl_debt_before_displayed_attack_increases() {
    for debt in [1, 2] {
        let mut g = setup();
        play(&mut g, PlayerId::One, "EX1_411");
        g.pm(PlayerId::One).weapon.as_mut().unwrap().attack_loss = 7 + debt;
        set_active(&mut g, PlayerId::One);
        g.pm(PlayerId::One).hero_attacks = 1;
        play(&mut g, PlayerId::One, "EX1_409");
        let p = g.observe(PlayerId::One).players[0].weapon.clone().unwrap();
        assert_eq!(
            (p.attack, p.attack_deficit, p.upgrades, p.durability),
            (0, debt - 1, 1, 2)
        );
        play(&mut g, PlayerId::One, "EX1_409");
        let p = g.observe(PlayerId::One).players[0].weapon.clone().unwrap();
        assert_eq!(
            (p.attack, p.attack_deficit, p.upgrades, p.durability),
            ((2 - debt) as u8, 0, 2, 3)
        );
        assert_eq!(
            g.p(PlayerId::One).weapon.as_ref().unwrap().attack_loss,
            7 + debt
        );
        assert_eq!(g.p(PlayerId::One).hero_attacks, 1);
    }
}
#[test]
fn upgrade_durability_is_captured_by_harrison_and_weapon_deathrattle_uses_existing_queue() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "FP1_021");
    play(&mut g, PlayerId::One, "EX1_409");
    assert_eq!(g.p(PlayerId::One).weapon.as_ref().unwrap().durability, 3);
    set_active(&mut g, PlayerId::Two);
    let before = g.p(PlayerId::Two).deck.len();
    let from_deck = usize::from(
        g.p(PlayerId::Two)
            .deck
            .iter()
            .any(|c| c.card.0 == "EX1_558"),
    );
    let t = play(&mut g, PlayerId::Two, "EX1_558");
    assert_eq!(g.p(PlayerId::Two).deck.len(), before - 3 - from_deck);
    assert!(g.p(PlayerId::One).weapon.is_none());
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 1);
    assert_eq!(
        t.events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Drawn { .. } | PlayerEvent::Burned { .. }))
            .count(),
        3
    );
}
#[test]
fn upgrade_generated_weapon_enables_deckhand_and_removal_disables_it_again() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "CS2_146");
    assert!(!g.observe(PlayerId::One).players[0].board[0].can_attack);
    play(&mut g, PlayerId::One, "EX1_409");
    assert!(g.observe(PlayerId::One).players[0].board[0].can_attack);
    g.effects(
        PlayerId::Two,
        &[EffectOp::DestroyOpposingWeapon],
        None,
        true,
        None,
        &mut vec![],
    );
    assert!(!g.observe(PlayerId::One).players[0].board[0].can_attack);
}
#[test]
fn upgrade_invalid_target_is_atomic_and_old_profile_rejects_new_semantics() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "EX1_409");
    atomic(
        &mut g,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    let current = game_content::tgt_upgrade().unwrap();
    let mut m = current.manifest().clone();
    m.ruleset_id = "tgt-slice-rules-v61".into();
    let old = ContentCatalog::checked_parts(m, current.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}
