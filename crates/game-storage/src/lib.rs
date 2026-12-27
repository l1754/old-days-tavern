//! Bounded, versioned all-information files. Never expose these DTOs to normal IPC.
pub mod deck_library;

use game_engine::{FullReplay, Game};
use game_model::ContentCatalog;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_STEPS: usize = 20_000;
const FORMAT: &str = "classic-tavern-full-information";
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileKind {
    Save,
    Replay,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    kind: FileKind,
    replay: FullReplay,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    format: String,
    schema_version: u32,
    checksum: String,
    payload: Payload,
}

#[derive(Debug)]
pub enum StorageError {
    Io(std::io::Error),
    TooLarge,
    InvalidFormat,
    UnsupportedFormat,
    WrongKind,
    ChecksumMismatch,
    MissingContent,
    IncompatibleOrDamagedReplay,
}
impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "文件读写失败：{e}"),
            Self::TooLarge => write!(f, "文件或操作数超过上限"),
            Self::InvalidFormat => write!(f, "文件格式错误或不完整"),
            Self::UnsupportedFormat => write!(f, "不支持此文件版本"),
            Self::WrongKind => write!(f, "文件类型不匹配"),
            Self::ChecksumMismatch => write!(f, "文件校验失败，可能已经损坏"),
            Self::MissingContent => write!(f, "缺少文件要求的精确历史内容包"),
            Self::IncompatibleOrDamagedReplay => {
                write!(f, "内容或规则版本不兼容，或操作记录已损坏")
            }
        }
    }
}
impl std::error::Error for StorageError {}
impl From<std::io::Error> for StorageError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

fn checksum(payload: &Payload) -> Result<String, StorageError> {
    let bytes = serde_json::to_vec(payload).map_err(|_| StorageError::InvalidFormat)?;
    Ok(format!("sha256:{:x}", Sha256::digest(bytes)))
}
fn validate(replay: &FullReplay, content: Arc<ContentCatalog>) -> Result<Game, StorageError> {
    if replay.steps.len() > MAX_STEPS {
        return Err(StorageError::TooLarge);
    }
    for step in &replay.steps {
        if step.request.expected_revision.len() > 20 || step.digest.len() != 71 {
            return Err(StorageError::InvalidFormat);
        }
        if let game_model::Action::Mulligan { cards } = &step.request.action {
            if cards.len() > 4 {
                return Err(StorageError::InvalidFormat);
            }
        }
    }
    replay
        .replay(content)
        .map_err(|_| StorageError::IncompatibleOrDamagedReplay)
}

/// Validates compatibility and every stable digest before returning any restored state.
pub fn decode(
    bytes: &[u8],
    kind: FileKind,
    content: Arc<ContentCatalog>,
) -> Result<FullReplay, StorageError> {
    decode_resolved(bytes, kind, |_| Some(content))
}
fn decode_resolved(
    bytes: &[u8],
    kind: FileKind,
    resolve: impl FnOnce(&game_model::ReleaseIdentity) -> Option<Arc<ContentCatalog>>,
) -> Result<FullReplay, StorageError> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(StorageError::TooLarge);
    }
    let envelope: Envelope =
        serde_json::from_slice(bytes).map_err(|_| StorageError::InvalidFormat)?;
    if envelope.format != FORMAT || envelope.schema_version != 1 {
        return Err(StorageError::UnsupportedFormat);
    }
    if envelope.payload.kind != kind {
        return Err(StorageError::WrongKind);
    }
    if checksum(&envelope.payload)? != envelope.checksum {
        return Err(StorageError::ChecksumMismatch);
    }
    let content = resolve(&envelope.payload.replay.release).ok_or(StorageError::MissingContent)?;
    validate(&envelope.payload.replay, content)?;
    Ok(envelope.payload.replay)
}
pub fn decode_with_catalogs(
    bytes: &[u8],
    kind: FileKind,
    catalogs: &[Arc<ContentCatalog>],
) -> Result<FullReplay, StorageError> {
    decode_resolved(bytes, kind, |release| {
        catalogs.iter().find(|c| c.identity() == release).cloned()
    })
}
pub fn load_with_catalogs(
    path: &Path,
    kind: FileKind,
    catalogs: &[Arc<ContentCatalog>],
) -> Result<FullReplay, StorageError> {
    decode_with_catalogs(&read_bounded(path)?, kind, catalogs)
}
pub fn encode(
    replay: &FullReplay,
    kind: FileKind,
    content: Arc<ContentCatalog>,
) -> Result<Vec<u8>, StorageError> {
    validate(replay, content)?;
    let payload = Payload {
        kind,
        replay: replay.clone(),
    };
    let checksum = checksum(&payload)?;
    let envelope = Envelope {
        format: FORMAT.into(),
        schema_version: 1,
        checksum,
        payload,
    };
    let bytes = serde_json::to_vec(&envelope).map_err(|_| StorageError::InvalidFormat)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(StorageError::TooLarge);
    }
    Ok(bytes)
}
fn read_bounded(path: &Path) -> Result<Vec<u8>, StorageError> {
    let file = File::open(path)?;
    if file.metadata()?.len() > MAX_FILE_BYTES {
        return Err(StorageError::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(StorageError::TooLarge);
    }
    Ok(bytes)
}
pub fn load(
    path: &Path,
    kind: FileKind,
    content: Arc<ContentCatalog>,
) -> Result<FullReplay, StorageError> {
    decode(&read_bounded(path)?, kind, content)
}
pub fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    PathBuf::from(name)
}

