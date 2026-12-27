use super::tests::{apply, begin, hand, minion, set_active};
use super::*;

fn game(seed: u64) -> Game {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let deck = game_content::fixed_deck_for("classic-4944-classes-v18", Class::Mage).unwrap();
    let mut g = Game::new(
        content,
        GameConfig {
            seed,
            classes: [Class::Mage; 2],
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
fn target(g: &Game, actor: PlayerId, id: EntityId) -> Option<Target> {
    Some(Target::Minion(g.handle(actor, id)))
}
fn play_on(g: &mut Game, actor: PlayerId, card: &str, id: EntityId) {
    let choice = target(g, actor, id);
    play(g, actor, card, choice);
}

#[test]
fn ysera_end_turn_generates_only_the_five_archived_dreams() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..128 {
        let mut g = game(seed);
        body(&mut g, PlayerId::One, "EX1_572");
        apply(&mut g, PlayerId::One, Action::EndTurn);
        let dream = g.p(PlayerId::One).hand.last().unwrap().card.0.clone();
        assert!(
            ["DREAM_01", "DREAM_02", "DREAM_03", "DREAM_04", "DREAM_05"].contains(&dream.as_str())
        );
        seen.insert(dream);
    }
    assert_eq!(seen.len(), 5);
}

#[test]
fn ysera_full_hand_creates_nothing_and_consumes_no_rng() {
    let mut g = game(83);
    body(&mut g, PlayerId::One, "EX1_572");
    while g.p(PlayerId::One).hand.len() < 10 {
        stock(&mut g, PlayerId::One, "CS2_182");
        hand(&mut g, PlayerId::One, "CS2_182");
    }
    let calls = g.state.rng.calls;
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).hand.len(), 10);
    assert_eq!(g.state.rng.calls, calls);
}

#[test]
fn two_yseras_each_generate_one_dream() {
    let mut g = game(84);
    body(&mut g, PlayerId::One, "EX1_572");
    body(&mut g, PlayerId::One, "EX1_572");
    let before = g.p(PlayerId::One).hand.len();
    apply(&mut g, PlayerId::One, Action::EndTurn);
    assert_eq!(g.p(PlayerId::One).hand.len(), before + 2);
}

#[test]
fn awakening_batches_spell_damage_and_exempts_both_yseras() {
    let mut g = game(85);
    body(&mut g, PlayerId::One, "EX1_572");
    body(&mut g, PlayerId::Two, "EX1_572");
    body(&mut g, PlayerId::One, "CS2_182");
    body(&mut g, PlayerId::One, "CS2_142"); // Kobold Geomancer: +1 spell damage.
    body(&mut g, PlayerId::Two, "CS2_182");
    play(&mut g, PlayerId::One, "DREAM_02", None);
    assert_eq!(
        (g.p(PlayerId::One).health, g.p(PlayerId::Two).health),
        (24, 24)
    );
    assert_eq!(
        g.p(PlayerId::One)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "EX1_572")
            .count(),
        1
    );
    assert_eq!(
        g.p(PlayerId::Two)
            .board
            .iter()
            .filter(|m| m.card.card.0 == "EX1_572")
            .count(),
        1
    );
    assert!(g
        .p(PlayerId::One)
        .board
        .iter()
        .all(|m| m.card.card.0 == "EX1_572"));
    assert!(g
        .p(PlayerId::Two)
        .board
        .iter()
        .all(|m| m.card.card.0 == "EX1_572"));
}

#[test]
fn dream_returns_friendly_minion_to_its_controller_hand() {
    let mut g = game(86);
    let id = body(&mut g, PlayerId::One, "CS2_182");
    let choice = target(&g, PlayerId::One, id);
    play(&mut g, PlayerId::One, "DREAM_04", choice);
    assert!(g.locate(id).is_none());
    assert!(g.p(PlayerId::One).hand.iter().any(|c| c.id == id));
}

