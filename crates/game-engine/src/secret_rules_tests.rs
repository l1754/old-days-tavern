//! Private handler tests ahead of registering a public secret-capable profile.
//! Synthetic identities exercise capacity without claiming more historical cards.
use super::tests::{apply, begin, hand, set_active};
use super::*;
fn setup() -> Game {
    let base = Arc::new(game_content::tgt_antonidas().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&base.identity().release_id, class).unwrap());
    let mut g = Game::new(
        base.clone(),
        GameConfig {
            seed: 1,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    let mut manifest = base.manifest().clone();
    let mut cards = base.cards().clone();
    for id in ['A', 'B', 'C', 'D', 'E', 'F'] {
        let mut c = cards[&CardId::from("CS2_029")].clone();
        c.id = CardId(format!("TEST_SECRET_{id}"));
        c.effects.clear();
        c.targeting = None;
        c.cost = 3;
        c.secret = Some(SecretEffect::HeroAttackedArmor { amount: 8 });
        manifest.card_ids.push(c.id.clone());
        cards.insert(c.id.clone(), c);
    }
    g.content = Arc::new(ContentCatalog::checked_parts(manifest, cards, "test".into()).unwrap());
    assert!(semantics_for(&g.content).is_none()); // not an enabled public ruleset
    g
}
fn give(g: &mut Game, id: &str) -> EntityHandle {
    let mut card = g.pm(PlayerId::One).deck.pop().unwrap();
    card.card = id.into();
    let entity = card.id;
    g.pm(PlayerId::One).hand.push(card);
    g.refresh_handles();
    g.handle(PlayerId::One, entity)
}
fn cast(g: &mut Game, id: &str) -> [Transition; 2] {
    let card = give(g, id);
    g.apply_for_both(
        PlayerId::One,
        ActionRequest {
            expected_revision: g.revision(),
            action: Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None,
            },
        },
    )
    .unwrap()
}
fn spawn(g: &mut Game, p: PlayerId, id: &str) -> EntityId {
    g.summon_token(p, &id.into(), g.p(p).board.len(), &mut vec![]);
    g.refresh_handles();
    g.p(p).board.last().unwrap().card.id
}
#[test]
fn secret_play_enters_hidden_zone_triggers_spell_sources_and_duplicate_is_atomic() {
    let mut g = setup();
    spawn(&mut g, PlayerId::One, "EX1_559");
    let before = g
        .p(PlayerId::One)
        .hand
        .iter()
        .filter(|c| c.card.0 == "CS2_029")
        .count();
    let t = cast(&mut g, "TEST_SECRET_A");
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    assert_eq!(g.p(PlayerId::One).armor, 0);
    assert_eq!(
        g.p(PlayerId::One)
            .hand
            .iter()
            .filter(|c| c.card.0 == "CS2_029")
            .count(),
        before + 1
    );
    assert!(matches!(
        t[0].events[0],
        PlayerEvent::SecretPlayed { card: Some(_), .. }
    ));
    assert!(matches!(
        t[1].events[0],
        PlayerEvent::SecretPlayed { card: None, .. }
    ));
    let card = give(&mut g, "TEST_SECRET_A");
    let before = serde_json::to_string(&g.state).unwrap();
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
    assert_eq!(serde_json::to_string(&g.state).unwrap(), before);
    assert_eq!(g.state.rng, rng);
}
#[test]
fn secret_armor_precedes_attack_damage_reveals_once_and_is_not_a_minion_death() {
    let mut g = setup();
    cast(&mut g, "TEST_SECRET_A");
    let attacker = spawn(&mut g, PlayerId::Two, "CS2_231");
    set_active(&mut g, PlayerId::Two);
    g.pm(PlayerId::Two).board[0].summoned_turn = 0;
    g.refresh_handles();
    let handle = g.handle(PlayerId::Two, attacker);
    let t = apply(
        &mut g,
        PlayerId::Two,
        Action::Attack {
            attacker: Target::Minion(handle),
            defender: Target::Hero(PlayerId::One),
        },
    );
    assert_eq!(g.p(PlayerId::One).armor, 7);
    assert_eq!(g.p(PlayerId::One).health, 30);
    assert!(g.p(PlayerId::One).secrets.is_empty());
    assert_eq!(g.state.minions_died_this_turn, 0);
    assert!(g
        .p(PlayerId::One)
        .graveyard
        .iter()
        .any(|c| c.card.0 == "TEST_SECRET_A"));
    let armor = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::ArmorGained { .. }))
        .unwrap();
    let revealed = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::SecretRevealed { .. }))
        .unwrap();
    let damage = t
        .events
        .iter()
        .position(|e| matches!(e, PlayerEvent::Damaged { .. }))
        .unwrap();
    assert!(armor < revealed && revealed < damage);
}
#[test]
fn secret_protects_against_weapon_attack_and_water_damage_to_armor_still_freezes() {
    for water in [true, false] {
        let mut g = setup();
        cast(&mut g, "TEST_SECRET_A");
        set_active(&mut g, PlayerId::Two);
        let attacker = if water {
            let id = spawn(&mut g, PlayerId::Two, "CS2_033");
            g.pm(PlayerId::Two).board[0].summoned_turn = 0;
            g.refresh_handles();
            Target::Minion(g.handle(PlayerId::Two, id))
        } else {
            let card = hand(&mut g, PlayerId::Two, "CS2_106");
            apply(
                &mut g,
                PlayerId::Two,
                Action::PlayCard {
                    card,
                    target: None,
                    position: None,
                    choice: None,
                },
            );
            Target::Hero(PlayerId::Two)
        };
        apply(
            &mut g,
            PlayerId::Two,
            Action::Attack {
                attacker,
                defender: Target::Hero(PlayerId::One),
            },
        );
        assert_eq!(g.p(PlayerId::One).armor, 5);
        assert_eq!(g.p(PlayerId::One).health, 30);
        assert_eq!(g.p(PlayerId::One).frozen, water);
    }
}
#[test]
fn secret_does_not_trigger_for_spell_damage_or_owner_turn_and_five_slots_are_separate_from_board() {
    let mut g = setup();
    cast(&mut g, "TEST_SECRET_A");
    g.damage(InternalTarget::Hero(PlayerId::One), 3, None, &mut vec![]);
    g.activate_attack_secrets(PlayerId::One, PlayerId::One, &mut vec![]);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
    assert_eq!(g.p(PlayerId::One).armor, 0);
    for id in [
        "TEST_SECRET_B",
        "TEST_SECRET_C",
        "TEST_SECRET_D",
        "TEST_SECRET_E",
    ] {
        g.pm(PlayerId::One).mana = 10;
        cast(&mut g, id);
    }
    let card = give(&mut g, "TEST_SECRET_F");
    let before = serde_json::to_string(&g.state).unwrap();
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
    assert_eq!(serde_json::to_string(&g.state).unwrap(), before);
    let mut g = setup();
    for _ in 0..7 {
        spawn(&mut g, PlayerId::One, "CS2_231");
    }
    cast(&mut g, "TEST_SECRET_A");
    assert_eq!(g.p(PlayerId::One).board.len(), 7);
    assert_eq!(g.p(PlayerId::One).secrets.len(), 1);
}

