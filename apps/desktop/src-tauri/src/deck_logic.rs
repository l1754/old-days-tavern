//! Pure deck DTO/path/display logic, shared by native commands and headless tests.
use game_model::{CardId, Class, ContentCatalog};
use game_storage::{
    deck_library::{DeckLibrary, LibrarySnapshot},
    SavedDeck,
};
use serde::Serialize;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) const SEEDED_RELEASE: &str = "classic-4944-classes-v48";

/// Only an absent choice uses the current default; explicit historical IDs stay exact.
pub(super) fn requested_release(id: Option<&str>) -> &str {
    id.unwrap_or(SEEDED_RELEASE)
}

#[cfg(test)]
#[test]
fn missing_release_uses_current_but_explicit_history_is_preserved() {
    assert_eq!(requested_release(None), "classic-4944-classes-v48");
    assert_eq!(
        requested_release(Some("classic-4944-classes-v47")),
        "classic-4944-classes-v47"
    );
    for id in [
        "classic-4944-classes-v46",
        "classic-4944-classes-v45",
        "classic-4944-classes-v44",
        "classic-4944-classes-v43",
        "classic-4944-slice-v1",
    ] {
        assert_eq!(requested_release(Some(id)), id);
    }
}

#[derive(Serialize)]
pub(super) struct SavedDeckView {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) release_id: String,
    pub(super) class: Class,
    pub(super) cards: Vec<CardId>,
}
pub(super) fn class_name(class: Class) -> String {
    serde_json::to_value(class)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| "Mage".into())
}
/// Pure path resolver, testable without touching the real environment or users.
fn normalized_path(path: &Path) -> String {
    let value = path
        .to_string_lossy()
        .replace(char::from(92), "/")
        .to_lowercase();
    let value = value.strip_prefix("//?/").unwrap_or(&value);
    let mut parts = Vec::new();
    for part in value.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}
fn allowed_legacy_root(root: &Path, excluded: &[PathBuf]) -> bool {
    let normalized = normalized_path(root);
    if normalized
        .split('/')
        .any(|part| part == "local.classic.tavern")
    {
        return false;
    }
    !excluded.iter().any(|path| {
        let prefix = normalized_path(path);
        normalized == prefix || normalized.starts_with(&(prefix + "/"))
    })
}
fn excluded_legacy_roots() -> Vec<PathBuf> {
    dirs::home_dir()
        .map(|home| home.join("炉石传说"))
        .into_iter()
        .collect()
}

pub(super) fn allowed_deck_directory(path: &Path) -> bool {
    let excluded = excluded_legacy_roots();
    if path.parent().is_none()
        || !allowed_legacy_root(path, &excluded)
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return false;
    }
    // Check existing ancestors as well, including junctions to excluded locations.
    for ancestor in path.ancestors() {
        match ancestor.canonicalize() {
            Ok(actual) => return allowed_legacy_root(&actual, &excluded),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return false,
        }
    }
    false
}
pub(super) fn resolve_library(
    appdata: Option<PathBuf>,
    legacy_roots: Vec<PathBuf>,
) -> Result<DeckLibrary, String> {
    resolve_library_excluding(appdata, legacy_roots, &excluded_legacy_roots())
}
fn resolve_library_excluding(
    appdata: Option<PathBuf>,
    legacy_roots: Vec<PathBuf>,
    excluded: &[PathBuf],
) -> Result<DeckLibrary, String> {
    let appdata = appdata
        .filter(|p| p.is_absolute())
        .ok_or("无法确定卡组库目录：APPDATA 未设置或不是绝对路径；未回退到临时目录")?;
    if !allowed_legacy_root(&appdata, excluded) {
        return Err("APPDATA 指向被排除的旧项目或旧应用目录；拒绝访问".into());
    }
    let directory = appdata.join("OldDays Hearthstone").join("decks");
    let mut legacy_files = Vec::new();
    for root in legacy_roots {
        if root.is_absolute() && allowed_legacy_root(&root, excluded) {
            let path = root.join("decks.json");
            if !legacy_files.contains(&path) {
                legacy_files.push(path);
            }
        }
    }
    Ok(DeckLibrary {
        directory,
        legacy_files,
    })
}

