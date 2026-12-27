use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game(seed: u64) -> Game {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v21", Class::Druid).unwrap();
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
fn play(g: &mut Game, p: PlayerId, id: &str) {
    stock(g, p, id);
    let card = hand(g, p, id);
    apply(
        g,
        p,
        Action::PlayCard {
            card,
            target: None,
            position: None,
            choice: None,
        },
    );
}

#[test]
fn bite_grants_four_temporary_attack_and_four_armor() {
    let mut g = game(140);
    play(&mut g, PlayerId::One, "EX1_570");
    assert_eq!(
        (
            g.p(PlayerId::One).hero_attack_bonus,
            g.p(PlayerId::One).armor
        ),
        (4, 4)
    );
    apply(&mut g, PlayerId::One, Action::EndTurn);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 0);
    assert_eq!(g.p(PlayerId::One).armor, 4);
}

#[test]
fn savage_roar_buffs_only_current_friendly_characters_this_turn() {
    let mut g = game(141);
    let ally = body(&mut g, PlayerId::One, "CS2_182");
    let enemy = body(&mut g, PlayerId::Two, "CS2_182");
    play(&mut g, PlayerId::One, "CS2_011");
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 2);
    let own = g
        .p(PlayerId::One)
        .board
        .iter()
        .find(|m| m.card.id == ally)
        .unwrap();
    assert_eq!(own.temporary_attack_bonus, 2);
    let foe = g
        .p(PlayerId::Two)
        .board
        .iter()
        .find(|m| m.card.id == enemy)
        .unwrap();
    assert_eq!(foe.temporary_attack_bonus, 0);
    let late = body(&mut g, PlayerId::One, "CS2_182");
    assert_eq!(
        g.p(PlayerId::One)
            .board
            .iter()
            .find(|m| m.card.id == late)
            .unwrap()
            .temporary_attack_bonus,
        0
    );
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).hero_attack_bonus, 0);
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .all(|m| m.temporary_attack_bonus == 0));
}

#[test]
fn v84_rejects_v85_effects_while_v21_replays() {
    let content = game_content::classic_classes_v25().unwrap();
    let mut old = content.manifest().clone();
    old.ruleset_id = "classic-slice-rules-v84".into();
    let old = Arc::new(
        ContentCatalog::checked_parts(old, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v21", Class::Druid).unwrap();
    assert!(matches!(
        Game::new(
            old,
            GameConfig {
                seed: 142,
                classes: [Class::Druid; 2],
                decks: [deck.clone(), deck.clone()]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let config = GameConfig {
        seed: 142,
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

#[test]
fn shipped_preset_decks_are_legal_and_seatable() {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let presets = game_content::preset_decks().unwrap();
    assert_eq!(presets.len(), 4);
    for preset in &presets {
        assert!(
            game_engine_inspect(&content, preset.class, &preset.cards).is_empty(),
            "{}",
            preset.id
        );
        let config = GameConfig {
            seed: 7,
            classes: [preset.class, preset.class],
            decks: [preset.cards.clone(), preset.cards.clone()],
        };
        Game::new(content.clone(), config)
            .unwrap_or_else(|error| panic!("{}: {error:?}", preset.id));
    }
}

#[test]
fn v23_starfire_requires_a_character_then_deals_five_and_draws() {
    let mut g = game(180);
    let actor = PlayerId::One;
    stock(&mut g, actor, "EX1_173");
    let card = hand(&mut g, actor, "EX1_173");
    let missing = Action::PlayCard {
        card,
        target: None,
        position: None,
        choice: None,
    };
    assert!(!g
        .observe(actor)
        .legal_actions
        .iter()
        .any(|a| a.action == missing));
    let deck_before = g.p(actor).deck.len();
    let hand_before = g.p(actor).hand.len();
    let health_before = g.p(PlayerId::Two).health;
    let result = apply(
        &mut g,
        actor,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::Two).health, health_before - 5);
    assert_eq!(g.p(actor).deck.len(), deck_before - 1);
    assert_eq!(g.p(actor).hand.len(), hand_before);
    let damage = result
        .events
        .iter()
        .position(|e| {
            matches!(
                e,
                PlayerEvent::Damaged {
                    target: Target::Hero(PlayerId::Two),
                    ..
                }
            )
        })
        .unwrap();
    let draw = result
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Drawn { card: Some(_), .. }))
        .unwrap();
    assert!(damage < draw);
}

#[test]
fn v23_ironbark_is_an_eight_mana_taunt_minion() {
    let mut g = game(181);
    let actor = PlayerId::One;
    stock(&mut g, actor, "CS2_232");
    let card = hand(&mut g, actor, "CS2_232");
    apply(
        &mut g,
        actor,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.p(actor).mana, 2);
    let view = g.observe(actor);
    let protector = view.players[actor.index()]
        .board
        .iter()
        .find(|m| m.card_id.0 == "CS2_232")
        .unwrap();
    assert_eq!((protector.attack, protector.health), (8, 8));
    assert!(protector.taunt);
}

fn game_engine_inspect(content: &ContentCatalog, class: Class, cards: &[CardId]) -> Vec<DeckIssue> {
    inspect_deck(content, class, cards)
}
