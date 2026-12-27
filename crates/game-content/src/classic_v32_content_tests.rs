use super::*;
use sha2::{Digest, Sha256};

#[test]
fn v32_retains_all_289_definitions_and_freezes_v31_bytes() {
    let previous = classic_classes_v31().unwrap();
    let latest = classic_classes_v32().unwrap();
    assert_eq!(previous.cards(), latest.cards());
    assert_eq!(latest.cards().len(), 289);
    assert_eq!(latest.identity().ruleset_id, "classic-slice-rules-v95");
    assert_ne!(
        previous.identity().content_digest,
        latest.identity().content_digest
    );
    for (input, expected) in [
        (
            include_bytes!("../../../content/cards/classic-4944-classes-v31.json").as_slice(),
            "d8d3a720da2cc683ca18dc5e50d4a564bd09ef815805f647053fba884f71d0fc",
        ),
        (
            include_bytes!("../../../content/releases/classic-4944-classes-v31.json").as_slice(),
            "d8e617452a8be034cbb42a01ca8610b6376ff6100eee76c6e3a78e7a5cc8abd0",
        ),
    ] {
        assert_eq!(format!("{:x}", Sha256::digest(input)), expected);
    }
    assert_eq!(
        available_catalogs()
            .unwrap()
            .iter()
            .filter(|c| c.identity().release_id == "classic-4944-classes-v31")
            .count(),
        1
    );
    assert!(available_catalogs()
        .unwrap()
        .iter()
        .any(|c| c.identity() == latest.identity()));
    for class in Class::ALL {
        assert_eq!(
            fixed_deck_for("classic-4944-classes-v31", class).unwrap(),
            fixed_deck_for("classic-4944-classes-v32", class).unwrap()
        );
    }
}

#[test]
fn v32_rejects_modified_or_unknown_choice_shapes() {
    let release = include_str!("../../../content/releases/classic-4944-classes-v32.json");
    let cards = include_str!("../../../content/cards/classic-4944-classes-v32.json");
    let mut data: serde_json::Value = serde_json::from_str(cards).unwrap();
    let claw = data
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["id"] == "EX1_165")
        .unwrap();
    claw["choices"][0]["id"] = "forged".into();
    assert!(load_json(release, &data.to_string()).is_err());
    let old = release.replace("classic-slice-rules-v95", "classic-slice-rules-v93");
    assert!(load_json(&old, cards).is_err());
}