#[test]
fn dream_returns_enemy_minion_to_enemy_hand() {
    let mut g = game(87);
    let id = body(&mut g, PlayerId::Two, "CS2_182");
    let choice = target(&g, PlayerId::One, id);
    play(&mut g, PlayerId::One, "DREAM_04", choice);
    assert!(g.p(PlayerId::Two).hand.iter().any(|c| c.id == id));
    assert!(!g.p(PlayerId::One).hand.iter().any(|c| c.id == id));
}

#[test]
fn dream_returns_stolen_minion_to_original_owner() {
    let mut g = game(88);
    let id = body(&mut g, PlayerId::Two, "CS2_182");
    let mut stolen = g.pm(PlayerId::Two).board.remove(0);
    stolen.original_owner = Some(PlayerId::Two);
    g.pm(PlayerId::One).board.push(stolen);
    g.refresh_handles();
    let choice = target(&g, PlayerId::One, id);
    play(&mut g, PlayerId::One, "DREAM_04", choice);
    assert!(g.p(PlayerId::Two).hand.iter().any(|c| c.id == id));
}

#[test]
fn nightmare_grants_five_five_until_casters_next_turn_even_on_enemy() {
    let mut g = game(89);
    let id = body(&mut g, PlayerId::Two, "CS2_182");
    let choice = target(&g, PlayerId::One, id);
    play(&mut g, PlayerId::One, "DREAM_05", choice);
    assert_eq!(
        (
            g.minion_attack(&g.p(PlayerId::Two).board[0]),
            g.minion_max_health(&g.p(PlayerId::Two).board[0])
        ),
        (9, 10)
    );
    g.start_turn(PlayerId::Two, &mut vec![]);
    assert!(g.locate(id).is_some());
    g.start_turn(PlayerId::One, &mut vec![]);
    assert!(g.locate(id).is_none());
}

#[test]
fn nightmare_expiry_is_per_caster_across_both_sides() {
    let mut g = game(98);
    let a = body(&mut g, PlayerId::One, "CS2_182");
    let b = body(&mut g, PlayerId::Two, "CS2_182");
    play_on(&mut g, PlayerId::One, "DREAM_05", b);
    set_active(&mut g, PlayerId::Two);
    play_on(&mut g, PlayerId::Two, "DREAM_05", a);
    g.start_turn(PlayerId::One, &mut vec![]);
    assert!(g.locate(a).is_some());
    assert!(g.locate(b).is_none());
    g.start_turn(PlayerId::Two, &mut vec![]);
    assert!(g.locate(a).is_none());
}

#[test]
fn nightmare_is_removed_by_silence_before_expiry() {
    let mut g = game(90);
    let id = body(&mut g, PlayerId::One, "CS2_182");
    play_on(&mut g, PlayerId::One, "DREAM_05", id);
    play_on(&mut g, PlayerId::One, "CS2_203", id);
    assert!(g.p(PlayerId::One).board[0].nightmare_casters.is_empty());
    g.start_turn(PlayerId::One, &mut vec![]);
    assert!(g.locate(id).is_some());
}

#[test]
fn nightmare_does_not_follow_polymorphed_entity() {
    let mut g = game(91);
    let id = body(&mut g, PlayerId::Two, "CS2_182");
    play_on(&mut g, PlayerId::One, "DREAM_05", id);
    play_on(&mut g, PlayerId::One, "CS2_022", id);
    assert_eq!(g.p(PlayerId::Two).board[0].card.card.0, "CS2_tk1");
    g.start_turn(PlayerId::One, &mut vec![]);
    assert_eq!(g.p(PlayerId::Two).board[0].card.card.0, "CS2_tk1");
}

#[test]
fn faceless_copy_of_nightmare_has_independent_expiry() {
    let mut g = game(92);
    let id = body(&mut g, PlayerId::Two, "CS2_182");
    play_on(&mut g, PlayerId::One, "DREAM_05", id);
    play_on(&mut g, PlayerId::One, "EX1_564", id);
    assert_eq!(
        g.p(PlayerId::One).board[0].nightmare_casters,
        [PlayerId::One]
    );
    g.start_turn(PlayerId::One, &mut vec![]);
    assert!(g.p(PlayerId::One).board.is_empty());
    assert!(g.p(PlayerId::Two).board.is_empty());
}

