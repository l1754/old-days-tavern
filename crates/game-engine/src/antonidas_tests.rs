use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_antonidas().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = if class == Class::Mage {
            vec![
                "EX1_559".into(),
                "CS2_029".into(),
                "CS2_029".into(),
                "CS2_023".into(),
                "CS2_027".into(),
                "CS2_231".into(),
            ]
        } else {
            vec![]
        };
        for c in deck_rules(&content, class).unwrap().choices {
            while d.len() < 30
                && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
            {
                d.push(c.card_id.clone());
            }
        }
        d
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 1,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn spawn(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    g.summon_token(p, &id.into(), g.p(p).board.len(), &mut vec![]);
    g.refresh_handles();
    g.p(p).board.last().unwrap().card.id
}
fn held(g: &mut Game, id: &str) -> EntityHandle {
    g.refresh_handles();
    if let Some(c) = g.p(PlayerId::One).hand.iter().find(|c| c.card.0 == id) {
        g.handle(PlayerId::One, c.id)
    } else {
        hand(g, PlayerId::One, id)
    }
}
fn play(g: &mut Game, id: &str, target: Option<Target>) -> Transition {
    let card = held(g, id);
    let position = (g.def(&id.into()).kind == CardKind::Minion)
        .then_some(g.p(PlayerId::One).board.len() as u8);
    apply(
        g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position,
            choice: None,
        },
    )
}
#[test]
fn antonidas_only_spell_play_generates_and_generated_fireball_replaces_itself_without_rng() {
    let mut g = setup();
    play(&mut g, "EX1_559", None);
    assert!(!g
        .p(PlayerId::One)
        .hand
        .iter()
        .any(|c| c.card.0 == "CS2_029"));
    play(&mut g, "CS2_027", None);
    assert_eq!(
        g.p(PlayerId::One)
            .hand
            .iter()
            .filter(|c| c.card.0 == "CS2_029")
            .count(),
        1
    );
    let deck = g.p(PlayerId::One).deck.len();
    let rng = g.state.rng.clone();
    let entity = g.state.next_entity;
    g.pm(PlayerId::One).mana = 10;
    let t = play(&mut g, "CS2_029", Some(Target::Hero(PlayerId::Two)));
    assert_eq!(
        g.p(PlayerId::One)
            .hand
            .iter()
            .filter(|c| c.card.0 == "CS2_029")
            .count(),
        1
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), deck);
    assert_eq!(g.state.rng, rng);
    assert_eq!(g.state.next_entity, entity + 1);
    assert!(t
        .events
        .iter()
        .any(|e| matches!(e,PlayerEvent::Created{card:Some(c),..}if c.0=="CS2_029")));
    held(&mut g, "CS2_231");
    let count = g.p(PlayerId::One).hand.len();
    apply(
        &mut g,
        PlayerId::One,
        Action::UseHeroPower {
            target: Some(Target::Hero(PlayerId::Two)),
        },
    );
    assert_eq!(g.p(PlayerId::One).hand.len(), count);
    play(&mut g, "CS2_231", None);
    assert_eq!(g.p(PlayerId::One).hand.len(), count - 1);
    let coin_owner = PlayerId::ALL
        .into_iter()
        .find(|p| g.p(*p).hand.iter().any(|c| c.card.0 == "GAME_005"))
        .unwrap();
    let at = g
        .p(coin_owner)
        .hand
        .iter()
        .position(|c| c.card.0 == "GAME_005")
        .unwrap();
    let coin = g.pm(coin_owner).hand.remove(at);
    g.pm(PlayerId::One).hand.push(coin);
    let fireballs = g
        .p(PlayerId::One)
        .hand
        .iter()
        .filter(|c| c.card.0 == "CS2_029")
        .count();
    play(&mut g, "GAME_005", None);
    assert_eq!(
        g.p(PlayerId::One)
            .hand
            .iter()
            .filter(|c| c.card.0 == "CS2_029")
            .count(),
        fireballs + 1
    );
}
#[test]
fn antonidas_generates_before_arcane_intellect_and_full_hand_refuses_without_entity_or_rng() {
    let mut g = setup();
    spawn(&mut g, PlayerId::One, "EX1_559");
    held(&mut g, "CS2_023");
    while g.p(PlayerId::One).hand.len() < 10 {
        g.draw(PlayerId::One, &mut vec![]);
    }
    let deck = g.p(PlayerId::One).deck.len();
    let t = play(&mut g, "CS2_023", None);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 2);
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    let created = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Created { .. }))
        .unwrap();
    let burns: Vec<_> = t
        .events
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e, PlayerEvent::Burned { .. }))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(burns.len(), 2);
    assert!(burns.iter().all(|i| *i > created));
    let entity = g.state.next_entity;
    let rng = g.state.rng.clone();
    let grave = g.p(PlayerId::One).graveyard.len();
    let mut events = vec![];
    g.create_hand_card(PlayerId::One, "CS2_029".into(), &mut events);
    assert!(matches!(
        events.as_slice(),
        [Event::CreationFailed(PlayerId::One)]
    ));
    assert_eq!(g.state.next_entity, entity);
    assert_eq!(g.state.rng, rng);
    assert_eq!(g.p(PlayerId::One).graveyard.len(), grave);
}
#[test]
fn antonidas_and_auctioneer_trigger_in_public_play_order_with_one_free_hand_slot() {
    for antonidas_first in [true, false] {
        let mut g = setup();
        for id in if antonidas_first {
            ["EX1_559", "EX1_095"]
        } else {
            ["EX1_095", "EX1_559"]
        } {
            spawn(&mut g, PlayerId::One, id);
        }
        while g.p(PlayerId::One).hand.len() < 9 {
            g.draw(PlayerId::One, &mut vec![]);
        }
        let mut e = vec![];
        g.card_play_triggers(PlayerId::One, true, &mut e);
        assert_eq!(g.p(PlayerId::One).hand.len(), 10);
        assert_eq!(
            e.iter().any(|e| matches!(e, Event::Created(..))),
            antonidas_first
        );
        assert_eq!(
            e.iter().any(|e| matches!(e, Event::Burned(..))),
            antonidas_first
        );
        assert_eq!(
            e.iter().any(|e| matches!(e, Event::CreationFailed(..))),
            !antonidas_first
        );
    }
    let mut g = setup();
    spawn(&mut g, PlayerId::One, "EX1_559");
    spawn(&mut g, PlayerId::One, "EX1_559");
    while g.p(PlayerId::One).hand.len() < 9 {
        g.draw(PlayerId::One, &mut vec![]);
    }
    let mut events = vec![];
    g.card_play_triggers(PlayerId::One, true, &mut events);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Created(..)))
            .count(),
        1
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::CreationFailed(..)))
            .count(),
        1
    );
}
#[test]
fn antonidas_silence_control_and_transform_use_current_controller_without_retracting_cards() {
    let mut g = setup();
    let id = spawn(&mut g, PlayerId::One, "EX1_559");
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut vec![],
    );
    let n = g.p(PlayerId::One).hand.len();
    g.card_play_triggers(PlayerId::One, true, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).hand.len(), n);
    let mut g = setup();
    let id = spawn(&mut g, PlayerId::One, "EX1_559");
    g.take_control(PlayerId::Two, &mut vec![]);
    let n = g.p(PlayerId::Two).hand.len();
    g.card_play_triggers(PlayerId::Two, true, &mut vec![]);
    assert_eq!(g.p(PlayerId::Two).hand.len(), n + 1);
    assert_eq!(g.p(PlayerId::Two).hand.last().unwrap().card.0, "CS2_029");
    g.transform_minion(InternalTarget::Minion(id), &"CS2_tk1".into(), &mut vec![]);
    g.card_play_triggers(PlayerId::Two, true, &mut vec![]);
    assert_eq!(g.p(PlayerId::Two).hand.len(), n + 1);
}
#[test]
fn antonidas_self_lethal_spell_generates_first_and_created_identity_is_owner_only() {
    let mut g = setup();
    let id = spawn(&mut g, PlayerId::One, "EX1_559");
    g.pm(PlayerId::One).board[0].damage = 1;
    let target = Target::Minion(g.handle(PlayerId::One, id));
    let t = play(&mut g, "CS2_029", Some(target));
    assert!(g.locate(id).is_none());
    let created = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Created { .. }))
        .unwrap();
    let hit = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    assert!(created < hit);
    for viewer in PlayerId::ALL {
        let event = g.project_event(
            &Event::Created(PlayerId::One, "CS2_029".into()),
            viewer,
            &g.state.handles,
            &mut BTreeMap::new(),
            &mut 1_000_000,
        );
        assert!(
            matches!(event,PlayerEvent::Created{card,..}if card.is_some()==(viewer==PlayerId::One))
        );
    }
}
#[test]
fn antonidas_illegal_operation_and_legacy_rules_reject_without_relaxing_decks() {
    let mut g = setup();
    spawn(&mut g, PlayerId::One, "EX1_559");
    let card = held(&mut g, "CS2_029");
    let before = g.full_information_digest();
    let rng = g.state.rng.clone();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: None,
                    position: None,
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(g.state.rng, rng);
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "tgt-slice-rules-v64".into();
    let old = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&old).is_none());
    assert_eq!(
        generated_hand_choices(&g.content, Class::Warrior).unwrap(),
        vec![CardId::from("CS2_029")]
    );
    assert!(deck_rules(&g.content, Class::Warrior)
        .unwrap()
        .choices
        .iter()
        .all(|c| c.card_id.0 != "CS2_029"));
    assert!(generated_hand_choices(
        &game_content::tgt_commanding_shout().unwrap(),
        Class::Warrior
    )
    .unwrap()
    .is_empty());
}
