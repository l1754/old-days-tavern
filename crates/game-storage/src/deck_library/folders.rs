//! Single-deck files use the existing portable backup grammar. The only
//! shared metadata is the migration and built-in seed ledger.
use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const ERAS: &[(&str, &str)] = &[
    ("classic", "经典"),
    ("naxx", "纳克萨玛斯"),
    ("gvg", "地精大战侏儒"),
    ("brm", "黑石山"),
    ("tgt", "冠军的试炼"),
    ("", "其他版本"),
];
const CLASSES: &[(&str, &str)] = &[
    ("Druid", "德鲁伊"),
    ("Hunter", "猎人"),
    ("Mage", "法师"),
    ("Paladin", "圣骑士"),
    ("Priest", "牧师"),
    ("Rogue", "潜行者"),
    ("Shaman", "萨满祭司"),
    ("Warlock", "术士"),
    ("Warrior", "战士"),
    ("", "其他职业"),
];

fn label<'a>(table: &[(&str, &'a str)], key: &str) -> &'a str {
    table
        .iter()
        .find(|(k, _)| *k == key || k.is_empty())
        .unwrap()
        .1
}
pub(super) fn deck_path(root: &Path, deck: &SavedDeck) -> PathBuf {
    let era = deck.release_id.split('-').next().unwrap_or_default();
    let name: String = deck
        .name
        .chars()
        .take(32)
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*."#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let tag = format!("{:x}", Sha256::digest(deck.id.as_bytes()));
    root.join(label(ERAS, era))
        .join(label(CLASSES, &deck.class))
        .join(format!("{}-{}.json", name.trim(), &tag[..16]))
}

fn plain(path: &Path) -> Result<bool, String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(error(path, e)),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(error(path, "不支持重解析点"));
        }
    }
    if meta.is_symlink() {
        return Err(error(path, "不支持符号链接"));
    }
    Ok(true)
}
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    plain(path)?;
    atomic_write(path, bytes, || Ok(())).map_err(|e| error(path, e))
}

type Files = BTreeMap<String, (SavedDeck, PathBuf)>;
fn scan(root: &Path, notices: &mut Vec<String>) -> Result<Files, String> {
    let mut files = Files::new();
    for (_, era) in ERAS {
        let group = root.join(era);
        if !plain(&group)? {
            continue;
        }
        for (_, class) in CLASSES {
            let dir = group.join(class);
            if !plain(&dir)? {
                continue;
            }
            let mut paths = fs::read_dir(&dir)
                .map_err(|e| error(&dir, e))?
                .map(|r| r.map(|e| e.path()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| error(&dir, e))?;
            paths.sort();
            for path in paths {
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
                {
                    continue;
                }
                let deck = match plain(&path).and_then(|_| read_backup(&path)) {
                    Ok(mut decks) if decks.len() == 1 => decks.pop().unwrap(),
                    Ok(_) => {
                        notices.push(error(&path, "仅识别单副卡组文件"));
                        continue;
                    }
                    Err(e) => {
                        notices.push(e);
                        continue;
                    }
                };
                if files.contains_key(&deck.id) {
                    notices.push(error(
                        &path,
                        "标识重复，未加载此副本。可使用导入功能保留冲突卡组",
                    ));
                    continue;
                }
                files.insert(deck.id.clone(), (deck, path));
                if files.len() > MAX_DECKS {
                    return Err(error(root, "卡组超过 100 副，请先移出多余文件"));
                }
            }
        }
    }
    Ok(files)
}

const INDEX_FORMAT: &str = "olddays-hearthstone-deck-folder";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    format: String,
    schema_version: u32,
    seeded: BTreeSet<String>,
}

