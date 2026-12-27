use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game(class: Class) -> Game {
    let content = Arc::new(game_content::classic_classes_v8().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v8", class).unwrap();
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 73,
            classes: [class, class],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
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

fn equip(game: &mut Game, owner: PlayerId, id: &str) {
    let entity = EntityId(game.state.next_entity);
    game.state.next_entity += 1;
    game.equip_weapon(
        owner,
        CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: entity,
            card: id.into(),
        },
        &mut Vec::new(),
    );
}

fn play(game: &mut Game, actor: PlayerId, id: &str, position: Option<u8>) {
    set_active(game, actor);
    let card = hand(game, actor, id);
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    );
}

fn play_minion(game: &mut Game, actor: PlayerId, id: &str) {
    let position = game.p(actor).board.len() as u8;
    play(game, actor, id, Some(position));
}

fn flames(game: &Game, owner: PlayerId) -> Vec<EntityId> {
    game.p(owner)
        .board
        .iter()
        .filter(|m| m.card.card.0 == "EX1_614t")
        .map(|m| m.card.id)
        .collect()
}

#[test]
fn illidan_summons_one_two_one_flame_per_own_card_and_stops_on_silence_or_full_board() {
    let mut game = game(Class::Mage);
    let illidan = minion(&mut game, PlayerId::One, "EX1_614");
    stock(&mut game, PlayerId::One, "CS2_231", 12);
    stock(&mut game, PlayerId::One, "CS2_023", 1);
    stock(&mut game, PlayerId::Two, "CS2_231", 2);

    play_minion(&mut game, PlayerId::One, "CS2_231");
    let first = flames(&game, PlayerId::One);
    assert_eq!(first.len(), 1);
    let (owner, index) = game.locate(first[0]).unwrap();
    let flame = &game.p(owner).board[index];
    assert_eq!(
        (game.minion_attack(flame), game.minion_max_health(flame)),
        (2, 1)
    );
    // Illidan, the played Wisp and the summoned Flame.
    assert_eq!(game.p(PlayerId::One).board.len(), 3);

    play_minion(&mut game, PlayerId::One, "CS2_231");
    assert_eq!(flames(&game, PlayerId::One).len(), 2);

    // The opponent's cards never trigger the controller's Illidan.
    play_minion(&mut game, PlayerId::Two, "CS2_231");
    assert_eq!(flames(&game, PlayerId::One).len(), 2);
    assert!(flames(&game, PlayerId::Two).is_empty());

    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(illidan)),
        false,
        None,
        &mut Vec::new(),
    );
    play_minion(&mut game, PlayerId::One, "CS2_231");
    assert_eq!(flames(&game, PlayerId::One).len(), 2);

    // A full board cannot play another minion, so the last card is a spell.
    while game.p(PlayerId::One).board.len() < 7 {
        minion(&mut game, PlayerId::One, "CS2_231");
    }
    let entities = game.state.next_entity;
    play(&mut game, PlayerId::One, "CS2_023", None);
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    assert_eq!(game.state.next_entity, entities);
}

#[test]
fn illidan_never_exceeds_seven_minions_when_the_played_card_is_a_minion() {
    let mut game = game(Class::Mage);
    minion(&mut game, PlayerId::One, "EX1_614");
    stock(&mut game, PlayerId::One, "CS2_231", 8);
    while game.p(PlayerId::One).board.len() < 6 {
        minion(&mut game, PlayerId::One, "CS2_231");
    }
    play_minion(&mut game, PlayerId::One, "CS2_231");
    // The played minion occupies the last slot, so the queued Flame is refused.
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    assert!(flames(&game, PlayerId::One).is_empty());
}

#[test]
fn spiteful_smith_enrage_adds_weapon_attack_until_healed_silenced_or_dead() {
    let mut game = game(Class::Warrior);
    let smith = minion(&mut game, PlayerId::One, "CS2_221");
    stock(&mut game, PlayerId::One, "CS2_221", 2);
    equip(&mut game, PlayerId::One, "CS2_106");
    let weapon_attack =
        |g: &Game| g.weapon_attack(PlayerId::One, g.p(PlayerId::One).weapon.as_ref().unwrap());
    // Classic Fiery War Axe is 3 Attack, so Enrage takes it to 5.
    assert_eq!(weapon_attack(&game), 3);

    game.damage(InternalTarget::Minion(smith), 1, None, &mut Vec::new());
    assert_eq!(weapon_attack(&game), 5);
    assert_eq!(game.attack_value(InternalTarget::Hero(PlayerId::One)), 5);
    let view = game.observe(PlayerId::One);
    assert_eq!(view.players[0].weapon.as_ref().unwrap().attack, 5);

    game.heal(InternalTarget::Minion(smith), 1, None, &mut Vec::new());
    assert_eq!(weapon_attack(&game), 3);

    game.damage(InternalTarget::Minion(smith), 1, None, &mut Vec::new());
    game.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(smith)),
        false,
        None,
        &mut Vec::new(),
    );
    assert_eq!(weapon_attack(&game), 3);

    // Two damaged smiths stack, and removing one leaves the other's bonus.
    let first = minion(&mut game, PlayerId::One, "CS2_221");
    let second = minion(&mut game, PlayerId::One, "CS2_221");
    game.damage(InternalTarget::Minion(first), 1, None, &mut Vec::new());
    game.damage(InternalTarget::Minion(second), 1, None, &mut Vec::new());
    assert_eq!(weapon_attack(&game), 7);
    game.checkpoint_with_destroyed(&mut Vec::new(), &[first]);
    assert_eq!(weapon_attack(&game), 5);
}

#[test]
fn old_rules_reject_v73_fields_and_the_model_rejects_bad_shapes() {
    let content = game_content::classic_classes_v8().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v72".into();
    let forged = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v8", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            forged,
            GameConfig {
                seed: 73,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck],
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));

    let mut cards = content.cards().clone();
    cards
        .get_mut(&"CS2_221".into())
        .unwrap()
        .damaged_weapon_attack = 3;
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );

    let mut cards = content.cards().clone();
    cards.get_mut(&"EX1_614".into()).unwrap().card_play_summon = Some("CS2_231".into());
    assert!(
        ContentCatalog::checked_parts(content.manifest().clone(), cards, "test".into()).is_err()
    );

    let old = game_content::classic_classes_v7().unwrap();
    assert_eq!(old.identity().ruleset_id, "classic-slice-rules-v72");
    assert!(old.card(&"EX1_614".into()).is_none());
    assert!(old.card(&"CS2_221".into()).is_none());
}