fn atomic_write(
    path: &Path,
    bytes: &[u8],
    before_replace: impl FnOnce() -> std::io::Result<()>,
) -> Result<(), StorageError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(format!(
        ".{}-{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let temp = PathBuf::from(tmp_name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        before_replace()?;
        // Same-directory rename replaces the destination atomically on Windows/Unix.
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(StorageError::Io)
}
/// Keep the previous valid generation; writers share an OS lock per slot.
pub fn save(
    path: &Path,
    replay: &FullReplay,
    kind: FileKind,
    content: Arc<ContentCatalog>,
) -> Result<(), StorageError> {
    let bytes = encode(replay, kind, content.clone())?;
    save_encoded(path, &bytes, |previous| {
        decode(previous, kind, content).map(|_| ())
    })
}
pub fn save_with_catalogs(
    path: &Path,
    replay: &FullReplay,
    kind: FileKind,
    catalogs: &[Arc<ContentCatalog>],
) -> Result<(), StorageError> {
    let content = catalogs
        .iter()
        .find(|c| c.identity() == &replay.release)
        .cloned()
        .ok_or(StorageError::MissingContent)?;
    let bytes = encode(replay, kind, content)?;
    save_encoded(path, &bytes, |previous| {
        decode_with_catalogs(previous, kind, catalogs).map(|_| ())
    })
}
fn save_encoded(
    path: &Path,
    bytes: &[u8],
    validate_previous: impl FnOnce(&[u8]) -> Result<(), StorageError>,
) -> Result<(), StorageError> {
    let _lock = lock_slot(path)?;
    match read_bounded(path) {
        Ok(previous) => {
            validate_previous(&previous)?;
            atomic_write(&backup_path(path), &previous, || Ok(()))?;
        }
        Err(StorageError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    atomic_write(path, bytes, || Ok(()))
}

fn lock_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".lock");
    name.into()
}
fn lock_slot(path: &Path) -> Result<File, StorageError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    // Keep this companion file: deleting it could split writers across two locks.
    // The OS releases the lock when this handle (or its process) closes.
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path(path))?;
    file.lock()?;
    Ok(file)
}

