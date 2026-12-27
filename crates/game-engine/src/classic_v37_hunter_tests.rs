use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup() -> Game {
    let classes = [Class::Hunter, Class::Hunter];
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v37().unwrap()),
        GameConfig {
            seed: 37,
            classes,
            decks: classes.map(|class| {
                game_content::fixed_deck_for("classic-4944-classes-v37", class).unwrap()
            }),
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn inject(g: &mut Game, owner: PlayerId, id: &str) {
    let entity = EntityId(g.state.next_entity);
    g.state.next_entity += 1;
    g.pm(owner).deck.push(CardInstance {
        cost_reduction: 0,
        cost_increase: 0,
        id: entity,
        card: id.into(),
    });
}
fn body(g: &mut Game, owner: PlayerId, id: &str) -> EntityId {
    inject(g, owner, id);
    minion(g, owner, id)
}
fn summon(g: &mut Game, owner: PlayerId, id: &str) -> EntityId {
    let mut events = Vec::new();
    g.summon_token(owner, &id.into(), 0, &mut events).unwrap()
}
fn play(g: &mut Game, owner: PlayerId, id: &str) -> Vec<PlayerEvent> {
    g.pm(owner).mana = 10;
    inject(g, owner, id);
    let card = hand(g, owner, id);
    apply(
        g,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    )
    .events
}
fn kill(g: &mut Game, ids: &[EntityId]) {
    let mut events = Vec::new();
    g.checkpoint_with_destroyed(&mut events, ids);
}

#[test]
fn hyena_only_grows_from_own_beast_deaths_and_excludes_dying_source() {
    let mut g = setup();
    let hyena = body(&mut g, PlayerId::One, "EX1_531");
    let enemy_beast = body(&mut g, PlayerId::Two, "EX1_534t");
    kill(&mut g, &[enemy_beast]);
    assert_eq!(
        g.p(PlayerId::One).board[g.locate(hyena).unwrap().1].attack_bonus,
        0
    );
    let nonbeast = body(&mut g, PlayerId::One, "CS2_231");
    kill(&mut g, &[nonbeast]);
    assert_eq!(
        g.p(PlayerId::One).board[g.locate(hyena).unwrap().1].attack_bonus,
        0
    );
    let beast = body(&mut g, PlayerId::One, "EX1_534t");
    kill(&mut g, &[beast]);
    let m = &g.p(PlayerId::One).board[g.locate(hyena).unwrap().1];
    assert_eq!((m.attack_bonus, m.health_bonus), (2, 1));
    let second = body(&mut g, PlayerId::One, "EX1_534t");
    kill(&mut g, &[hyena, second]);
    assert!(g.locate(hyena).is_none());
    let silent = body(&mut g, PlayerId::One, "EX1_531");
    let silent_index = g.locate(silent).unwrap().1;
    g.pm(PlayerId::One).board[silent_index].silenced = true;
    let beast = body(&mut g, PlayerId::One, "EX1_534t");
    kill(&mut g, &[beast]);
    assert_eq!(
        g.p(PlayerId::One).board[g.locate(silent).unwrap().1].attack_bonus,
        0
    );
    // Transferred Beast deaths belong to the current controller.
    let foreign = body(&mut g, PlayerId::Two, "EX1_534t");
    let foreign_index = g.locate(foreign).unwrap().1;
    let moved = g.pm(PlayerId::Two).board.remove(foreign_index);
    g.pm(PlayerId::One).board.push(moved);
    let active = body(&mut g, PlayerId::One, "EX1_531");
    kill(&mut g, &[foreign]);
    assert_eq!(
        g.p(PlayerId::One).board[g.locate(active).unwrap().1].attack_bonus,
        2
    );
}

#[test]
fn buzzard_draws_on_own_summoned_or_played_beasts_but_not_self_or_enemy() {
    let mut g = setup();
    let initial = g.p(PlayerId::One).hand.len();
    let initial_deck = g.p(PlayerId::One).deck.len();
    play(&mut g, PlayerId::One, "CS2_237");
    assert_eq!(g.p(PlayerId::One).hand.len(), initial);
    assert_eq!(g.p(PlayerId::One).deck.len(), initial_deck);
    summon(&mut g, PlayerId::Two, "EX1_534t");
    assert_eq!(g.p(PlayerId::One).deck.len(), initial_deck);
    summon(&mut g, PlayerId::One, "CS2_231");
    assert_eq!(g.p(PlayerId::One).deck.len(), initial_deck);
    summon(&mut g, PlayerId::One, "EX1_534t");
    assert_eq!(g.p(PlayerId::One).deck.len(), initial_deck - 1);
    let events = play(&mut g, PlayerId::One, "EX1_531");
    assert!(events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Drawn { .. })));
    let buzzard = g
        .p(PlayerId::One)
        .board
        .iter()
        .position(|m| m.card.card.0 == "CS2_237")
        .unwrap();
    g.pm(PlayerId::One).board[buzzard].silenced = true;
    let remaining = g.p(PlayerId::One).deck.len();
    summon(&mut g, PlayerId::One, "EX1_534t");
    assert_eq!(g.p(PlayerId::One).deck.len(), remaining);
}