/// Lock the per-user location while selecting and using a library, then
/// lock the folder as well (two users can share the same directory).
pub struct DeckFolders {
    pub store: DeckLibrary,
    settings: PathBuf,
    _guard: fs::File,
}
impl DeckFolders {
    pub fn open(
        old: &DeckLibrary,
        default: &Path,
        requested: Option<&Path>,
        seeds: &[SavedDeck],
        allowed: impl Fn(&Path) -> bool,
    ) -> Result<Self, String> {
        let settings = old.directory.join("deck-folder.json");
        let guard = lock_slot(&settings).map_err(|e| error(&settings, e))?;
        let configured: Option<PathBuf> = if plain(&settings)? {
            Some(
                serde_json::from_slice(&read_bounded(&settings).map_err(|e| error(&settings, e))?)
                    .map_err(|e| error(&settings, e))?,
            )
        } else {
            None
        };
        let current = configured.as_deref().unwrap_or(default);
        let target = requested.unwrap_or(current);
        let validate = |path: &Path| {
            if !path.is_absolute() || !allowed(path) || path == old.directory {
                return Err(error(path, "请选择允许的独立卡组目录"));
            }
            Ok(())
        };
        validate(target)?;
        let mut folders = Self {
            store: DeckLibrary {
                directory: current.into(),
                legacy_files: vec![],
            },
            settings,
            _guard: guard,
        };
        let destination = target.join("library.json");
        if requested.is_some() && target != current && plain(&destination)? {
            folders.store.directory = target.into();
            folders.snapshot(seeds)?;
        } else {
            validate(current)?;
            if configured.is_some() && !plain(&current.join("library.json"))? {
                return Err(error(
                    current,
                    "已配置的卡组目录不可用，请检查磁盘或切换至已有卡组库",
                ));
            }
            if !plain(&current.join("library.json"))? {
                let (_, lib, _) = old.load_sources(seeds)?;
                folders.initialize(lib)?;
            }
            if target != current {
                let source = folders.snapshot(seeds)?;
                if !source.notices.is_empty() {
                    return Err("源目录存在异常文件，请先检查卡组库提示".into());
                }
                let lib = Library {
                    seeded: folders.ledger()?.seeded,
                    decks: source.decks,
                    ..Library::default()
                };
                folders.store.directory = target.into();
                folders.initialize(lib)?;
            }
        }
        if configured.as_deref() != Some(target) {
            write(&folders.settings, &bounded_json(&target)?)?;
        }
        Ok(folders)
    }

    fn ledger(&self) -> Result<Index, String> {
        let path = self.store.directory.join("library.json");
        plain(&path)?;
        let ledger: Index =
            serde_json::from_slice(&read_bounded(&path).map_err(|e| error(&path, e))?)
                .map_err(|e| error(&path, e))?;
        if ledger.format != INDEX_FORMAT || ledger.schema_version != 1 {
            return Err(error(&path, "目录索引版本或格式不支持"));
        }
        Ok(ledger)
    }

    fn initialize(&self, mut lib: Library) -> Result<(), String> {
        let root = &self.store.directory;
        let path = root.join("library.json");
        let _lock = lock_slot(&path).map_err(|e| error(&path, e))?;
        if plain(&path)? {
            return Err(error(&path, "目标已初始化，请刷新后重试"));
        }
        let mut notices = vec![];
        let files = scan(root, &mut notices)?;
        if !notices.is_empty() {
            return Err(notices.join("\n"));
        }
        let mut decks: Vec<_> = files.values().map(|(d, _)| d.clone()).collect();
        for d in lib.decks.drain(..) {
            match files.get(&d.id) {
                Some((existing, _)) if *existing == d => continue,
                Some(_) => return Err(error(root, "目标存在同 ID 不同内容的卡组，请改用空目录")),
                None => decks.push(d),
            }
        }
        self.commit(&files, &decks)?;
        write(
            &path,
            &bounded_json(&Index {
                format: INDEX_FORMAT.into(),
                schema_version: 1,
                seeded: lib.seeded,
            })?,
        )
    }

