use super::deck_logic::{
    compatible_views, deck_problem, duplicate_ids, info, readable, resolve_library, seeds,
    selected_decks, LibraryInfo,
};
use super::{fresh_id, AppState, SavedDeckView};
use game_storage::{
    deck_library::{DeckFolders, DeckLibrary},
    SavedDeck,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

fn roaming_data_dir() -> Option<PathBuf> {
    let override_dir = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    return override_dir.or_else(dirs::data_dir);
    #[cfg(not(target_os = "macos"))]
    override_dir
}

/// Capture before prepare_data_dir mutates WebView/OLDAYS environment.
pub(super) fn capture_library(identifier: &str) -> Result<DeckLibrary, String> {
    let mut roots = vec![];
    for name in ["OLDAYS_DATA_DIR", "WEBVIEW2_USER_DATA_FOLDER"] {
        if let Some(value) = std::env::var_os(name) {
            roots.push(value.into());
        }
    }
    #[cfg(debug_assertions)]
    if let Some(value) = std::env::var_os("TAVERN_QA_DATA_DIR") {
        roots.push(value.into());
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join(identifier));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            roots.push(parent.join("data"));
        }
    }
    roots.push(std::env::temp_dir().join(identifier));
    resolve_library(roaming_data_dir(), roots)
}
fn folders(state: &AppState, requested: Option<&str>) -> Result<DeckFolders, String> {
    let old = state.deck_library.as_ref().map_err(Clone::clone)?;
    // An isolated APPDATA must never lead a test into the real Documents folder.
    let roaming = roaming_data_dir().ok_or("无法定位应用数据目录")?;
    let docs = if dirs::data_dir().as_deref() == Some(roaming.as_path()) {
        dirs::document_dir().ok_or("无法定位我的文档")?
    } else {
        roaming.join("Documents")
    };
    let default = docs.join("旧日炉石").join("我的卡组");
    let target = requested.map(|s| {
        if s.is_empty() {
            default.as_path()
        } else {
            Path::new(s)
        }
    });
    let folders = DeckFolders::open(
        old,
        &default,
        target,
        &[],
        super::deck_logic::allowed_deck_directory,
    )?;
    let presets = seeds(&state.catalogs)?;
    retire_imports(&folders, &presets, &state.catalogs)?;
    let retired = super::deck_logic::retired(&state.catalogs)?;
    folders.retire_presets("cn-ladder-v1", &retired)?;
    folders.snapshot(&presets)?;
    Ok(folders)
}
fn retire_imports(
    folders: &DeckFolders,
    presets: &[SavedDeck],
    catalogs: &[std::sync::Arc<game_model::ContentCatalog>],
) -> Result<(), String> {
    folders.migrate_once("naxx-2014-imports-v1", |decks| {
        let old: Vec<SavedDeck> = serde_json::from_str(include_str!(
            "../../../../content/decks/naxx-2014-imports.json"
        ))
        .map_err(|e| e.to_string())?;
        let removed: Vec<_> = decks.iter().filter(|d| old.contains(d)).cloned().collect();
        if removed.is_empty() {
            return Ok(());
        }
        let (backup, _) = game_storage::deck_library::export_pair(
            &folders.store.exports_directory(),
            &fresh_id()?,
            decks,
            &readable(decks, catalogs),
        )?;
        if game_storage::deck_library::read_backup(&backup)? != *decks {
            return Err("卡组备份校验失败，未执行清理".into());
        }
        decks.retain(|d| !removed.contains(d));
        // Earlier deduplication may have kept an import instead of the reference.
        // Restore only equivalent references, never a deleted unrelated preset.
        for seed in presets {
            let same = |d: &SavedDeck| {
                if d.release_id != seed.release_id || d.class != seed.class {
                    return false;
                }
                let mut a = d.cards.clone();
                let mut b = seed.cards.clone();
                a.sort();
                b.sort();
                a == b
            };
            if removed.iter().any(same)
                && !decks.iter().any(|d| d.id == seed.id || same(d))
                && decks.len() < game_storage::MAX_DECKS
            {
                decks.push(seed.clone());
            }
        }
        Ok(())
    })
}
fn library(state: &AppState) -> Result<DeckFolders, String> {
    folders(state, None)
}