/// One user-saved deck. Cards are stored as stable content IDs, never as
/// resolved definitions, so an old deck keeps its exact list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedDeck {
    pub id: String,
    pub name: String,
    pub release_id: String,
    pub class: String,
    pub cards: Vec<String>,
}
pub const MAX_DECKS: usize = 100;
pub const MAX_DECK_CARDS: usize = 30;
/// A missing deck file is an empty library, not an error.
pub fn load_decks(path: &Path) -> Result<Vec<SavedDeck>, StorageError> {
    match read_bounded(path) {
        Ok(bytes) => {
            let decks: Vec<SavedDeck> =
                serde_json::from_slice(&bytes).map_err(|_| StorageError::InvalidFormat)?;
            if decks.len() > MAX_DECKS
                || decks.iter().any(|deck| {
                    deck.name.trim().is_empty()
                        || deck.cards.len() != MAX_DECK_CARDS
                        || deck.cards.iter().any(|card| card.is_empty())
                })
            {
                return Err(StorageError::InvalidFormat);
            }
            Ok(decks)
        }
        Err(StorageError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}
pub fn save_decks(path: &Path, decks: &[SavedDeck]) -> Result<(), StorageError> {
    if decks.len() > MAX_DECKS {
        return Err(StorageError::TooLarge);
    }
    let bytes = serde_json::to_vec_pretty(decks).map_err(|_| StorageError::InvalidFormat)?;
    let _lock = lock_slot(path)?;
    atomic_write(path, &bytes, || Ok(()))
}

#[test]
fn saved_decks_roundtrip_and_reject_bad_shapes() {
    let dir = std::env::temp_dir().join(format!(
        "tavern-decks-{}-{}",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let path = dir.join("decks.json");
    assert_eq!(load_decks(&path).unwrap(), Vec::new());
    let deck = SavedDeck {
        id: "d1".into(),
        name: "武器战".into(),
        release_id: "classic-4944-classes-v21".into(),
        class: "Warrior".into(),
        cards: (0..30).map(|i| format!("CS2_{i:03}")).collect(),
    };
    save_decks(&path, std::slice::from_ref(&deck)).unwrap();
    assert_eq!(load_decks(&path).unwrap(), vec![deck.clone()]);
    let mut short = deck.clone();
    short.cards.truncate(29);
    save_decks(&path, &[short]).unwrap();
    assert!(matches!(
        load_decks(&path),
        Err(StorageError::InvalidFormat)
    ));
    let _ = fs::remove_dir_all(dir);
}

#[cfg(test)]
mod classic_v43_storage_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use game_engine::GameConfig;
    use game_model::*;
    #[test]
    fn independent_writers_share_slot_lock_and_preserve_backup() {
        let (content, mut game, mut replay) = fixture();
        let dir = std::env::temp_dir().join(format!(
            "tavern-lock-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let path = dir.join("存档.json");
        save(&path, &replay, FileKind::Save, content.clone()).unwrap();
        let previous = fs::read(&path).unwrap();
        replay
            .apply_and_record(&mut game, PlayerId::One, Action::Mulligan { cards: vec![] })
            .unwrap();
        let guard = lock_slot(&path).unwrap();
        let independent = OpenOptions::new()
            .read(true)
            .write(true)
            .open(lock_path(&path))
            .unwrap();
        assert!(matches!(
            independent.try_lock(),
            Err(std::fs::TryLockError::WouldBlock)
        ));
        drop(independent);
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let next_path = path.clone();
        let next_content = content.clone();
        let next_replay = replay.clone();
        let writer = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            let result = save(&next_path, &next_replay, FileKind::Save, next_content);
            done_tx.send(result).unwrap();
        });
        started_rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        assert!(matches!(
            done_rx.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        ));
        assert_eq!(fs::read(&path).unwrap(), previous);
        drop(guard);
        done_rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .unwrap();
        writer.join().unwrap();
        assert_eq!(load(&path, FileKind::Save, content).unwrap(), replay);
        assert_eq!(fs::read(backup_path(&path)).unwrap(), previous);
        fs::remove_file(&path).unwrap();
        fs::remove_file(backup_path(&path)).unwrap();
        fs::remove_file(lock_path(&path)).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn v39_tracking_save_load_pending_choice_and_resume_with_same_digest() {
        let content = Arc::new(game_content::classic_classes_v39().unwrap());
        let classes = [Class::Hunter; 2];
        let (config, mut game) = (0..128)
            .find_map(|seed| {
                let config = GameConfig {
                    seed,
                    classes,
                    decks: classes.map(|class| {
                        game_content::fixed_deck_for("classic-4944-classes-v39", class).unwrap()
                    }),
                };
                let game = Game::new(content.clone(), config.clone()).unwrap();
                let active = game.observe(PlayerId::One).active_player;
                game.observe(active)
                    .hand
                    .iter()
                    .any(|card| card.card_id.0 == "DS1_184")
                    .then_some((config, game))
            })
            .expect("at least one opening Tracking hand");
        let mut replay = FullReplay::new(&game, config).unwrap();
        for actor in PlayerId::ALL {
            replay
                .apply_and_record(&mut game, actor, Action::Mulligan { cards: vec![] })
                .unwrap();
        }
        let actor = game.observe(PlayerId::One).active_player;
        let tracking = game
            .observe(actor)
            .hand
            .iter()
            .find(|c| c.card_id.0 == "DS1_184")
            .unwrap()
            .handle;
        replay
            .apply_and_record(
                &mut game,
                actor,
                Action::PlayCard {
                    card: tracking,
                    target: None,
                    position: None,
                    choice: None,
                },
            )
            .unwrap();
        let before = game.observe(actor);
        assert_eq!(before.tracking_candidates.len(), 3);
        let digest = game.full_information_digest();
        let dir = std::env::temp_dir().join(format!(
            "tracking-v39-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tracking-save.json");
        save(&path, &replay, FileKind::Save, content.clone()).unwrap();
        let loaded_replay =
            load_with_catalogs(&path, FileKind::Save, std::slice::from_ref(&content)).unwrap();
        let mut loaded = loaded_replay.replay(content.clone()).unwrap();
        assert_eq!(loaded.full_information_digest(), digest);
        assert_eq!(loaded.observe(actor), before);
        let chosen = Action::ChooseTracking {
            card: before.tracking_candidates[2].handle,
        };
        let mut resumed_replay = loaded_replay;
        resumed_replay
            .apply_and_record(&mut loaded, actor, chosen.clone())
            .unwrap();
        replay.apply_and_record(&mut game, actor, chosen).unwrap();
        assert_eq!(
            loaded.full_information_digest(),
            game.full_information_digest()
        );
        assert_eq!(
            resumed_replay
                .replay(content)
                .unwrap()
                .full_information_digest(),
            game.full_information_digest()
        );
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(lock_path(&path));
        let _ = fs::remove_dir(&dir);
    }
    #[test]
    fn v41_freezing_real_file_save_load_replay_and_resume() {
        let content = Arc::new(game_content::classic_classes_v41().unwrap());
        let mut checkpoint = None;
        for seed in 0..32 {
            let classes = [Class::Hunter; 2];
            let config = GameConfig {
                seed,
                classes,
                decks: classes
                    .map(|c| game_content::fixed_deck_for("classic-4944-classes-v41", c).unwrap()),
            };
            let mut game = Game::new(content.clone(), config.clone()).unwrap();
            let mut replay = FullReplay::new(&game, config).unwrap();
            for actor in PlayerId::ALL {
                replay
                    .apply_and_record(&mut game, actor, Action::Mulligan { cards: vec![] })
                    .unwrap();
            }
            for _ in 0..300 {
                let active = game.observe(PlayerId::One).active_player;
                let view = game.observe(active);
                if view.outcome.is_some() {
                    break;
                }
                let freeze=view.legal_actions.iter().find(|l|matches!(l.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_611")));
                let attack = if !view.players[active.other().index()].secrets.is_empty() {
                    view.legal_actions.iter().find(|l| {
                        matches!(
                            l.action,
                            Action::Attack {
                                attacker: game_model::Target::Minion(_),
                                ..
                            }
                        )
                    })
                } else {
                    None
                };
                let minion = if view.players[active.index()].board.len() < 2 {
                    view.legal_actions.iter().find(|l|matches!(l.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&content.card(&c.card_id).unwrap().kind==game_model::CardKind::Minion)))
                } else {
                    None
                };
                let action = attack
                    .or(freeze)
                    .or(minion)
                    .map_or(Action::EndTurn, |l| l.action.clone());
                replay.apply_and_record(&mut game, active, action).unwrap();
                if PlayerId::ALL
                    .iter()
                    .any(|p| game.observe(*p).hand.iter().any(|c| c.cost_increase > 0))
                {
                    checkpoint = Some((game, replay));
                    break;
                }
            }
            if checkpoint.is_some() {
                break;
            }
        }
        let (mut game, mut replay) =
            checkpoint.expect("cooperative legal game reaches Freezing return");
        let dir = std::env::temp_dir().join(format!(
            "tavern-v41-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let path = dir.join("freezing.json");
        let before = game.full_information_digest();
        save(&path, &replay, FileKind::Save, content.clone()).unwrap();
        let mut loaded_replay = load(&path, FileKind::Save, content.clone()).unwrap();
        let mut loaded = loaded_replay.replay(content.clone()).unwrap();
        assert_eq!(loaded.full_information_digest(), before);
        for p in PlayerId::ALL {
            assert_eq!(loaded.observe(p), game.observe(p));
        }
        let active = game.observe(PlayerId::One).active_player;
        loaded_replay
            .apply_and_record(&mut loaded, active, Action::EndTurn)
            .unwrap();
        replay
            .apply_and_record(&mut game, active, Action::EndTurn)
            .unwrap();
        assert_eq!(
            loaded.full_information_digest(),
            game.full_information_digest()
        );
        assert_eq!(
            loaded_replay
                .replay(content)
                .unwrap()
                .full_information_digest(),
            game.full_information_digest()
        );
        fs::remove_file(&path).unwrap();
        fs::remove_file(lock_path(&path)).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn v42_bow_real_file_save_load_replay_and_resume() {
        let content = Arc::new(game_content::classic_classes_v42().unwrap());
        let mut checkpoint = None;
        for seed in 0..32 {
            let classes = [Class::Hunter; 2];
            let config = GameConfig {
                seed,
                classes,
                decks: classes
                    .map(|c| game_content::fixed_deck_for("classic-4944-classes-v42", c).unwrap()),
            };
            let mut game = Game::new(content.clone(), config.clone()).unwrap();
            let mut replay = FullReplay::new(&game, config).unwrap();
            for actor in PlayerId::ALL {
                replay
                    .apply_and_record(&mut game, actor, Action::Mulligan { cards: vec![] })
                    .unwrap();
            }
            for _ in 0..300 {
                let active = game.observe(PlayerId::One).active_player;
                let view = game.observe(active);
                if view.outcome.is_some() {
                    break;
                }
                let bow=view.legal_actions.iter().find(|l|matches!(l.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_536")));
                let freeze=view.legal_actions.iter().find(|l|matches!(l.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&matches!(c.card_id.0.as_str(),"EX1_611"|"EX1_610"|"EX1_609"))));
                let attack = if !view.players[active.other().index()].secrets.is_empty() {
                    view.legal_actions.iter().find(|l| {
                        matches!(
                            l.action,
                            Action::Attack {
                                attacker: game_model::Target::Minion(_),
                                ..
                            }
                        )
                    })
                } else {
                    None
                };
                let minion = if view.players[active.index()].board.len() < 2 {
                    view.legal_actions.iter().find(|l|matches!(l.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&content.card(&c.card_id).unwrap().kind==game_model::CardKind::Minion)))
                } else {
                    None
                };
                let action = attack
                    .or(bow)
                    .or(freeze)
                    .or(minion)
                    .map_or(Action::EndTurn, |l| l.action.clone());
                replay.apply_and_record(&mut game, active, action).unwrap();
                if PlayerId::ALL.iter().any(|p| {
                    game.observe(*p).players[p.index()]
                        .weapon
                        .as_ref()
                        .is_some_and(|w| w.card_id.0 == "EX1_536" && w.durability > 2)
                }) {
                    checkpoint = Some((game, replay));
                    break;
                }
            }
            if checkpoint.is_some() {
                break;
            }
        }
        let (mut game, mut replay) =
            checkpoint.expect("cooperative legal game reaches a Bow reveal checkpoint");
        let dir = std::env::temp_dir().join(format!(
            "tavern-v42-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let path = dir.join("bow.json");
        let before = game.full_information_digest();
        save(&path, &replay, FileKind::Save, content.clone()).unwrap();
        let mut loaded_replay = load(&path, FileKind::Save, content.clone()).unwrap();
        let mut loaded = loaded_replay.replay(content.clone()).unwrap();
        assert_eq!(loaded.full_information_digest(), before);
        for p in PlayerId::ALL {
            assert_eq!(loaded.observe(p), game.observe(p));
        }
        let active = game.observe(PlayerId::One).active_player;
        loaded_replay
            .apply_and_record(&mut loaded, active, Action::EndTurn)
            .unwrap();
        replay
            .apply_and_record(&mut game, active, Action::EndTurn)
            .unwrap();
        assert_eq!(
            loaded.full_information_digest(),
            game.full_information_digest()
        );
        assert_eq!(
            loaded_replay
                .replay(content)
                .unwrap()
                .full_information_digest(),
            game.full_information_digest()
        );
        fs::remove_file(&path).unwrap();
        fs::remove_file(lock_path(&path)).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    fn fixture() -> (Arc<ContentCatalog>, Game, FullReplay) {
        let content = Arc::new(game_content::classic_slice().unwrap());
        let config = GameConfig {
            seed: u64::MAX,
            classes: [Class::Mage, Class::Warrior],
            decks: [
                game_content::fixed_deck(Class::Mage).unwrap(),
                game_content::fixed_deck(Class::Warrior).unwrap(),
            ],
        };
        let game = Game::new(content.clone(), config.clone()).unwrap();
        let replay = FullReplay::new(&game, config).unwrap();
        (content, game, replay)
    }
    #[test]
    fn nine_class_catalog_roundtrips() {
        let content = Arc::new(game_content::classic_classes().unwrap());
        let config = GameConfig {
            seed: 20261021,
            classes: [Class::Mage, Class::Druid],
            decks: [
                game_content::fixed_deck_for(&content.identity().release_id, Class::Mage).unwrap(),
                game_content::fixed_deck_for(&content.identity().release_id, Class::Druid).unwrap(),
            ],
        };
        let mut game = Game::new(content.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&game, config).unwrap();
        for player in PlayerId::ALL {
            replay
                .apply_and_record(&mut game, player, Action::Mulligan { cards: vec![] })
                .unwrap();
        }
        let dir = std::env::temp_dir().join(format!(
            "tavern-classes-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let path = dir.join("classes.json");
        save(&path, &replay, FileKind::Save, content.clone()).unwrap();
        let loaded = load(&path, FileKind::Save, content.clone()).unwrap();
        let restored = loaded.replay(content.clone()).unwrap();
        assert_eq!(
            restored.full_information_digest(),
            game.full_information_digest()
        );
        assert_eq!(loaded.release, *content.identity());
        fs::remove_file(&path).unwrap();
        fs::remove_file(lock_path(&path)).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn exact_content_resolution_and_cross_snapshot_backup_restore() {
        let (old, _, old_replay) = fixture();
        let new = Arc::new(game_content::classic_expanded().unwrap());
        let config = GameConfig {
            seed: 42,
            classes: [Class::Mage, Class::Warrior],
            decks: [
                game_content::fixed_deck_for(&new.identity().release_id, Class::Mage).unwrap(),
                game_content::fixed_deck_for(&new.identity().release_id, Class::Warrior).unwrap(),
            ],
        };
        let game = Game::new(new.clone(), config.clone()).unwrap();
        let new_replay = FullReplay::new(&game, config).unwrap();
        let catalogs = vec![old.clone(), new.clone()];
        let old_bytes = encode(&old_replay, FileKind::Save, old.clone()).unwrap();
        assert_eq!(
            decode_with_catalogs(&old_bytes, FileKind::Save, &catalogs).unwrap(),
            old_replay
        );
        assert!(matches!(
            decode_with_catalogs(&old_bytes, FileKind::Save, &[new]),
            Err(StorageError::MissingContent)
        ));
        let dir = std::env::temp_dir().join(format!(
            "tavern-catalogs-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let path = dir.join("slot.json");
        save_with_catalogs(&path, &old_replay, FileKind::Save, &catalogs).unwrap();
        save_with_catalogs(&path, &new_replay, FileKind::Save, &catalogs).unwrap();
        assert_eq!(
            load_with_catalogs(&path, FileKind::Save, &catalogs).unwrap(),
            new_replay
        );
        assert_eq!(
            load_with_catalogs(&backup_path(&path), FileKind::Save, &catalogs).unwrap(),
            old_replay
        );
        fs::remove_file(&path).unwrap();
        fs::remove_file(backup_path(&path)).unwrap();
        fs::remove_file(lock_path(&path)).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn restore_mulligan_then_continue_with_identical_rng_and_digests() {
        for catalog in game_content::available_catalogs().unwrap() {
            let content = Arc::new(catalog);
            let config = GameConfig {
                seed: u64::MAX,
                classes: [Class::Mage, Class::Warrior],
                decks: [
                    game_content::fixed_deck_for(&content.identity().release_id, Class::Mage)
                        .unwrap(),
                    game_content::fixed_deck_for(&content.identity().release_id, Class::Warrior)
                        .unwrap(),
                ],
            };
            let mut original = Game::new(content.clone(), config.clone()).unwrap();
            let mut replay = FullReplay::new(&original, config).unwrap();
            let cards = original
                .observe(PlayerId::One)
                .hand
                .iter()
                .map(|c| c.handle)
                .collect();
            replay
                .apply_and_record(&mut original, PlayerId::One, Action::Mulligan { cards })
                .unwrap();
            let bytes = encode(&replay, FileKind::Save, content.clone()).unwrap();
            let loaded = decode(&bytes, FileKind::Save, content.clone()).unwrap();
            let mut restored = loaded.replay(content).unwrap();
            assert_eq!(
                original.full_information_digest(),
                restored.full_information_digest()
            );
            let mut count = 0;
            while original.phase() != Phase::Finished && count < 1000 {
                let p = if original.phase() == Phase::Mulligan {
                    PlayerId::Two
                } else {
                    original.active_player()
                };
                let a = original
                    .legal_actions(p)
                    .into_iter()
                    .find(|a| !matches!(a.action, Action::Concede))
                    .unwrap()
                    .action;
                let request = ActionRequest {
                    expected_revision: original.revision(),
                    action: a,
                };
                original.apply(p, request.clone()).unwrap();
                restored.apply(p, request).unwrap();
                assert_eq!(
                    original.full_information_digest(),
                    restored.full_information_digest()
                );
                count += 1;
            }
            assert_eq!(original.phase(), Phase::Finished);
        }
    }
    #[test]
    fn rejects_truncation_unknown_version_kind_checksum_and_incompatible_content() {
        let (content, _, replay) = fixture();
        let bytes = encode(&replay, FileKind::Save, content.clone()).unwrap();
        assert!(matches!(
            decode(&bytes[..bytes.len() / 2], FileKind::Save, content.clone()),
            Err(StorageError::InvalidFormat)
        ));
        assert!(matches!(
            decode(&bytes, FileKind::Replay, content.clone()),
            Err(StorageError::WrongKind)
        ));
        let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        json["schema_version"] = 99.into();
        assert!(matches!(
            decode(
                &serde_json::to_vec(&json).unwrap(),
                FileKind::Save,
                content.clone()
            ),
            Err(StorageError::UnsupportedFormat)
        ));
        json["schema_version"] = 1.into();
        json["payload"]["replay"]["config"]["seed"] = "10".into();
        assert!(matches!(
            decode(
                &serde_json::to_vec(&json).unwrap(),
                FileKind::Save,
                content.clone()
            ),
            Err(StorageError::ChecksumMismatch)
        ));
        let mut bad = replay.clone();
        bad.release.content_digest = "wrong".into();
        assert!(matches!(
            encode(&bad, FileKind::Save, content.clone()),
            Err(StorageError::IncompatibleOrDamagedReplay)
        ));
        let mut bad = replay;
        bad.semantics_version = "future".into();
        assert!(encode(&bad, FileKind::Save, content).is_err());
        assert!(matches!(
            decode(
                &vec![0; MAX_FILE_BYTES as usize + 1],
                FileKind::Save,
                fixture().0
            ),
            Err(StorageError::TooLarge)
        ));
    }
    #[test]
    fn failed_replace_preserves_previous_generation_and_backup() {
        let (content, mut game, mut replay) = fixture();
        let dir = std::env::temp_dir().join(format!(
            "tavern-storage-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let path = dir.join("存档.json");
        save(&path, &replay, FileKind::Save, content.clone()).unwrap();
        let old = fs::read(&path).unwrap();
        replay
            .apply_and_record(&mut game, PlayerId::One, Action::Mulligan { cards: vec![] })
            .unwrap();
        save(&path, &replay, FileKind::Save, content.clone()).unwrap();
        assert_eq!(fs::read(backup_path(&path)).unwrap(), old);
        let current = fs::read(&path).unwrap();
        assert!(
            atomic_write(&path, b"interrupted", || Err(std::io::Error::other(
                "injected disk failure"
            )))
            .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), current);
        assert_eq!(
            load(&path, FileKind::Save, content.clone()).unwrap(),
            replay
        );
        fs::write(&path, b"truncated").unwrap();
        assert!(load(&path, FileKind::Save, content.clone()).is_err());
        assert_eq!(
            load(&backup_path(&path), FileKind::Save, content)
                .unwrap()
                .steps
                .len(),
            0
        );
        // Only these explicitly created files are removed; never recursive cleanup.
        fs::remove_file(&path).unwrap();
        fs::remove_file(backup_path(&path)).unwrap();
        fs::remove_file(lock_path(&path)).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