    fn commit(&self, files: &Files, decks: &[SavedDeck]) -> Result<(), String> {
        validate_decks(decks, true)?;
        let mut changes = vec![];
        for deck in decks {
            if files.get(&deck.id).is_some_and(|(old, _)| old == deck) {
                continue;
            }
            let path = deck_path(&self.store.directory, deck);
            let existing = files.get(&deck.id).map(|(_, p)| p);
            if plain(&path)? && existing != Some(&path) {
                return Err(error(&path, "文件已存在，未覆盖"));
            }
            changes.push((path, backup_bytes(std::slice::from_ref(deck))?));
        }
        let mut obsolete = vec![];
        for (old, path) in files.values() {
            if decks.contains(old) {
                continue;
            }
            if read_backup(path)? != [old.clone()] {
                return Err(error(path, "文件被外部修改，请刷新"));
            }
            let backup = backup_path(path);
            write(&backup, &backup_bytes(std::slice::from_ref(old))?)?;
            if !changes.iter().any(|(new, _)| new == path) {
                obsolete.push(path)
            }
        }
        // Imports only add files. Roll back new files on a normal I/O failure.
        let mut added = Vec::new();
        let result = (|| {
            for (path, bytes) in &changes {
                let new = !plain(path)?;
                write(path, bytes)?;
                if new {
                    added.push(path)
                }
            }
            for path in obsolete {
                fs::remove_file(path).map_err(|e| error(path, e))?
            }
            Ok(())
        })();
        if result.is_err() {
            for path in added {
                fs::remove_file(path).map_err(|e| error(path, e))?
            }
        }
        result
    }

    /// Remove only unchanged factory copies, once per folder. Run before seeding
    /// so a full library can use the freed slots. Explicit reimports survive.
    pub fn retire_presets(&self, migration: &str, retired: &[SavedDeck]) -> Result<(), String> {
        self.migrate_once(migration, |decks| {
            decks.retain(|deck| !retired.contains(deck));
            Ok(())
        })
    }

    /// Hold the library lock across backup, migration and the per-folder marker.
    pub fn migrate_once(
        &self,
        migration: &str,
        change: impl FnOnce(&mut Vec<SavedDeck>) -> Result<(), String>,
    ) -> Result<(), String> {
        let root = &self.store.directory;
        let path = root.join("library.json");
        let _guard = lock_slot(&path).map_err(|e| error(&path, e))?;
        let mut ledger = self.ledger()?;
        if !ledger.seeded.insert(format!("migration-{migration}")) {
            return Ok(());
        }
        let files = scan(root, &mut Vec::new())?;
        let mut kept: Vec<_> = files.values().map(|(deck, _)| deck.clone()).collect();
        change(&mut kept)?;
        self.commit(&files, &kept)?;
        write(&path, &bounded_json(&ledger)?)
    }
    pub fn transaction<T>(
        &self,
        seeds: &[SavedDeck],
        change: impl FnOnce(&mut Vec<SavedDeck>) -> Result<T, String>,
    ) -> Result<(T, LibrarySnapshot), String> {
        let root = &self.store.directory;
        let path = root.join("library.json");
        let _guard = lock_slot(&path).map_err(|e| error(&path, e))?;
        let mut ledger = self.ledger()?;
        let mut notices = vec![];
        let files = scan(root, &mut notices)?;
        let mut decks: Vec<_> = files.values().map(|(d, _)| d.clone()).collect();
        let mut dirty = false;
        for seed in seeds {
            if ledger.seeded.insert(seed.id.clone()) {
                dirty = true;
                if !files.contains_key(&seed.id) && decks.len() < MAX_DECKS {
                    merge(&mut decks, std::slice::from_ref(seed))?;
                }
            }
        }
        let result = change(&mut decks)?;
        self.commit(&files, &decks)?;
        if dirty {
            write(&path, &bounded_json(&ledger)?)?
        }
        Ok((result, LibrarySnapshot { decks, notices }))
    }
    pub fn snapshot(&self, seeds: &[SavedDeck]) -> Result<LibrarySnapshot, String> {
        self.transaction(seeds, |_| Ok(())).map(|(_, s)| s)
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