#[tauri::command]
pub(super) fn set_deck_directory(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<LibraryInfo, String> {
    let store = folders(&state, Some(path.trim()))?;
    Ok(info(
        &store.store,
        store.snapshot(&seeds(&state.catalogs)?)?,
        &state.catalogs,
    ))
}

#[cfg(test)]
#[test]
fn folder_commands_persist_across_isolated_native_processes() {
    use std::process::Command;
    const PHASE: &str = "OLDAYS_DECK_TEST_STAGE";
    if let Ok(phase) = std::env::var(PHASE) {
        let base = std::env::temp_dir();
        let roaming = base.join("roaming");
        assert!(base
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("deck-native-"));
        assert_eq!(std::env::var_os("APPDATA").unwrap(), roaming);
        let state = AppState {
            controller: Default::default(),
            storage: Default::default(),
            playback: Default::default(),
            catalogs: vec![std::sync::Arc::new(
                game_content::classic_classes().unwrap(),
            )],
            deck_library: resolve_library(Some(roaming.clone()), vec![]),
        };
        let default = roaming.join("Documents/旧日炉石/我的卡组");
        let custom = base.join("独立目录");
        match phase.as_str() {
            "write" => {
                let old = state.deck_library.as_ref().unwrap();
                let mut user = seeds(&state.catalogs).unwrap()[0].clone();
                user.id = "mine".into();
                user.name = "测试牌组".into();
                old.transaction(&[], |decks| {
                    decks.push(user);
                    Ok(())
                })
                .unwrap();
                let original = std::fs::read(old.path()).unwrap();
                assert_eq!(list(&state).unwrap().len(), 19);
                assert!(default.join("library.json").is_file());
                assert_eq!(std::fs::read(old.path()).unwrap(), original);
                let target = folders(&state, custom.to_str()).unwrap();
                assert_eq!(target.store.directory, custom);
                drop(target);
                change(&state, |decks| {
                    decks.iter_mut().find(|d| d.id == "mine").unwrap().name =
                        "自定义目录修改".into();
                    Ok(())
                })
                .unwrap();
                let decks = library(&state).unwrap().snapshot(&[]).unwrap().decks;
                let keep = decks.iter().find(|d| d.id == "mine").unwrap().clone();
                let duplicate = seeds(&state.catalogs).unwrap()[0].clone();
                let group = vec![keep, duplicate];
                assert!(clean_library(
                    &state,
                    default.to_string_lossy().into_owned(),
                    vec![group.clone()]
                )
                .is_err());
                let result =
                    clean_library(&state, custom.to_string_lossy().into_owned(), vec![group])
                        .unwrap();
                assert_eq!(result.library.entries.len(), 18);
                assert_eq!(result.backup.count, 19);
                assert_eq!(
                    game_storage::deck_library::read_backup(Path::new(&result.backup.json_path))
                        .unwrap(),
                    decks
                );
                assert!(Path::new(&result.backup.text_path).is_file());
            }
            "cold" => {
                assert_eq!(library(&state).unwrap().store.directory, custom);
                assert_eq!(list(&state).unwrap().len(), 18);
                assert!(list(&state)
                    .unwrap()
                    .iter()
                    .any(|d| d.name == "自定义目录修改"));
                assert_eq!(folders(&state, Some("")).unwrap().store.directory, default);
                assert_eq!(list(&state).unwrap().len(), 19);
                assert!(list(&state).unwrap().iter().any(|d| d.name == "测试牌组"));
            }
            _ => panic!("unexpected phase"),
        }
        return;
    }
    let tmp = std::env::temp_dir().join(format!("deck-native-{}", fresh_id().unwrap()));
    std::fs::create_dir(&tmp).unwrap();
    for phase in ["write", "cold"] {
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "deck_commands::folder_commands_persist_across_isolated_native_processes",
            ])
            .env(PHASE, phase)
            .env("TEMP", &tmp)
            .env("TMP", &tmp)
            .env("TMPDIR", &tmp)
            .env("APPDATA", tmp.join("roaming"))
            .status()
            .unwrap();
        assert!(status.success());
        assert!(tmp.join("独立目录/library.json").is_file());
    }
    std::fs::remove_dir_all(tmp).unwrap();
}

