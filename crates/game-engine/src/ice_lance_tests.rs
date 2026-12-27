use super::tests::{apply, begin, hand, minion, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_ice_lance().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let wanted: &[&str] = if class == Class::Mage {
            &["CS2_031", "CS2_031", "EX1_563"]
        } else {
            &["EX1_414", "EX1_402", "EX1_008", "NEW1_023"]
        };
        let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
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
            seed: 9,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn lance(g: &mut Game, target: Target) -> Transition {
    let card = hand(g, PlayerId::One, "CS2_031");
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    )
}
fn target(g: &Game, id: EntityId) -> Target {
    Target::Minion(g.handle(PlayerId::One, id))
}
#[test]
fn freeze_branch_does_no_damage_even_with_spell_power_or_shield() {
    let mut g = setup();
    let id = minion(&mut g, PlayerId::Two, "EX1_008");
    minion(&mut g, PlayerId::One, "EX1_563");
    let t = target(&g, id);
    let shield = g.p(PlayerId::Two).board[0].divine_shield;
    lance(&mut g, t);
    let m = &g.p(PlayerId::Two).board[0];
    assert!(m.frozen);
    assert_eq!(m.damage, 0);
    assert_eq!(m.divine_shield, shield);
    lance(&mut g, t);
    let m = &g.p(PlayerId::Two).board[0];
    assert!(m.frozen);
    assert_eq!(m.damage, 0);
    assert!(!m.divine_shield);
}
#[test]
fn frozen_damage_branch_snapshots_spell_power_and_preserves_frozen() {
    let mut g = setup();
    let id = minion(&mut g, PlayerId::Two, "EX1_414");
    minion(&mut g, PlayerId::One, "EX1_563");
    let t = target(&g, id);
    g.freeze(InternalTarget::Minion(id), &mut vec![]);
    lance(&mut g, t);
    assert!(
        g.p(PlayerId::Two).board.is_empty(),
        "4+5 spell damage kills 9 health"
    );
}
#[test]
fn heroes_choose_branch_from_frozen_not_armor_and_damage_does_not_thaw() {
    let mut g = setup();
    g.pm(PlayerId::Two).armor = 7;
    lance(&mut g, Target::Hero(PlayerId::Two));
    assert_eq!(g.p(PlayerId::Two).armor, 7);
    assert!(g.p(PlayerId::Two).frozen);
    lance(&mut g, Target::Hero(PlayerId::Two));
    assert_eq!(g.p(PlayerId::Two).armor, 3);
    assert_eq!(g.p(PlayerId::Two).health, 30);
    assert!(g.p(PlayerId::Two).frozen);
    let mut g = setup();
    lance(&mut g, Target::Hero(PlayerId::One));
    assert!(g.p(PlayerId::One).frozen);
    assert_eq!(g.p(PlayerId::One).health, 30);
}
#[test]
fn damage_uses_shared_triggers_and_silence_does_not_remove_existing_freeze() {
    let mut g = setup();
    let id = minion(&mut g, PlayerId::Two, "EX1_414");
    let armor = minion(&mut g, PlayerId::Two, "EX1_402");
    let t = target(&g, id);
    lance(&mut g, t);
    g.pm(PlayerId::Two).board[0].silenced = true;
    lance(&mut g, t);
    let m = &g.p(PlayerId::Two).board[0];
    assert_eq!(m.damage, 4);
    assert!(m.frozen);
    assert_eq!(g.minion_attack(m), 4);
    assert_eq!(g.p(PlayerId::Two).armor, 1);
    assert_ne!(id, armor);
}
#[test]
fn illegal_elusive_target_is_atomic_and_old_semantics_reject_new_operation() {
    let mut g = setup();
    let id = minion(&mut g, PlayerId::Two, "NEW1_023");
    let t = target(&g, id);
    let card = hand(&mut g, PlayerId::One, "CS2_031");
    let before = g.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(t),
                    position: None,
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(
        g.full_information_digest(),
        before.full_information_digest()
    );
    let mut manifest = g.content.manifest().clone();
    manifest.ruleset_id = "tgt-slice-rules-v30".into();
    let old =
        ContentCatalog::checked_parts(manifest, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
}