#[test]
fn buzzard_full_hand_burns_and_empty_deck_fatigues_after_summon_event() {
    let mut g = setup();
    body(&mut g, PlayerId::One, "CS2_237");
    while g.p(PlayerId::One).hand.len() < 10 {
        let card = g.pm(PlayerId::One).deck.pop().unwrap();
        g.pm(PlayerId::One).hand.push(card);
    }
    let before = g.p(PlayerId::One).deck.len();
    let mut events = Vec::new();
    g.summon_token(PlayerId::One, &"EX1_534t".into(), 0, &mut events);
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert_eq!(g.p(PlayerId::One).deck.len(), before - 1);
    assert!(
        events
            .iter()
            .position(|e| matches!(e, Event::Summoned(..)))
            .unwrap()
            < events
                .iter()
                .position(|e| matches!(e, Event::Burned(..)))
                .unwrap()
    );
    g.pm(PlayerId::One).deck.clear();
    let health = g.p(PlayerId::One).health;
    let fatigue = g.p(PlayerId::One).fatigue;
    let mut events = Vec::new();
    g.summon_token(PlayerId::One, &"EX1_534t".into(), 0, &mut events);
    assert_eq!(g.p(PlayerId::One).fatigue, fatigue + 1);
    assert_eq!(g.p(PlayerId::One).health, health - (fatigue + 1) as i32);
    assert!(
        events
            .iter()
            .position(|e| matches!(e, Event::Summoned(..)))
            .unwrap()
            < events
                .iter()
                .position(|e| matches!(e, Event::Damage { .. }))
                .unwrap()
    );
}

#[test]
fn rhino_charge_public_hypothesis_rebuilds_without_guessing_hidden_information() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "DS1_178");
    summon(&mut g, PlayerId::One, "EX1_534t");
    g.refresh_handles();
    let view = g.observe(PlayerId::One);
    let hidden = HiddenHypothesis {
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
        opponent_secrets: Vec::new(),
        simulation_seed: 99,
    };
    let reconstructed = Game::from_hypothesis(g.content.clone(), &view, hidden).unwrap();
    assert_eq!(reconstructed.observe(PlayerId::One), view);
}

#[test]
fn rhino_charge_is_live_friendly_only_and_never_resets_spent_attacks() {
    let mut g = setup();
    let beast = body(&mut g, PlayerId::One, "EX1_534t");
    let enemy = body(&mut g, PlayerId::Two, "EX1_534t");
    play(&mut g, PlayerId::One, "DS1_178");
    let rhino = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.card.0 == "DS1_178")
        .unwrap()
        .card
        .id;
    assert!(g.minion_charge(
        PlayerId::One,
        &g.p(PlayerId::One).board[g.locate(rhino).unwrap().1]
    ));
    assert!(g.ready(
        PlayerId::One,
        &g.p(PlayerId::One).board[g.locate(beast).unwrap().1]
    ));
    assert!(!g.minion_charge(
        PlayerId::Two,
        &g.p(PlayerId::Two).board[g.locate(enemy).unwrap().1]
    ));
    let fresh = summon(&mut g, PlayerId::One, "EX1_534t");
    assert!(g.ready(
        PlayerId::One,
        &g.p(PlayerId::One).board[g.locate(fresh).unwrap().1]
    ));
    let fresh_index = g.locate(fresh).unwrap().1;
    g.pm(PlayerId::One).board[fresh_index].attacks = 1;
    assert!(!g.ready(
        PlayerId::One,
        &g.p(PlayerId::One).board[g.locate(fresh).unwrap().1]
    ));
    let rhino_index = g.locate(rhino).unwrap().1;
    g.pm(PlayerId::One).board[rhino_index].silenced = true;
    assert!(!g.minion_charge(
        PlayerId::One,
        &g.p(PlayerId::One).board[g.locate(fresh).unwrap().1]
    ));
    g.pm(PlayerId::One).board[rhino_index].silenced = false;
    assert!(g.minion_charge(
        PlayerId::One,
        &g.p(PlayerId::One).board[g.locate(fresh).unwrap().1]
    ));
    let moved = g.pm(PlayerId::One).board.remove(rhino_index);
    g.pm(PlayerId::Two).board.push(moved);
    assert!(!g.minion_charge(
        PlayerId::One,
        &g.p(PlayerId::One).board[g.locate(fresh).unwrap().1]
    ));
    assert!(g.minion_charge(
        PlayerId::Two,
        &g.p(PlayerId::Two).board[g.locate(enemy).unwrap().1]
    ));
    kill(&mut g, &[rhino]);
    assert!(!g.minion_charge(
        PlayerId::Two,
        &g.p(PlayerId::Two).board[g.locate(enemy).unwrap().1]
    ));
}
