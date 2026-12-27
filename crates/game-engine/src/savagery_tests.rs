use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let classes = [Class::Druid, Class::Warrior];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 21,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

fn body(g: &mut Game, owner: PlayerId) -> EntityId {
    let id = g
        .p(owner)
        .deck
        .iter()
        .chain(g.p(owner).hand.iter())
        .find(|c| g.def(&c.card).kind == CardKind::Minion)
        .unwrap()
        .card
        .0
        .clone();
    minion(g, owner, &id)
}

fn cast(g: &mut Game, id: EntityId) {
    let card = hand(g, PlayerId::One, "EX1_578");
    let target = Target::Minion(g.handle(PlayerId::One, id));
    assert!(g.legal_actions(PlayerId::One).iter().any(|a|
        matches!(&a.action, Action::PlayCard { card: c, target: Some(t), .. } if *c == card && *t == target)));
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    );
}

#[test]
fn savagery_zero_attack_is_playable_on_either_side_and_hero_is_illegal() {
    for owner in PlayerId::ALL {
        let mut g = setup();
        let id = body(&mut g, owner);
        let card = hand(&mut g, PlayerId::One, "EX1_578");
        let choices = g.legal_actions(PlayerId::One);
        assert!(choices.iter().any(|a| matches!(&a.action, Action::PlayCard { card: c, target: Some(Target::Minion(_)), .. } if *c == card)));
        assert!(!choices.iter().any(|a| matches!(&a.action, Action::PlayCard { card: c, target: Some(Target::Hero(_)), .. } if *c == card)));
        assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 0);
        let hp = g
            .p(owner)
            .board
            .iter()
            .find(|m| m.card.id == id)
            .unwrap()
            .damage;
        let mana = g.p(PlayerId::One).mana;
        let target = Target::Minion(g.handle(PlayerId::One, id));
        apply(
            &mut g,
            PlayerId::One,
            Action::PlayCard {
                card,
                target: Some(target),
                position: None,
                choice: None,
            },
        );
        assert_eq!(
            g.p(owner)
                .board
                .iter()
                .find(|m| m.card.id == id)
                .unwrap()
                .damage,
            hp
        );
        assert_eq!(g.p(PlayerId::One).mana, mana - 1);
    }
}

#[test]
fn savagery_uses_current_weapon_and_hero_bonus_with_spell_damage() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::Two);
    g.pm(PlayerId::Two).board[0].health_bonus = 12;
    g.pm(PlayerId::One).hero_attack_bonus = 2;
    g.effects(
        PlayerId::One,
        &[EffectOp::EquipWeapon {
            card: "CS2_082".into(),
        }],
        None,
        true,
        None,
        &mut vec![],
    );
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 3);
    g.pm(PlayerId::One).weapon.as_mut().unwrap().upgrades = 2;
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 5);
    let spell_body = body(&mut g, PlayerId::One);
    let index = g.locate(spell_body).unwrap().1;
    g.pm(PlayerId::One).board[index].spell_damage_bonus = 1;
    cast(&mut g, id);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 6);
}

#[test]
fn savagery_zero_hero_attack_still_receives_spell_damage() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::Two);
    g.pm(PlayerId::Two).board[0].health_bonus = 6;
    let spell_body = body(&mut g, PlayerId::One);
    let index = g.locate(spell_body).unwrap().1;
    g.pm(PlayerId::One).board[index].spell_damage_bonus = 1;
    assert_eq!(g.attack_value(InternalTarget::Hero(PlayerId::One)), 0);
    cast(&mut g, id);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 1);
}

#[test]
fn savagery_shield_absorbs_hero_attack_damage() {
    let mut g = setup();
    let id = body(&mut g, PlayerId::One);
    g.pm(PlayerId::One).board[0].divine_shield = true;
    g.pm(PlayerId::One).hero_attack_bonus = 3;
    cast(&mut g, id);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    assert!(!g.p(PlayerId::One).board[0].divine_shield);
}

#[test]
fn old_ruleset_refuses_new_op_but_preserves_v23_catalog() {
    let old = game_content::classic_classes_v23().unwrap();
    assert!(semantics_for(&old).is_some());
    let latest = game_content::classic_classes_v24().unwrap();
    assert_eq!(semantics_for(&latest), Some("engine-slice-v87"));
    let mut manifest = latest.manifest().clone();
    manifest.ruleset_id = old.identity().ruleset_id.clone();
    let incompatible =
        ContentCatalog::checked_parts(manifest, latest.cards().clone(), "test".into()).unwrap();
    assert!(semantics_for(&incompatible).is_none());
}
