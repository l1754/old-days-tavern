//! Generates a new synthetic native-GUI save; never opens a GUI or a real save.
//! Run only after the coordinator authorizes Cargo. No private state injection.
use game_engine::{FullReplay, Game, GameConfig, ReplayStep};
use game_model::*;
use game_storage::{load, save, FileKind};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

fn fixture_deck(content: &ContentCatalog, smite: bool) -> Vec<CardId> {
    let mut deck = if smite {
        vec![CardId::from("CS1_130"); 2]
    } else {
        vec![]
    };
    for card in content.cards().values().filter(|c| {
        c.collectible
            && c.class == Class::Neutral
            && c.kind == CardKind::Minion
            && c.rarity != Some(Rarity::Legendary)
    }) {
        for _ in 0..2 {
            if deck.len() < 30 {
                deck.push(card.id.clone());
            }
        }
    }
    assert_eq!(deck.len(), 30);
    deck
}

fn apply_recorded(
    game: &mut Game,
    replay: &mut FullReplay,
    actor: PlayerId,
    action: Action,
) -> [Transition; 2] {
    assert!(game.legal_actions(actor).iter().any(|l| l.action == action));
    let request = ActionRequest {
        expected_revision: game.revision(),
        action,
    };
    let result = game.apply_for_both(actor, request.clone()).unwrap();
    replay.steps.push(ReplayStep {
        actor,
        request,
        digest: game.full_information_digest(),
    });
    result
}
fn source_step(
    game: &mut Game,
    replay: &mut FullReplay,
    source: &mut Vec<Value>,
    actor: PlayerId,
    action: Action,
) {
    let result = apply_recorded(game, replay, actor, action);
    source.push(
        json!({"step": replay.steps.last().unwrap(), "both_events": result.map(|t| t.events)}),
    );
}
fn both_views(game: &Game) -> [PlayerObservation; 2] {
    PlayerId::ALL.map(|p| game.observe(p))
}
fn smite_enemy_hero(view: &PlayerObservation) -> Option<Action> {
    let card = view.hand.iter().find(|c| c.card_id.0 == "CS1_130")?;
    view.legal_actions.iter().find(|l| matches!(&l.action, Action::PlayCard { card: handle, target: Some(Target::Hero(PlayerId::Two)), .. } if *handle == card.handle)).map(|l| l.action.clone())
}
fn initial_ready(game: &Game) {
    let view = game.observe(PlayerId::One);
    assert_eq!(view.phase, Phase::Playing);
    assert_eq!(view.active_player, PlayerId::One);
    assert_eq!(view.players[0].class, Class::Priest);
    assert_eq!(view.players[1].class, Class::Mage);
    assert!(view.players[0].mana >= 3);
    assert_eq!(view.players[0].health, 29);
    assert!(!view.players[0].power_used);
    assert_eq!(
        view.players[0].hero_power_card_id,
        Some(CardId::from("CS1h_001"))
    );
    assert!(view
        .players
        .iter()
        .all(|p| p.board.is_empty() && p.secrets.is_empty() && p.spell_damage == 0));
    assert!(smite_enemy_hero(&view).is_some());
    assert!(view.legal_actions.iter().any(|l| l.action
        == Action::UseHeroPower {
            target: Some(Target::Hero(PlayerId::One))
        }));
}

