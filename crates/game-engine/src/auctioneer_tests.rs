use super::tests::{apply, begin, hand, set_active};
use super::*;

fn setup() -> Game {
    let content = Arc::new(game_content::classic_auctioneer().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    if !decks[0].iter().any(|c| c.0 == "CS2_029") {
        decks[0][2] = "CS2_029".into();
    }
    let mut game = Game::new(
        content,
        GameConfig {
            seed: 0,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut game);
    set_active(&mut game, PlayerId::One);
    game
}

fn source(g: &mut Game, owner: PlayerId, order: u32, id: &str) -> EntityId {
    let right = g.p(owner).board.len();
    g.summon_token(owner, &id.into(), right, &mut Vec::new());
    let m = g.pm(owner).board.last_mut().unwrap();
    m.play_order = order;
    let id = m.card.id;
    g.refresh_handles();
    id
}
#[test]
fn auctioneers_and_wyrm_trigger_in_public_order_before_spell_text() {
    let mut g = setup();
    source(&mut g, PlayerId::One, 1, "EX1_095");
    let wyrm = source(&mut g, PlayerId::One, 2, "NEW1_012");
    source(&mut g, PlayerId::One, 3, "EX1_095");
    let card = hand(&mut g, PlayerId::One, "CS2_029");
    let n = g.p(PlayerId::One).deck.len();
    let rng = g.state.rng.clone();
    let t = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    let kinds: Vec<_> = t
        .events
        .iter()
        .filter_map(|e| match e {
            PlayerEvent::Drawn { .. } => Some("draw"),
            PlayerEvent::AttackGained { .. } => Some("attack"),
            PlayerEvent::Damaged { .. } => Some("damage"),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, vec!["draw", "attack", "draw", "damage"]);
    assert_eq!(g.p(PlayerId::One).deck.len(), n - 2);
    assert_eq!(g.attack_value(InternalTarget::Minion(wyrm)), 2);
    assert_eq!(g.state.rng, rng);
}
#[test]
fn auctioneer_lethal_fatigue_does_not_cancel_other_sources_or_spell_text() {
    let mut g = setup();
    source(&mut g, PlayerId::One, 1, "EX1_095");
    source(&mut g, PlayerId::One, 2, "EX1_095");
    let card = hand(&mut g, PlayerId::One, "CS2_029");
    g.pm(PlayerId::One).deck.clear();
    g.pm(PlayerId::One).health = 1;
    g.pm(PlayerId::Two).health = 6;
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).fatigue, 2);
    assert_eq!(g.p(PlayerId::Two).health, 0);
    assert_eq!(g.outcome(), Some(Outcome::Draw));
}
#[test]
fn auctioneer_uses_hand_space_after_payment_and_burns_only_second_draw() {
    let mut g = setup();
    source(&mut g, PlayerId::One, 1, "EX1_095");
    source(&mut g, PlayerId::One, 2, "EX1_095");
    let card = hand(&mut g, PlayerId::One, "CS2_029");
    while g.p(PlayerId::One).hand.len() < 10 {
        let c = g.pm(PlayerId::One).deck.pop().unwrap();
        g.pm(PlayerId::One).hand.push(c);
    }
    g.refresh_handles();
    let t = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert_eq!(
        t.events
            .iter()
            .filter(|e| matches!(e, PlayerEvent::Burned { .. }))
            .count(),
        1
    );
}
#[test]
fn auctioneer_silence_and_control_and_illegal_spell_are_safe() {
    let mut g = setup();
    let id = source(&mut g, PlayerId::Two, 1, "EX1_095");
    let m = g.pm(PlayerId::Two).board.remove(0);
    g.pm(PlayerId::One).board.push(m);
    let card = hand(&mut g, PlayerId::One, "CS2_029");
    let before = g.state.clone();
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
    assert_eq!(g.state, before);
    let n = g.p(PlayerId::One).deck.len();
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(Target::Hero(PlayerId::Two)),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), n - 1);
    let mut e = Vec::new();
    g.effects(
        PlayerId::One,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(id)),
        false,
        None,
        &mut e,
    );
    let n = g.p(PlayerId::One).deck.len();
    g.card_play_triggers(PlayerId::One, true, &mut e);
    assert_eq!(g.p(PlayerId::One).deck.len(), n);
}

#[test]
fn auctioneer_only_spells_not_hero_power_or_minions_and_draws_before_own_destruction() {
    let mut g = setup();
    let source_id = source(&mut g, PlayerId::One, 1, "EX1_095");
    source(&mut g, PlayerId::Two, 2, "EX1_095");
    let n = g.p(PlayerId::One).deck.len();
    let enemy = g.p(PlayerId::Two).deck.len();
    apply(
        &mut g,
        PlayerId::One,
        Action::UseHeroPower {
            target: Some(Target::Hero(PlayerId::Two)),
        },
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), n);
    let id = g
        .p(PlayerId::One)
        .deck
        .iter()
        .chain(g.p(PlayerId::One).hand.iter())
        .find(|c| g.def(&c.card).kind == CardKind::Minion && g.def(&c.card).effects.is_empty())
        .unwrap()
        .card
        .0
        .clone();
    let card = hand(&mut g, PlayerId::One, &id);
    let n = g.p(PlayerId::One).deck.len();
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: None,
            position: Some(1),
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), n);
    g.pm(PlayerId::One).mana = 10;
    let card = hand(&mut g, PlayerId::One, "CS2_029");
    let n = g.p(PlayerId::One).deck.len();
    let target = Target::Minion(g.handle(PlayerId::One, source_id));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target: Some(target),
            position: None,
            choice: None,
        },
    );
    assert_eq!(g.p(PlayerId::One).deck.len(), n - 1);
    assert!(g.locate(source_id).is_none());
    assert_eq!(g.p(PlayerId::Two).deck.len(), enemy);
}
