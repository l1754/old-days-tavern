use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn setup(classic: bool) -> Game {
    let content = Arc::new(
        if classic {
            game_content::classic_battlecry()
        } else {
            game_content::tgt_battlecry()
        }
        .unwrap(),
    );
    let classes = [Class::Mage, Class::Mage];
    let mut decks =
        classes.map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
    if !classic {
        for deck in &mut decks {
            for id in deck {
                if id.0 == "AT_087" {
                    *id = "CS2_142".into();
                }
            }
        }
    }
    let mut g = Game::new(
        content,
        GameConfig {
            seed: 593,
            classes,
            decks,
        },
    )
    .unwrap();
    begin(&mut g);
    set_active(&mut g, PlayerId::One);
    g
}

#[test]
fn nightblade_automatically_hits_the_opposing_hero_for_both_seats_ignores_spell_damage_and_respects_armor(
) {
    for classic in [false, true] {
        for actor in PlayerId::ALL {
            let mut g = setup(classic);
            set_active(&mut g, actor);
            minion(&mut g, actor, "CS2_142");
            g.pm(actor.other()).health = 10;
            g.pm(actor.other()).armor = 2;
            let card = hand(&mut g, actor, "EX1_593");
            let illegal = Action::PlayCard {
                card,
                target: Some(Target::Hero(actor.other())),
                position: Some(0),
                choice: None,
            };
            let before = g.full_information_digest();
            let rng = g.state.rng.clone();
            assert!(g
                .apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: illegal
                    }
                )
                .is_err());
            assert_eq!(g.full_information_digest(), before);
            assert_eq!(g.state.rng, rng);
            let result = apply(
                &mut g,
                actor,
                Action::PlayCard {
                    card,
                    target: None,
                    position: Some(0),
                    choice: None,
                },
            );
            assert_eq!(
                (g.p(actor.other()).health, g.p(actor.other()).armor),
                (9, 0)
            );
            assert_eq!(g.p(actor).health, 30);
            assert!(result.events.iter().any(|e|matches!(e,PlayerEvent::Damaged{target:Target::Hero(p),amount:3, ..} if *p==actor.other())));
            assert_eq!(
                (
                    g.observe(actor).players[actor.index()].board[0].attack,
                    g.observe(actor).players[actor.index()].board[0].health
                ),
                (4, 4)
            );
        }
    }
}

#[test]
fn nightblade_battlecry_can_finish_the_match_at_the_normal_checkpoint() {
    let mut g = setup(false);
    let p = PlayerId::One;
    g.pm(p.other()).health = 3;
    let card = hand(&mut g, p, "EX1_593");
    let result = apply(
        &mut g,
        p,
        Action::PlayCard {
            card,
            target: None,
            position: Some(0),
            choice: None,
        },
    );
    assert_eq!(g.outcome(), Some(Outcome::Winner(p)));
    assert!(matches!(
        result.events.last(),
        Some(PlayerEvent::Finished { .. })
    ));
}

#[test]
fn frost_elemental_can_freeze_magic_protected_minions_but_cannot_target_stealth_or_itself() {
    let mut g = setup(false);
    let p = PlayerId::One;
    let protected = minion(&mut g, p.other(), "GVG_091");
    let hidden = minion(&mut g, p.other(), "AT_095");
    let card = hand(&mut g, p, "EX1_283");
    let target = Target::Minion(g.handle(p, protected));
    for bad in [
        None,
        Some(Target::Minion(g.handle(p, hidden))),
        Some(Target::Minion(card)),
    ] {
        let before = g.full_information_digest();
        let rng = g.state.rng.clone();
        assert!(g
            .apply(
                p,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::PlayCard {
                        card,
                        target: bad,
                        position: Some(0),
                        choice: None,
                    }
                }
            )
            .is_err());
        assert_eq!(g.full_information_digest(), before);
        assert_eq!(g.state.rng, rng);
    }
    let result = apply(
        &mut g,
        p,
        Action::PlayCard {
            card,
            target: Some(target),
            position: Some(0),
            choice: None,
        },
    );
    let m = &g.observe(p).players[1].board[0];
    assert!(m.frozen && m.elusive && m.taunt);
    assert_eq!(m.health, 5);
    assert!(result
        .events
        .iter()
        .any(|e| matches!(e,PlayerEvent::Frozen{target:t, ..} if *t==target)));
    assert!(!result
        .events
        .iter()
        .any(|e| matches!(e, PlayerEvent::Damaged { .. })));
    let view = g.observe(p);
    let hidden = HiddenHypothesis {
        opponent_secrets: Vec::new(),
        decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
        opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],

        simulation_seed: 7,
    };
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &view, hidden)
            .unwrap()
            .observe(p),
        view
    );
}

#[test]
fn fixed_opposing_hero_selector_requires_its_declared_semantics() {
    let g = setup(true);
    for rules in [
        RULESET,
        BATCH_RULESET,
        SHIELD_RULESET,
        FREEZE_RULESET,
        SILENCE_RULESET,
        WINDFURY_RULESET,
        STEALTH_RULESET,
        SPELL_DAMAGE_RULESET,
        RANDOM_DESTROY_RULESET,
        NAXX_RULESET,
        GVG_RULESET,
        BRM_RULESET,
        TGT_RULESET,
        TGT_EXPANDED_RULESET,
        "classic-slice-rules-v999",
    ] {
        let mut manifest = g.content.manifest().clone();
        manifest.ruleset_id = rules.into();
        let mut cards = g.content.cards().clone();
        if rules == "classic-slice-rules-v999" {
            // Keep the future profile structurally valid so rejection still exercises the engine.
            let current = game_content::classic_classes_v48().unwrap();
            let token = current.card(&"CS2_013t".into()).unwrap();
            manifest.card_ids.push(token.id.clone());
            cards.insert(token.id.clone(), token.clone());
        }
        let c = ContentCatalog::checked_parts(manifest, cards, "test".into()).unwrap();
        assert_eq!(semantics_for(&c), None);
    }
}
