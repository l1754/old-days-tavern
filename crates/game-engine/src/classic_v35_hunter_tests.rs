use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup(seed: u64) -> Game {
    let classes = [Class::Hunter, Class::Warrior];
    let mut game = Game::new(
        Arc::new(game_content::classic_classes_v35().unwrap()),
        GameConfig {
            seed,
            classes,
            decks: classes.map(|class| {
                game_content::fixed_deck_for("classic-4944-classes-v35", class).unwrap()
            }),
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}
fn inject(game: &mut Game, player: PlayerId, id: &str) {
    let entity = EntityId(game.state.next_entity);
    game.state.next_entity += 1;
    game.pm(player).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
}
fn minion(game: &mut Game, player: PlayerId, id: &str) -> EntityId {
    inject(game, player, id);
    super::tests::minion(game, player, id)
}
fn cast(game: &mut Game, id: &str) {
    inject(game, PlayerId::One, id);
    let card = hand(game, PlayerId::One, id);
    apply(
        game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
}
fn find(g: &Game, id: EntityId) -> &Minion {
    g.p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.id == id)
        .unwrap()
}
#[test]
fn animal_companion_uniform_three_identity_pool_and_full_board_rejection() {
    let mut found = BTreeSet::new();
    for seed in 1..=96 {
        let mut game = setup(seed);
        cast(&mut game, "NEW1_031");
        assert_eq!(game.p(PlayerId::One).board.len(), 1);
        let token = &game.p(PlayerId::One).board[0];
        assert!(matches!(
            token.card.card.0.as_str(),
            "NEW1_032" | "NEW1_033" | "NEW1_034"
        ));
        found.insert(token.card.card.0.clone());
    }
    assert_eq!(found.len(), 3);
    let mut game = setup(3);
    for _ in 0..7 {
        minion(&mut game, PlayerId::One, "CS2_231");
    }
    inject(&mut game, PlayerId::One, "NEW1_031");
    let card = hand(&mut game, PlayerId::One, "NEW1_031");
    let action = Action::PlayCard {
        card,
        target: None,
        position: None,
        choice: None,
    };
    assert_eq!(
        game.validate_action(PlayerId::One, &action),
        Err(RuleError::InvalidAction)
    );
}

#[test]
fn timber_wolf_follows_controller_then_disappears_on_death() {
    let mut game = setup(4);
    let own_beast = minion(&mut game, PlayerId::One, "EX1_534t");
    let enemy_beast = minion(&mut game, PlayerId::Two, "EX1_534t");
    let wolf = minion(&mut game, PlayerId::One, "DS1_175");
    game.recompute_auras();
    assert_eq!(game.minion_attack(find(&game, own_beast)), 3);
    let own_index = game
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.id == own_beast)
        .unwrap();
    game.pm(PlayerId::One).board[own_index].silenced = true;
    game.recompute_auras();
    assert_eq!(game.minion_attack(find(&game, own_beast)), 2);
    game.pm(PlayerId::One).board[own_index].silenced = false;
    game.recompute_auras();
    assert_eq!(
        game.minion_attack(
            game.p(PlayerId::Two)
                .board
                .iter()
                .find(|m| m.card.id == enemy_beast)
                .unwrap()
        ),
        2
    );
    // Leave Wolf as the sole transferable body.
    let own = game
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.id == own_beast)
        .unwrap();
    game.pm(PlayerId::One).board.remove(own);
    let mut events = Vec::new();
    game.take_control(PlayerId::Two, &mut events);
    game.recompute_auras();
    assert!(game
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.id == wolf));
    assert_eq!(
        game.minion_attack(
            game.p(PlayerId::Two)
                .board
                .iter()
                .find(|m| m.card.id == enemy_beast)
                .unwrap()
        ),
        3
    );
    let index = game
        .p(PlayerId::Two)
        .board
        .iter()
        .position(|m| m.card.id == wolf)
        .unwrap();
    game.pm(PlayerId::Two).board.remove(index);
    game.recompute_auras();
    assert_eq!(
        game.minion_attack(
            game.p(PlayerId::Two)
                .board
                .iter()
                .find(|m| m.card.id == enemy_beast)
                .unwrap()
        ),
        2
    );
}
#[test]
fn hounds_snapshot_enemy_count_zero_and_board_cap_with_dynamic_auras() {
    let mut game = setup(35);
    cast(&mut game, "EX1_538");
    assert!(game.p(PlayerId::One).board.is_empty());
    for _ in 0..4 {
        minion(&mut game, PlayerId::Two, "CS2_231");
    }
    let wolf = minion(&mut game, PlayerId::One, "DS1_175");
    let leokk = minion(&mut game, PlayerId::One, "NEW1_033");
    let non_beast = minion(&mut game, PlayerId::One, "CS2_231");
    game.recompute_auras();
    cast(&mut game, "EX1_538");
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    assert_eq!(
        game.p(PlayerId::One)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "EX1_538t")
            .count(),
        4
    );

    assert_eq!(game.minion_attack(find(&game, wolf)), 2); // Leokk, not self
    assert_eq!(game.minion_attack(find(&game, leokk)), 3); // Wolf, not self
    assert_eq!(game.minion_attack(find(&game, non_beast)), 2); // Leokk only
    for hound in game
        .p(PlayerId::One)
        .board
        .iter()
        .filter(|m| m.card.card.0 == "EX1_538t")
    {
        assert_eq!(game.minion_attack(hound), 3);
        assert!(game.legal_actions(PlayerId::One).iter().any(|action| matches!(action.action, Action::Attack { attacker: Target::Minion(handle), .. } if handle == game.handle(PlayerId::One, hound.card.id))));
    }
    let idx = game
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.id == wolf)
        .unwrap();
    game.pm(PlayerId::One).board[idx].silenced = true;
    game.recompute_auras();
    assert_eq!(
        game.minion_attack(game.p(PlayerId::One).board.last().unwrap()),
        2
    );
    let idx = game
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.id == leokk)
        .unwrap();
    game.pm(PlayerId::One).board[idx].silenced = true;
    game.recompute_auras();
    assert_eq!(
        game.minion_attack(game.p(PlayerId::One).board.last().unwrap()),
        1
    );
}
