use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game() -> Game {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v11", Class::Mage).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 76,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    stock(&mut game, PlayerId::One, "CS2_231", 8);
    stock(&mut game, PlayerId::Two, "CS2_231", 8);
    game
}

fn stock(game: &mut Game, owner: PlayerId, id: &str, count: usize) {
    for _ in 0..count {
        let entity = EntityId(game.state.next_entity);
        game.state.next_entity += 1;
        game.pm(owner).deck.push(CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: entity,
            card: id.into(),
        });
    }
}

fn play(
    game: &mut Game,
    actor: PlayerId,
    id: &str,
    target: Option<Target>,
    position: Option<u8>,
) -> Transition {
    set_active(game, actor);
    let card = hand(game, actor, id);
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    )
}

#[test]
fn deathwing_destroys_other_minions_and_discards_the_hand() {
    let mut game = game();
    minion(&mut game, PlayerId::One, "CS2_231");
    minion(&mut game, PlayerId::Two, "CS2_231");
    minion(&mut game, PlayerId::Two, "CS2_231");
    let kept = hand(&mut game, PlayerId::One, "CS2_231");
    assert!(!game.p(PlayerId::One).hand.is_empty());
    let _ = kept;
    let position = game.p(PlayerId::One).board.len() as u8;
    let result = play(&mut game, PlayerId::One, "NEW1_030", None, Some(position));
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Died { .. })));
    assert!(game.p(PlayerId::One).hand.is_empty());
    assert!(game.p(PlayerId::Two).board.is_empty());
    assert_eq!(game.p(PlayerId::One).board.len(), 1);
    assert_eq!(game.p(PlayerId::One).board[0].card.card.0, "NEW1_030");
}

#[test]
fn mukla_gives_two_bananas_that_buff_any_minion() {
    let mut game = game();
    let wisp = minion(&mut game, PlayerId::One, "CS2_231");
    let before = game.p(PlayerId::Two).hand.len();
    let position = game.p(PlayerId::One).board.len() as u8;
    play(&mut game, PlayerId::One, "EX1_014", None, Some(position));
    assert_eq!(game.p(PlayerId::Two).hand.len(), before + 2);
    assert_eq!(
        game.p(PlayerId::Two)
            .hand
            .iter()
            .filter(|c| c.card.0 == "EX1_014t")
            .count(),
        2
    );

    let target = Target::Minion(game.handle(PlayerId::Two, wisp));
    play(&mut game, PlayerId::Two, "EX1_014t", Some(target), None);
    let (owner, index) = game.locate(wisp).unwrap();
    let body = &game.p(owner).board[index];
    assert_eq!(
        (game.minion_attack(body), game.minion_max_health(body)),
        (2, 2)
    );
}

#[test]
fn old_rules_reject_v76_effects_and_the_model_rejects_bad_shapes() {
    let content = game_content::classic_classes_v25().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v75".into();
    let forged = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v11", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            forged,
            GameConfig {
                seed: 76,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let mut cards = content.cards().clone();
    cards.get_mut(&"EX1_014".into()).unwrap().effects = vec![EffectOp::GiveOpponentCards {
        card: "EX1_014t".into(),
        count: 1,
    }];
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );
    let old = game_content::classic_classes_v10().unwrap();
    assert!(old.card(&"NEW1_030".into()).is_none());
    assert!(old.card(&"EX1_014".into()).is_none());
}
