use super::*;

#[test]
fn cleanup_compares_exact_snapshots_and_preserves_history() {
    let mut keep = raw_deck();
    keep.cards = vec!["A".into(), "B".into(), "B".into()];
    let mut copy = keep.clone();
    copy.id = "copy".into();
    copy.name = "另一名称".into();
    copy.cards.reverse();
    let decks = vec![keep.clone(), copy.clone()];
    assert_eq!(
        duplicate_ids(&decks, std::slice::from_ref(&decks)).unwrap(),
        ["copy".into()].into()
    );
    assert!(duplicate_ids(&decks, &[decks.clone(), decks.clone()]).is_err());
    for field in 0..4 {
        let mut changed = decks.clone();
        match field {
            0 => changed[1].release_id.push('X'),
            1 => changed[1].class.push('X'),
            2 => changed[1].cards[0] = "A".into(),
            _ => changed[1].name.push('X'),
        }
        assert!(duplicate_ids(&changed, std::slice::from_ref(&decks)).is_err());
        if field != 3 {
            assert!(duplicate_ids(&changed, std::slice::from_ref(&changed)).is_err());
        }
    }
}

fn raw_deck() -> SavedDeck {
    SavedDeck {
        id: "id$-original".into(),
        name: "用户$名称".into(),
        release_id: "unknown-old-release".into(),
        class: "UnknownClass".into(),
        cards: vec!["RAW$ID".into(); 30],
    }
}
#[test]
fn custom_directory_requires_a_dedicated_non_legacy_path() {
    let tmp = std::env::temp_dir();
    assert!(allowed_deck_directory(&tmp.join("synthetic-folder-choice")));
    assert!(!allowed_deck_directory(
        &tmp.join("local.classic.tavern/decks")
    ));
    assert!(!allowed_deck_directory(&tmp.join("../outside")));
    assert!(!allowed_deck_directory(tmp.ancestors().last().unwrap()));
}