fn basic_ready() -> (Arc<ContentCatalog>, Game, FullReplay, Vec<Value>) {
    let content = Arc::new(game_content::classic_classes_v45().unwrap());
    assert_eq!(content.identity().release_id, "classic-4944-classes-v45");
    assert_eq!(content.identity().ruleset_id, "classic-slice-rules-v107");
    let decks = [fixture_deck(&content, true), fixture_deck(&content, false)];
    for seed in 0..128 {
        let config = GameConfig {
            seed,
            classes: [Class::Priest, Class::Mage],
            decks: decks.clone(),
        };
        let mut game = Game::new(content.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&game, config).unwrap();
        let mut source = vec![];
        for actor in PlayerId::ALL {
            source_step(
                &mut game,
                &mut replay,
                &mut source,
                actor,
                Action::Mulligan { cards: vec![] },
            );
        }
        for _ in 0..10 {
            if game
                .observe(PlayerId::One)
                .players
                .iter()
                .all(|p| p.max_mana >= 3)
            {
                break;
            }
            let actor = game.active_player();
            source_step(&mut game, &mut replay, &mut source, actor, Action::EndTurn);
        }
        if game.active_player() == PlayerId::One {
            source_step(
                &mut game,
                &mut replay,
                &mut source,
                PlayerId::One,
                Action::EndTurn,
            );
        }
        assert_eq!(game.active_player(), PlayerId::Two);
        // The only wound comes from a legal Mage hero power; no fatigue or damage setup hacks.
        source_step(
            &mut game,
            &mut replay,
            &mut source,
            PlayerId::Two,
            Action::UseHeroPower {
                target: Some(Target::Hero(PlayerId::One)),
            },
        );
        source_step(
            &mut game,
            &mut replay,
            &mut source,
            PlayerId::Two,
            Action::EndTurn,
        );
        if smite_enemy_hero(&game.observe(PlayerId::One)).is_some() {
            initial_ready(&game);
            assert_eq!(replay.semantics_version, "engine-slice-v107");
            assert_eq!(
                replay
                    .replay(content.clone())
                    .unwrap()
                    .full_information_digest(),
                game.full_information_digest()
            );
            return (content, game, replay, source);
        }
    }
    panic!("BASIC_READY synthetic seed search exhausted; no fixture generated");
}

