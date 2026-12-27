//! Standalone deck data. No environment lookup: callers inject every path.
//! Atomic replacement protects against interrupted writes, not every power loss.
use super::{
    atomic_write, backup_path, lock_slot, read_bounded, SavedDeck, MAX_DECKS, MAX_FILE_BYTES,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

const LIBRARY_FORMAT: &str = "olddays-hearthstone-deck-library";
const BACKUP_FORMAT: &str = "olddays-hearthstone-deck-backup";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Library {
    format: String,
    schema_version: u32,
    decks: Vec<SavedDeck>,
    migrated_sources: BTreeSet<String>,
    seeded: BTreeSet<String>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            format: LIBRARY_FORMAT.into(),
            schema_version: 1,
            decks: vec![],
            migrated_sources: BTreeSet::new(),
            seeded: BTreeSet::new(),
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    format: String,
    schema_version: u32,
    decks: Vec<SavedDeck>,
}

/// Only these exact files and their adjacent seed-marker names are inspected.
#[derive(Clone, Debug)]
pub struct DeckLibrary {
    pub directory: PathBuf,
    pub legacy_files: Vec<PathBuf>,
}
#[derive(Debug)]
pub struct LibrarySnapshot {
    pub decks: Vec<SavedDeck>,
    pub notices: Vec<String>,
}
#[derive(Debug, Default)]
pub struct MergeCount {
    pub imported: usize,
    pub skipped: usize,
}

fn error(path: &Path, message: impl std::fmt::Display) -> String {
    format!("卡组库 {}：{message}", path.display())
}
fn bounded_json<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("卡组文件超过 16 MiB 上限".into());
    }
    Ok(bytes)
}
fn validate_decks(decks: &[SavedDeck], unique_ids: bool) -> Result<(), String> {
    if decks.len() > MAX_DECKS {
        return Err("卡组数量超过 100，上次数据保持不变".into());
    }
    let mut ids = BTreeSet::new();
    for d in decks {
        if d.id.is_empty()
            || d.name.trim().is_empty()
            || d.release_id.is_empty()
            || d.class.is_empty()
            || d.cards.len() != 30
            || d.cards.iter().any(String::is_empty)
        {
            return Err("卡组格式损坏：需要非空标识/名称/历史版本/职业及 30 张卡牌".into());
        }
        if unique_ids && !ids.insert(&d.id) {
            return Err("卡组库有重复标识，拒绝覆盖".into());
        }
    }
    Ok(())
}
fn decode_library(bytes: &[u8]) -> Result<Library, String> {
    let lib: Library = serde_json::from_slice(bytes).map_err(|e| format!("卡组库格式损坏：{e}"))?;
    if lib.format != LIBRARY_FORMAT || lib.schema_version != 1 {
        return Err("不支持此卡组库格式或版本".into());
    }
    validate_decks(&lib.decks, true)?;
    Ok(lib)
}
fn logical_equal(a: &SavedDeck, b: &SavedDeck) -> bool {
    if a.name != b.name || a.release_id != b.release_id || a.class != b.class {
        return false;
    }
    let mut ac = a.cards.iter().collect::<Vec<_>>();
    let mut bc = b.cards.iter().collect::<Vec<_>>();
    ac.sort();
    bc.sort();
    ac == bc
}
/// No replacement: identical logical decks deduplicate; ID collisions preserve both.
fn merge(target: &mut Vec<SavedDeck>, incoming: &[SavedDeck]) -> Result<MergeCount, String> {
    validate_decks(incoming, false)?;
    let mut count = MergeCount::default();
    for source in incoming {
        if target.iter().any(|d| logical_equal(d, source)) {
            count.skipped += 1;
            continue;
        }
        let mut deck = source.clone();
        if target.iter().any(|d| d.id == deck.id) {
            let original = deck.id.clone();
            let mut suffix = 1_u64;
            loop {
                deck.id = format!("{original}-import-{suffix}");
                if !target.iter().any(|d| d.id == deck.id) {
                    break;
                }
                suffix += 1;
            }
        }
        target.push(deck);
        count.imported += 1;
    }
    validate_decks(target, true)?;
    Ok(count)
}

