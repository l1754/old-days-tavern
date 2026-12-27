use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game(seed: u64) -> Game {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v20", Class::Druid).unwrap();
    let mut g = Game::new(
        content,
        GameConfig {
            seed,
            classes: [Class::Druid; 2],
            decks: [deck.clone(), deck],
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn stock(g: &mut Game, p: PlayerId, id: &str) {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(p).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
}
fn body(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    stock(g, p, id);
    let entity = minion(g, p, id);
    g.state.next_play_order += 1;
    let order = g.state.next_play_order;
    g.pm(p)
        .board
        .iter_mut()
        .find(|m| m.card.id == entity)
        .unwrap()
        .play_order = order;
    entity
}
fn play_on(g: &mut Game, actor: PlayerId, card: &str, id: EntityId) {
    let choice = Some(Target::Minion(g.handle(actor, id)));
    play(g, actor, card, choice);
}
fn play(g: &mut Game, p: PlayerId, id: &str, target: Option<Target>) {
    stock(g, p, id);
    let card = hand(g, p, id);
    apply(
        g,
        p,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    );
}

#[test]
fn mark_of_the_wild_grants_taunt_and_two_two_permanently() {
    let mut g = game(130);
    let ally = body(&mut g, PlayerId::One, "CS2_182");
    play_on(&mut g, PlayerId::One, "CS2_009", ally);
    let m = &g.p(PlayerId::One).board[0];
    assert_eq!(
        (m.attack_bonus, m.health_bonus, m.granted_taunt),
        (2, 2, true)
    );
    assert!(g.minion_taunt(m));
    apply(&mut g, PlayerId::One, Action::EndTurn);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    let m = &g.p(PlayerId::One).board[0];
    assert_eq!((m.attack_bonus, m.health_bonus), (2, 2));
}

#[test]
fn mark_of_the_wild_can_be_placed_on_an_enemy_minion() {
    let mut g = game(131);
    let enemy = body(&mut g, PlayerId::Two, "CS2_182");
    play_on(&mut g, PlayerId::One, "CS2_009", enemy);
    let m = &g.p(PlayerId::Two).board[0];
    assert_eq!(
        (m.attack_bonus, m.health_bonus, m.granted_taunt),
        (2, 2, true)
    );
}

#[test]
fn wild_growth_adds_an_empty_crystal_without_refilling_mana() {
    let mut g = game(132);
    g.pm(PlayerId::One).max_mana = 3;
    g.pm(PlayerId::One).mana = 3;
    play(&mut g, PlayerId::One, "CS2_013", None);
    // Paying the 2-mana cost leaves 1 mana; the new crystal is empty.
    assert_eq!(
        (g.p(PlayerId::One).max_mana, g.p(PlayerId::One).mana),
        (4, 1)
    );
    let mut capped = game(133);
    capped.pm(PlayerId::One).max_mana = 10;
    capped.pm(PlayerId::One).mana = 10;
    play(&mut capped, PlayerId::One, "CS2_013", None);
    assert_eq!(
        (
            capped.p(PlayerId::One).max_mana,
            capped.p(PlayerId::One).mana
        ),
        (10, 8)
    );
}

#[test]
fn naturalize_destroys_any_minion_and_the_opponent_draws_two() {
    let mut g = game(134);
    let enemy = body(&mut g, PlayerId::Two, "CS2_182");
    let enemy_hand = g.p(PlayerId::Two).hand.len();
    let enemy_deck = g.p(PlayerId::Two).deck.len();
    play_on(&mut g, PlayerId::One, "EX1_161", enemy);
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert_eq!(g.p(PlayerId::Two).hand.len(), enemy_hand + 2);
    assert_eq!(g.p(PlayerId::Two).deck.len(), enemy_deck - 2);
    let own = body(&mut g, PlayerId::One, "CS2_182");
    let again = g.p(PlayerId::Two).hand.len();
    play_on(&mut g, PlayerId::One, "EX1_161", own);
    assert!(g.p(PlayerId::One).board.is_empty());
    assert_eq!(g.p(PlayerId::Two).hand.len(), again + 2);
}

#[test]
fn v83_rejects_v84_effects_while_v20_replays() {
    let content = game_content::classic_classes_v25().unwrap();
    let mut old = content.manifest().clone();
    old.ruleset_id = "classic-slice-rules-v83".into();
    let old = Arc::new(
        ContentCatalog::checked_parts(old, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v20", Class::Druid).unwrap();
    assert!(matches!(
        Game::new(
            old,
            GameConfig {
                seed: 135,
                classes: [Class::Druid; 2],
                decks: [deck.clone(), deck.clone()]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let config = GameConfig {
        seed: 135,
        classes: [Class::Druid; 2],
        decks: [deck.clone(), deck],
    };
    let mut g = Game::new(Arc::new(content), config.clone()).unwrap();
    let mut replay = FullReplay::new(&g, config).unwrap();
    for player in PlayerId::ALL {
        replay
            .apply_and_record(&mut g, player, Action::Mulligan { cards: vec![] })
            .unwrap();
    }
    let mut steps = 0;
    while g.phase() != Phase::Finished && steps < 60 {
        let actor = g.active_player();
        let choices: Vec<Action> = g
            .observe(actor)
            .legal_actions
            .iter()
            .map(|a| a.action.clone())
            .filter(|a| !matches!(a, Action::Concede))
            .collect();
        if choices.is_empty() {
            break;
        }
        replay
            .apply_and_record(&mut g, actor, choices[steps % choices.len()].clone())
            .unwrap();
        steps += 1;
    }
    assert_eq!(replay.replay(g.content.clone()).unwrap().state, g.state);
}
