use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let classes = [Class::Hunter; 2];
    let mut g = Game::new(
        Arc::new(game_content::classic_classes_v40().unwrap()),
        GameConfig {
            seed: 40,
            classes,
            decks: classes.map(|class| {
                game_content::fixed_deck_for("classic-4944-classes-v40", class).unwrap()
            }),
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn give(g: &mut Game, owner: PlayerId, id: &str) -> EntityHandle {
    if !g
        .p(owner)
        .deck
        .iter()
        .chain(g.p(owner).hand.iter())
        .any(|c| c.card.0 == id)
    {
        let entity = EntityId(g.state.next_entity);
        g.state.next_entity += 1;
        g.pm(owner).deck.push(CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: entity,
            card: id.into(),
        });
    }
    hand(g, owner, id)
}
fn play(g: &mut Game, owner: PlayerId, id: &str) -> Transition {
    set_active(g, owner);
    let card = give(g, owner, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion).then_some(0);
    apply(
        g,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    )
}
fn attack(g: &mut Game, id: &str) -> Transition {
    set_active(g, PlayerId::Two);
    let entity = g
        .p(PlayerId::Two)
        .board
        .iter()
        .find(|m| m.card.card.0 == id)
        .unwrap()
        .card
        .id;
    let index = g.locate(entity).unwrap().1;
    g.pm(PlayerId::Two).board[index].summoned_turn = 0;
    let attacker = Target::Minion(g.handle(PlayerId::Two, entity));
    apply(
        g,
        PlayerId::Two,
        Action::Attack {
            attacker,
            defender: Target::Hero(PlayerId::One),
        },
    )
}
#[test]
fn snipe_kills_after_play_and_mirror_obeys_play_order() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_609");
    let t = play(&mut g, PlayerId::Two, "CS2_231");
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert!(t
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::SecretRevealed { .. })));
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_609");
    let order = g.state.next_play_order + 1;
    g.pm(PlayerId::One).secrets.push(Secret {
        card: CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: EntityId(7001),
            card: "EX1_294".into(),
        },
        play_order: order,
    });
    play(&mut g, PlayerId::Two, "CS2_231");
    assert!(g
        .p(PlayerId::One)
        .secrets
        .iter()
        .any(|s| s.card.card.0 == "EX1_294"));
    let mut g = setup();
    g.pm(PlayerId::One).secrets.push(Secret {
        card: CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: EntityId(7002),
            card: "EX1_294".into(),
        },
        play_order: 1,
    });
    g.state.next_play_order = 1;
    play(&mut g, PlayerId::One, "EX1_609");
    play(&mut g, PlayerId::Two, "CS2_231");
    assert_eq!(g.p(PlayerId::One).board.len(), 1);
}
#[test]
fn explosive_trap_kills_before_combat_and_respects_spellpower_and_shield() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_610");
    play(&mut g, PlayerId::Two, "CS2_231");
    let health = g.p(PlayerId::One).health;
    attack(&mut g, "CS2_231");
    assert_eq!(g.p(PlayerId::One).health, health);
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert_eq!(g.p(PlayerId::Two).health, 28);
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_610");
    play(&mut g, PlayerId::One, "CS2_142");
    play(&mut g, PlayerId::Two, "CS2_231");
    g.pm(PlayerId::Two).board[0].divine_shield = true;
    attack(&mut g, "CS2_231");
    assert_eq!(g.p(PlayerId::Two).health, 27);
    assert_eq!(g.p(PlayerId::Two).board[0].damage, 0);
    assert!(!g.p(PlayerId::Two).board[0].divine_shield);
}
#[test]
fn snipe_duplicate_is_atomic_and_summons_do_not_trigger_it() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_609");
    set_active(&mut g, PlayerId::One);
    let duplicate = give(&mut g, PlayerId::One, "EX1_609");
    let before = serde_json::to_string(&g.state).unwrap();
    let action = Action::PlayCard {
        card: duplicate,
        target: None,
        position: None,
        choice: None,
    };
    assert_eq!(
        g.validate_action(PlayerId::One, &action),
        Err(RuleError::InvalidAction)
    );
    assert_eq!(serde_json::to_string(&g.state).unwrap(), before);
    g.summon_token(PlayerId::Two, &"CS2_231".into(), 0, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
}
#[test]
fn two_hunter_secrets_only_trigger_for_the_matching_event_and_hide_identity() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_609");
    play(&mut g, PlayerId::One, "EX1_610");
    let other = g.observe(PlayerId::Two);
    assert_eq!(other.players[PlayerId::One.index()].secrets.len(), 2);
    play(&mut g, PlayerId::Two, "CS2_231");
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    assert_eq!(g.p(PlayerId::One).secrets[0].card.card.0, "EX1_610");
    play(&mut g, PlayerId::Two, "CS2_125");
    attack(&mut g, "CS2_125");
    assert!(g.p(PlayerId::One).secrets.is_empty());
}
#[test]
fn explosive_trap_deathrattle_and_attack_secret_order() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_610");
    play(&mut g, PlayerId::Two, "EX1_096");
    let before = g.p(PlayerId::Two).hand.len();
    attack(&mut g, "EX1_096");
    assert!(g.p(PlayerId::Two).board.is_empty());
    assert!(g.p(PlayerId::Two).hand.len() > before);
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_610");
    let order = g.state.next_play_order + 1;
    g.pm(PlayerId::One).secrets.push(Secret {
        card: CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: EntityId(8001),
            card: "EX1_289".into(),
        },
        play_order: order,
    });
    play(&mut g, PlayerId::Two, "CS2_125");
    attack(&mut g, "CS2_125");
    assert_eq!(g.p(PlayerId::One).armor, 5);
    assert_eq!(g.p(PlayerId::One).health, 30);
    let mut g = setup();
    g.pm(PlayerId::One).secrets.push(Secret {
        card: CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: EntityId(8002),
            card: "EX1_594".into(),
        },
        play_order: 1,
    });
    g.state.next_play_order = 1;
    play(&mut g, PlayerId::One, "EX1_610");
    play(&mut g, PlayerId::Two, "CS2_231");
    attack(&mut g, "CS2_231");
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    assert_eq!(g.p(PlayerId::One).secrets[0].card.card.0, "EX1_610");
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_610");
    let order = g.state.next_play_order + 1;
    g.pm(PlayerId::One).secrets.push(Secret {
        card: CardInstance {
            cost_reduction: 0,
            cost_increase: 0,
            id: EntityId(8003),
            card: "EX1_594".into(),
        },
        play_order: order,
    });
    play(&mut g, PlayerId::Two, "CS2_231");
    attack(&mut g, "CS2_231");
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    assert_eq!(g.p(PlayerId::One).secrets[0].card.card.0, "EX1_594");
}
#[test]
fn explosive_trap_combat_uses_post_secret_enrage_and_surviving_auras() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_610");
    play(&mut g, PlayerId::Two, "EX1_412");
    attack(&mut g, "EX1_412");
    assert_eq!(
        g.p(PlayerId::One).health,
        26,
        "damaged Worgen attacks for 4"
    );

    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_610");
    play(&mut g, PlayerId::Two, "DS1_175");
    play(&mut g, PlayerId::Two, "CS2_125");
    attack(&mut g, "CS2_125");
    assert_eq!(
        g.p(PlayerId::One).health,
        27,
        "Grizzly loses dead Wolfs aura"
    );
}
#[test]
fn snipe_reveals_after_the_played_minions_battlecry_draw() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_609");
    let transition = play(&mut g, PlayerId::Two, "EX1_015");
    let draw = transition
        .events
        .iter()
        .position(|event| matches!(event, PlayerEvent::Drawn { .. }))
        .expect("Novice Engineer battlecry draws before dying");
    let reveal = transition
        .events
        .iter()
        .position(|event| matches!(event, PlayerEvent::SecretRevealed { .. }))
        .expect("Snipe reveals for the played minion");
    assert!(draw < reveal);
    assert!(g.p(PlayerId::Two).board.is_empty());
}
#[test]
fn explosive_trap_can_kill_the_attacking_hero_before_combat() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "EX1_610");
    set_active(&mut g, PlayerId::Two);
    g.pm(PlayerId::Two).health = 1;
    g.pm(PlayerId::Two).hero_attack_bonus = 1;
    apply(
        &mut g,
        PlayerId::Two,
        Action::Attack {
            attacker: Target::Hero(PlayerId::Two),
            defender: Target::Hero(PlayerId::One),
        },
    );
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert_eq!(g.state.outcome, Some(Outcome::Winner(PlayerId::One)));
}
