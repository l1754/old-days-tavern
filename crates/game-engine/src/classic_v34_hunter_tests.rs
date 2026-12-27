use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let classes = [Class::Hunter, Class::Warrior];
    let mut game = Game::new(
        Arc::new(game_content::classic_classes_v34().unwrap()),
        GameConfig {
            seed: 34,
            classes,
            decks: [
                game_content::fixed_deck_for("classic-4944-classes-v34", classes[0]).unwrap(),
                game_content::fixed_deck_for("classic-4944-classes-v34", classes[1]).unwrap(),
            ],
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn fixture(game: &mut Game, player: PlayerId, card: &str) -> EntityId {
    let entity = EntityId(game.state.next_entity);
    game.state.next_entity += 1;
    game.pm(player).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: card.into(),
    });
    minion(game, player, card)
}

fn cast(game: &mut Game, id: &str, target: Option<Target>) {
    let card = hand(game, PlayerId::One, id);
    apply(
        game,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    );
}

#[test]
fn multi_shot_requires_two_distinct_enemy_minions_and_respects_shields_spellpower() {
    let mut game = setup();
    let card = hand(&mut game, PlayerId::One, "DS1_183");
    let no_target = Action::PlayCard {
        card,
        target: None,
        position: None,
        choice: None,
    };
    let before = game.full_information_digest();
    assert!(!game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == no_target));
    assert_eq!(
        game.validate_action(PlayerId::One, &no_target),
        Err(RuleError::InvalidAction)
    );
    assert_eq!(game.full_information_digest(), before);
    fixture(&mut game, PlayerId::Two, "EX1_008"); // Divine Shield
    assert!(!game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == no_target));
    fixture(&mut game, PlayerId::Two, "CS1_069"); // 3/6
    fixture(&mut game, PlayerId::One, "CS2_142"); // Spell Damage +1
    assert!(game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == no_target));
    apply(&mut game, PlayerId::One, no_target);
    let board = &game.p(PlayerId::Two).board;
    assert_eq!(board.len(), 2);
    assert!(!board[0].divine_shield);
    assert_eq!(board[0].damage, 0);
    assert_eq!(board[1].damage, 4);
}

#[test]
fn deadly_shot_includes_high_attack_stealth_and_elusive_and_rejects_empty_board() {
    let mut game = setup();
    let card = hand(&mut game, PlayerId::One, "EX1_617");
    let play = Action::PlayCard {
        card,
        target: None,
        position: None,
        choice: None,
    };
    let before = game.full_information_digest();
    assert_eq!(
        game.validate_action(PlayerId::One, &play),
        Err(RuleError::InvalidAction)
    );
    assert_eq!(game.full_information_digest(), before);
    let high = fixture(&mut game, PlayerId::Two, "CS1_069");
    game.pm(PlayerId::Two).board[0].attack_bonus = 40;
    assert!(game
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| a.action == play));
    apply(&mut game, PlayerId::One, play);
    assert!(game.p(PlayerId::Two).board.is_empty());
    let hidden = fixture(&mut game, PlayerId::Two, "EX1_028");
    let entity = EntityId(game.state.next_entity);
    game.state.next_entity += 1;
    game.pm(PlayerId::One).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: "EX1_617".into(),
    });
    cast(&mut game, "EX1_617", None);
    assert!(!game
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.id == hidden));
    assert_ne!(high, hidden);
    let elusive = fixture(&mut game, PlayerId::Two, "DREAM_01");
    let entity = EntityId(game.state.next_entity);
    game.state.next_entity += 1;
    game.pm(PlayerId::One).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: "EX1_617".into(),
    });
    cast(&mut game, "EX1_617", None);
    assert!(!game
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.id == elusive));
}

#[test]
fn highmane_summons_two_beast_hyenas_and_silence_suppresses_deathrattle() {
    for (fill, expected) in [(0, 2), (5, 2), (6, 1)] {
        let mut game = setup();
        let lion = fixture(&mut game, PlayerId::One, "EX1_534");
        for _ in 0..fill {
            fixture(&mut game, PlayerId::One, "CS2_231");
        }
        let idx = game
            .p(PlayerId::One)
            .board
            .iter()
            .position(|m| m.card.id == lion)
            .unwrap();
        game.pm(PlayerId::One).board[idx].damage = 3;
        let target = game.handle(PlayerId::One, lion);
        cast(&mut game, "DS1_185", Some(Target::Minion(target)));
        let hyenas: Vec<_> = game
            .p(PlayerId::One)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "EX1_534t")
            .collect();
        assert_eq!(hyenas.len(), expected);
        for hyena in hyenas {
            assert_eq!(
                (game.minion_attack(hyena), game.minion_max_health(hyena)),
                (2, 2)
            );
        }
    }
    let mut game = setup();
    let lion = fixture(&mut game, PlayerId::One, "EX1_534");
    game.pm(PlayerId::One).board[0].silenced = true;
    game.pm(PlayerId::One).board[0].damage = 3;
    let target = game.handle(PlayerId::One, lion);
    cast(&mut game, "DS1_185", Some(Target::Minion(target)));
    assert!(game.p(PlayerId::One).board.is_empty());
}
#[test]
fn highmane_pending_deathrattle_at_zero_free_slots_does_not_overfill() {
    let mut game = setup();
    let lion = fixture(&mut game, PlayerId::One, "EX1_534");
    let rattles = game.def(&"EX1_534".into()).deathrattle.clone();
    let position = game
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.id == lion)
        .unwrap();
    game.pm(PlayerId::One).board.remove(position);
    // Model a full-board checkpoint after another pending trigger fills the freed slot.
    for _ in 0..7 {
        fixture(&mut game, PlayerId::One, "CS2_231");
    }
    let mut events = Vec::new();
    game.run_deathrattle(PlayerId::One, &rattles, position, None, &mut events);
    assert_eq!(game.p(PlayerId::One).board.len(), 7);
    assert!(!game
        .p(PlayerId::One)
        .board
        .iter()
        .any(|m| m.card.card.0 == "EX1_534t"));
}

#[test]
fn multi_shot_kills_two_highmanes_in_one_batch_and_summons_four_hyenas() {
    let mut game = setup();
    for _ in 0..2 {
        let lion = fixture(&mut game, PlayerId::Two, "EX1_534");
        let index = game
            .p(PlayerId::Two)
            .board
            .iter()
            .position(|m| m.card.id == lion)
            .unwrap();
        game.pm(PlayerId::Two).board[index].damage = 2;
    }
    cast(&mut game, "DS1_183", None);
    let board = &game.p(PlayerId::Two).board;
    assert_eq!(board.len(), 4);
    assert!(board.iter().all(|m| m.card.card.0 == "EX1_534t"));
}

#[test]
fn deadly_shot_on_enemy_highmane_resolves_enemy_deathrattle() {
    let mut game = setup();
    fixture(&mut game, PlayerId::Two, "EX1_534");
    cast(&mut game, "EX1_617", None);
    let board = &game.p(PlayerId::Two).board;
    assert_eq!(board.len(), 2);
    assert!(board.iter().all(|m| m.card.card.0 == "EX1_534t"));
}
