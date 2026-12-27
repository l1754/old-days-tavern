use super::tests::{apply, begin, minion, set_active};
use super::*;
use std::sync::Arc;

fn setup(seed: u64) -> Game {
    let content = Arc::new(game_content::classic_classes_v4().unwrap());
    let mut deck = game_content::fixed_deck_for("classic-4944-classes-v4", Class::Mage).unwrap();
    // A shield and a deathrattle body exercise destruction rather than damage.
    deck[0] = "EX1_023".into();
    deck[1] = "EX1_012".into();
    deck[2] = "CS2_120".into();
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
    game
}

#[test]
fn demolisher_targets_both_enemy_hero_and_minion_and_ignores_other_turn() {
    let mut hit_hero = false;
    let mut hit_minion = false;
    for seed in 1..48 {
        let mut g = setup(seed);
        minion(&mut g, PlayerId::One, "EX1_102");
        let victim = minion(&mut g, PlayerId::Two, "CS2_120");
        let mut events = Vec::new();
        g.start_turn(PlayerId::One, &mut events);
        hit_hero |= g.p(PlayerId::Two).health == 28;
        hit_minion |= g
            .locate(victim)
            .is_some_and(|(owner, index)| g.p(owner).board[index].damage == 2);
        assert_eq!(g.p(PlayerId::One).health, 30);
        if hit_hero && hit_minion {
            break;
        }
    }
    assert!(hit_hero && hit_minion);

    let mut g = setup(2);
    minion(&mut g, PlayerId::One, "EX1_102");
    let mut events = Vec::new();
    g.start_turn(PlayerId::Two, &mut events);
    assert_eq!(g.p(PlayerId::One).health, 30);
}

#[test]
fn nat_pagle_half_chance_is_seeded_and_draws_before_normal_draw() {
    let mut outcomes = [false; 2];
    for seed in 1..64 {
        let mut g = setup(seed);
        minion(&mut g, PlayerId::One, "EX1_557");
        let before = g.p(PlayerId::One).deck.len();
        let mut events = Vec::new();
        g.start_turn(PlayerId::One, &mut events);
        let draws = before - g.p(PlayerId::One).deck.len();
        assert!((1..=2).contains(&draws));
        outcomes[draws - 1] = true;
    }
    assert!(outcomes.into_iter().all(|seen| seen));
}

#[test]
fn doomsayer_destroys_divine_shields_and_itself_before_normal_draw() {
    let mut g = setup(5);
    minion(&mut g, PlayerId::One, "NEW1_021");
    minion(&mut g, PlayerId::One, "EX1_012");
    let shield = minion(&mut g, PlayerId::Two, "EX1_023");
    assert!(g
        .p(PlayerId::Two)
        .board
        .iter()
        .any(|m| m.card.id == shield && m.divine_shield));
    let before = g.p(PlayerId::One).deck.len();
    let mut events = Vec::new();
    g.start_turn(PlayerId::One, &mut events);
    assert!(g.p(PlayerId::One).board.is_empty());
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert!(g
        .p(PlayerId::One)
        .graveyard
        .iter()
        .any(|c| c.card.0 == "NEW1_021"));
    // Bloodmage deathrattle + the ordinary start-of-turn draw.
    assert_eq!(before - g.p(PlayerId::One).deck.len(), 2);
}

#[test]
fn silence_and_earlier_doomsayer_cancel_later_queued_trigger() {
    let mut g = setup(9);
    minion(&mut g, PlayerId::One, "NEW1_021");
    minion(&mut g, PlayerId::One, "EX1_102");
    g.pm(PlayerId::One).board[0].play_order = 1;
    g.pm(PlayerId::One).board[1].play_order = 2;
    let mut events = Vec::new();
    g.start_turn(PlayerId::One, &mut events);
    assert_eq!(g.p(PlayerId::Two).health, 30);
    assert!(g.p(PlayerId::One).board.is_empty());

    let mut g = setup(9);
    let doom = minion(&mut g, PlayerId::One, "NEW1_021");
    let (p, i) = g.locate(doom).unwrap();
    g.pm(p).board[i].silenced = true;
    let mut events = Vec::new();
    g.start_turn(PlayerId::One, &mut events);
    assert!(g.locate(doom).is_some());
}

#[test]
fn end_turn_action_fires_only_the_incoming_players_start_trigger() {
    let mut g = setup(14);
    minion(&mut g, PlayerId::One, "NEW1_021");
    minion(&mut g, PlayerId::Two, "EX1_023");
    set_active(&mut g, PlayerId::Two);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert_eq!(g.active_player(), PlayerId::One);
    assert!(g.p(PlayerId::One).board.is_empty());
    assert!(g.p(PlayerId::Two).board.is_empty());
}

#[test]
fn older_rulesets_reject_start_of_turn_cards_but_preserve_old_catalogs() {
    for old in [
        game_content::classic_classes_v2().unwrap(),
        game_content::classic_classes_v3().unwrap(),
    ] {
        let classes = [Class::Mage; 2];
        let decks = classes
            .map(|class| game_content::fixed_deck_for(&old.identity().release_id, class).unwrap());
        assert!(Game::new(
            Arc::new(old),
            GameConfig {
                seed: 1,
                classes,
                decks
            }
        )
        .is_ok());
    }
    let content = game_content::classic_classes_v4().unwrap();
    let mut manifest = content.manifest().clone();
    manifest.ruleset_id = "classic-slice-rules-v68".into();
    let modified = Arc::new(
        ContentCatalog::checked_parts(manifest, content.cards().clone(), "test".into()).unwrap(),
    );
    let decks = [Class::Mage; 2]
        .map(|class| game_content::fixed_deck_for("classic-4944-classes-v4", class).unwrap());
    assert!(matches!(
        Game::new(
            modified,
            GameConfig {
                seed: 1,
                classes: [Class::Mage; 2],
                decks
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
}
