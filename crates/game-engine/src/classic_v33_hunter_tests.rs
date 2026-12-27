use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let classes = [Class::Hunter, Class::Warrior];
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v33().unwrap()),
        GameConfig {
            seed: 33,
            classes,
            decks: [
                game_content::fixed_deck_for("classic-4944-classes-v33", classes[0]).unwrap(),
                game_content::fixed_deck_for("classic-4944-classes-v33", classes[1]).unwrap(),
            ],
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

fn fixture(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(p).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
    minion(g, p, id)
}

#[test]
fn arcane_shot_targets_any_character_and_rejects_missing_target_atomically() {
    let mut g = setup();
    let own = fixture(&mut g, PlayerId::One, "CS2_231");
    let enemy = fixture(&mut g, PlayerId::Two, "CS2_231");
    let card = hand(&mut g, PlayerId::One, "DS1_185");
    let possible: Vec<_> = g
        .legal_actions(PlayerId::One)
        .into_iter()
        .map(|a| a.action)
        .filter(|a| matches!(a, Action::PlayCard { card: c, .. } if *c == card))
        .collect();
    for target in [
        Target::Hero(PlayerId::One),
        Target::Hero(PlayerId::Two),
        Target::Minion(g.handle(PlayerId::One, own)),
        Target::Minion(g.handle(PlayerId::One, enemy)),
    ] {
        assert!(possible.contains(&Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None
        }));
    }
    let before = g.full_information_digest();
    assert_eq!(
        g.validate_action(
            PlayerId::One,
            &Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None
            }
        ),
        Err(RuleError::InvalidAction)
    );
    assert_eq!(g.full_information_digest(), before);
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::Two).health, 28);
}

#[test]
fn king_krush_has_immediate_eight_attack_and_no_eighth_board_slot() {
    let mut g = setup();
    let card = hand(&mut g, PlayerId::One, "EX1_543");
    let played = g.resolve(PlayerId::One, card).unwrap();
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
    let body = &g.p(PlayerId::One).board[0];
    assert_eq!(body.card.id, played);
    assert_eq!((g.minion_attack(body), g.minion_max_health(body)), (8, 8));
    assert!(g.ready(PlayerId::One, body));
    let attacker = g.handle(PlayerId::One, played);
    apply(
        &mut g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Minion(attacker),
            defender: Target::Hero(PlayerId::Two),
        },
    );
    assert_eq!(g.p(PlayerId::Two).health, 22);
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(PlayerId::One).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: "EX1_543".into(),
    });
    let another = hand(&mut g, PlayerId::One, "EX1_543");
    for _ in 0..6 {
        fixture(&mut g, PlayerId::One, "CS2_231");
    }
    let before = g.full_information_digest();
    assert!(!g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action, Action::PlayCard { card, .. } if card == another)));
    assert_eq!(g.full_information_digest(), before);
}

#[test]
fn v33_new_cards_are_excluded_from_v32_and_legendary_copy_limit() {
    let old = Arc::new(game_content::classic_classes_v32().unwrap());
    let new = Arc::new(game_content::classic_classes_v33().unwrap());
    assert!(old.card(&"DS1_185".into()).is_none());
    assert!(old.card(&"EX1_543".into()).is_none());
    let mut hunter =
        game_content::fixed_deck_for("classic-4944-classes-v33", Class::Hunter).unwrap();
    let warrior = game_content::fixed_deck_for("classic-4944-classes-v33", Class::Warrior).unwrap();
    assert!(Game::new(
        new.clone(),
        GameConfig {
            seed: 4,
            classes: [Class::Hunter, Class::Warrior],
            decks: [hunter.clone(), warrior.clone()]
        }
    )
    .is_ok());
    hunter[0] = "EX1_543".into();
    assert!(Game::new(
        new,
        GameConfig {
            seed: 4,
            classes: [Class::Hunter, Class::Warrior],
            decks: [hunter.clone(), warrior.clone()]
        }
    )
    .is_err());
    hunter[0] = "DS1_185".into();
    assert!(Game::new(
        old,
        GameConfig {
            seed: 4,
            classes: [Class::Hunter, Class::Warrior],
            decks: [hunter, warrior]
        }
    )
    .is_err());
}

#[test]
fn king_krush_charge_obeys_enemy_taunt() {
    let mut g = setup();
    let taunt = fixture(&mut g, PlayerId::Two, "CS1_042");
    let card = hand(&mut g, PlayerId::One, "EX1_543");
    let played = g.resolve(PlayerId::One, card).unwrap();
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
    let attack_hero = Action::Attack {
        attacker: Target::Minion(g.handle(PlayerId::One, played)),
        defender: Target::Hero(PlayerId::Two),
    };
    let before = g.full_information_digest();
    assert_eq!(
        g.validate_action(PlayerId::One, &attack_hero),
        Err(RuleError::InvalidAction)
    );
    assert_eq!(g.full_information_digest(), before);
    let attacker = g.handle(PlayerId::One, played);
    let defender = g.handle(PlayerId::One, taunt);
    apply(
        &mut g,
        PlayerId::One,
        Action::Attack {
            attacker: Target::Minion(attacker),
            defender: Target::Minion(defender),
        },
    );
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert_eq!(g.p(PlayerId::Two).health, 30);
}

#[test]
fn arcane_shot_uses_spellpower_and_breaks_divine_shield_without_health_loss() {
    let mut g = setup();
    fixture(&mut g, PlayerId::One, "CS2_142");
    let shielded = fixture(&mut g, PlayerId::Two, "EX1_008");
    let card = hand(&mut g, PlayerId::One, "DS1_185");
    let target = Target::Minion(g.handle(PlayerId::One, shielded));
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
    let body = &g.p(PlayerId::Two).board[0];
    assert_eq!(g.minion_max_health(body) - body.damage, 1);
    assert!(!body.divine_shield);
    let card = hand(&mut g, PlayerId::One, "DS1_185");
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::Two).health, 27);
}
