use super::*;
use std::{
    process::{Command, Stdio},
    sync::atomic::Ordering,
};
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "oldays-stable-deck-test-{}-{}",
            std::process::id(),
            crate::NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn store(&self) -> DeckLibrary {
        DeckLibrary {
            directory: self.0.join("stable"),
            legacy_files: vec![],
        }
    }
    fn old(&self, name: &str, decks: &[SavedDeck]) -> PathBuf {
        let path = self.0.join(name).join("decks.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, serde_json::to_vec(decks).unwrap()).unwrap();
        path
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        assert!(self
            .0
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("oldays-stable-deck-test-"));
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn deck(id: &str) -> SavedDeck {
    SavedDeck {
        id: id.into(),
        name: format!("用户$-{id}"),
        release_id: "archive-v-old".into(),
        class: "FutureClass".into(),
        cards: (0..30).map(|n| format!("RAW_$-{n}")).collect(),
    }
}
fn append(store: &DeckLibrary, d: SavedDeck) {
    store
        .transaction(&[], |decks| {
            decks.push(d);
            Ok(())
        })
        .unwrap();
}

#[test]
fn folder_migration_preserves_source_isolates_corruption_and_keeps_deletions() {
    let tmp = Scratch::new();
    let old = tmp.store();
    let docs = tmp.0.join("我的文档");
    let mut a = deck("a");
    a.name = "../../冰法:*?".into();
    a.release_id = "classic-4944-classes-v47".into();
    a.class = "Mage".into();
    let mut b = a.clone();
    b.id = "b".into();
    append(&old, a.clone());
    append(&old, b.clone());
    let bytes = fs::read(old.path()).unwrap();
    let open = || DeckFolders::open(&old, &docs, None, &[], |_| true).unwrap();
    let (pa, pb) = (folders::deck_path(&docs, &a), folders::deck_path(&docs, &b));
    {
        let store = open();
        assert_eq!(store.snapshot(&[]).unwrap().decks.len(), 2);
        assert_ne!(pa, pb);
        assert_eq!(pa.parent().unwrap(), docs.join("经典/法师"));
        assert_eq!(read_backup(&pa).unwrap(), [a.clone()]);
        fs::write(&pb, b"broken").unwrap();
        let view = store.snapshot(&[]).unwrap();
        assert_eq!(view.decks, [a.clone()]);
        assert_eq!(view.notices.len(), 1);
        store
            .transaction(&[], |decks| {
                decks[0].cards.reverse();
                Ok(())
            })
            .unwrap();
        assert_eq!(read_backup(&backup_path(&pa)).unwrap(), [a]);
        assert_eq!(fs::read(&pb).unwrap(), b"broken");
        store
            .transaction(&[], |decks| {
                decks.clear();
                Ok(())
            })
            .unwrap();
    }
    assert!(open().snapshot(&[]).unwrap().decks.is_empty());
    assert_eq!(fs::read(old.path()).unwrap(), bytes);
}

#[test]
fn folder_switch_copies_once_reopens_and_recovers_offline_location() {
    let tmp = Scratch::new();
    let old = tmp.store();
    let docs = tmp.0.join("docs");
    let custom = tmp.0.join("custom");
    let seed = deck("seed");
    let open = |path: Option<&Path>| {
        DeckFolders::open(&old, &docs, path, std::slice::from_ref(&seed), |_| true)
    };
    {
        let store = open(None).unwrap();
        store
            .transaction(&[], |v| {
                v.clear();
                v.push(deck("user"));
                Ok(())
            })
            .unwrap();
    }
    {
        let store = open(Some(&custom)).unwrap();
        assert_eq!(store.snapshot(&[]).unwrap().decks, [deck("user")]);
        store
            .transaction(&[], |v| {
                v[0].name = "编辑".into();
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(
        open(None).unwrap().snapshot(&[]).unwrap().decks[0].name,
        "编辑"
    );
    fs::rename(&custom, tmp.0.join("offline")).unwrap();
    assert!(open(None).is_err());
    assert!(!custom.exists());
    assert_eq!(
        open(Some(&docs)).unwrap().snapshot(&[]).unwrap().decks,
        [deck("user")]
    );
    assert!(open(Some(Path::new("relative"))).is_err());
    assert_eq!(open(None).unwrap().store.directory, docs);
}

#[test]
fn portable_file_drop_and_import_preserve_unrelated_files() {
    let tmp = Scratch::new();
    let docs = tmp.0.join("docs");
    let store = DeckFolders::open(&tmp.store(), &docs, None, &[], |_| true).unwrap();
    let a = deck("a");
    let path = folders::deck_path(&docs, &a);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let data = backup_bytes(std::slice::from_ref(&a)).unwrap();
    fs::write(&path, &data).unwrap();
    assert_eq!(store.snapshot(&[]).unwrap().decks, [a]);
    assert_eq!(store.import(&path, &[]).unwrap().0.skipped, 1);
    let ext = tmp.0.join("backup.json");
    fs::write(&ext, backup_bytes(&[deck("b"), deck("c")]).unwrap()).unwrap();
    assert_eq!(store.import(&ext, &[]).unwrap().0.imported, 2);
    assert_eq!(fs::read(&path).unwrap(), data);
    assert!(!backup_path(&path).exists());
    assert_eq!(store.snapshot(&[]).unwrap().decks.len(), 3);
}
#[test]
fn migration_preserves_conflicts_deduplicates_and_ledgers_deletions() {
    let s = Scratch::new();
    let mut store = s.store();
    let a = deck("same-id");
    let mut duplicate = a.clone();
    duplicate.id = "different-id".into();
    duplicate.cards.reverse();
    let mut conflict = a.clone();
    conflict.cards[0] = "DIFFERENT".into();
    let mut same_name = conflict.clone();
    same_name.id = "other-id".into();
    same_name.cards[1] = "OTHER".into();
    let old1 = s.old("old1", &[a.clone(), duplicate]);
    let old2 = s.old("old2", &[conflict.clone(), same_name.clone()]);
    let before1 = fs::read(&old1).unwrap();
    let before2 = fs::read(&old2).unwrap();
    store.legacy_files = vec![old1.clone(), old2.clone()];
    let migrated = store.snapshot(&[]).unwrap();
    assert_eq!(migrated.decks.len(), 3);
    assert_eq!(migrated.notices.len(), 2);
    assert_eq!(migrated.decks[0], a);
    assert_eq!(migrated.decks[1].id, "same-id-import-1");
    assert_eq!(migrated.decks[1].cards, conflict.cards);
    assert_eq!(migrated.decks[2], same_name);
    assert_eq!(fs::read(&old1).unwrap(), before1);
    assert_eq!(fs::read(&old2).unwrap(), before2);
    store
        .transaction(&[], |decks| {
            decks.clear();
            Ok(())
        })
        .unwrap();
    assert!(store.snapshot(&[]).unwrap().decks.is_empty());
    fs::write(old1, serde_json::to_vec(&[deck("new-old")]).unwrap()).unwrap();
    assert!(store.snapshot(&[]).unwrap().decks.is_empty());
}
#[test]
fn seed_deletion_markers_survive_retries() {
    let s = Scratch::new();
    let mut store = s.store();
    let seed = deck("builtin-archive-preset");
    let source = s.old("legacy", &[]);
    let marker = source.with_file_name(format!("decks.seeded.{}", seed.id));
    fs::write(&marker, b"").unwrap();
    store.legacy_files.push(source);
    assert!(store
        .snapshot(std::slice::from_ref(&seed))
        .unwrap()
        .decks
        .is_empty());
    assert!(marker.is_file());
    let other = deck("builtin-other");
    assert_eq!(
        store.snapshot(std::slice::from_ref(&other)).unwrap().decks,
        vec![other.clone()]
    );
    store
        .transaction(std::slice::from_ref(&other), |decks| {
            decks.clear();
            Ok(())
        })
        .unwrap();
    assert!(store.snapshot(&[seed, other]).unwrap().decks.is_empty());
}
#[test]
fn corrupt_source_aborts_whole_migration_then_retry_succeeds() {
    let s = Scratch::new();
    let mut store = s.store();
    append(&store, deck("existing"));
    let previous = fs::read(store.path()).unwrap();
    let good = s.old("good", &[deck("good")]);
    let bad = s.old("bad", &[]);
    fs::write(&bad, b"truncated").unwrap();
    store.legacy_files = vec![good.clone(), bad.clone()];
    assert!(store.snapshot(&[]).unwrap_err().contains("迁移已停止"));
    assert_eq!(fs::read(store.path()).unwrap(), previous);
    assert!(!backup_path(&store.path()).exists());
    assert_eq!(fs::read(&bad).unwrap(), b"truncated");
    fs::write(&bad, b"[]").unwrap();
    assert_eq!(store.snapshot(&[]).unwrap().decks.len(), 2);
    assert!(good.is_file());
}
#[test]
fn corrupt_future_target_never_falls_back_or_overwrites_valid_backup() {
    let s = Scratch::new();
    let store = s.store();
    append(&store, deck("existing"));
    append(&store, deck("second"));
    let backup = fs::read(backup_path(&store.path())).unwrap();
    for bytes in [
        b"broken".to_vec(),
        bounded_json(&Library {
            schema_version: 99,
            ..Library::default()
        })
        .unwrap(),
    ] {
        fs::write(store.path(), &bytes).unwrap();
        assert!(store.snapshot(&[]).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
        assert_eq!(fs::read(backup_path(&store.path())).unwrap(), backup);
    }
}
#[test]
fn failed_replace_after_sync_preserves_previous_and_valid_backup() {
    let s = Scratch::new();
    let store = s.store();
    append(&store, deck("old"));
    let before = fs::read(store.path()).unwrap();
    let result = store.transaction_before_commit(
        &[],
        |decks| {
            decks.push(deck("new"));
            Ok(())
        },
        || Err(std::io::Error::other("injected after sync before replace")),
    );
    assert!(result.is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before);
    assert_eq!(fs::read(backup_path(&store.path())).unwrap(), before);
    assert!(!fs::read_dir(&store.directory).unwrap().any(|e| e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".tmp")));
    append(&store, deck("new"));
    assert_eq!(
        decode_library(&fs::read(backup_path(&store.path())).unwrap())
            .unwrap()
            .decks,
        vec![deck("old")]
    );
}
#[test]
fn backup_failure_and_invalid_directory_fail_without_fallback() {
    let s = Scratch::new();
    let store = s.store();
    append(&store, deck("old"));
    let before = fs::read(store.path()).unwrap();
    fs::create_dir(backup_path(&store.path())).unwrap();
    assert!(store
        .transaction(&[], |decks| {
            decks.push(deck("new"));
            Ok(())
        })
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before);
    let blocked = s.0.join("file-not-directory");
    fs::write(&blocked, b"owned").unwrap();
    let bad = DeckLibrary {
        directory: blocked.join("decks"),
        legacy_files: vec![],
    };
    assert!(bad
        .snapshot(&[])
        .unwrap_err()
        .contains("file-not-directory"));
    assert_eq!(fs::read(blocked).unwrap(), b"owned");
}
#[cfg(windows)]
#[test]
fn windows_occupied_target_rejects_atomic_replace_without_data_loss() {
    use std::os::windows::fs::OpenOptionsExt;
    let s = Scratch::new();
    let store = s.store();
    append(&store, deck("old"));
    let before = fs::read(store.path()).unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(store.path())
        .unwrap();
    assert!(store
        .transaction(&[], |decks| {
            decks.push(deck("new"));
            Ok(())
        })
        .is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before);
    assert_eq!(fs::read(backup_path(&store.path())).unwrap(), before);
    drop(held);
    append(&store, deck("new"));
    assert_eq!(store.snapshot(&[]).unwrap().decks.len(), 2);
}
#[test]
fn full_library_merge_aborts_without_displacing_unknown_records() {
    let s = Scratch::new();
    let mut store = s.store();
    let full: Vec<_> = (0..100).map(|n| deck(&format!("d-{n}"))).collect();
    store
        .transaction(&[], |decks| {
            *decks = full.clone();
            Ok(())
        })
        .unwrap();
    let before = fs::read(store.path()).unwrap();
    store
        .legacy_files
        .push(s.old("overflow", &[deck("overflow")]));
    assert!(store.snapshot(&[]).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before);
    store.legacy_files.clear();
    assert_eq!(store.snapshot(&[deck("builtin-new")]).unwrap().decks, full);
}
#[test]
fn single_full_backup_exact_roundtrip_and_restore_idempotency() {
    let s = Scratch::new();
    let store = s.store();
    let decks = vec![deck("first"), deck("second")];
    for (token, list) in [("a1", &decks[..1]), ("a2", &decks[..])] {
        let (json, text) =
            export_pair(&store.exports_directory(), token, list, "可读内容").unwrap();
        assert_eq!(read_backup(&json).unwrap(), list);
        assert_eq!(fs::read_to_string(text).unwrap(), "可读内容");
        assert_eq!(store.import(&json, &[]).unwrap().0.imported, 1);
        assert!(export_pair(&store.exports_directory(), token, list, "new").is_err());
    }
    assert_eq!(store.snapshot(&[]).unwrap().decks, decks);
    let (count, snapshot) = store
        .import(
            &store.exports_directory().join("deck-backup-a2/decks.json"),
            &[],
        )
        .unwrap();
    assert_eq!(count.imported, 0);
    assert_eq!(count.skipped, 2);
    assert_eq!(snapshot.decks, decks);
    assert!(export_pair(&store.exports_directory(), "../bad", &decks, "").is_err());
}
#[test]
fn rejects_foreign_future_truncated_oversize_and_bad_shapes() {
    let s = Scratch::new();
    let store = s.store();
    let file = s.0.join("input.json");
    let mut short = deck("short");
    short.cards.pop();
    let mut empty_id = deck("id");
    empty_id.id.clear();
    let mut duplicate = deck("id");
    duplicate.name = "different".into();
    let cases = vec![b"[]".to_vec(), b"{truncated".to_vec(),
        br#"{"format":"classic-tavern-full-information","schema_version":1,"payload":{"kind":"Replay"}}"#.to_vec(),
        serde_json::to_vec(&Backup { format: BACKUP_FORMAT.into(), schema_version: 2, decks: vec![] }).unwrap(),
        serde_json::to_vec(&Backup { format: BACKUP_FORMAT.into(), schema_version: 1, decks: vec![short] }).unwrap(),
        serde_json::to_vec(&Backup { format: BACKUP_FORMAT.into(), schema_version: 1, decks: vec![empty_id] }).unwrap(),
        serde_json::to_vec(&Backup { format: BACKUP_FORMAT.into(), schema_version: 1, decks: vec![deck("id"), duplicate] }).unwrap()];
    for bytes in cases {
        fs::write(&file, bytes).unwrap();
        assert!(store.import(&file, &[]).is_err());
        assert!(!store.path().exists());
    }
    fs::File::create(&file)
        .unwrap()
        .set_len(MAX_FILE_BYTES + 1)
        .unwrap();
    assert!(store.import(&file, &[]).unwrap_err().contains("上限"));
    assert!(!store.path().exists());
}
#[test]
fn import_capacity_aborts_whole_batch() {
    let s = Scratch::new();
    let store = s.store();
    store
        .transaction(&[], |decks| {
            *decks = (0..99).map(|n| deck(&format!("base{n}"))).collect();
            Ok(())
        })
        .unwrap();
    let before = fs::read(store.path()).unwrap();
    let file = s.0.join("two.json");
    fs::write(
        &file,
        backup_bytes(&[deck("extra1"), deck("extra2")]).unwrap(),
    )
    .unwrap();
    assert!(store.import(&file, &[]).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), before);
}
#[test]
fn transaction_child() {
    let Some(directory) = std::env::var_os("OLDAYS_SYNTHETIC_CHILD_LIBRARY") else {
        return;
    };
    let directory = PathBuf::from(directory);
    assert!(directory
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("oldays-stable-deck-test-"));
    let store = DeckLibrary {
        directory,
        legacy_files: vec![],
    };
    for n in 0..8 {
        append(&store, deck(&format!("child-{}-{n}", std::process::id())));
    }
}
#[test]
fn concurrent_process_transactions_lose_no_updates() {
    let s = Scratch::new();
    let store = s.store();
    let mut children = vec![];
    for _ in 0..4 {
        children.push(
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "deck_library::tests::transaction_child",
                    "--nocapture",
                ])
                .env("OLDAYS_SYNTHETIC_CHILD_LIBRARY", &store.directory)
                .stdin(Stdio::null())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .spawn()
                .unwrap(),
        );
    }
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    let snapshot = store.snapshot(&[]).unwrap();
    assert_eq!(snapshot.decks.len(), 32);
    assert_eq!(
        snapshot
            .decks
            .iter()
            .map(|d| &d.id)
            .collect::<BTreeSet<_>>()
            .len(),
        32
    );
}
