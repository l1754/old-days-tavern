use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game(seed: u64) -> Game {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v19", Class::Druid).unwrap();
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
fn target(g: &Game, actor: PlayerId, id: EntityId) -> Option<Target> {
    Some(Target::Minion(g.handle(actor, id)))
}
fn play_on(g: &mut Game, actor: PlayerId, card: &str, id: EntityId) {
    let choice = target(g, actor, id);
    play(g, actor, card, choice);
}
fn play(g: &mut Game, p: PlayerId, id: &str, target: Option<Target>) {
    stock(g, p, id);
    let card = hand(g, p, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion).then_some(g.p(p).board.len() as u8);
    apply(
        g,
        p,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    );
}

#[test]
fn claw_grants_temporary_attack_and_permanent_armor() {
    let mut g = game(120);
    play(&mut g, PlayerId::One, "CS2_005", None);
    assert_eq!(
        (
            g.p(PlayerId::One).hero_attack_bonus,
            g.p(PlayerId::One).armor
        ),
        (2, 2)
    );
    apply(&mut g, PlayerId::One, Action::EndTurn);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 0);
    assert_eq!(g.p(PlayerId::One).armor, 2);
}

#[test]
fn healing_touch_restores_eight_and_caps_at_max_health() {
    let mut g = game(121);
    g.pm(PlayerId::One).health = 20;
    let card = {
        stock(&mut g, PlayerId::One, "CS2_007");
        hand(&mut g, PlayerId::One, "CS2_007")
    };
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::One)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 28);
    let wounded = body(&mut g, PlayerId::Two, "CS2_182");
    g.pm(PlayerId::Two).board.last_mut().unwrap().damage = 5;
    play_on(&mut g, PlayerId::One, "CS2_007", wounded);
    assert_eq!(g.p(PlayerId::Two).board.last().unwrap().damage, 0);
    assert_eq!(g.p(PlayerId::One).health, 28);
    let full = body(&mut g, PlayerId::One, "CS2_182");
    play_on(&mut g, PlayerId::One, "CS2_007", full);
    assert_eq!(g.p(PlayerId::One).board.last().unwrap().damage, 0);
}

#[test]
fn targeted_spells_require_a_target() {
    let mut g = game(122);
    stock(&mut g, PlayerId::One, "CS2_007");
    let healing = hand(&mut g, PlayerId::One, "CS2_007");
    assert!(!g.legal_actions(PlayerId::One).iter().any(
        |a| matches!(a.action, Action::PlayCard { card, target: None, .. } if card == healing)
    ));
    stock(&mut g, PlayerId::One, "CS2_008");
    let moon = hand(&mut g, PlayerId::One, "CS2_008");
    assert!(!g
        .legal_actions(PlayerId::One)
        .iter()
        .any(|a| matches!(a.action, Action::PlayCard { card, target: None, .. } if card == moon)));
    let enemy = body(&mut g, PlayerId::Two, "CS2_182");
    assert!(g.legal_actions(PlayerId::One).iter().any(
        |a| matches!(a.action, Action::PlayCard { card, target: Some(Target::Minion(_)), .. } if card == moon)
    ));
    let _ = enemy;
}

#[test]
fn moonfire_damage_scales_with_spell_damage_and_can_kill() {
    let mut g = game(123);
    body(&mut g, PlayerId::One, "CS2_142");
    let enemy = body(&mut g, PlayerId::Two, "CS2_182");
    g.pm(PlayerId::Two).board.last_mut().unwrap().damage = 4;
    play_on(&mut g, PlayerId::One, "CS2_008", enemy);
    assert_eq!(g.p(PlayerId::Two).board.len(), 0);
    let hero = g.p(PlayerId::Two).health;
    let action_target = Some(Target::Hero(PlayerId::Two));
    let card = {
        stock(&mut g, PlayerId::One, "CS2_008");
        hand(&mut g, PlayerId::One, "CS2_008")
    };
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: action_target,
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::Two).health, hero - 2);
}

#[test]
fn innervate_adds_two_temporary_mana_without_permanent_crystals() {
    let mut g = game(124);
    let crystals = g.p(PlayerId::One).max_mana;
    g.pm(PlayerId::One).mana = 0;
    play(&mut g, PlayerId::One, "EX1_169", None);
    assert_eq!(g.p(PlayerId::One).mana, 2);
    assert_eq!(g.p(PlayerId::One).max_mana, crystals);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert!(g.p(PlayerId::One).mana <= g.p(PlayerId::One).max_mana);
}

#[test]
fn v19_replay_roundtrips_with_druid_spells() {
    let content = game_content::classic_classes().unwrap();
    let deck = game_content::fixed_deck_for("classic-4944-classes-v19", Class::Druid).unwrap();
    let config = GameConfig {
        seed: 125,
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