type LoadedSources = (Option<Vec<u8>>, Library, Vec<String>);
impl DeckLibrary {
    pub fn path(&self) -> PathBuf {
        self.directory.join("library.json")
    }
    pub fn exports_directory(&self) -> PathBuf {
        self.directory.join("exports")
    }

    /// The OS lock spans read -> migrate -> modify -> validate -> backup -> commit.
    /// Legacy inputs are never modified; all validation completes before disk commit.
    pub fn transaction<T>(
        &self,
        seeds: &[SavedDeck],
        change: impl FnOnce(&mut Vec<SavedDeck>) -> Result<T, String>,
    ) -> Result<(T, LibrarySnapshot), String> {
        self.transaction_before_commit(seeds, change, || Ok(()))
    }
    fn transaction_before_commit<T>(
        &self,
        seeds: &[SavedDeck],
        change: impl FnOnce(&mut Vec<SavedDeck>) -> Result<T, String>,
        before_commit: impl FnOnce() -> std::io::Result<()>,
    ) -> Result<(T, LibrarySnapshot), String> {
        let path = self.path();
        let _guard = lock_slot(&path).map_err(|e| error(&path, e))?;
        let (previous, mut lib, notices) = self.load_sources(seeds)?;
        let result = change(&mut lib.decks)?;
        validate_decks(&lib.decks, true).map_err(|e| error(&path, e))?;
        let bytes = bounded_json(&lib).map_err(|e| error(&path, e))?;
        if previous.as_deref() != Some(bytes.as_slice()) {
            if let Some(previous) = &previous {
                // Only a successfully decoded, valid generation reaches this point.
                atomic_write(&backup_path(&path), previous, || Ok(()))
                    .map_err(|e| error(&path, e))?;
            }
            atomic_write(&path, &bytes, before_commit).map_err(|e| error(&path, e))?;
        }
        Ok((
            result,
            LibrarySnapshot {
                decks: lib.decks,
                notices,
            },
        ))
    }
    fn load_sources(&self, seeds: &[SavedDeck]) -> Result<LoadedSources, String> {
        let path = self.path();
        let previous = match read_bounded(&path) {
            Ok(bytes) => Some(bytes),
            Err(super::StorageError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(error(&path, e)),
        };
        let mut lib = match &previous {
            Some(bytes) => decode_library(bytes).map_err(|e| error(&path, e))?,
            None => Library::default(),
        };
        let mut notices = vec![];
        // A successful source is ledgered by exact path, not only current payload.
        // Later changes in an obsolete app must not resurrect a user-deleted deck.
        for source in &self.legacy_files {
            if source == &path {
                continue;
            }
            let key = source.to_string_lossy().into_owned();
            if lib.migrated_sources.contains(&key) {
                continue;
            }
            let bytes = match read_bounded(source) {
                Ok(bytes) => Some(bytes),
                Err(super::StorageError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(error(source, e)),
            };
            let mut markers = BTreeSet::new();
            if let Some(parent) = source.parent() {
                match fs::read_dir(parent) {
                    Ok(entries) => {
                        for entry in entries {
                            let entry = entry.map_err(|e| error(parent, e))?;
                            let name = entry.file_name();
                            if let Some(id) =
                                name.to_str().and_then(|s| s.strip_prefix("decks.seeded."))
                            {
                                if !id.is_empty()
                                    && entry.file_type().map_err(|e| error(parent, e))?.is_file()
                                {
                                    markers.insert(id.to_owned());
                                }
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(error(parent, e)),
                }
            }
            if let Some(bytes) = bytes {
                let incoming: Vec<SavedDeck> = serde_json::from_slice(&bytes)
                    .map_err(|e| error(source, format!("旧卡组文件损坏，迁移已停止：{e}")))?;
                let count = merge(&mut lib.decks, &incoming).map_err(|e| error(source, e))?;
                notices.push(format!(
                    "已从 {} 保留导入 {} 副，跳过精确重复 {} 副；源文件未改动",
                    source.display(),
                    count.imported,
                    count.skipped
                ));
                lib.migrated_sources.insert(key);
                lib.seeded.extend(markers);
            } else if !markers.is_empty() {
                lib.migrated_sources.insert(key);
                lib.seeded.extend(markers);
            }
        }
        for seed in seeds {
            if lib.seeded.contains(&seed.id) {
                continue;
            }
            // Never displace a user deck for a built-in seed at full capacity.
            if !lib.decks.iter().any(|d| d.id == seed.id) && lib.decks.len() < MAX_DECKS {
                merge(&mut lib.decks, std::slice::from_ref(seed))?;
            }
            lib.seeded.insert(seed.id.clone());
        }
        Ok((previous, lib, notices))
    }
    pub fn snapshot(&self, seeds: &[SavedDeck]) -> Result<LibrarySnapshot, String> {
        self.transaction(seeds, |_| Ok(()))
            .map(|(_, snapshot)| snapshot)
    }
    pub fn import(
        &self,
        path: &Path,
        seeds: &[SavedDeck],
    ) -> Result<(MergeCount, LibrarySnapshot), String> {
        let incoming = read_backup(path)?;
        self.transaction(seeds, |decks| merge(decks, &incoming))
    }
}

pub fn backup_bytes(decks: &[SavedDeck]) -> Result<Vec<u8>, String> {
    validate_decks(decks, true)?;
    bounded_json(&Backup {
        format: BACKUP_FORMAT.into(),
        schema_version: 1,
        decks: decks.to_vec(),
    })
}
pub fn read_backup(path: &Path) -> Result<Vec<SavedDeck>, String> {
    let bytes = read_bounded(path).map_err(|e| error(path, e))?;
    let backup: Backup = serde_json::from_slice(&bytes).map_err(|e| {
        error(
            path,
            format!("不是有效的卡组 JSON 备份（不接受对局/回放文件）：{e}"),
        )
    })?;
    if backup.format != BACKUP_FORMAT || backup.schema_version != 1 {
        return Err(error(path, "不支持此备份格式或版本"));
    }
    validate_decks(&backup.decks, true).map_err(|e| error(path, e))?;
    Ok(backup.decks)
}

/// Reserve a unique export folder. On failure no partial pair is returned.
pub fn export_pair(
    directory: &Path,
    token: &str,
    decks: &[SavedDeck],
    text: &str,
) -> Result<(PathBuf, PathBuf), String> {
    if token.is_empty() || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("无效的导出标识".into());
    }
    let bytes = backup_bytes(decks)?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err("可读文本超过 16 MiB".into());
    }
    fs::create_dir_all(directory).map_err(|e| error(directory, e))?;
    let folder = directory.join(format!("deck-backup-{token}"));
    fs::create_dir(&folder).map_err(|e| error(&folder, e))?;
    let json = folder.join("decks.json");
    let txt = folder.join("decks.txt");
    let outcome = (|| {
        atomic_write(&json, &bytes, || Ok(())).map_err(|e| error(&json, e))?;
        atomic_write(&txt, text.as_bytes(), || Ok(())).map_err(|e| error(&txt, e))?;
        // Verify the serialized grammar before reporting a successful backup.
        read_backup(&json)?;
        Ok((json.clone(), txt.clone()))
    })();
    if outcome.is_err() {
        let _ = fs::remove_file(json);
        let _ = fs::remove_file(txt);
        let _ = fs::remove_dir(folder);
    }
    outcome
}

#[cfg(test)]
mod tests;

mod folders;
pub use folders::DeckFolders;
