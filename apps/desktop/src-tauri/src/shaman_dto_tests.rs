//! Native bridge DTO regression only: no GUI, disk storage or rules settlement.
use super::*;

fn v47_native_snapshot() -> Snapshot {
    let content = Arc::new(game_content::classic_classes_v47().unwrap());
    let config = GameConfig {
        seed: 4709,
        classes: [Class::Shaman, Class::Mage],
        decks: [
            player_deck_for(&content, Class::Shaman, None, None, 4709).unwrap(),
            player_deck_for(&content, Class::Mage, None, None, 4709).unwrap(),
        ],
    };
    Session::new("desktop-v47-public-dto".into(), content, config)
        .unwrap()
        .snapshot(PlayerId::One)
}

#[test]
fn v47_native_session_snapshot_keeps_zero_omission_and_public_enchantment_roundtrip() {
    let mut snapshot = v47_native_snapshot();
    let initial = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(
        initial["observation"]["release"]["release_id"],
        "classic-4944-classes-v47"
    );
    assert_eq!(
        initial["observation"]["release"]["ruleset_id"],
        "classic-slice-rules-v109"
    );
    for player in initial["observation"]["players"].as_array().unwrap() {
        assert!(player.get("overload_pending").is_none());
        assert!(player.get("overload_locked").is_none());
        assert!(player.get("hand").is_none());
        assert!(player.get("deck").is_none());
    }
    for field in ["seed", "rng_state", "rng"] {
        assert!(initial["observation"].get(field).is_none());
    }
    assert!(initial["observation"]["hand"][0]
        .get("cost_reduction")
        .is_none());
    let old_minion = serde_json::json!({
        "handle": 88, "card_id": "EX1_258", "name": "Unbound Elemental",
        "attack": 2, "health": 4, "max_health": 4, "taunt": false, "can_attack": false
    });
    let mut minion: game_model::MinionView = serde_json::from_value(old_minion).unwrap();
    let old_wire = serde_json::to_value(&minion).unwrap();
    for field in ["cost_reduction", "granted_windfury", "ancestral_spirits"] {
        assert!(old_wire.get(field).is_none());
    }
    minion.cost_reduction = 3;
    minion.granted_windfury = true;
    minion.ancestral_spirits = 2;
    for player in &mut snapshot.observation.players {
        player.overload_locked = 2;
        player.overload_pending = 3;
        player.board.push(minion.clone());
    }
    snapshot.observation.hand[0].cost_reduction = 3;
    snapshot.observation.players[0].weapon = Some(
        serde_json::from_value::<game_model::WeaponView>(serde_json::json!({
            "card_id": "EX1_567", "attack": 2, "durability": 7, "play_order": 47
        }))
        .unwrap(),
    );
    let wire = serde_json::to_value(&snapshot).unwrap();
    for player in wire["observation"]["players"].as_array().unwrap() {
        assert_eq!(player["overload_locked"], 2);
        assert_eq!(player["overload_pending"], 3);
        assert_eq!(player["board"][0]["cost_reduction"], 3);
        assert_eq!(player["board"][0]["granted_windfury"], true);
        assert_eq!(player["board"][0]["ancestral_spirits"], 2);
        assert!(player.get("hand").is_none());
        assert!(player.get("deck").is_none());
    }
    assert_eq!(wire["observation"]["hand"][0]["cost_reduction"], 3);
    assert_eq!(
        wire["observation"]["players"][0]["weapon"]["play_order"],
        47
    );
    assert_eq!(serde_json::from_value::<Snapshot>(wire).unwrap(), snapshot);
}

#[test]
fn v47_native_public_dto_rejects_invalid_new_u8_and_boolean_fields() {
    let snapshot = serde_json::to_value(v47_native_snapshot()).unwrap();
    for key in ["overload_locked", "overload_pending"] {
        for invalid in [
            serde_json::json!(-1),
            serde_json::json!(256),
            serde_json::json!(0.5),
            serde_json::json!("1"),
            serde_json::Value::Null,
        ] {
            let mut player = snapshot["observation"]["players"][0].clone();
            player[key] = invalid;
            assert!(serde_json::from_value::<game_model::PlayerView>(player).is_err());
        }
    }
    for invalid in [
        serde_json::json!(-1),
        serde_json::json!(256),
        serde_json::json!(true),
        serde_json::Value::Null,
    ] {
        let mut card = snapshot["observation"]["hand"][0].clone();
        card["cost_reduction"] = invalid;
        assert!(serde_json::from_value::<game_model::CardView>(card).is_err());
    }
    let base = serde_json::json!({
        "handle": 88, "card_id": "EX1_258", "name": "Unbound Elemental",
        "attack": 2, "health": 4, "max_health": 4, "taunt": false, "can_attack": false
    });
    for key in ["cost_reduction", "ancestral_spirits"] {
        for invalid in [
            serde_json::json!(-1),
            serde_json::json!(256),
            serde_json::json!(0.5),
            serde_json::json!("1"),
            serde_json::Value::Null,
        ] {
            let mut minion = base.clone();
            minion[key] = invalid;
            assert!(serde_json::from_value::<game_model::MinionView>(minion).is_err());
        }
    }
    for invalid in [
        serde_json::json!(0),
        serde_json::json!(1),
        serde_json::json!("true"),
        serde_json::Value::Null,
    ] {
        let mut minion = base.clone();
        minion["granted_windfury"] = invalid;
        assert!(serde_json::from_value::<game_model::MinionView>(minion).is_err());
    }
}
