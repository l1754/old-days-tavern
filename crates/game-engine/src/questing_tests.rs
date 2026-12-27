use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let content = Arc::new(game_content::tgt_questing().unwrap());
    let classes = [Class::Warrior; 2];
    let decks = classes.map(|class| {
        let mut d: Vec<CardId> = [
            "EX1_044", "EX1_044", "CS2_231", "CS2_106", "EX1_607", "FP1_021",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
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
            seed: 9,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}
fn play(g: &mut Game, owner: PlayerId, id: &str, position: Option<u8>) -> EntityId {
    let card = hand(g, owner, id);
    let entity = g.resolve(owner, card).unwrap();
    apply(
        g,
        owner,
        Action::PlayCard {
            card,
            target: None,
            position,
            choice: None,
        },
    );
    entity
}
fn stats(g: &Game, id: EntityId) -> (u32, u32, u32) {
    let (p, i) = g.locate(id).unwrap();
    let m = &g.p(p).board[i];
    (
        g.minion_attack(m),
        g.minion_max_health(m) - m.damage,
        g.minion_max_health(m),
    )
}
#[test]
fn questing_excludes_itself_and_triggers_for_minion_weapon_spell_but_not_power_enemy_or_summon() {
    let mut g = setup();
    let a = play(&mut g, PlayerId::One, "EX1_044", Some(0));
    assert_eq!(stats(&g, a), (2, 2, 2));
    play(&mut g, PlayerId::One, "CS2_231", Some(0));
    assert_eq!(stats(&g, a), (3, 3, 3));
    let b = play(&mut g, PlayerId::One, "EX1_044", Some(0));
    assert_eq!(stats(&g, a), (4, 4, 4));
    assert_eq!(stats(&g, b), (2, 2, 2));
    play(&mut g, PlayerId::One, "CS2_106", None);
    assert_eq!(stats(&g, a), (5, 5, 5));
    assert_eq!(stats(&g, b), (3, 3, 3));
    let card = hand(&mut g, PlayerId::One, "EX1_607");
    let target = Some(Target::Minion(g.handle(PlayerId::One, a)));
    apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    );
    assert_eq!(stats(&g, a), (8, 5, 6));
    assert_eq!(stats(&g, b), (4, 4, 4));
    apply(&mut g, PlayerId::One, Action::UseHeroPower { target: None });
    assert_eq!(stats(&g, a), (8, 5, 6));
    set_active(&mut g, PlayerId::Two);
    play(&mut g, PlayerId::Two, "CS2_231", Some(0));
    g.summon_token(PlayerId::One, &"EX1_044".into(), 0, &mut vec![]);
    assert_eq!(stats(&g, a), (8, 5, 6));
    assert_eq!(g.p(PlayerId::One).board[0].health_bonus, 0);
}
#[test]
fn questing_merges_spell_sources_in_public_play_order_before_spell_text() {
    let mut g = setup();
    let mut e = vec![];
    for id in ["EX1_095", "EX1_044", "NEW1_012"] {
        let right = g.p(PlayerId::One).board.len();
        g.summon_token(PlayerId::One, &id.into(), right, &mut e);
    }
    let q = g.p(PlayerId::One).board[1].card.id;
    let wyrm = g.p(PlayerId::One).board[2].card.id;
    let card = hand(&mut g, PlayerId::One, "EX1_607");
    let target = Some(Target::Minion(g.handle(PlayerId::One, q)));
    let t = apply(
        &mut g,
        PlayerId::One,
        Action::PlayCard {
            card,
            target,
            position: None,
            choice: None,
        },
    );
    let draw = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Drawn { .. }))
        .unwrap();
    let qgain = t
        .events
        .iter()
        .position(|e| matches!(e,PlayerEvent::AttackGained{target:Target::Minion(h),amount:1, ..}if *h==g.handle(PlayerId::One,q)))
        .unwrap();
    let wgain = t
        .events
        .iter()
        .position(|e| matches!(e,PlayerEvent::AttackGained{target:Target::Minion(h),amount:1, ..}if *h==g.handle(PlayerId::One,wyrm)))
        .unwrap();
    let text = t
        .events
        .iter()
        .position(|e| matches!(e,PlayerEvent::AttackGained{target:Target::Minion(h),amount:2, ..}if *h==g.handle(PlayerId::One,q)))
        .unwrap();
    assert!(draw < qgain && qgain < wgain && wgain < text);
    assert_eq!(stats(&g, q), (5, 2, 3));
}
#[test]
fn questing_weapon_play_increases_health_before_replaced_deathsbite_damage() {
    let mut g = setup();
    play(&mut g, PlayerId::One, "FP1_021", None);
    let q = play(&mut g, PlayerId::One, "EX1_044", Some(0));
    g.damage(InternalTarget::Minion(q), 1, None, &mut vec![]);
    assert_eq!(stats(&g, q), (2, 1, 2));
    play(&mut g, PlayerId::One, "CS2_106", None);
    assert_eq!(stats(&g, q), (3, 1, 3));
    assert_eq!(g.state.minions_died_this_turn, 0);
}

