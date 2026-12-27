use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

/// Picks the first registered catalog that ships every requested card, so the
/// battle-log contract is tested against real content rather than a stub.
fn catalog_with(ids: &[&str]) -> Arc<ContentCatalog> {
    game_content::available_catalogs()
        .unwrap()
        .into_iter()
        .find(|catalog| {
            ids.iter()
                .all(|id| catalog.card(&CardId::from(*id)).is_some())
        })
        .map(Arc::new)
        .expect("a catalog ships the requested cards")
}

fn setup(ids: &[&str], classes: [Class; 2]) -> Game {
    setup_with(catalog_with(ids), ids, classes)
}

fn setup_with(content: Arc<ContentCatalog>, ids: &[&str], classes: [Class; 2]) -> Game {
    let release = content.identity().release_id.clone();
    let mut decks = classes.map(|class| game_content::fixed_deck_for(&release, class).unwrap());
    // Put any card the fixed deck lacks into a free slot, on both sides when the
    // class may run it: a minion must be fetchable from either player's deck.
    for index in 0..2 {
        for (i, id) in ids.iter().enumerate() {
            let card = CardId::from(*id);
            let needed = ids[..=i].iter().filter(|x| *x == id).count();
            if decks[index].iter().filter(|c| **c == card).count() >= needed {
                continue;
            }
            // Tokens never go into a deck; they are only summoned directly.
            let runnable = content.card(&card).is_some_and(|def| {
                def.collectible && (def.class == Class::Neutral || def.class == classes[index])
            });
            if !runnable {
                continue;
            }
            let slot = decks[index]
                .iter()
                .position(|c| !ids.contains(&c.0.as_str()))
                .expect("fixture deck must have a replaceable slot");
            decks[index][slot] = card;
        }
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 4944,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn handle(game: &Game, viewer: PlayerId, id: EntityId) -> Target {
    Target::Minion(game.handle(viewer, id))
}

/// The stats a played card reported, if its `Played` line is in this batch.
fn played_stats(events: &[PlayerEvent], id: &str) -> Option<(Option<u32>, Option<i32>)> {
    events.iter().find_map(|event| match event {
        PlayerEvent::Played {
            card,
            attack,
            health,
            ..
        } if card.0 == id => Some((*attack, *health)),
        _ => None,
    })
}

fn damage_events(events: &[PlayerEvent]) -> Vec<&PlayerEvent> {
    events
        .iter()
        .filter(|event| matches!(event, PlayerEvent::Damaged { .. }))
        .collect()
}

/// Viewer-local entity handles legitimately differ between the two logs; every
/// other byte of the same action must match.
fn scrub_handles(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("\"Minion\":") {
        let (head, tail) = rest.split_at(at + "\"Minion\":".len());
        out.push_str(head);
        let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
        out.push('H');
        rest = &tail[digits.len()..];
    }
    out.push_str(rest);
    out
}

fn card(id: &str) -> CardId {
    CardId::from(id)
}

fn play(game: &mut Game, actor: PlayerId, id: &str, target: Option<Target>) -> Transition {
    let card = hand(game, actor, id);
    let position = (game.def(&CardId::from(id)).kind == CardKind::Minion)
        .then_some(game.p(actor).board.len() as u8);
    apply(
        game,
        actor,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    )
}

#[test]
fn spell_damage_names_the_spell_and_the_life_change() {
    let mut game = setup(&["CS2_029"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let result = play(&mut game, actor, "CS2_029", Some(Target::Hero(enemy)));
    let hits = damage_events(&result.events);
    assert_eq!(hits.len(), 1);
    assert_eq!(
        *hits[0],
        PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target: Target::Hero(enemy),
            amount: 6,
            target_card: None,
            source: Some(LogSource::Card {
                owner: actor,
                card: card("CS2_029")
            }),
            life_before: Some(30),
            life_after: Some(24),
            armor_absorbed: 0
        }
    );
    assert_eq!(game.p(enemy).health, 24);
}

#[test]
fn minion_damage_names_the_target_and_reaches_zero_life() {
    let mut game = setup(&["CS2_029", "CS2_182"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let yeti = minion(&mut game, enemy, "CS2_182");
    let target = handle(&game, actor, yeti);
    let result = play(&mut game, actor, "CS2_029", Some(target));
    let hits = damage_events(&result.events);
    assert_eq!(hits.len(), 1);
    assert_eq!(
        *hits[0],
        PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target,
            amount: 6,
            target_card: Some(card("CS2_182")),
            source: Some(LogSource::Card {
                owner: actor,
                card: card("CS2_029")
            }),
            life_before: Some(5),
            life_after: Some(0),
            armor_absorbed: 0
        }
    );
    assert!(result
        .events
        .iter()
        .any(|event| matches!(event, PlayerEvent::Died { card: dead, .. } if dead.0 == "CS2_182")));
}

#[test]
fn battlecry_damage_blames_the_played_minion() {
    let mut game = setup(&["CS2_150", "CS2_120"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let croc = minion(&mut game, enemy, "CS2_120");
    let target = handle(&game, actor, croc);
    let result = play(&mut game, actor, "CS2_150", Some(target));
    let hits = damage_events(&result.events);
    assert_eq!(hits.len(), 1);
    assert_eq!(
        *hits[0],
        PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target,
            amount: 2,
            target_card: Some(card("CS2_120")),
            source: Some(LogSource::Card {
                owner: actor,
                card: card("CS2_150")
            }),
            life_before: Some(3),
            life_after: Some(1),
            armor_absorbed: 0
        }
    );
}

#[test]
fn deathrattle_damage_blames_the_dying_card() {
    let mut game = setup(&["EX1_029", "CS2_182"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let gnome = minion(&mut game, actor, "EX1_029");
    let yeti = minion(&mut game, enemy, "CS2_182");
    let attacker = handle(&game, actor, gnome);
    let defender = handle(&game, actor, yeti);
    let result = apply(&mut game, actor, Action::Attack { attacker, defender });
    // The gnome dies to retaliation, and its deathrattle blames its own card.
    assert!(result.events.iter().any(|event| matches!(
        event,
        PlayerEvent::Damaged {
            target_owner: Some(PlayerId::Two),
            target: Target::Hero(PlayerId::Two),
            amount: 2,
            target_card: None,
            source: Some(LogSource::Card { owner: PlayerId::One, card }),
            life_before: Some(30),
            life_after: Some(28),
            armor_absorbed: 0,
        } if *card == self::card("EX1_029")
    )));
}

#[test]
fn weapon_attack_blames_the_weapon() {
    let mut game = setup(&["CS2_106"], [Class::Warrior, Class::Mage]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    play(&mut game, actor, "CS2_106", None);
    assert_eq!(game.p(actor).weapon.as_ref().unwrap().durability, 2);
    let result = apply(
        &mut game,
        actor,
        Action::Attack {
            attacker: Target::Hero(actor),
            defender: Target::Hero(enemy),
        },
    );
    assert!(result.events.iter().any(|event| matches!(
        event,
        PlayerEvent::Attacked {
            player: PlayerId::One,
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
            attacker_card: None,
            defender_card: None,
        }
    )));
    assert_eq!(
        damage_events(&result.events)[0],
        &PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target: Target::Hero(enemy),
            amount: 3,
            target_card: None,
            source: Some(LogSource::Weapon {
                owner: actor,
                card: card("CS2_106")
            }),
            life_before: Some(30),
            life_after: Some(27),
            armor_absorbed: 0
        }
    );
}

#[test]
fn hero_power_damage_blames_the_hero_power() {
    let mut game = setup(&[], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let power = game.power(actor).id.clone();
    let result = apply(
        &mut game,
        actor,
        Action::UseHeroPower {
            target: Some(Target::Hero(enemy)),
        },
    );
    assert_eq!(power, card("CS2_034"));
    assert_eq!(
        damage_events(&result.events)[0],
        &PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target: Target::Hero(enemy),
            amount: 1,
            target_card: None,
            source: Some(LogSource::HeroPower { owner: actor }),
            life_before: Some(30),
            life_after: Some(29),
            armor_absorbed: 0
        }
    );
}

#[test]
fn fatigue_damage_blames_fatigue() {
    let mut game = setup(&[], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let deck = std::mem::take(&mut game.pm(enemy).deck);
    game.pm(enemy).graveyard.extend(deck);
    let result = apply(&mut game, actor, Action::EndTurn);
    assert_eq!(
        damage_events(&result.events)[0],
        &PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target: Target::Hero(enemy),
            amount: 1,
            target_card: None,
            source: Some(LogSource::Fatigue { owner: enemy }),
            life_before: Some(30),
            life_after: Some(29),
            armor_absorbed: 0
        }
    );
}

#[test]
fn area_damage_reports_each_target_with_its_own_life() {
    let mut game = setup(
        &["CS2_025", "CS2_120", "CS2_182"],
        [Class::Mage, Class::Warrior],
    );
    let actor = PlayerId::One;
    let enemy = actor.other();
    let croc = minion(&mut game, enemy, "CS2_120");
    let yeti = minion(&mut game, enemy, "CS2_182");
    let result = play(&mut game, actor, "CS2_025", None);
    let hits = damage_events(&result.events);
    assert_eq!(hits.len(), 2);
    assert_eq!(
        hits,
        vec![
            &PlayerEvent::Damaged {
                target_owner: Some(enemy),
                target: handle(&game, actor, croc),
                amount: 1,
                target_card: Some(card("CS2_120")),
                source: Some(LogSource::Card {
                    owner: actor,
                    card: card("CS2_025")
                }),
                life_before: Some(3),
                life_after: Some(2),
                armor_absorbed: 0
            },
            &PlayerEvent::Damaged {
                target_owner: Some(enemy),
                target: handle(&game, actor, yeti),
                amount: 1,
                target_card: Some(card("CS2_182")),
                source: Some(LogSource::Card {
                    owner: actor,
                    card: card("CS2_025")
                }),
                life_before: Some(5),
                life_after: Some(4),
                armor_absorbed: 0
            }
        ]
    );
}

#[test]
fn retaliation_blames_the_defender_and_the_attacker_in_turn() {
    let mut game = setup(&["CS2_171", "CS2_182"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let boar = minion(&mut game, actor, "CS2_171");
    let yeti = minion(&mut game, enemy, "CS2_182");
    let attacker = handle(&game, actor, boar);
    let defender = handle(&game, actor, yeti);
    let result = apply(&mut game, actor, Action::Attack { attacker, defender });
    assert!(result.events.iter().any(|event| matches!(
        event,
        PlayerEvent::Attacked {
            player: PlayerId::One,
            attacker: Target::Minion(_),
            defender: Target::Minion(_),
            attacker_card: Some(attacking),
            defender_card: Some(defending),
        } if *attacking == self::card("CS2_171") && *defending == self::card("CS2_182")
    )));
    let hits = damage_events(&result.events);
    assert_eq!(
        hits[0],
        &PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target: defender,
            amount: 1,
            target_card: Some(card("CS2_182")),
            source: Some(LogSource::Minion {
                owner: actor,
                card: card("CS2_171")
            }),
            life_before: Some(5),
            life_after: Some(4),
            armor_absorbed: 0
        }
    );
    assert_eq!(
        hits[1],
        &PlayerEvent::Damaged {
            target_owner: Some(actor),
            target: attacker,
            amount: 4,
            target_card: Some(card("CS2_171")),
            source: Some(LogSource::Minion {
                owner: enemy,
                card: card("CS2_182")
            }),
            life_before: Some(1),
            life_after: Some(0),
            armor_absorbed: 0
        }
    );
}

#[test]
fn divine_shield_absorbs_without_a_damage_event() {
    let mut game = setup(&["EX1_008"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let squire = minion(&mut game, enemy, "EX1_008");
    let target = handle(&game, actor, squire);
    let result = apply(
        &mut game,
        actor,
        Action::UseHeroPower {
            target: Some(target),
        },
    );
    assert!(damage_events(&result.events).is_empty());
    assert!(result.events.contains(&PlayerEvent::ShieldLost {
        target,
        target_card: Some(card("EX1_008")),
        amount: Some(1)
    }));
    let (owner, index) = game.locate(squire).unwrap();
    assert_eq!(game.p(owner).board[index].damage, 0);
}

#[test]
fn armor_absorbed_is_reported_apart_from_life() {
    let mut game = setup(&["CS2_029"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    game.pm(enemy).armor = 4;
    let result = play(&mut game, actor, "CS2_029", Some(Target::Hero(enemy)));
    assert_eq!(
        damage_events(&result.events)[0],
        &PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target: Target::Hero(enemy),
            amount: 6,
            target_card: None,
            source: Some(LogSource::Card {
                owner: actor,
                card: card("CS2_029")
            }),
            life_before: Some(30),
            life_after: Some(28),
            armor_absorbed: 4
        }
    );
    assert_eq!((game.p(enemy).health, game.p(enemy).armor), (28, 0));
}

#[test]
fn minimum_health_one_truncates_amount_and_keeps_life_consistent() {
    let mut game = setup(&["NEW1_036", "CS2_182"], [Class::Warrior, Class::Mage]);
    let actor = PlayerId::One;
    let yeti = minion(&mut game, actor, "CS2_182");
    play(&mut game, actor, "NEW1_036", None);
    let mut events = vec![];
    game.damage(InternalTarget::Minion(yeti), 5, None, &mut events);
    match events.as_slice() {
        [Event::Damage {
            target_owner,
            source: None,
            target: InternalTarget::Minion(hit),
            target_card: Some(target_card),
            amount,
            life_before,
            life_after,
            armor_absorbed,
        }] => {
            assert_eq!(*hit, yeti);
            assert_eq!(*target_owner, Some(actor));
            assert_eq!(*target_card, card("CS2_182"));
            assert_eq!(*amount, 4);
            assert_eq!(*life_before, 5);
            assert_eq!(*life_after, 1);
            assert_eq!(*armor_absorbed, 0);
        }
        other => panic!("expected one clamped hit, got {other:?}"),
    }
    let (owner, index) = game.locate(yeti).unwrap();
    assert_eq!(game.p(owner).board[index].damage, 4);
}

#[test]
fn draw_and_burn_report_the_counts_at_that_moment() {
    let mut game = setup(&[], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let hand_before = game.p(enemy).hand.len();
    let deck_before = game.p(enemy).deck.len();
    let result = apply(&mut game, actor, Action::EndTurn);
    assert!(result.events.iter().any(|event| matches!(
        event,
        PlayerEvent::Drawn {
            player: PlayerId::Two,
            hand_after: Some(hand_after),
            deck_after: Some(deck_after),
            ..
        } if *hand_after as usize == hand_before + 1 && *deck_after as usize == deck_before - 1
    )));
    // A full hand turns the next draw into a burn with the same at-the-moment
    // counts: the hand stays full and only the deck shrinks.
    while game.p(enemy).hand.len() < 10 {
        let next = game.pm(enemy).deck.pop().unwrap();
        game.pm(enemy).hand.push(next);
    }
    let mut events = vec![];
    let deck_before = game.p(enemy).deck.len();
    game.draw(enemy, &mut events);
    match events.as_slice() {
        [Event::Burned(player, _, hand_after, deck_after)] => {
            assert_eq!(*player, enemy);
            assert_eq!(*hand_after, 10);
            assert_eq!(*deck_after as usize, deck_before - 1);
        }
        other => panic!("expected one burn event, got {other:?}"),
    }
}

#[test]
fn summoned_reports_the_stats_it_entered_with() {
    let mut game = setup(&["skele21"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let mut events = vec![];
    let summoned = game
        .summon_token(actor, &card("skele21"), 0, &mut events)
        .expect("the board has room for the token");
    match events.as_slice() {
        [Event::Summoned(owner, summoned_card, attack, health)] => {
            assert_eq!(*owner, actor);
            assert_eq!(*summoned_card, card("skele21"));
            assert_eq!(*attack, Some(2));
            assert_eq!(*health, Some(1));
        }
        other => panic!("expected one summon event, got {other:?}"),
    }
    let mut synthetic = BTreeMap::new();
    let mut next_synthetic = 1_000_000u32;
    let projected = game.project_event(
        &events[0],
        PlayerId::One,
        &game.state.handles,
        &mut synthetic,
        &mut next_synthetic,
    );
    assert_eq!(
        projected,
        PlayerEvent::Summoned {
            owner: actor,
            card: card("skele21"),
            attack: Some(2),
            health: Some(1)
        }
    );
    assert_eq!(game.p(actor).board[0].card.id, summoned);
    assert_eq!(game.minion_attack(&game.p(actor).board[0]), 2);
    assert_eq!(game.minion_max_health(&game.p(actor).board[0]), 1);
}

#[test]
fn frostbolt_kills_before_the_freeze_can_resolve() {
    // Document 10 section 4.1, measured rather than guessed: for a body the
    // Frostbolt also kills, the engine emits the damage, then the Death Phase
    // removes the body, and the freeze that would have followed finds nothing
    // to freeze, so no Frozen event is emitted at all.
    let mut game = setup(&["CS2_024", "CS2_120"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let croc = minion(&mut game, enemy, "CS2_120");
    let target = handle(&game, actor, croc);
    let result = play(&mut game, actor, "CS2_024", Some(target));
    let damage_at = result
        .events
        .iter()
        .position(|event| matches!(event, PlayerEvent::Damaged { .. }))
        .expect("damage is emitted");
    let died_at = result
        .events
        .iter()
        .position(|event| matches!(event, PlayerEvent::Died { .. }))
        .expect("the death phase follows the damage");
    assert!(damage_at < died_at);
    assert_eq!(
        result.events[damage_at],
        PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target,
            amount: 3,
            target_card: Some(card("CS2_120")),
            source: Some(LogSource::Card {
                owner: actor,
                card: card("CS2_024")
            }),
            life_before: Some(3),
            life_after: Some(0),
            armor_absorbed: 0
        }
    );
    assert!(
        !result
            .events
            .iter()
            .any(|event| matches!(event, PlayerEvent::Frozen { .. })),
        "a frozen lethal hit leaves nothing in play to freeze"
    );
    assert!(game.locate(croc).is_none());
}

#[test]
fn frostbolt_freezes_a_body_that_survives() {
    // The same card on a body that survives does emit the freeze, after the
    // damage: that is the ordering the renderer can rely on.
    let mut game = setup(&["CS2_024", "CS2_182"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let yeti = minion(&mut game, enemy, "CS2_182");
    let target = handle(&game, actor, yeti);
    let result = play(&mut game, actor, "CS2_024", Some(target));
    let damage_at = result
        .events
        .iter()
        .position(|event| matches!(event, PlayerEvent::Damaged { .. }))
        .expect("damage is emitted");
    let freeze_at = result
        .events
        .iter()
        .position(|event| matches!(event, PlayerEvent::Frozen { .. }))
        .expect("freeze is emitted");
    assert!(damage_at < freeze_at);
    assert_eq!(
        result.events[freeze_at],
        PlayerEvent::Frozen {
            target,
            target_card: Some(card("CS2_182"))
        }
    );
    assert_eq!(
        result.events[damage_at],
        PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target,
            amount: 3,
            target_card: Some(card("CS2_182")),
            source: Some(LogSource::Card {
                owner: actor,
                card: card("CS2_024")
            }),
            life_before: Some(5),
            life_after: Some(2),
            armor_absorbed: 0
        }
    );
}

#[test]
fn old_shape_json_without_the_new_fields_still_parses() {
    let damaged: PlayerEvent =
        serde_json::from_str(r#"{"Damaged":{"target":{"Hero":"Two"},"amount":6}}"#).unwrap();
    assert_eq!(
        damaged,
        PlayerEvent::Damaged {
            target_owner: None,
            target: Target::Hero(PlayerId::Two),
            amount: 6,
            target_card: None,
            source: None,
            life_before: None,
            life_after: None,
            armor_absorbed: 0
        }
    );
    let healed: PlayerEvent =
        serde_json::from_str(r#"{"Healed":{"target":{"Minion":7},"amount":3}}"#).unwrap();
    assert_eq!(
        healed,
        PlayerEvent::Healed {
            target_owner: None,
            target: Target::Minion(EntityHandle(7)),
            amount: 3,
            target_card: None,
            source: None,
            life_before: None,
            life_after: None
        }
    );
    let frozen: PlayerEvent =
        serde_json::from_str(r#"{"Frozen":{"target":{"Minion":7}}}"#).unwrap();
    assert_eq!(
        frozen,
        PlayerEvent::Frozen {
            target: Target::Minion(EntityHandle(7)),
            target_card: None
        }
    );
    let drawn: PlayerEvent =
        serde_json::from_str(r#"{"Drawn":{"player":"One","card":null}}"#).unwrap();
    assert_eq!(
        drawn,
        PlayerEvent::Drawn {
            player: PlayerId::One,
            card: None,
            hand_after: None,
            deck_after: None
        }
    );
    // An owner that was never recorded stays out of the JSON entirely, so old
    // lines keep their exact shape.
    let bare_damage = serde_json::to_string(&damaged).unwrap();
    assert!(!bare_damage.contains("target_owner"), "{bare_damage}");
    // The new shape round-trips, and unset optionals are omitted, not null.
    let full = PlayerEvent::Damaged {
        target_owner: Some(PlayerId::Two),
        target: Target::Minion(EntityHandle(9)),
        amount: 2,
        target_card: Some(card("CS2_120")),
        source: Some(LogSource::Fatigue {
            owner: PlayerId::Two,
        }),
        life_before: Some(3),
        life_after: Some(1),
        armor_absorbed: 0,
    };
    let json = serde_json::to_string(&full).unwrap();
    assert!(!json.contains("armor_absorbed"), "{json}");
    assert_eq!(serde_json::from_str::<PlayerEvent>(&json).unwrap(), full);
    let bare = serde_json::to_string(&PlayerEvent::Frozen {
        target: Target::Minion(EntityHandle(9)),
        target_card: None,
    })
    .unwrap();
    assert!(!bare.contains("target_card"), "{bare}");
    // A Played line written before the card carried stats still parses, and the
    // missing stats stay missing instead of turning into nulls.
    let played: PlayerEvent =
        serde_json::from_str(r#"{"Played":{"player":"One","card":"CS2_173"}}"#).unwrap();
    assert_eq!(
        played,
        PlayerEvent::Played {
            player: PlayerId::One,
            card: card("CS2_173"),
            attack: None,
            health: None
        }
    );
    assert_eq!(
        serde_json::to_string(&played).unwrap(),
        r#"{"Played":{"player":"One","card":"CS2_173"}}"#
    );
}

#[test]
fn both_viewers_read_the_same_battle_log_and_hidden_secrets_stay_hidden() {
    let mut game = setup(&["EX1_289", "CS2_171"], [Class::Warrior, Class::Mage]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let boar = minion(&mut game, actor, "CS2_171");
    let attacker = handle(&game, actor, boar);
    set_active(&mut game, enemy);
    // The opponent plays a secret: only its owner may see which one.
    let secret = hand(&mut game, enemy, "EX1_289");
    let request = ActionRequest {
        expected_revision: game.revision(),
        action: Action::PlayCard {
            card: secret,
            target: None,
            position: None,
            choice: None,
        },
    };
    let played = game.apply_for_both(enemy, request).unwrap();
    let seen_by_actor = serde_json::to_string(&played[actor.index()].events).unwrap();
    let seen_by_owner = serde_json::to_string(&played[enemy.index()].events).unwrap();
    assert!(!seen_by_actor.contains("EX1_289"), "{seen_by_actor}");
    assert!(seen_by_owner.contains("EX1_289"), "{seen_by_owner}");
    assert!(played[actor.index()]
        .events
        .iter()
        .any(|event| matches!(event, PlayerEvent::SecretPlayed { card: None, .. })));
    set_active(&mut game, actor);
    // An attack at the hero reveals the secret, so both views carry the same
    // lines and the identity is public from that point on.
    let revealed = game
        .apply_for_both(
            actor,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::Attack {
                    attacker,
                    defender: Target::Hero(enemy),
                },
            },
        )
        .unwrap();
    let one = serde_json::to_string(&revealed[PlayerId::One.index()].events).unwrap();
    let two = serde_json::to_string(&revealed[PlayerId::Two.index()].events).unwrap();
    assert_eq!(scrub_handles(&one), scrub_handles(&two), "{one} vs {two}");
    assert_ne!(one, two, "the viewer-local handle differs by design");
    assert!(one.contains("SecretRevealed"), "{one}");
    assert!(one.contains("EX1_289"), "{one}");
}

#[test]
fn minion_attack_blames_the_body_and_not_a_card_effect() {
    // A body swinging for itself is Minion; a spell, battlecry or deathrattle
    // of the same card would still be Card. The renderer keys on the JSON tag,
    // so the tag itself is pinned here.
    let mut game = setup(&["CS2_171"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let boar = minion(&mut game, actor, "CS2_171");
    let attacker = handle(&game, actor, boar);
    let result = apply(
        &mut game,
        actor,
        Action::Attack {
            attacker,
            defender: Target::Hero(enemy),
        },
    );
    let hits = damage_events(&result.events);
    assert_eq!(
        hits[0],
        &PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target: Target::Hero(enemy),
            amount: 1,
            target_card: None,
            source: Some(LogSource::Minion {
                owner: actor,
                card: card("CS2_171")
            }),
            life_before: Some(30),
            life_after: Some(29),
            armor_absorbed: 0
        }
    );
    let json = serde_json::to_string(&LogSource::Minion {
        owner: actor,
        card: card("CS2_171"),
    })
    .unwrap();
    assert_eq!(json, r#"{"Minion":{"owner":"One","card":"CS2_171"}}"#);
    assert_eq!(
        serde_json::from_str::<LogSource>(&json).unwrap(),
        LogSource::Minion {
            owner: actor,
            card: card("CS2_171"),
        }
    );
}

#[test]
fn weapon_deathrattle_blames_the_weapon_and_leaves_no_pending_queue() {
    // A weapon that breaks queues its deathrattle for the Death Phase of the
    // same action, which is where it used to lose its own card.
    // The historical digest includes its catalog, even when newer sets ship the same cards.
    let mut game = setup_with(
        Arc::new(game_content::tgt_weapon_deathrattle().unwrap()),
        &["FP1_021", "CS2_182"],
        [Class::Warrior, Class::Mage],
    );
    let actor = PlayerId::One;
    let enemy = actor.other();
    play(&mut game, actor, "FP1_021", None);
    // One swing left: the next one tears the weapon off the board.
    game.pm(actor).weapon.as_mut().unwrap().durability = 1;
    let yeti = minion(&mut game, enemy, "CS2_182");
    let result = apply(
        &mut game,
        actor,
        Action::Attack {
            attacker: Target::Hero(actor),
            defender: Target::Hero(enemy),
        },
    );
    assert!(result
        .events
        .contains(&PlayerEvent::WeaponBroken { player: actor }));
    let hits = damage_events(&result.events);
    assert_eq!(hits.len(), 2);
    assert_eq!(
        hits[0],
        &PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target: Target::Hero(enemy),
            amount: 4,
            target_card: None,
            source: Some(LogSource::Weapon {
                owner: actor,
                card: card("FP1_021")
            }),
            life_before: Some(30),
            life_after: Some(26),
            armor_absorbed: 0
        }
    );
    // The delayed deathrattle is a card effect, owned by the weapon's owner.
    assert_eq!(
        hits[1],
        &PlayerEvent::Damaged {
            target_owner: Some(enemy),
            target: handle(&game, actor, yeti),
            amount: 1,
            target_card: Some(card("CS2_182")),
            source: Some(LogSource::Card {
                owner: actor,
                card: card("FP1_021")
            }),
            life_before: Some(5),
            life_after: Some(4),
            armor_absorbed: 0
        }
    );
    // The queue that carried the deathrattle is drained by the Death Phase of
    // the same action, so no state that can be digested or saved ever holds it.
    assert!(game.state.pending_rattles.is_empty());
    let state = serde_json::to_string(&game.state).unwrap();
    assert!(!state.contains("pending_rattles"), "{state}");
    // This digest was recorded by the engine before a queued element carried
    // its card: unchanged bytes prove the old state summary still holds.
    assert_eq!(
        game.full_information_digest(),
        "sha256:7799d505370047b8efcb92d81b6862039072bca52ec4f47f36b1271ade59f64b"
    );
}

#[test]
fn summoned_reports_the_stats_after_the_auras_reapply() {
    // Stormwind Champion is already in play when Raid Leader is summoned: the
    // event must report the 3/3 the board shows, not the 2/2 on the card.
    let mut game = setup(&["CS2_222", "CS2_122"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    minion(&mut game, actor, "CS2_222");
    let mut events = vec![];
    game.summon_token(actor, &card("CS2_122"), 1, &mut events)
        .expect("the board has room for the token");
    match events.as_slice() {
        [Event::Summoned(owner, summoned_card, attack, health)] => {
            assert_eq!(*owner, actor);
            assert_eq!(*summoned_card, card("CS2_122"));
            assert_eq!(*attack, Some(3));
            assert_eq!(*health, Some(3));
        }
        other => panic!("expected one summon event, got {other:?}"),
    }
}

#[test]
fn area_damage_names_each_targets_controller_without_any_attack() {
    // The owner is captured when the damage lands, not inferred from earlier
    // attack lines: neither body ever attacked or was attacked in this turn.
    let mut game = setup(
        &["EX1_400", "CS2_182", "CS2_120"],
        [Class::Warrior, Class::Mage],
    );
    let actor = PlayerId::One;
    let enemy = actor.other();
    let own = minion(&mut game, actor, "CS2_182");
    let theirs = minion(&mut game, enemy, "CS2_120");
    let own_target = handle(&game, actor, own);
    let their_target = handle(&game, actor, theirs);
    let result = play(&mut game, actor, "EX1_400", None);
    assert!(
        !result
            .events
            .iter()
            .any(|event| matches!(event, PlayerEvent::Attacked { .. })),
        "no attack happens in this turn"
    );
    let hits = damage_events(&result.events);
    assert_eq!(hits.len(), 2);
    for hit in &hits {
        let PlayerEvent::Damaged {
            target,
            target_owner,
            target_card,
            amount,
            ..
        } = hit
        else {
            panic!("only damage events are collected");
        };
        assert_eq!(*amount, 1);
        if *target == own_target {
            assert_eq!(*target_owner, Some(actor));
            assert_eq!(target_card, &Some(card("CS2_182")));
        } else if *target == their_target {
            assert_eq!(*target_owner, Some(enemy));
            assert_eq!(target_card, &Some(card("CS2_120")));
        } else {
            panic!("unexpected target {target:?}");
        }
    }
}

/// Builds a TGT match whose two decks start with `ids`, so a test can reach
/// bodies the recommended deck does not ship. Both sides run Warrior: the deck
/// swap only needs Neutral and Warrior cards, which keeps the fixture small.
fn tgt_deck(seed: u64, ids: &[&str]) -> Game {
    let content = Arc::new(game_content::tgt_control().unwrap());
    let classes = [Class::Warrior; 2];
    let mut decks = classes
        .map(|class| game_content::fixed_deck_for(&content.identity().release_id, class).unwrap());
    let wanted: Vec<CardId> = ids
        .iter()
        .map(|id| CardId::from(*id))
        .filter(|wanted| {
            content.card(wanted).is_some_and(|def| {
                def.collectible && (def.class == Class::Neutral || def.class == Class::Warrior)
            })
        })
        .collect();
    // Replace rather than accumulate: the recommended deck may already run one
    // copy of a requested legendary, and two copies would fail deck validation.
    for deck in &mut decks {
        deck.retain(|carried| !wanted.contains(carried));
        let mut merged = wanted.clone();
        merged.extend(deck.iter().cloned());
        merged.truncate(30);
        *deck = merged;
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

/// A body discarded because the board taking control is already full still
/// owns its own deathrattle: the delayed damage must blame that card, and the
/// queue carrying it is drained inside the same action, so the summary of an
/// otherwise identical match keeps its exact old bytes.
#[test]
fn a_full_board_control_transfer_blames_the_discarded_bodys_own_rattle() {
    let mut game = tgt_deck(
        3,
        &[
            "EX1_016", "FP1_002", "GVG_096", "FP1_012", "EX1_170", "EX1_110", "FP1_001", "EX1_029",
        ],
    );
    let actor = PlayerId::One;
    let enemy = actor.other();
    let sylvanas = minion(&mut game, actor, "EX1_016");
    let creeper = minion(&mut game, actor, "FP1_002");
    game.pm(actor).board.last_mut().unwrap().play_order = 1;
    for (index, id) in ["GVG_096", "FP1_012", "EX1_170", "EX1_110", "FP1_001"]
        .into_iter()
        .enumerate()
    {
        minion(&mut game, actor, id);
        game.pm(actor).board.last_mut().unwrap().play_order = 3 + index as u32;
    }
    assert_eq!(game.p(actor).board.len(), 7);
    game.pm(actor).board.iter_mut().for_each(|m| {
        if m.card.id != creeper {
            m.play_order += 10;
        }
    });
    minion(&mut game, enemy, "EX1_029");
    // Wound the two bodies mortally: their deaths open the Death Phase that the
    // hero power below triggers without touching the enemy's only body.
    for (id, card_id) in [(sylvanas, "EX1_016"), (creeper, "FP1_002")] {
        let health = u32::from(game.content.card(&CardId::from(card_id)).unwrap().health);
        let index = game
            .p(actor)
            .board
            .iter()
            .position(|m| m.card.id == id)
            .unwrap();
        game.pm(actor).board[index].damage = health;
    }
    let result = apply(&mut game, actor, Action::UseHeroPower { target: None });
    // The transfer cannot happen at all, so the victim dies where it stands.
    assert!(game.p(enemy).board.is_empty());
    assert!(
        !result
            .events
            .iter()
            .any(|event| matches!(event, PlayerEvent::ControlChanged { .. })),
        "a full board never changes control"
    );
    assert!(result.events.contains(&PlayerEvent::Died {
        owner: enemy,
        card: card("EX1_029"),
    }));
    // Its own deathrattle burns the enemy hero and is blamed on that card: the
    // original owner owns the trigger, exactly like a body that died inside a
    // Death Phase. Before this change the line said "an unknown effect".
    let hits = damage_events(&result.events);
    assert_eq!(hits.len(), 1);
    assert_eq!(
        *hits[0],
        PlayerEvent::Damaged {
            target: Target::Hero(actor),
            amount: 2,
            target_card: None,
            target_owner: Some(actor),
            source: Some(LogSource::Card {
                owner: enemy,
                card: card("EX1_029"),
            }),
            // The hero power's two armor absorbs the whole hit.
            life_before: Some(30),
            life_after: Some(30),
            armor_absorbed: 2,
        }
    );
    // Nothing is left queued: the Death Phase of the same action drained it, so
    // no state that can be digested or saved ever holds the captured card.
    assert!(game.state.pending_rattles.is_empty());
    let state = serde_json::to_string(&game.state).unwrap();
    assert!(!state.contains("pending_rattles"), "{state}");
    // This summary was recorded by the engine before a discarded body carried
    // its card into the queue. Unchanged bytes prove that an old save, replay or
    // comparison of the same match still summarizes identically.
    assert_eq!(
        game.full_information_digest(),
        "sha256:f2582e67ade5d4616cec6bf11a390e45cffa9d5214c6625eae55e48fc140a698"
    );
}

#[test]
fn a_played_minion_reports_its_card_stats_and_a_spell_reports_none() {
    // A body played from hand emits no `Summoned`, so its own `Played` line is
    // the only place the log can show what it entered play as.
    let mut game = setup(&["CS2_173", "CS2_029"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let result = play(&mut game, actor, "CS2_173", None);
    // 2/1 is the card face; a buff or damage applied later must not rewrite it.
    assert_eq!(
        played_stats(&result.events, "CS2_173"),
        Some((Some(2), Some(1)))
    );
    let face = game.def(&card("CS2_173")).clone();
    assert_eq!(
        played_stats(&result.events, "CS2_173"),
        Some((Some(u32::from(face.attack)), Some(i32::from(face.health))))
    );
    // A spell has no body, so both stats stay out of the line and out of the
    // JSON: an old-shaped line is still produced byte for byte.
    let result = play(&mut game, actor, "CS2_029", Some(Target::Hero(enemy)));
    assert_eq!(played_stats(&result.events, "CS2_029"), Some((None, None)));
    let line = result
        .events
        .iter()
        .find(|event| matches!(event, PlayerEvent::Played { .. }))
        .expect("the spell reports being played");
    assert_eq!(
        serde_json::to_string(line).unwrap(),
        r#"{"Played":{"player":"One","card":"CS2_029"}}"#
    );
    // The minion's line carries the stats as numbers in the same tag.
    let line = serde_json::to_string(&PlayerEvent::Played {
        player: actor,
        card: card("CS2_173"),
        attack: Some(2),
        health: Some(1),
    })
    .unwrap();
    assert_eq!(
        line,
        r#"{"Played":{"player":"One","card":"CS2_173","attack":2,"health":1}}"#
    );
}

#[test]
fn a_played_minions_line_stays_in_front_of_its_own_battlecry() {
    // The renderer groups the battlecry's damage under the `Played` line, so
    // the stats it reports must arrive before the effect, never after it.
    let mut game = setup(&["CS2_150", "CS2_120"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let croc = minion(&mut game, enemy, "CS2_120");
    let target = handle(&game, actor, croc);
    let result = play(&mut game, actor, "CS2_150", Some(target));
    let played_at = result
        .events
        .iter()
        .position(|event| matches!(event, PlayerEvent::Played { card, .. } if card.0 == "CS2_150"))
        .expect("the minion reports being played");
    let hit_at = result
        .events
        .iter()
        .position(|event| matches!(event, PlayerEvent::Damaged { .. }))
        .expect("the battlecry deals damage");
    assert!(
        played_at < hit_at,
        "Played must stay in front of the battlecry: {played_at} vs {hit_at}"
    );
    let commander = game.def(&card("CS2_150")).clone();
    assert_eq!(
        played_stats(&result.events, "CS2_150"),
        Some((
            Some(u32::from(commander.attack)),
            Some(i32::from(commander.health))
        ))
    );
}

#[test]
fn ragnaros_end_of_turn_damage_is_logged_with_its_source() {
    let mut game = setup(&["EX1_298"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    minion(&mut game, actor, "EX1_298");
    set_active(&mut game, actor);
    // The enemy board is empty, so the random enemy character is the hero.
    let result = apply(&mut game, actor, Action::EndTurn);
    let damage = damage_events(&result.events);
    assert_eq!(damage.len(), 1, "events: {:?}", result.events);
    match damage[0] {
        PlayerEvent::Damaged {
            target,
            amount,
            source,
            target_owner,
            life_before,
            life_after,
            ..
        } => {
            assert_eq!(*target, Target::Hero(actor.other()));
            assert_eq!(*amount, 8);
            assert_eq!(
                source,
                &Some(LogSource::Card {
                    owner: actor,
                    card: card("EX1_298")
                })
            );
            assert_eq!(*target_owner, Some(actor.other()));
            assert_eq!((*life_before, *life_after), (Some(30), Some(22)));
        }
        other => panic!("unexpected damage event {other:?}"),
    }
}

/// Ice Block used to swallow the whole hit: the log showed the secret being
/// revealed and then nothing, so a lethal Ragnaros blast looked like it never
/// happened. The prevented hit is now its own line, after the reveal.
#[test]
fn a_revealed_ice_block_names_the_lethal_hit_it_stopped() {
    let mut game = setup(&["EX1_298", "EX1_295"], [Class::Mage, Class::Mage]);
    let victim = PlayerId::One;
    let rag_owner = PlayerId::Two;
    // A real secret, played from hand, and a hero already at three health.
    play(&mut game, victim, "EX1_295", None);
    game.pm(victim).health = 3;
    minion(&mut game, rag_owner, "EX1_298");
    set_active(&mut game, rag_owner);
    // The victim's board is empty, so the random enemy character is the hero.
    let result = apply(&mut game, rag_owner, Action::EndTurn);
    assert!(
        damage_events(&result.events).is_empty(),
        "a prevented hit is not a Damaged event: {:?}",
        result.events
    );
    let revealed = result
        .events
        .iter()
        .position(|event| {
            matches!(event, PlayerEvent::SecretRevealed { card, .. } if card.0 == "EX1_295")
        })
        .unwrap_or_else(|| panic!("no Ice Block reveal in {:?}", result.events));
    let prevented = result
        .events
        .iter()
        .position(|event| matches!(event, PlayerEvent::DamagePrevented { .. }))
        .unwrap_or_else(|| panic!("no prevented hit in {:?}", result.events));
    assert!(
        revealed < prevented,
        "the reveal comes first: {:?}",
        result.events
    );
    assert_eq!(
        result.events[prevented],
        PlayerEvent::DamagePrevented {
            target: Target::Hero(victim),
            amount: 8,
            target_card: None,
            target_owner: Some(victim),
            source: Some(LogSource::Card {
                owner: rag_owner,
                card: card("EX1_298")
            }),
            cause: PreventCause::IceBlock
        }
    );
    // The hit never touched the hero, and the secret is spent.
    assert_eq!(game.p(victim).health, 3);
    assert!(game.p(victim).secrets.is_empty());
}

/// The second hit of the same turn lands on the immunity Ice Block just
/// granted: it is prevented too, but by immunity rather than by a reveal.
#[test]
fn a_second_hit_on_an_immune_hero_is_reported_as_prevented() {
    let mut game = setup(
        &["EX1_295", "CS2_029", "CS2_029"],
        [Class::Mage, Class::Mage],
    );
    let victim = PlayerId::One;
    let caster = PlayerId::Two;
    play(&mut game, victim, "EX1_295", None);
    game.pm(victim).health = 3;
    set_active(&mut game, caster);
    let first = play(&mut game, caster, "CS2_029", Some(Target::Hero(victim)));
    assert!(first.events.contains(&PlayerEvent::DamagePrevented {
        target: Target::Hero(victim),
        amount: 6,
        target_card: None,
        target_owner: Some(victim),
        source: Some(LogSource::Card {
            owner: caster,
            card: card("CS2_029")
        }),
        cause: PreventCause::IceBlock
    }));
    assert!(game.p(victim).immune);
    let second = play(&mut game, caster, "CS2_029", Some(Target::Hero(victim)));
    assert!(
        damage_events(&second.events).is_empty(),
        "an immune hero takes no damage: {:?}",
        second.events
    );
    assert_eq!(
        second.events,
        vec![
            PlayerEvent::Played {
                player: caster,
                card: card("CS2_029"),
                attack: None,
                health: None
            },
            PlayerEvent::DamagePrevented {
                target: Target::Hero(victim),
                amount: 6,
                target_card: None,
                target_owner: Some(victim),
                source: Some(LogSource::Card {
                    owner: caster,
                    card: card("CS2_029")
                }),
                cause: PreventCause::Immune
            }
        ]
    );
    assert_eq!(game.p(victim).health, 3);
}

/// A divine shield absorbs the whole hit and emits no damage line, so the
/// amount it swallowed is the only number left to show.
#[test]
fn a_divine_shield_reports_the_hit_it_swallowed() {
    let mut game = setup(&["EX1_008", "CS2_029"], [Class::Mage, Class::Warrior]);
    let actor = PlayerId::One;
    let enemy = actor.other();
    let squire = minion(&mut game, enemy, "EX1_008");
    let target = handle(&game, actor, squire);
    let result = play(&mut game, actor, "CS2_029", Some(target));
    assert!(damage_events(&result.events).is_empty());
    assert!(result.events.contains(&PlayerEvent::ShieldLost {
        target,
        target_card: Some(card("EX1_008")),
        amount: Some(6)
    }));
    let (owner, index) = game.locate(squire).unwrap();
    assert_eq!(game.p(owner).board[index].damage, 0);
}

/// Log lines written before the prevention fields existed must still parse, and
/// a line with nothing to report must serialize without the new keys.
#[test]
fn old_shape_json_still_parses_after_the_prevention_fields() {
    let shield: PlayerEvent =
        serde_json::from_str(r#"{"ShieldLost":{"target":{"Minion":7}}}"#).unwrap();
    assert_eq!(
        shield,
        PlayerEvent::ShieldLost {
            target: Target::Minion(EntityHandle(7)),
            target_card: None,
            amount: None
        }
    );
    assert_eq!(
        serde_json::to_string(&shield).unwrap(),
        r#"{"ShieldLost":{"target":{"Minion":7}}}"#
    );
    // The new shape round-trips, and an owner that was never recorded stays out
    // of the JSON entirely.
    let prevented = PlayerEvent::DamagePrevented {
        target: Target::Hero(PlayerId::Two),
        amount: 8,
        target_card: None,
        target_owner: Some(PlayerId::Two),
        source: Some(LogSource::Card {
            owner: PlayerId::One,
            card: card("EX1_298"),
        }),
        cause: PreventCause::IceBlock,
    };
    let json = serde_json::to_string(&prevented).unwrap();
    assert_eq!(
        json,
        r#"{"DamagePrevented":{"target":{"Hero":"Two"},"amount":8,"target_owner":"Two","source":{"Card":{"owner":"One","card":"EX1_298"}},"cause":"IceBlock"}}"#
    );
    assert_eq!(
        serde_json::from_str::<PlayerEvent>(&json).unwrap(),
        prevented
    );
}
