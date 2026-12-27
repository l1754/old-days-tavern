//! Compile the actual backend pure logic without linking the Windows GUI SDK.
#[path = "../../../apps/desktop/src-tauri/src/deck_logic.rs"]
mod deck_logic;

#[test]
fn replacement_ids_do_not_reuse_retired_slots() {
    let catalogs = [
        game_content::classic_classes().unwrap(),
        game_content::naxx_classes_v2().unwrap(),
        game_content::gvg_classes_v1().unwrap(),
    ]
    .map(std::sync::Arc::new);
    let retired = deck_logic::retired(&catalogs).unwrap();
    let live = deck_logic::seeds(&catalogs).unwrap();
    assert_eq!((retired.len(), live.len()), (88, 63));
    for deck in live {
        assert!(!retired.iter().any(|old| old.id == deck.id));
    }
}