pub(super) fn live_presets(release: &str) -> Result<Vec<game_content::PresetDeck>, String> {
    if !matches!(
        release,
        SEEDED_RELEASE | game_content::NAXX_RELEASE | game_content::GVG_RELEASE
    ) {
        return game_content::preset_decks_for(release);
    }
    type Pool = std::collections::BTreeMap<String, Vec<game_content::PresetDeck>>;
    static POOL: std::sync::OnceLock<Result<Pool, String>> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../content/decks/cn-ladder.json"))
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(Clone::clone)?
    .get(release)
    .cloned()
    .ok_or_else(|| format!("缺少国服预设 {release}"))
}

pub(super) fn seeds(catalogs: &[Arc<ContentCatalog>]) -> Result<Vec<SavedDeck>, String> {
    collect_seeds(catalogs, live_presets)
}
pub(super) fn retired(catalogs: &[Arc<ContentCatalog>]) -> Result<Vec<SavedDeck>, String> {
    collect_seeds(catalogs, game_content::preset_decks_for)
}
fn collect_seeds(
    catalogs: &[Arc<ContentCatalog>],
    loader: fn(&str) -> Result<Vec<game_content::PresetDeck>, String>,
) -> Result<Vec<SavedDeck>, String> {
    let mut seeds = vec![];
    for release in [
        SEEDED_RELEASE,
        game_content::NAXX_RELEASE,
        game_content::GVG_RELEASE,
    ] {
        let Some(content) = catalogs.iter().find(|c| c.identity().release_id == release) else {
            continue;
        };
        for preset in loader(release)? {
            if !game_engine::inspect_deck(content, preset.class, &preset.cards).is_empty() {
                return Err(format!("内置卡组 {} 不合法", preset.id));
            }
            seeds.push(SavedDeck {
                id: format!("builtin-{release}-{}", preset.id),
                name: preset.name,
                release_id: release.into(),
                class: class_name(preset.class),
                cards: preset.cards.into_iter().map(|c| c.0).collect(),
            });
        }
    }
    Ok(seeds)
}
pub(super) fn compatible_views(decks: Vec<SavedDeck>) -> Vec<SavedDeckView> {
    decks
        .into_iter()
        .filter_map(|d| {
            Some(SavedDeckView {
                class: serde_json::from_value(serde_json::Value::String(d.class)).ok()?,
                id: d.id,
                name: d.name,
                release_id: d.release_id,
                cards: d.cards.into_iter().map(CardId).collect(),
            })
        })
        .collect()
}

#[derive(Serialize)]
pub(super) struct LibraryEntry {
    pub(super) deck: SavedDeck,
    pub(super) usable: bool,
    pub(super) problem: Option<String>,
}
#[derive(Serialize)]
pub(super) struct LibraryInfo {
    pub(super) directory: String,
    pub(super) exports_directory: String,
    pub(super) entries: Vec<LibraryEntry>,
    pub(super) notices: Vec<String>,
}

// Each group starts with the exact record the player chose to keep.
pub(super) fn duplicate_ids(
    decks: &[SavedDeck],
    groups: &[Vec<SavedDeck>],
) -> Result<std::collections::BTreeSet<String>, String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut remove = std::collections::BTreeSet::new();
    if groups.is_empty() {
        return Err("没有重复卡组".into());
    }
    for group in groups {
        if group.len() < 2 {
            return Err("重复组缺少保留项或副本".into());
        }
        let keep = &group[0];
        let mut cards = keep.cards.clone();
        cards.sort();
        for item in group {
            if !seen.insert(&item.id) || !decks.contains(item) {
                return Err("卡组库已变化，请刷新后重试".into());
            }
            let mut other = item.cards.clone();
            other.sort();
            if item.class != keep.class || item.release_id != keep.release_id || other != cards {
                return Err("仅可清理同卡池、同职业且卡牌数量完全相同的副本".into());
            }
            if item.id != keep.id {
                remove.insert(item.id.clone());
            }
        }
    }
    Ok(remove)
}

