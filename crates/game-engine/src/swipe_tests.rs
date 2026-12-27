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
            seed: 29,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g.pm(PlayerId::One).mana = 10;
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

fn cast(g: &mut Game, target: Target) {
    let card = hand(g, PlayerId::One, "CS2_012");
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
fn swipe_enemy_hero_primary_and_minion_splash_only() {
    let mut g = setup();
    let enemy = body(&mut g, PlayerId::Two);
    let friendly = body(&mut g, PlayerId::One);
    g.pm(PlayerId::Two).board[0].health_bonus = 8;
    let card = hand(&mut g, PlayerId::One, "CS2_012");
    for action in g.legal_actions(PlayerId::One) {
        if let Action::PlayCard {
            card: c,
            target: Some(t),
            ..
        } = action.action
        {
            if c == card {
                assert_ne!(t, Target::Hero(PlayerId::One));
                assert_ne!(t, Target::Minion(g.handle(PlayerId::One, friendly)));
            }
        }
    }
    cast(&mut g, Target::Hero(PlayerId::Two));
    assert_eq!(g.p(PlayerId::Two).health, 26);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 1);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    assert!(g.locate(enemy).is_some());
}

#[test]
fn swipe_enemy_minion_primary_shield_and_spell_damage_snapshot() {
    let mut g = setup();
    let primary = body(&mut g, PlayerId::Two);
    let secondary = body(&mut g, PlayerId::Two);
    let friendly = body(&mut g, PlayerId::One);
    for m in &mut g.pm(PlayerId::Two).board {
        m.health_bonus = 9;
    }
    g.pm(PlayerId::Two).board[0].divine_shield = true;
    g.pm(PlayerId::One).board[0].spell_damage_bonus = 2;
    let target = Target::Minion(g.handle(PlayerId::One, primary));
    cast(&mut g, target);
    assert!(!g.pm(PlayerId::Two).board[0].divine_shield);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 0);
    assert_eq!(g.p(PlayerId::Two).board[1].damage, 3);
    assert_eq!(g.p(PlayerId::Two).health, 27);
    assert_eq!(g.p(PlayerId::One).board[0].damage, 0);
    assert!(g.locate(secondary).is_some() && g.locate(friendly).is_some());
}

#[test]
fn swipe_all_hits_precede_death_checkpoint() {
    let mut g = setup();
    let primary = body(&mut g, PlayerId::Two);
    let secondary = body(&mut g, PlayerId::Two);
    for m in &mut g.pm(PlayerId::Two).board {
        m.health_bonus = 5;
    }
    let a = g.minion_max_health(&g.p(PlayerId::Two).board[0]);
    let b = g.minion_max_health(&g.p(PlayerId::Two).board[1]);
    g.pm(PlayerId::Two).board[0].damage = a - 4;
    g.pm(PlayerId::Two).board[1].damage = b - 1;
    let card = hand(&mut g, PlayerId::One, "CS2_012");
    let target = Target::Minion(g.handle(PlayerId::One, primary));
    let transition = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    );
    let last_hit = transition
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    let first_death = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Died { .. }))
        .unwrap();
    assert!(last_hit < first_death);
    assert!(g.locate(primary).is_none() && g.locate(secondary).is_none());
}

#[test]
fn swipe_deathrattle_token_appears_only_after_all_original_hits() {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let classes = [Class::Druid, Class::Warrior];
    let mut decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    decks[1][0] = "EX1_110".into();
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 29,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g.pm(PlayerId::One).mana = 10;
    let cairne = minion(&mut g, PlayerId::Two, "EX1_110");
    let other = body(&mut g, PlayerId::Two);
    g.pm(PlayerId::Two).board[0].damage = 3;
    let max = g.minion_max_health(&g.p(PlayerId::Two).board[1]);
    g.pm(PlayerId::Two).board[1].damage = max - 1;
    let card = hand(&mut g, PlayerId::One, "CS2_012");
    let target = Target::Minion(g.handle(PlayerId::One, cairne));
    let transition = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    );
    let first_summon = transition
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Summoned { card, .. } if card.0 == "EX1_110t"))
        .unwrap();
    let last_damage = transition
        .events
        .iter()
        .rposition(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    assert!(last_damage < first_summon);
    assert!(g.locate(cairne).is_none() && g.locate(other).is_none());
    assert_eq!(g.p(PlayerId::Two).board[0].card.card.0, "EX1_110t");
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 0);
}

#[test]
fn swipe_v88_rejected_by_v87_and_v24_preserved() {
    let old = game_content::classic_classes_v24().unwrap();
    assert_eq!(semantics_for(&old), Some("engine-slice-v87"));
    // v26 is the current release, so this batch's newest catalog is pinned.
    let latest = game_content::classic_classes_v25().unwrap();
    assert_eq!(semantics_for(&latest), Some("engine-slice-v88"));
    let mut manifest = latest.manifest().clone();
    manifest.ruleset_id = old.identity().ruleset_id.clone();
    let incompatible =
        ContentCatalog::checked_parts(manifest, latest.cards().clone(), "test".into()).unwrap();
    assert!(semantics_for(&incompatible).is_none());
}