#[test]
fn etc_gives_both_players_independent_chords() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..96 {
        let mut g = game(seed);
        let calls = g.state.rng.calls;
        play(&mut g, PlayerId::One, "PRO_001", None);
        for p in PlayerId::ALL {
            let chord = &g.p(p).hand.last().unwrap().card.0;
            assert!(["PRO_001a", "PRO_001b", "PRO_001c"].contains(&chord.as_str()));
            seen.insert(chord.clone());
        }
        assert_eq!(g.state.rng.calls, calls + 2);
    }
    assert_eq!(seen.len(), 3);
}

#[test]
fn etc_full_opponent_hand_skips_only_opponent_rng() {
    let mut g = game(93);
    while g.p(PlayerId::Two).hand.len() < 10 {
        stock(&mut g, PlayerId::Two, "CS2_182");
        hand(&mut g, PlayerId::Two, "CS2_182");
    }
    let own = g.p(PlayerId::One).hand.len();
    let calls = g.state.rng.calls;
    play(&mut g, PlayerId::One, "PRO_001", None);
    assert_eq!(g.p(PlayerId::Two).hand.len(), 10);
    assert_eq!(g.p(PlayerId::One).hand.len(), own + 1);
    assert_eq!(g.state.rng.calls, calls + 1);
}

#[test]
fn murloc_chord_rolls_three_to_five_and_respects_board_capacity() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..64 {
        let mut g = game(seed);
        play(&mut g, PlayerId::One, "PRO_001a", None);
        seen.insert(g.p(PlayerId::One).board.len());
        assert!(g
            .p(PlayerId::One)
            .board
            .iter()
            .all(|m| m.card.card.0 == "PRO_001at"));
    }
    assert_eq!(seen, [3, 4, 5].into());
    let mut g = game(94);
    for _ in 0..6 {
        body(&mut g, PlayerId::One, "CS2_182");
    }
    play(&mut g, PlayerId::One, "PRO_001a", None);
    assert_eq!(g.p(PlayerId::One).board.len(), 7);
    let mut g = game(95);
    for _ in 0..7 {
        body(&mut g, PlayerId::One, "CS2_182");
    }
    let calls = g.state.rng.calls;
    play(&mut g, PlayerId::One, "PRO_001a", None);
    assert_eq!(g.state.rng.calls, calls);
}

#[test]
fn damage_chord_hits_chosen_character_and_draws_one() {
    let mut g = game(96);
    stock(&mut g, PlayerId::One, "CS2_182");
    let deck = g.p(PlayerId::One).deck.len();
    let hand = g.p(PlayerId::One).hand.len();
    play(
        &mut g,
        PlayerId::One,
        "PRO_001b",
        Some(Target::Hero(PlayerId::Two)),
    );
    assert_eq!(g.p(PlayerId::Two).health, 26);
    assert_eq!(g.p(PlayerId::One).deck.len(), deck - 1);
    assert_eq!(g.p(PlayerId::One).hand.len(), hand + 1);
}

#[test]
fn horde_chord_uses_six_champions_and_full_board_skips_rng() {
    let pool = [
        "CS2_121", "EX1_021", "EX1_023", "EX1_110", "EX1_390", "CS2_179",
    ];
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..128 {
        let mut g = game(seed);
        play(&mut g, PlayerId::One, "PRO_001c", None);
        assert_eq!(g.p(PlayerId::One).board.len(), 1);
        let id = g.p(PlayerId::One).board[0].card.card.0.clone();
        assert!(pool.contains(&id.as_str()));
        seen.insert(id);
    }
    assert_eq!(seen.len(), 6);
    let mut g = game(97);
    for _ in 0..7 {
        body(&mut g, PlayerId::One, "CS2_182");
    }
    let calls = g.state.rng.calls;
    play(&mut g, PlayerId::One, "PRO_001c", None);
    assert_eq!(g.state.rng.calls, calls);
}