#[test]
fn real_ice_barrier_reconstructs_both_active_views_and_rejects_forged_secrets() {
    for content in [
        game_content::classic_ice_barrier().unwrap(),
        game_content::tgt_ice_barrier().unwrap(),
    ] {
        let content = Arc::new(content);
        let classes = [Class::Mage; 2];
        let decks = classes.map(|class| {
            let mut deck = vec![CardId::from("EX1_289"); 2];
            for choice in deck_rules(&content, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == choice.card_id).count()
                        < usize::from(choice.max_copies)
                {
                    deck.push(choice.card_id.clone());
                }
            }
            deck
        });
        let mut g = Game::new(
            content.clone(),
            GameConfig {
                seed: 8,
                classes,
                decks,
            },
        )
        .unwrap();
        begin(&mut g);
        set_active(&mut g, PlayerId::One);
        let card = hand(&mut g, PlayerId::One, "EX1_289");
        apply(
            &mut g,
            PlayerId::One,
            Action::PlayCard {
                card,
                target: None,
                position: None,
                choice: None,
            },
        );
        for viewer in PlayerId::ALL {
            set_active(&mut g, viewer);
            let view = g.observe(viewer);
            let hidden = || HiddenHypothesis {
                decks: g
                    .state
                    .players
                    .clone()
                    .map(|p| p.deck.into_iter().map(|c| c.card).collect()),
                opponent_hand: g
                    .p(viewer.other())
                    .hand
                    .iter()
                    .map(|c| c.card.clone())
                    .collect(),
                opponent_secrets: g
                    .p(viewer.other())
                    .secrets
                    .iter()
                    .map(|s| s.card.card.clone())
                    .collect(),
                simulation_seed: 19,
            };
            let mut simulated = Game::from_hypothesis(content.clone(), &view, hidden()).unwrap();
            assert_eq!(simulated.observe(viewer), view);
            assert_eq!(simulated.legal_actions(viewer), g.legal_actions(viewer));
            let mut bad = view.clone();
            if viewer == PlayerId::One {
                bad.players[0].secrets[0].card_id = None;
            } else {
                bad.players[0].secrets[0].card_id = Some("EX1_289".into());
            }
            assert!(Game::from_hypothesis(content.clone(), &bad, hidden()).is_err());
            let mut bad = view.clone();
            bad.players[0].secrets[0].play_order = 0;
            assert!(Game::from_hypothesis(content.clone(), &bad, hidden()).is_err());
            let mut bad = hidden();
            bad.decks[0].fill("EX1_289".into());
            assert!(Game::from_hypothesis(content.clone(), &view, bad).is_err());
            // Reconstructed secret keeps its original card entity and is usable.
            if viewer == PlayerId::Two {
                simulated.activate_attack_secrets(viewer, PlayerId::One, &mut vec![]);
                assert_eq!(simulated.p(PlayerId::One).armor, 8);
                assert!(simulated.p(PlayerId::One).secrets.is_empty());
            }
        }
    }
}