pub(super) fn deck_problem(deck: &SavedDeck, catalogs: &[Arc<ContentCatalog>]) -> Option<String> {
    let class: Class = match serde_json::from_value(serde_json::Value::String(deck.class.clone())) {
        Ok(class) => class,
        Err(_) => return Some(format!("未知职业 {}；原始数据已保留，可导出", deck.class)),
    };
    let Some(content) = catalogs
        .iter()
        .find(|c| c.identity().release_id == deck.release_id)
    else {
        return Some(format!(
            "缺少精确历史卡池 {}；未转换为当前卡池，原始数据已保留",
            deck.release_id
        ));
    };
    let cards: Vec<_> = deck.cards.iter().cloned().map(CardId).collect();
    let issues = game_engine::inspect_deck(content, class, &cards);
    if issues.is_empty() {
        None
    } else {
        Some(format!(
            "此卡组不符合所属历史卡池规则：{issues:?}；原始数据已保留"
        ))
    }
}
pub(super) fn info(
    store: &DeckLibrary,
    snapshot: LibrarySnapshot,
    catalogs: &[Arc<ContentCatalog>],
) -> LibraryInfo {
    LibraryInfo {
        directory: store.directory.to_string_lossy().into_owned(),
        exports_directory: store.exports_directory().to_string_lossy().into_owned(),
        entries: snapshot
            .decks
            .into_iter()
            .map(|deck| {
                let problem = deck_problem(&deck, catalogs);
                LibraryEntry {
                    usable: problem.is_none(),
                    problem,
                    deck,
                }
            })
            .collect(),
        notices: snapshot.notices,
    }
}

pub(super) fn selected_decks(
    decks: Vec<SavedDeck>,
    ids: Option<Vec<String>>,
) -> Result<Vec<SavedDeck>, String> {
    let Some(ids) = ids else {
        return Ok(decks);
    };
    let requested: BTreeSet<_> = ids.into_iter().collect();
    if requested.is_empty() {
        return Err("请选择要导出的卡组".into());
    }
    if requested
        .iter()
        .any(|id| !decks.iter().any(|d| &d.id == id))
    {
        return Err("部分卡组已不存在，请刷新列表后重试".into());
    }
    Ok(decks
        .into_iter()
        .filter(|d| requested.contains(&d.id))
        .collect())
}
pub(super) fn display_card_name(name: &str) -> String {
    name.replace('$', "")
}
pub(super) fn readable(decks: &[SavedDeck], catalogs: &[Arc<ContentCatalog>]) -> String {
    let mut text = String::from(
        "旧日酒馆 · 卡组备份说明
JSON 文件用于恢复；此文本仅供阅读，不包含对局或隐藏信息。

",
    );
    for deck in decks {
        text.push_str(&format!(
            "{}
ID: {}
历史卡池: {}
职业: {}
",
            deck.name, deck.id, deck.release_id, deck.class
        ));
        if let Some(problem) = deck_problem(deck, catalogs) {
            text.push_str(&format!(
                "注意: {problem}
"
            ));
        }
        let content = catalogs
            .iter()
            .find(|c| c.identity().release_id == deck.release_id);
        // Preserve card multiplicity/order and raw IDs; sanitize only displayed names.
        for id in &deck.cards {
            let name = content
                .and_then(|c| c.card(&CardId(id.clone())))
                .map(|c| display_card_name(&c.name));
            match name {
                Some(name) => text.push_str(&format!(
                    "- {name} [{id}]
"
                )),
                None => text.push_str(&format!(
                    "- [{id}]
"
                )),
            }
        }
        text.push('\n');
    }
    text
}

#[cfg(test)]
#[path = "deck_commands/tests.rs"]
mod tests;
