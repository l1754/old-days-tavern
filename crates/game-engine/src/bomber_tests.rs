use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game(seed: u64) -> Game {
    let content = Arc::new(game_content::classic_classes_v10().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v10", Class::Mage).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed,
            classes: [Class::Mage, Class::Mage],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    stock(&mut game, PlayerId::Two, "CS2_120", 2);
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

fn play_bomber(game: &mut Game) -> (EntityId, Transition) {
    set_active(game, PlayerId::One);
    let position = game.p(PlayerId::One).board.len() as u8;
    let card = hand(game, PlayerId::One, "EX1_082");
    let id = game.resolve(PlayerId::One, card).unwrap();
    let result = apply(
        game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(position),
            choice: None,
        },
    );
    (id, result)
}

#[test]
fn bomber_deals_exactly_three_one_damage_hits_and_never_targets_itself() {
    let mut game = game(75);
    minion(&mut game, PlayerId::Two, "CS2_120");
    let (bomber, result) = play_bomber(&mut game);
    let hits = result
        .events
        .iter()
        .filter(|e| matches!(e, PlayerEvent::Damaged { amount: 1, .. }))
        .count();
    assert_eq!(hits, 3);

    let dealt: i32 = (30 - game.p(PlayerId::One).health)
        + (30 - game.p(PlayerId::Two).health)
        + game
            .p(PlayerId::One)
            .board
            .iter()
            .map(|m| m.damage as i32)
            .sum::<i32>()
        + game
            .p(PlayerId::Two)
            .board
            .iter()
            .map(|m| m.damage as i32)
            .sum::<i32>();
    assert_eq!(dealt, 3);

    let (owner, index) = game.locate(bomber).unwrap();
    assert_eq!(game.p(owner).board[index].damage, 0);
}

#[test]
fn bomber_spends_all_three_hits_even_when_a_body_dies() {
    for seed in [1u64, 2, 3, 4, 5, 6, 7, 8] {
        let mut game = game(seed);
        stock(&mut game, PlayerId::One, "CS2_231", 1);
        minion(&mut game, PlayerId::One, "CS2_231");
        let (_, result) = play_bomber(&mut game);
        let hits = result
            .events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Damaged { amount: 1, .. }))
            .count();
        assert_eq!(hits, 3, "seed {seed}");
        assert!(game.p(PlayerId::One).board.len() <= 2);
    }
}

#[test]
fn old_rules_reject_the_bomber_and_the_model_rejects_bad_counts() {
    let content = game_content::classic_classes_v10().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v74".into();
    let forged = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v10", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            forged,
            GameConfig {
                seed: 75,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck],
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));

    let mut cards = content.cards().clone();
    cards.get_mut(&"EX1_082".into()).unwrap().effects =
        vec![EffectOp::DamageRandomOtherCharacters { count: 2 }];
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );

    let old = game_content::classic_classes_v9().unwrap();
    assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v74");
    assert!(old.card(&"EX1_082".into()).is_none());
}