#[test]
fn fixed_path_does_not_depend_on_executable_version_or_webview() {
    let base = std::env::temp_dir().join("synthetic-roaming-only-no-io");
    let first = resolve_library(
        Some(base.clone()),
        vec![base.join("exe-v1/data"), base.join("webview1")],
    )
    .unwrap();
    let second = resolve_library(
        Some(base.clone()),
        vec![base.join("exe-v2/data"), base.join("webview2")],
    )
    .unwrap();
    assert_eq!(first.directory, second.directory);
    assert_eq!(first.directory, base.join("OldDays Hearthstone/decks"));
    assert_eq!(first.legacy_files[0], base.join("exe-v1/data/decks.json"));
    assert_eq!(first.exports_directory(), first.directory.join("exports"));
    assert!(resolve_library(None, vec![])
        .unwrap_err()
        .contains("APPDATA"));
    assert!(resolve_library(Some(PathBuf::from("relative")), vec![]).is_err());
}
#[test]
fn legacy_paths_are_exact_deduplicated_and_not_recursively_discovered() {
    let base = std::env::temp_dir().join("synthetic-path-resolution-no-io");
    let store = resolve_library(
        Some(base.clone()),
        vec![
            base.join("legacy"),
            base.join("legacy"),
            PathBuf::from("relative"),
        ],
    )
    .unwrap();
    assert_eq!(store.legacy_files, vec![base.join("legacy/decks.json")]);
}
#[test]
fn old_project_and_old_identifier_are_excluded_without_filesystem_reads() {
    let base = std::env::temp_dir().join("synthetic-exclusion-no-io");
    let excluded = base.join("synthetic-oldproject");
    let allowed = base.join("new-product");
    let store = resolve_library_excluding(
        Some(base.clone()),
        vec![
            excluded.clone(),
            excluded.join("nested"),
            base.join("LOCAL.CLASSIC.TAVERN"),
            base.join("sibling/../synthetic-oldproject/data"),
            allowed.clone(),
        ],
        &[excluded],
    )
    .unwrap();
    assert_eq!(store.legacy_files, vec![allowed.join("decks.json")]);
    let excluded = base.join("synthetic-oldproject");
    assert!(resolve_library_excluding(
        Some(excluded.clone()),
        vec![],
        std::slice::from_ref(&excluded)
    )
    .is_err());
    let extended = PathBuf::from(format!("//?/{}", excluded.to_string_lossy()));
    assert!(!allowed_legacy_root(&extended, &[excluded]));
}
#[test]
fn compatible_dto_keeps_recognized_entries_without_altering_raw_library() {
    let unknown = raw_deck();
    let mut known = unknown.clone();
    known.class = "Mage".into();
    known.id = "known".into();
    let raw = vec![unknown.clone(), known.clone()];
    let views = compatible_views(raw.clone());
    assert_eq!(views.len(), 1);
    let json = serde_json::to_value(&views[0]).unwrap();
    assert_eq!(json.as_object().unwrap().len(), 5);
    assert_eq!(json["class"], "Mage");
    assert_eq!(json["release_id"], "unknown-old-release");
    assert_eq!(raw, vec![unknown, known]);
}
#[test]
fn info_preserves_unknown_class_release_cards_and_exact_contract() {
    let store = resolve_library(
        Some(std::env::temp_dir().join("synthetic-info-no-io")),
        vec![],
    )
    .unwrap();
    let raw = raw_deck();
    let view = info(
        &store,
        LibrarySnapshot {
            decks: vec![raw.clone()],
            notices: vec!["notice".into()],
        },
        &[],
    );
    assert_eq!(view.entries.len(), 1);
    assert_eq!(view.entries[0].deck, raw);
    assert!(!view.entries[0].usable);
    assert!(view.entries[0]
        .problem
        .as_ref()
        .unwrap()
        .contains("未知职业"));
    let json = serde_json::to_value(view).unwrap();
    assert_eq!(json.as_object().unwrap().len(), 4);
    assert!(json["directory"].is_string());
    assert!(json["exports_directory"].is_string());
    assert_eq!(json["entries"][0]["deck"]["class"], "UnknownClass");
    assert_eq!(json["entries"][0]["deck"]["cards"][0], "RAW$ID");
    assert_eq!(json["entries"][0].as_object().unwrap().len(), 3);
    let mut known_class = raw;
    known_class.class = "Mage".into();
    assert!(deck_problem(&known_class, &[])
        .unwrap()
        .contains("缺少精确历史卡池"));
}
#[test]
fn usability_uses_authoritative_inspector_without_rebinding_release() {
    let content = Arc::new(game_content::classic_classes().unwrap());
    let seeds = seeds(std::slice::from_ref(&content)).unwrap();
    assert_eq!(seeds.len(), 18);
    for seed in &seeds {
        assert!(deck_problem(seed, std::slice::from_ref(&content)).is_none());
    }
    let mut invalid = seeds[0].clone();
    invalid.cards[0] = "UNKNOWN-CARD".into();
    assert!(deck_problem(&invalid, std::slice::from_ref(&content))
        .unwrap()
        .contains("UnknownCard"));
    invalid.release_id = "other-history".into();
    assert!(deck_problem(&invalid, &[content])
        .unwrap()
        .contains("other-history"));
}
#[test]
fn readable_export_sanitizes_only_card_display_names_not_user_data() {
    assert_eq!(display_card_name("造成$3点$$伤害"), "造成3点伤害");
    let raw = raw_deck();
    let text = readable(std::slice::from_ref(&raw), &[]);
    assert!(text.contains("用户$名称"));
    assert!(text.contains("RAW$ID"));
    assert!(text.contains("unknown-old-release"));
    assert_eq!(text.matches("- [RAW$ID]").count(), 30);
    assert_eq!(raw, raw_deck());
}
#[test]
fn export_selection_is_exact_single_full_and_rejects_stale_ids() {
    let one = raw_deck();
    let mut two = one.clone();
    two.id = "two".into();
    assert_eq!(
        selected_decks(vec![one.clone(), two.clone()], None)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        selected_decks(vec![one.clone(), two], Some(vec![one.id.clone()])).unwrap(),
        vec![one.clone()]
    );
    assert!(selected_decks(vec![one.clone()], Some(vec![])).is_err());
    assert!(selected_decks(vec![one], Some(vec!["stale".into()])).is_err());
}