#[test]
fn generate_priest_basic_ready_native_fixture() {
    let (content, original, replay, source_actions) = basic_ready();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tools/priest-next/storage/native")
        .join(format!(
            "run-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("BASIC_READY.save.json");
    save(&path, &replay, FileKind::Save, content.clone()).unwrap();
    let bytes = fs::read(&path).unwrap();
    let restored_replay = load(&path, FileKind::Save, content.clone()).unwrap();
    assert_eq!(restored_replay, replay);
    let mut game = restored_replay.replay(content.clone()).unwrap();
    initial_ready(&game);
    assert_eq!(
        game.full_information_digest(),
        original.full_information_digest()
    );
    assert_eq!(both_views(&game), both_views(&original));
    for p in PlayerId::ALL {
        assert_eq!(game.legal_actions(p), original.legal_actions(p));
    }
    let initial = both_views(&game);
    let mut continuation = restored_replay.clone();
    let mut baseline = original.clone();
    let mut reference_replay = replay.clone();
    let mut steps = vec![];
    for index in 0..3 {
        let (action, selector) = match index {
            0 => (
                smite_enemy_hero(&game.observe(PlayerId::One)).unwrap(),
                json!({"kind": "PlayCard", "card_id": "CS1_130", "occurrence": 1, "target": {"kind": "Hero", "player": PlayerId::Two}}),
            ),
            1 => (
                Action::UseHeroPower {
                    target: Some(Target::Hero(PlayerId::One)),
                },
                json!({"kind": "UseHeroPower", "card_id": "CS1h_001", "occurrence": 1, "target": {"kind": "Hero", "player": PlayerId::One}}),
            ),
            _ => (Action::EndTurn, json!({"kind": "EndTurn"})),
        };
        let before = both_views(&game);
        let result = apply_recorded(&mut game, &mut continuation, PlayerId::One, action.clone());
        let reference = apply_recorded(
            &mut baseline,
            &mut reference_replay,
            PlayerId::One,
            action.clone(),
        );
        assert_eq!(result, reference);
        assert_eq!(both_views(&game), both_views(&baseline));
        assert_eq!(
            game.full_information_digest(),
            baseline.full_information_digest()
        );
        for p in PlayerId::ALL {
            assert_eq!(game.legal_actions(p), baseline.legal_actions(p));
        }
        let after = both_views(&game);
        match index {
            0 => {
                assert_eq!(after[0].players[1].health, before[0].players[1].health - 2);
                assert_eq!(after[0].players[0].health, 29);
                assert!(result[0].events.iter().any(|e| matches!(
                    e,
                    PlayerEvent::Damaged {
                        target: Target::Hero(PlayerId::Two),
                        amount: 2,
                        ..
                    }
                )));
            }
            1 => {
                assert_eq!(after[0].players[0].health, 30);
                assert!(after[0].players[0].power_used);
                assert!(result[0].events.iter().any(|e| matches!(
                    e,
                    PlayerEvent::Healed {
                        target: Target::Hero(PlayerId::One),
                        amount: 1,
                        ..
                    }
                )));
            }
            _ => {
                assert_eq!(game.active_player(), PlayerId::Two);
                assert_eq!(game.phase(), Phase::Playing);
                assert!(!game.legal_actions(PlayerId::Two).is_empty());
            }
        }
        steps.push(json!({"number": index + 1, "actor": PlayerId::One, "selector": selector, "offline_authoritative_action": action, "before_both_observations": before, "after_both_observations": after, "both_events": result.map(|t| t.events), "after_digest": game.full_information_digest()}));
    }
    // Demonstrate a legal computer-seat continuation, not an unexecuted AI-policy claim.
    let mage_action = Action::UseHeroPower {
        target: Some(Target::Hero(PlayerId::One)),
    };
    let mage_result = apply_recorded(
        &mut game,
        &mut continuation,
        PlayerId::Two,
        mage_action.clone(),
    );
    let mage_after = both_views(&game);
    assert_eq!(mage_after[0].players[0].health, 29);
    assert_eq!(
        continuation
            .replay(content.clone())
            .unwrap()
            .full_information_digest(),
        game.full_information_digest()
    );
    let manifest = json!({
        "schema": "priest-native-basic-ready-v1", "scope": "synthetic-offline-only", "fixture": "BASIC_READY",
        "save": {"path": path, "kind": FileKind::Save, "bytes": bytes.len(), "sha256": format!("{:x}", Sha256::digest(&bytes))},
        "identity": content.identity(), "semantics_version": replay.semantics_version, "initial_digest": original.full_information_digest(),
        "offline_provenance": {"seed": replay.config.seed, "config": replay.config, "initial_replay_digest": replay.initial_digest, "source_actions": source_actions},
        "initial_both_observations": initial, "recommended_actions": steps,
        "selector_contract": {"occurrence_base": 1, "hand_order": "current bound-viewer observation.hand order", "targets": "public Hero/player selectors", "resolve_handles_again_after_load": true, "delete_rule_fields_for_comparison": false},
        "transport_after_load": {"status": "expectations-not-observed-by-storage-test", "game_id": "fresh runtime session identity; must differ from prior loaded session", "timer": {"limit_ms": 75000, "remaining_ms": "wall-clock dependent; inspect actual session snapshot", "paused": false}, "computer_pending_initial": false, "computer_pending_after_end_turn": true, "comparison": "keep all rule observation fields exact; compare fresh game_id and wall-clock timer separately"},
        "computer_seat_legal_witness": {"not_ai_policy_execution": true, "actor": PlayerId::Two, "action": mage_action, "both_events": mage_result.map(|t| t.events), "after_both_observations": mage_after, "after_digest": game.full_information_digest()},
        "native_acceptance_pending": ["load saved file in real native development GUI under fresh session", "perform recommended Smite -> heal -> EndTurn", "verify actual AI ticket/pending and normal AI advancement; storage test does not run AI or GUI"]
    });
    fs::write(
        root.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    eprintln!("BASIC_READY native fixture: {}", root.display());
}