#[test]
fn v82_rejects_new_cards_while_v83_replay_roundtrips() {
    let content = game_content::classic_classes_v25().unwrap();
    let mut old = content.manifest().clone();
    old.ruleset_id = "classic-slice-rules-v82".into();
    let old = Arc::new(
        ContentCatalog::checked_parts(old, content.cards().clone(), "test".into()).unwrap(),
    );
    let deck = game_content::fixed_deck_for("classic-4944-classes-v18", Class::Mage).unwrap();
    assert!(matches!(
        Game::new(
            old,
            GameConfig {
                seed: 83,
                classes: [Class::Mage; 2],
                decks: [deck.clone(), deck.clone()]
            }
        ),
        Err(RuleError::UnsupportedRules)
    ));
    let config = GameConfig {
        seed: 83,
        classes: [Class::Mage; 2],
        decks: [deck.clone(), deck],
    };
    let mut g = Game::new(Arc::new(content), config.clone()).unwrap();
    let mut replay = FullReplay::new(&g, config).unwrap();
    replay
        .apply_and_record(&mut g, PlayerId::One, Action::Mulligan { cards: vec![] })
        .unwrap();
    replay
        .apply_and_record(&mut g, PlayerId::Two, Action::Mulligan { cards: vec![] })
        .unwrap();
    let actor = g.active_player();
    replay
        .apply_and_record(&mut g, actor, Action::EndTurn)
        .unwrap();
    assert_eq!(replay.replay(g.content.clone()).unwrap().state, g.state);
}

fn public_roundtrip(g: &Game, viewer: PlayerId) {
    let view = g.observe(viewer);
    let guess = HiddenHypothesis {
        decks: std::array::from_fn(|i| {
            g.state.players[i]
                .deck
                .iter()
                .map(|c| c.card.clone())
                .collect()
        }),
        opponent_hand: g
            .p(viewer.other())
            .hand
            .iter()
            .map(|c| c.card.clone())
            .collect(),
        opponent_secrets: vec![],
        simulation_seed: 81,
    };
    assert_eq!(
        Game::from_hypothesis(g.content.clone(), &view, guess)
            .unwrap()
            .observe(viewer),
        view
    );
}

#[test]
fn public_v83_baseline_reconstructs_exactly() {
    let mut g = game(100);
    public_roundtrip(&g, PlayerId::One);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    public_roundtrip(&g, PlayerId::Two);
}

#[test]
fn dream_generated_hand_reconstructs_without_revealing_to_opponent() {
    let mut g = game(98);
    body(&mut g, PlayerId::One, "EX1_572");
    public_roundtrip(&g, PlayerId::One);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    let generated = g.p(PlayerId::One).hand.last().unwrap().card.0.clone();
    assert!(generated.starts_with("DREAM_"));
    assert!(!serde_json::to_string(&g.observe(PlayerId::Two))
        .unwrap()
        .contains(&generated));
    public_roundtrip(&g, PlayerId::Two);
    apply(&mut g, PlayerId::Two, Action::EndTurn);
    public_roundtrip(&g, PlayerId::One);
}

#[test]
fn public_nightmare_enchantment_reconstructs_exactly() {
    let mut g = game(99);
    let target = body(&mut g, PlayerId::Two, "CS2_182");
    public_roundtrip(&g, PlayerId::One);
    play_on(&mut g, PlayerId::One, "DREAM_05", target);
    assert_eq!(
        g.p(PlayerId::Two).board[0].nightmare_casters,
        vec![PlayerId::One]
    );
    public_roundtrip(&g, PlayerId::One);
    apply(&mut g, PlayerId::One, Action::EndTurn);
    public_roundtrip(&g, PlayerId::Two);
}