#[test]
fn questing_control_keeps_bonuses_then_new_controller_triggers_and_silence_transform_reset() {
    let mut g = setup();
    let q = play(&mut g, PlayerId::One, "EX1_044", Some(0));
    play(&mut g, PlayerId::One, "CS2_106", None);
    assert_eq!(stats(&g, q), (3, 3, 3));
    let mut e = vec![];
    g.take_control(PlayerId::Two, &mut e);
    set_active(&mut g, PlayerId::Two);
    play(&mut g, PlayerId::Two, "CS2_231", Some(0));
    assert_eq!(stats(&g, q), (4, 4, 4));
    g.effects(
        PlayerId::Two,
        &[EffectOp::Silence],
        Some(InternalTarget::Minion(q)),
        false,
        None,
        &mut e,
    );
    assert_eq!(stats(&g, q), (2, 2, 2));
    play(&mut g, PlayerId::Two, "CS2_106", None);
    assert_eq!(stats(&g, q), (2, 2, 2));
    g.transform_minion(InternalTarget::Minion(q), &"EX1_044".into(), &mut e);
    let replacement = g
        .p(PlayerId::Two)
        .board
        .iter()
        .find(|m| m.card.card.0 == "EX1_044")
        .unwrap()
        .card
        .id;
    assert_eq!(stats(&g, replacement), (2, 2, 2));
}
#[test]
fn questing_invalid_play_is_atomic_and_old_profile_rejects_trigger() {
    let mut g = setup();
    let q = play(&mut g, PlayerId::One, "EX1_044", Some(0));
    let card = hand(&mut g, PlayerId::One, "EX1_044");
    let before = g.full_information_digest();
    assert!(g
        .apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::PlayCard {
                    card,
                    target: Some(Target::Hero(PlayerId::Two)),
                    position: Some(0),
                    choice: None,
                }
            }
        )
        .is_err());
    assert_eq!(g.full_information_digest(), before);
    assert_eq!(stats(&g, q), (2, 2, 2));
    let mut m = g.content.manifest().clone();
    m.ruleset_id = "tgt-slice-rules-v53".into();
    let c = ContentCatalog::checked_parts(m, g.content.cards().clone(), "old".into()).unwrap();
    assert!(semantics_for(&c).is_none());
}

#[test]
fn questing_and_spell_text_continue_after_auctioneer_lethal_fatigue() {
    let content = Arc::new(game_content::tgt_questing().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes.map(|class| {
        let mut deck = game_content::fixed_deck_for(&content.identity().release_id, class).unwrap();
        if class == Class::Mage && !deck.iter().any(|c| c.0 == "CS2_029") {
            deck[2] = "CS2_029".into();
        }
        deck
    });
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 0,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    let mut e = vec![];
    g.summon_token(PlayerId::One, &"EX1_095".into(), 0, &mut e);
    g.summon_token(PlayerId::One, &"EX1_044".into(), 1, &mut e);
    let q = g.p(PlayerId::One).board[1].card.id;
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
    assert_eq!(stats(&g, q), (3, 3, 3));
    assert_eq!(g.outcome(), Some(Outcome::Draw));
}
