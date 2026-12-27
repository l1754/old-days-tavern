use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::tgt_raging_worgen().unwrap());
    let classes = [Class::Warrior, Class::Mage];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Warrior {
            &[
                "EX1_412", "EX1_412", "CS1_042", "CS1_042", "CS2_103", "CS2_103", "EX1_607",
                "CS2_104",
            ]
        } else {
            &["EX1_412", "EX1_412", "CS1_042", "CS2_022"]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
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
fn hit(g: &mut Game, id: EntityId, amount: u32) {
    let mut events = vec![];
    g.damage(InternalTarget::Minion(id), amount, None, &mut events);
}
fn heal(g: &mut Game, id: EntityId, amount: u8) {
    let mut events = vec![];
    g.heal(InternalTarget::Minion(id), amount, None, &mut events);
}
fn attack(g: &mut Game, id: EntityId, target: Target) {
    let h = g.handle(PlayerId::One, id);
    apply(
        g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Minion(h),
            defender: target,
        },
    );
}
fn view(g: &Game, owner: PlayerId) -> MinionView {
    g.observe(owner).players[owner.index()]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_412")
        .unwrap()
        .clone()
}
#[test]
fn ordinary_attack_gains_windfury_after_retaliation_and_allows_exactly_one_more() {
    let mut g = setup(1);
    let id = minion(&mut g, PlayerId::One, "EX1_412");
    let enemy = minion(&mut g, PlayerId::Two, "CS1_042");
    assert!(!view(&g, PlayerId::One).windfury);
    let target = Target::Minion(g.handle(PlayerId::One, enemy));
    attack(&mut g, id, target);
    let m = view(&g, PlayerId::One);
    assert_eq!(
        (m.attack, m.health, m.attacks_used, m.windfury, m.can_attack),
        (4, 2, 1, true, true)
    );
    attack(&mut g, id, Target::Hero(PlayerId::Two));
    assert_eq!(g.p(PlayerId::Two).health, 26);
    assert_eq!(view(&g, PlayerId::One).attacks_used, 2);
    assert!(!view(&g, PlayerId::One).can_attack);
    let before = g.full_information_digest();
    let h = g.handle(PlayerId::One, id);
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::Attack {
                    attacker: Target::Minion(h),
                    defender: Target::Hero(PlayerId::Two)
                }
            }
        )
        .is_err());
    assert_eq!(before, g.full_information_digest());
}
#[test]
fn healing_and_reinjuring_never_refresh_attacks_and_silence_removes_conditional_bonus() {
    let mut g = setup(2);
    let id = minion(&mut g, PlayerId::One, "EX1_412");
    attack(&mut g, id, Target::Hero(PlayerId::Two));
    hit(&mut g, id, 1);
    assert!(view(&g, PlayerId::One).can_attack);
    heal(&mut g, id, 1);
    let m = view(&g, PlayerId::One);
    assert_eq!(
        (m.attack, m.windfury, m.attacks_used, m.can_attack),
        (3, false, 1, false)
    );
    hit(&mut g, id, 1);
    attack(&mut g, id, Target::Hero(PlayerId::Two));
    heal(&mut g, id, 1);
    hit(&mut g, id, 1);
    assert_eq!(view(&g, PlayerId::One).attacks_used, 2);
    assert!(!view(&g, PlayerId::One).can_attack);
    let mut events = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut events,
    );
    let m = view(&g, PlayerId::One);
    assert_eq!(
        (m.attack, m.windfury, m.attacks_used, m.can_attack),
        (3, false, 2, false)
    );
}
#[test]
fn health_buffs_and_partial_healing_keep_enrage_until_dynamic_full_health() {
    let mut g = setup(3);
    let id = minion(&mut g, PlayerId::One, "EX1_412");
    hit(&mut g, id, 2);
    let mut events = vec![];
    g.effects(
        PlayerId::One,
        &[EffectOp::BuffDamagedMinion {
            attack: 3,
            health: 3,
        }],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut events,
    );
    let m = view(&g, PlayerId::One);
    assert_eq!(
        (m.attack, m.health, m.max_health, m.windfury),
        (7, 4, 6, true)
    );
    heal(&mut g, id, 1);
    assert!(view(&g, PlayerId::One).windfury);
    heal(&mut g, id, 1);
    let m = view(&g, PlayerId::One);
    assert_eq!(
        (m.attack, m.health, m.max_health, m.windfury),
        (6, 6, 6, false)
    );
}
#[test]
fn fresh_injured_worgen_is_still_sick_until_charge_and_freezing_still_blocks_both() {
    let mut g = setup(4);
    let card = hand(&mut g, PlayerId::One, "EX1_412");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    let id = g.p(PlayerId::One).board[0].card.id;
    hit(&mut g, id, 1);
    assert!(!view(&g, PlayerId::One).can_attack);
    let card = hand(&mut g, PlayerId::One, "CS2_103");
    let target = Some(Target::Minion(g.handle(PlayerId::One, id)));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    );
    assert!(view(&g, PlayerId::One).can_attack);
    let mut events = vec![];
    g.freeze(InternalTarget::Minion(id), &mut events);
    assert!(!view(&g, PlayerId::One).can_attack);
    assert!(view(&g, PlayerId::One).windfury);
}
#[test]
fn zero_damage_and_synthetic_divine_shield_do_not_activate_windfury() {
    let mut g = setup(5);
    let mut cards = g.content.cards().clone();
    cards
        .get_mut(&"EX1_412".into())
        .unwrap()
        .keywords
        .push(Keyword::DivineShield);
    g.content = Arc::new(
        ContentCatalog::checked_parts(
            g.content.manifest().clone(),
            cards,
            "synthetic-shield-worgen".into(),
        )
        .unwrap(),
    );
    let id = minion(&mut g, PlayerId::One, "EX1_412");
    hit(&mut g, id, 0);
    assert!(view(&g, PlayerId::One).divine_shield);
    assert!(!view(&g, PlayerId::One).windfury);
    hit(&mut g, id, 1);
    assert!(!view(&g, PlayerId::One).divine_shield);
    assert!(!view(&g, PlayerId::One).windfury);
    hit(&mut g, id, 1);
    assert!(view(&g, PlayerId::One).windfury);
}
#[test]
fn transfer_keeps_damage_attacks_and_new_bodies_reset_conditional_windfury() {
    let mut g = setup(6);
    let id = minion(&mut g, PlayerId::One, "EX1_412");
    hit(&mut g, id, 1);
    attack(&mut g, id, Target::Hero(PlayerId::Two));
    let mut events = vec![];
    g.take_control(PlayerId::Two, &mut events);
    set_active(&mut g, PlayerId::Two);
    let m = view(&g, PlayerId::Two);
    assert_eq!((m.attacks_used, m.windfury, m.can_attack), (1, true, true));
    g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut events);
    g.refresh_handles();
    let m = &g.observe(PlayerId::Two).players[1].board[0];
    assert_eq!((m.windfury, m.attacks_used), (false, 1));
    g.summon_token(PlayerId::Two, &"EX1_412".into(), 1, &mut events);
    g.refresh_handles();
    let m = view(&g, PlayerId::Two);
    assert_eq!(
        (m.health, m.windfury, m.attacks_used, m.can_attack),
        (3, false, 0, false)
    );
}
#[test]
fn old_rules_reject_conditional_windfury_and_repeated_runs_keep_digests() {
    let g = setup(7);
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v41".into();
    let bad = Arc::new(
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "bad".into()).unwrap(),
    );
    assert!(matches!(
        Game::new(
            bad,
            GameConfig {
                seed: 1,
                classes: [Class::Warrior; 2],
                decks: [vec![], vec![]]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut a = setup(8);
    let mut b = setup(8);
    let ai = minion(&mut a, PlayerId::One, "EX1_412");
    let bi = minion(&mut b, PlayerId::One, "EX1_412");
    hit(&mut a, ai, 1);
    hit(&mut b, bi, 1);
    attack(&mut a, ai, Target::Hero(PlayerId::Two));
    attack(&mut b, bi, Target::Hero(PlayerId::Two));
    assert_eq!(a.full_information_digest(), b.full_information_digest());
}