pub(super) fn list(state: &AppState) -> Result<Vec<SavedDeckView>, String> {
    Ok(compatible_views(
        library(state)?.snapshot(&seeds(&state.catalogs)?)?.decks,
    ))
}
pub(super) fn change(
    state: &AppState,
    operation: impl FnOnce(&mut Vec<SavedDeck>) -> Result<(), String>,
) -> Result<Vec<SavedDeckView>, String> {
    let (_, snapshot) = library(state)?.transaction(&seeds(&state.catalogs)?, operation)?;
    Ok(compatible_views(snapshot.decks))
}
#[derive(Serialize)]
pub(super) struct ExportResult {
    json_path: String,
    text_path: String,
    count: usize,
}
#[derive(Serialize)]
pub(super) struct CleanupResult {
    backup: ExportResult,
    library: LibraryInfo,
}

#[tauri::command]
pub(super) fn deduplicate_decks(
    state: tauri::State<'_, AppState>,
    directory: String,
    groups: Vec<Vec<SavedDeck>>,
) -> Result<CleanupResult, String> {
    clean_library(&state, directory, groups)
}

fn clean_library(
    state: &AppState,
    directory: String,
    groups: Vec<Vec<SavedDeck>>,
) -> Result<CleanupResult, String> {
    let store = library(state)?;
    if store.store.directory != Path::new(&directory) {
        return Err("卡组目录已切换，请刷新后重试".into());
    }
    let (backup, snapshot) = store.transaction(&seeds(&state.catalogs)?, |decks| {
        let remove = duplicate_ids(decks, &groups)?;
        for group in &groups {
            if let Some(reason) = deck_problem(&group[0], &state.catalogs) {
                return Err(reason);
            }
        }
        let (json, txt) = game_storage::deck_library::export_pair(
            &store.store.exports_directory(),
            &fresh_id()?,
            decks,
            &readable(decks, &state.catalogs),
        )?;
        let backup = ExportResult {
            json_path: json.to_string_lossy().into_owned(),
            text_path: txt.to_string_lossy().into_owned(),
            count: decks.len(),
        };
        decks.retain(|d| !remove.contains(&d.id));
        Ok(backup)
    })?;
    Ok(CleanupResult {
        backup,
        library: info(&store.store, snapshot, &state.catalogs),
    })
}
#[derive(Serialize)]
pub(super) struct ImportResult {
    imported: usize,
    skipped: usize,
    notices: Vec<String>,
    library: LibraryInfo,
}
#[tauri::command]
pub(super) fn deck_library_info(state: tauri::State<'_, AppState>) -> Result<LibraryInfo, String> {
    let store = library(&state)?;
    Ok(info(
        &store.store,
        store.snapshot(&seeds(&state.catalogs)?)?,
        &state.catalogs,
    ))
}
#[tauri::command]
pub(super) fn export_decks(
    state: tauri::State<'_, AppState>,
    ids: Option<Vec<String>>,
) -> Result<ExportResult, String> {
    let store = library(&state)?;
    let decks = selected_decks(store.snapshot(&seeds(&state.catalogs)?)?.decks, ids)?;
    let (json, txt) = game_storage::deck_library::export_pair(
        &store.store.exports_directory(),
        &fresh_id()?,
        &decks,
        &readable(&decks, &state.catalogs),
    )?;
    Ok(ExportResult {
        json_path: json.to_string_lossy().into_owned(),
        text_path: txt.to_string_lossy().into_owned(),
        count: decks.len(),
    })
}
#[tauri::command]
pub(super) fn import_decks(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<ImportResult, String> {
    let path = Path::new(&path);
    if !path.is_absolute() {
        return Err("请选择卡组 JSON 备份的完整绝对路径".into());
    }
    let store = library(&state)?;
    let (count, snapshot) = store.import(path, &seeds(&state.catalogs)?)?;
    let mut notices = snapshot.notices.clone();
    notices.push(format!(
        "已恢复 {} 副，跳过精确重复 {} 副；未覆盖现有卡组或改变历史卡池",
        count.imported, count.skipped
    ));
    Ok(ImportResult {
        imported: count.imported,
        skipped: count.skipped,
        notices,
        library: info(&store.store, snapshot, &state.catalogs),
    })
}
#[tauri::command]
pub(super) fn open_deck_library_directory(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let store = library(&state)?;
    store.snapshot(&seeds(&state.catalogs)?)?;
    #[cfg(windows)]
    {
        let windows = std::env::var_os("WINDIR").ok_or("无法定位 Windows 资源管理器")?;
        let explorer = PathBuf::from(windows).join("explorer.exe");
        if !explorer.is_absolute() {
            return Err("资源管理器路径必须是绝对路径".into());
        }
        std::process::Command::new(explorer)
            .arg(&store.store.directory)
            .spawn()
            .map_err(|e| {
                format!(
                    "无法打开卡组库目录 {}：{e}",
                    store.store.directory.display()
                )
            })?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("/usr/bin/open")
            .arg(&store.store.directory)
            .status()
            .map_err(|_| "无法打开卡组库目录")?;
        if status.success() {
            Ok(())
        } else {
            Err("无法打开卡组库目录".into())
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    Err("当前平台不支持打开资源管理器，请使用显示的卡组库目录".into())
}

#[test]
fn historical_imports_are_backed_up_and_only_originals_replaced_once() {
    let catalogs = vec![std::sync::Arc::new(
        game_content::naxx_classes_v2().unwrap(),
    )];
    let presets = seeds(&catalogs).unwrap();
    let old: Vec<SavedDeck> = serde_json::from_str(include_str!(
        "../../../../content/decks/naxx-2014-imports.json"
    ))
    .unwrap();
    assert_eq!(old.len(), 29);
    let root = std::env::temp_dir().join(format!("naxx-library-{}", fresh_id().unwrap()));
    let legacy = resolve_library(Some(root.clone()), vec![]).unwrap();
    let folders =
        DeckFolders::open(&legacy, &root.join("decks"), None, &presets, |_| true).unwrap();
    let mut input = old.clone();
    input[0].name.push('改');
    input[1].cards.reverse();
    let mut personal = old[2].clone();
    personal.id = "my-own-copy".into();
    input.push(personal.clone());
    folders
        .transaction(&[], |d| {
            *d = input.clone();
            Ok(())
        })
        .unwrap();
    let path = folders.store.exports_directory();
    std::fs::write(&path, b"blocked").unwrap();
    assert!(retire_imports(&folders, &presets, &catalogs).is_err());
    assert_eq!(folders.snapshot(&[]).unwrap().decks.len(), input.len());
    std::fs::remove_file(&path).unwrap();
    retire_imports(&folders, &presets, &catalogs).unwrap();
    let list = folders.snapshot(&presets).unwrap().decks;
    for d in [&input[0], &input[1], &personal] {
        assert!(list.contains(d));
    }
    assert!(list.iter().any(|d| d.name == "科学家冰法"));
    assert!(!list.iter().any(|d| old.contains(d)));
    let backup = std::fs::read_dir(&path)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join("decks.json");
    let original = game_storage::deck_library::read_backup(&backup).unwrap();
    assert_eq!(original.len(), input.len());
    assert!(input.iter().all(|d| original.contains(d)));
    folders
        .transaction(&[], |v| {
            v.push(old[3].clone());
            Ok(())
        })
        .unwrap();
    retire_imports(&folders, &presets, &catalogs).unwrap();
    assert!(folders.snapshot(&[]).unwrap().decks.contains(&old[3]));
    assert_eq!(std::fs::read_dir(&path).unwrap().count(), 1);
}
