// Tauri already links this resource to the app bin, but not to lib unit tests.
// GNU embed-resource emits libresource.a as a COFF object, not an archive; its
// dylib-style lookup passes that object to the linker without rlib bundling.
#[cfg(all(test, target_os = "windows", target_env = "gnu"))]
#[link(name = "resource", kind = "dylib")]
extern "C" {}

mod battle_ai;
mod chatgpt;
mod deck_commands;
mod deck_logic;
mod deck_reader;
mod local_advisor;
mod model_api;
#[cfg(test)]
mod shaman_dto_tests;
mod vault;
use deck_logic::SEEDED_RELEASE;
use deck_logic::{class_name, SavedDeckView};

use game_ai::SearchAgent;
use game_engine::{GameConfig, ReplayCursor};
use game_model::{Action, CardDef, CardId, Class, ContentCatalog, DeckIssue, DeckRules, PlayerId};
use game_session::{Ack, Command, Session, Snapshot};
use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::Manager;

#[derive(Default)]
struct Controller {
    ai: battle_ai::Match,
    session: Option<Session>,
    cancel: Option<Arc<AtomicBool>>,
}
struct AppState {
    controller: Arc<Mutex<Controller>>,
    catalogs: Vec<Arc<ContentCatalog>>,
    deck_library: Result<game_storage::deck_library::DeckLibrary, String>,
    storage: Arc<Mutex<()>>,
    playback: Arc<Mutex<Option<ReplayCursor>>>,
}
#[derive(Serialize)]
struct ReleaseOption {
    historical_patch: String,
    date: String,
    status: String,
    id: String,
    name: String,
    description: String,
    cards: Vec<CardDef>,
    presets: Vec<DeckPreset>,
}
#[derive(Serialize)]
struct DeckPreset {
    rules: DeckRules,
    cards: Vec<CardId>,
}
#[derive(Serialize)]
struct DeckView {
    id: String,
    name: String,
    class: Class,
    cards: Vec<CardId>,
}
#[derive(Serialize)]
struct Bootstrap {
    app_version: &'static str,
    releases: Vec<ReleaseOption>,
    preset_decks: Vec<DeckView>,
    saved_decks: Vec<SavedDeckView>,
    deck_library_error: Option<String>,
}
fn catalog_for(
    catalogs: &[Arc<ContentCatalog>],
    release: &game_model::ReleaseIdentity,
) -> Result<Arc<ContentCatalog>, String> {
    catalogs
        .iter()
        .find(|c| c.identity() == release)
        .cloned()
        .ok_or_else(|| "缺少此对局要求的精确内容包".to_string())
}

#[cfg(test)]
fn seed_marker(path: &std::path::Path, id: &str) -> std::path::PathBuf {
    path.with_file_name(format!("decks.seeded.{id}"))
}

// Read before writing: a corrupt library must never be replaced by an empty one.
#[cfg(test)]
fn load_and_seed_decks(
    path: &std::path::Path,
    catalogs: &[Arc<ContentCatalog>],
) -> Result<Vec<game_storage::SavedDeck>, String> {
    let mut decks = game_storage::load_decks(path).map_err(|e| e.to_string())?;
    let Some(content) = catalogs
        .iter()
        .find(|c| c.identity().release_id == SEEDED_RELEASE)
    else {
        return Ok(decks);
    };
    let presets = deck_logic::live_presets(SEEDED_RELEASE)?;
    let mut handled = Vec::new();
    let mut changed = false;
    for preset in presets {
        let id = format!("builtin-{SEEDED_RELEASE}-{}", preset.id);
        let marker = seed_marker(path, &id);
        if marker.exists() {
            continue;
        }
        if decks.iter().any(|d| d.id == id) {
            handled.push((id, marker));
            continue;
        }
        let issues = game_engine::inspect_deck(content, preset.class, &preset.cards);
        if !issues.is_empty() {
            eprintln!("skip built-in deck {}: {issues:?}", preset.id);
            continue;
        }
        if decks.len() >= game_storage::MAX_DECKS {
            eprintln!("skip built-in deck {}: saved deck limit reached", preset.id);
            continue;
        }
        decks.push(game_storage::SavedDeck {
            id: id.clone(),
            name: preset.name,
            release_id: SEEDED_RELEASE.into(),
            class: class_name(preset.class),
            cards: preset.cards.into_iter().map(|c| c.0).collect(),
        });
        handled.push((id, marker));
        changed = true;
    }
    if changed {
        game_storage::save_decks(path, &decks).map_err(|e| e.to_string())?;
    }
    for (id, marker) in handled {
        // A separate marker survives deletion and leaves the five-field decks.json untouched.
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&marker)
        {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("无法记录内置牌组 {id} 的导入状态: {e}")),
        }
    }
    Ok(decks)
}

fn load_saved_decks(
    app: &tauri::AppHandle,
    state: &AppState,
) -> Result<Vec<SavedDeckView>, String> {
    let _ = app;
    deck_commands::list(state)
}
#[tauri::command]
fn set_paused(paused: bool, state: tauri::State<'_, AppState>) -> Result<Snapshot, String> {
    let mut guard = state
        .controller
        .lock()
        .map_err(|_| "会话不可用，请重新启动应用".to_string())?;
    if guard.ai.blocked {
        guard.ai.resume_after_block = !paused;
        return Ok(guard
            .session
            .as_ref()
            .ok_or("请先开始对局")?
            .snapshot(PlayerId::One));
    }
    let session = guard.session.as_mut().ok_or("请先开始对局")?;
    session.set_paused(paused);
    Ok(session.snapshot(PlayerId::One))
}
#[tauri::command]
fn poll_timer(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Option<Snapshot>, String> {
    let _ = &app;
    let mut guard = state.controller.lock().map_err(|_| "会话不可用")?;
    let configured = guard.ai.setup.is_some();
    if guard.ai.blocked {
        return Ok(None);
    }
    let Some(session) = guard.session.as_mut() else {
        return Ok(None);
    };
    if session.timer().paused
        || session.timer().remaining_ms > 0
        || (!configured
            && session.snapshot(PlayerId::One).observation.active_player != PlayerId::One)
    {
        return Ok(None);
    }
    let expired = session.expire_timeout();
    if expired.is_some() {
        let content = catalog_for(&state.catalogs, &session.full_replay().release)?;
        let cancel = Arc::new(AtomicBool::new(false));
        if let Some(old) = guard.cancel.replace(cancel.clone()) {
            old.store(true, Ordering::Release);
        }
        drop(guard);
        launch_computer(state.controller.clone(), content, cancel);
    }
    Ok(expired)
}

#[tauri::command]
fn bootstrap(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Bootstrap, String> {
    let preset_decks = deck_logic::live_presets(SEEDED_RELEASE)
        .unwrap_or_default()
        .into_iter()
        .map(|deck| DeckView {
            id: deck.id,
            name: deck.name,
            class: deck.class,
            cards: deck.cards,
        })
        .collect();
    // Keep directory recovery available even if a removable drive is offline.
    let (saved_decks, deck_library_error) = match load_saved_decks(&app, &state) {
        Ok(decks) => (decks, None),
        Err(message) => (vec![], Some(message)),
    };
    Ok(Bootstrap {
        app_version: env!("CARGO_PKG_VERSION"),
        preset_decks,
        saved_decks,
        deck_library_error,
        releases: state
            .catalogs
            .iter()
            .filter(|c| {
                state
                    .catalogs
                    .iter()
                    .find(|item| item.identity().release_id == c.identity().release_id)
                    .is_some_and(|first| Arc::ptr_eq(first, c))
            })
            .map(|content| ReleaseOption {
                historical_patch: content.manifest().historical_patch.clone(),
                date: content.manifest().date.clone(),
                status: content.manifest().status.clone(),
                id: content.identity().release_id.clone(),
                name: match content.identity().release_id.as_str() {
                    "classic-4944-weapon-break-v1" => "4944 · 武器克制/冻结实验小卡池",
                    "tgt-9786-weapon-break-v1" => "9786 · 冠军的试炼武器克制实验卡池",
                    "classic-4944-weapon-draw-v1" => "4944 · 哈里森武器抽牌实验小卡池",
                    "tgt-9786-weapon-draw-v1" => "9786 · 冠军的试炼武器抽牌实验卡池",
                    "classic-4944-deathrattle-v1" => "4944 · 亡语/哈里森实验小卡池",
                    "tgt-9786-deathrattle-v1" => "9786 · 冠军的试炼亡语实验卡池",
                    "classic-4944-summon-v1" => "4944 · 亡语召唤实验小卡池",
                    "tgt-9786-summon-v1" => "9786 · 冠军的试炼亡语召唤实验卡池",
                    "classic-4944-summon-v2" => "4944 · 亡语召唤 II 实验小卡池",
                    "tgt-9786-summon-v2" => "9786 · 冠军的试炼亡语召唤 II 实验卡池",
                    "tgt-9786-deathrattle-aoe-v1" => "9786 · 冠军的试炼亡语群伤实验卡池",
                    "tgt-9786-weapon-deathrattle-v1" => "9786 · 冠军的试炼武器亡语实验卡池",
                    "classic-4944-polymorph-v1" => "4944 · 变形术实验小卡池",
                    "tgt-9786-polymorph-v1" => "9786 · 冠军的试炼变形术实验卡池",
                    "tgt-9786-random-summon-v1" => "9786 · 冠军的试炼随机召唤实验卡池",
                    "tgt-9786-random-summon2-v1" => "9786 · 冠军的试炼随机召唤 II 实验卡池",
                    "tgt-9786-deathrattle-drawback-v1" => "9786 · 冠军的试炼亡语反噬实验卡池",
                    "classic-4944-control-v1" => "4944 · 控制权转移实验小卡池",
                    "tgt-9786-control-v1" => "9786 · 冠军的试炼控制权转移实验卡池",
                    "tgt-9786-deathrattle-pair-v1" => "9786 · 冠军的试炼亡语组合实验卡池",
                    "tgt-9786-resurrect-v1" => "9786 · 冠军的试炼亡语复活实验卡池",
                    "classic-4944-class-minion-v1" => "4944 · 职业随从（0.39旧元数据）",
                    "tgt-9786-class-minion-v1" => "9786 · 职业随从（0.39旧元数据）",
                    "classic-4944-class-minion-v2" => "4944 · 职业随从（稀有度修订）",
                    "tgt-9786-class-minion-v2" => "9786 · 职业随从（稀有度修订）",
                    "classic-4944-equip-v1" => "4944 · 装备战吼",
                    "tgt-9786-equip-v1" => "9786 · 装备战吼",
                    "classic-4944-class-spells-v1" => "4944 · 镜像与斩杀",
                    "tgt-9786-class-spells-v1" => "9786 · 镜像与斩杀",
                    "classic-4944-spell-trigger-v1" => "4944 · 施法加攻",
                    "tgt-9786-spell-trigger-v1" => "9786 · 施法加攻",
                    "classic-4944-giants-v1" => "4944 · 巨人",
                    "classic-4944-mountain-giant-v1" => "4944 · 山岭巨人",
                    "classic-4944-adjacent-taunt-v1" => "4944 · 邻位嘲讽",
                    "classic-4944-coldlight-v1" => "4944 · 寒光智者",
                    "classic-4944-warden-v1" => "4944 · 魔古山守望者",
                    "classic-4944-watcher-v1" => "4944 · 上古看守者",
                    "classic-4944-heroic-strike-v1" => "4944 · 英勇打击",
                    "classic-4944-upgrade-v1" => "4944 · 升级！",
                    "classic-4944-antonidas-v1" => "4944 · 安东尼达斯",
                    "tgt-9786-antonidas-v1" => "9786 · 安东尼达斯",
                    "classic-4944-classes-v1" => "4944 · 九职业框架（旧 v66 回放）",
                    "classic-4944-classes-v2" => "4944 · 九职业框架（修正回合结束时点）",
                    "classic-4944-classes-v3" => {
                        "4944 · 九职业框架（炎术师/教师/魔瘾者/拉格纳罗斯）"
                    }
                    "classic-4944-classes-v4" => "4944 · 九职业框架（攻城车/帕格/末日预言者）",
                    "classic-4944-classes-v5" => "4944 · 九职业框架（法力怨魂/风险投资公司雇佣兵）",
                    "classic-4944-classes-v6" => "4944 · 九职业框架（血骑士/银色侍从配合）",
                    "classic-4944-classes-v7" => "4944 · 九职业框架（圣光护卫者/奥秘守护者）",
                    "classic-4944-classes-v8" => "4944 · 九职业框架（伊利丹/恶毒铁匠）",
                    "classic-4944-classes-v9" => "4944 · 九职业框架（精神控制技师/年迈的法师）",
                    "classic-4944-classes-v10" => "4944 · 九职业框架（疯狂投弹者）",
                    "classic-4944-classes-v11" => "4944 · 九职业框架（死亡之翼/穆克拉）",
                    "classic-4944-classes-v12" => "4944 · 九职业框架（报警机器人/腐肉食尸鬼）",
                    "classic-4944-classes-v13" => "4944 · 九职业框架（教派领袖/炼金师/傀儡/酒仙）",
                    "classic-4944-classes-v14" => "4944 · 九职业框架（鱼人部族/南海船长）",
                    "classic-4944-classes-v15" => {
                        "4944 · 九职业框架（鹦鹉/鱼人杀手蟹/老瞎眼/小个子召唤师）"
                    }
                    "classic-4944-classes-v16" => "4944 · 九职业框架（周卓/米尔豪斯/工匠大师）",
                    "classic-4944-classes-v17" => "4944 · 九职业框架（无面操纵者/格尔宾·梅卡托克）",
                    "classic-4944-classes-v18" => "4944 · 九职业框架（伊瑟拉/精英牛头人酋长）",
                    "classic-4944-classes-v19" => "4944 · 九职业框架（德鲁伊基础法术）",
                    "classic-4944-classes-v20" => "4944 · 九职业框架（野性印记/成长/自然平衡）",
                    "classic-4944-classes-v21" => "4944 · 九职业框架（撕咬/野蛮咆哮）",
                    "classic-4944-classes-v22" => "4944 · 九职业框架（诺兹多姆/回合计时）",
                    "classic-4944-classes-v23" => "4944 · 九职业框架（星火术/埃隆巴克保护者）",
                    "classic-4944-classes-v24" => "4944 · 九职业框架（野蛮之击）",
                    "classic-4944-classes-v25" => "4944 · 九职业框架（横扫）",
                    "classic-4944-classes-v26" => "4944 · 九职业框架（愤怒/滋养）",
                    "classic-4944-classes-v27" => "4944 · 九职业框架（星辰坠落/丛林守护者）",
                    "classic-4944-classes-v28" => "4944 · 九职业框架（野性之力/自然印记/知识古树）",
                    "classic-4944-classes-v29" => "4944 · 九职业框架（利爪德鲁伊/战争古树）",
                    "classic-4944-classes-v30" => "4944 · 九职业框架（丛林之魂/自然之力）",
                    "classic-4944-classes-v31" => "4944 · 德鲁伊完整（塞纳留斯）",
                    "classic-4944-classes-v32" => "4944 · 德鲁伊完整（利爪与塞纳留斯修订）",
                    "classic-4944-classes-v33" => "4944 · 猎人首批（奥术射击与暴龙王）",
                    "classic-4944-classes-v34" => "4944 · 猎人三卡（多重射击/致命射击/长鬃草原狮）",
                    "classic-4944-classes-v35" => "4944 · 猎人野兽（森林狼/动物伙伴/关门放狗）",
                    "classic-4944-classes-v36" => "4944 · 猎人三卡（杀戮命令/驯兽师/爆炸射击）",
                    "classic-4944-classes-v37" => "4944 · 猎人野兽（食腐土狼/饥饿的秃鹫/苔原犀牛）",
                    "classic-4944-classes-v38" => {
                        "4944 · 猎人状态与攻击（猎人印记/狂野怒火/角斗士的长弓）"
                    }
                    "classic-4944-classes-v39" => "4944 · 猎人追踪术（私有牌库三选一）",
                    "classic-4944-classes-v42" => "4944 · 猎人照明弹/鹰角弓",
                    "classic-4944-classes-v43" => "4944 · 猎人25/25（误导）",
                    "classic-4944-classes-v44" => "4944 · 圣骑士25/25",
                    "classic-4944-classes-v45" => "4944 · 牧师25/25",
                    "classic-4944-classes-v46" => "4944 · 术士25/25",
                    "classic-4944-classes-v47" => "4944 · 萨满25/25",
                    "classic-4944-classes-v48" => "4944 · 经典九职业",
                    "classic-4944-classes-v41" => "4944 · 猎人毒蛇/冰冻陷阱",
                    "classic-4944-classes-v40" => "4944 · 猎人奥秘（狙击/爆炸陷阱）",
                    "classic-4944-ice-barrier-v1" => "4944 · 寒冰护体奥秘",
                    "tgt-9786-ice-barrier-v1" => "9786 · 寒冰护体奥秘",
                    "classic-4944-commanding-shout-v1" => "4944 · 命令怒吼",
                    "tgt-9786-commanding-shout-v1" => "9786 · 命令怒吼",
                    "classic-4944-warsong-v1" => "4944 · 战歌指挥官",
                    "tgt-9786-warsong-v1" => "9786 · 战歌指挥官",
                    "tgt-9786-upgrade-v1" => "9786 · 升级！",
                    "tgt-9786-heroic-strike-v1" => "9786 · 英勇打击",
                    "tgt-9786-watcher-v1" => "9786 · 上古看守者",
                    "tgt-9786-warden-v1" => "9786 · 魔古山守望者",
                    "tgt-9786-coldlight-v1" => "9786 · 寒光智者",
                    "tgt-9786-adjacent-taunt-v1" => "9786 · 邻位嘲讽",
                    "tgt-9786-mountain-giant-v1" => "9786 · 山岭巨人",
                    "tgt-9786-giants-v1" => "9786 · 巨人",
                    "classic-4944-self-damage-decks-v2" => "4944 · 修正版推荐",
                    "tgt-9786-self-damage-decks-v2" => "9786 · 修正版推荐",
                    "classic-4944-questing-control-v1" => "4944 · 修正版任务达人",
                    "tgt-9786-questing-control-v1" => "9786 · 修正版任务达人",
                    "classic-4944-questing-v1" => "4944 · 任务达人",
                    "tgt-9786-questing-v1" => "9786 · 任务达人",
                    "classic-4944-dread-corsair-v1" => "4944 · 恐怖海盗",
                    "tgt-9786-dread-corsair-v1" => "9786 · 恐怖海盗",
                    "classic-4944-corsair-v1" => "4944 · 血帆海盗",
                    "tgt-9786-corsair-v1" => "9786 · 血帆海盗",
                    "classic-4944-deckhand-v1" => "4944 · 南海船工",
                    "tgt-9786-deckhand-v1" => "9786 · 南海船工",
                    "classic-4944-bloodsail-raider-v1" => "4944 · 血帆袭击者",
                    "tgt-9786-bloodsail-raider-v1" => "9786 · 血帆袭击者",
                    "classic-4944-frostwolf-v1" => "4944 · 霜狼督军",
                    "tgt-9786-frostwolf-v1" => "9786 · 霜狼督军",
                    "classic-4944-battlecry-summon-bodies-v1" => "4944 · 猎潮者与白银之手",
                    "tgt-9786-battlecry-summon-bodies-v1" => "9786 · 猎潮者与白银之手",
                    "classic-4944-battlecry-summon-v1" => "4944 · 战吼召唤",
                    "tgt-9786-battlecry-summon-v1" => "9786 · 战吼召唤",
                    "classic-4944-self-damage-decks-v1" => "4944 · 受伤·抽牌·治疗推荐",
                    "tgt-9786-self-damage-decks-v1" => "9786 · 受伤·抽牌·治疗推荐",
                    "classic-4944-blademaster-v1" => "4944 · 负伤剑圣",
                    "tgt-9786-blademaster-v1" => "9786 · 负伤剑圣",
                    "classic-4944-auctioneer-v1" => "4944 · 加基森拍卖师",
                    "tgt-9786-auctioneer-v1" => "9786 · 加基森拍卖师",
                    "classic-4944-group-heal-v1" => "4944 · 友方群体治疗",
                    "tgt-9786-group-heal-v1" => "9786 · 友方群体治疗",
                    "classic-4944-enrage-bodies-v1" => "4944 · 激怒双卡",
                    "tgt-9786-enrage-bodies-v1" => "9786 · 激怒双卡",
                    "classic-4944-gurubashi-v1" => "4944 · 古拉巴什狂暴者",
                    "tgt-9786-gurubashi-v1" => "9786 · 古拉巴什狂暴者",
                    "classic-4944-acolyte-v1" => "4944 · 苦痛侍僧",
                    "tgt-9786-acolyte-v1" => "9786 · 苦痛侍僧",
                    "classic-4944-raging-worgen-v1" => "4944 · 暴怒的狼人",
                    "tgt-9786-raging-worgen-v1" => "9786 · 暴怒的狼人",
                    "classic-4944-black-knight-v1" => "4944 · 黑骑士",
                    "tgt-9786-black-knight-v1" => "9786 · 黑骑士",
                    "classic-4944-big-game-hunter-v1" => "4944 · 王牌猎人",
                    "tgt-9786-big-game-hunter-v1" => "9786 · 王牌猎人",
                    "classic-4944-alexstrasza-v1" => "4944 · 阿莱克丝塔萨",
                    "tgt-9786-alexstrasza-v1" => "9786 · 阿莱克丝塔萨",
                    "classic-4944-shield-bodies-v1" => "4944 · 圣盾随从",
                    "tgt-9786-shield-bodies-v1" => "9786 · 圣盾随从",
                    "classic-4944-thalnos-v1" => "4944 · 血法师萨尔诺斯",
                    "tgt-9786-thalnos-v1" => "9786 · 血法师萨尔诺斯",
                    "classic-4944-shattered-sun-v1" => "4944 · 友方生命战吼",
                    "tgt-9786-shattered-sun-v1" => "9786 · 友方生命战吼",
                    "classic-4944-rampage-v1" => "4944 · 狂暴生命附魔",
                    "tgt-9786-rampage-v1" => "9786 · 狂暴生命附魔",
                    "classic-4944-charge-spell-v1" => "4944 · 冲锋法术",
                    "tgt-9786-charge-spell-v1" => "9786 · 冲锋法术",
                    "classic-4944-brawl-v1" => "4944 · 绝命乱斗",
                    "tgt-9786-brawl-v1" => "9786 · 绝命乱斗",
                    "classic-4944-gorehowl-v1" => "4944 · 血吼攻击损耗",
                    "tgt-9786-gorehowl-v1" => "9786 · 血吼攻击损耗",
                    "classic-4944-cone-of-cold-v1" => "4944 · 冰锥术相邻冻结",
                    "tgt-9786-cone-of-cold-v1" => "9786 · 冰锥术相邻冻结",
                    "classic-4944-arcane-missiles-v1" => "4944 · 奥术飞弹",
                    "tgt-9786-arcane-missiles-v1" => "9786 · 奥术飞弹",
                    "classic-4944-ice-lance-v1" => "4944 · 冰枪术",
                    "tgt-9786-ice-lance-v1" => "9786 · 冰枪术",
                    "classic-4944-enrage-v1" => "4944 · 格罗玛什与阿曼尼激怒",
                    "tgt-9786-enrage-v1" => "9786 · 格罗玛什与阿曼尼激怒",
                    "classic-4944-rage-buff-v1" => "4944 · 怒火中烧与严酷的监工",
                    "tgt-9786-rage-buff-v1" => "9786 · 怒火中烧与严酷的监工",
                    "classic-4944-slam-v1" => "4944 · 猛击存活抽牌",
                    "tgt-9786-slam-v1" => "9786 · 猛击存活抽牌",
                    "classic-4944-conditional-damage-v1" => "4944 · 盾牌猛击与致死打击",
                    "tgt-9786-conditional-damage-v1" => "9786 · 盾牌猛击与致死打击",
                    "classic-4944-damage-triggers-v1" => "4944 · 铸甲师与暴乱狂战士",
                    "tgt-9786-damage-triggers-v1" => "9786 · 铸甲师与暴乱狂战士",
                    "classic-4944-battle-rage-v1" => "4944 · 战斗怒火受伤抽牌",
                    "tgt-9786-battle-rage-v1" => "9786 · 战斗怒火受伤抽牌",
                    "classic-4944-cleave-v1" => "4944 · 顺劈斩随机群伤",
                    "tgt-9786-cleave-v1" => "9786 · 顺劈斩随机群伤",
                    "classic-4944-finishers-v1" => "4944 · 炎爆术与奥金斧",
                    "tgt-9786-finishers-v1" => "9786 · 炎爆术与奥金斧",
                    "classic-4944-water-elemental-v1" => "4944 · 水元素伤害冻结",
                    "tgt-9786-water-elemental-v1" => "9786 · 水元素伤害冻结",
                    "classic-4944-cost-aura-v1" => "4944 · 法术减费光环",
                    "tgt-9786-cost-aura-v1" => "9786 · 法术减费光环",
                    "classic-4944-legendary-v1" => "4944 · 传说/冻结实验小卡池",
                    "tgt-9786-legendary-v1" => "9786 · 冠军的试炼传说实验卡池",
                    "classic-4944-poisonous-v1" => "4944 · 眼镜蛇/冻结实验小卡池",
                    "tgt-9786-poisonous-v1" => "9786 · 冠军的试炼眼镜蛇实验卡池",
                    "classic-4944-battlecry-v1" => "4944 · 战吼/冻结实验小卡池",
                    "tgt-9786-battlecry-v1" => "9786 · 冠军的试炼战吼实验卡池",
                    "tgt-9786-expanded-v1" => "9786 · 冠军的试炼扩展实验卡池",
                    "brm-8416-slice-v1" => "8416 · 黑石山实验小卡池",
                    "naxx-6284-slice-v1" => "6284 · 纳克萨玛斯实验小卡池",
                    game_content::GVG_RELEASE => "7234 · 地精大战侏儒（九职业完整卡池）",
                    "naxx-6284-classes-v2" => "6284 · 纳克萨玛斯（九职业完整卡池）",
                    "gvg-7234-slice-v1" => "7234 · 地精大战侏儒实验小卡池（旧回放）",
                    "gvg-7234-slice-v2" => "7234 · 地精大战侏儒收割机实验小卡池",
                    "tgt-9786-slice-v1" => "9786 · 冠军的试炼实验小卡池",
                    "classic-4944-random-destroy-v1" => "4944 · 科多兽/冻结实验小卡池",
                    "classic-4944-spell-damage-v1" => "4944 · 法伤/冻结实验小卡池",
                    "classic-4944-stealth-v1" => "4944 · 潜行/冻结实验小卡池",
                    "classic-4944-windfury-v1" => "4944 · 风怒/冻结实验小卡池",
                    "classic-4944-silence-v1" => "4944 · 沉默/冻结实验小卡池",
                    "classic-4944-freeze-v1" => "4944 · 冻结实验小卡池",
                    "classic-4944-shield-v1" => "4944 · 圣盾小卡池",
                    "classic-4944-batch-v1" => "4944 · 群体伤害小卡池",
                    "classic-4944-expanded-v2" => "4944 · 扩展小卡池 II",
                    "classic-4944-expanded-v1" => "4944 · 扩展小卡池 I",
                    _ => "4944 · 原始小卡池",
                }
                .into(),
                description: format!(
                    "{} · {} 张可构筑卡牌",
                    content.manifest().date,
                    content.cards().values().filter(|c| c.collectible).count()
                ),
                cards: content.cards().values().cloned().collect(),
                presets: if matches!(
                    content.identity().release_id.as_str(),
                    "classic-4944-classes-v1"
                        | "classic-4944-classes-v2"
                        | "classic-4944-classes-v3"
                        | "classic-4944-classes-v4"
                        | "classic-4944-classes-v5"
                        | "classic-4944-classes-v6"
                        | "classic-4944-classes-v7"
                        | "classic-4944-classes-v8"
                        | "classic-4944-classes-v9"
                        | "classic-4944-classes-v10"
                        | "classic-4944-classes-v11"
                        | "classic-4944-classes-v12"
                        | "classic-4944-classes-v13"
                        | "classic-4944-classes-v14"
                        | "classic-4944-classes-v15"
                        | "classic-4944-classes-v16"
                        | "classic-4944-classes-v17"
                        | "classic-4944-classes-v18"
                        | "classic-4944-classes-v19"
                        | "classic-4944-classes-v20"
                        | "classic-4944-classes-v21"
                        | "classic-4944-classes-v22"
                        | "classic-4944-classes-v23"
                        | "classic-4944-classes-v24"
                        | "classic-4944-classes-v25"
                        | "classic-4944-classes-v26"
                        | "classic-4944-classes-v27"
                        | "classic-4944-classes-v28"
                        | "classic-4944-classes-v29"
                        | "classic-4944-classes-v30"
                        | "classic-4944-classes-v31"
                        | "classic-4944-classes-v32"
                        | "classic-4944-classes-v33"
                        | "classic-4944-classes-v34"
                        | "classic-4944-classes-v35"
                        | "classic-4944-classes-v36"
                        | "classic-4944-classes-v37"
                        | "classic-4944-classes-v38"
                        | "classic-4944-classes-v39"
                        | "classic-4944-classes-v40"
                        | "classic-4944-classes-v41"
                        | "classic-4944-classes-v42"
                        | "classic-4944-classes-v43"
                        | "classic-4944-classes-v44"
                        | "classic-4944-classes-v45"
                        | "classic-4944-classes-v46"
                        | "classic-4944-classes-v47"
                        | "classic-4944-classes-v48"
                        | "naxx-6284-classes-v2"
                        | game_content::GVG_RELEASE
                ) {
                    Class::ALL.to_vec()
                } else {
                    vec![Class::Mage, Class::Warrior]
                }
                .into_iter()
                .map(|class| DeckPreset {
                    rules: game_engine::deck_rules(content, class).expect("embedded deck rules"),
                    cards: player_deck_for(content, class, None, None, 0).expect("embedded preset"),
                })
                .collect(),
            })
            .collect(),
    })
}
fn preset_seat(
    content: &ContentCatalog,
    class: Class,
    requested: Option<&str>,
    roll: u64,
) -> Result<Option<Vec<CardId>>, String> {
    let presets = deck_logic::live_presets(&content.identity().release_id)?;
    let usable = |cards: &[CardId]| cards.iter().all(|id| content.card(id).is_some());
    if let Some(id) = requested {
        let deck = presets
            .iter()
            .find(|deck| deck.id == id)
            .ok_or("未知的预设卡组")?;
        if deck.class != class {
            return Err("预设卡组与所选职业不匹配".into());
        }
        if !usable(&deck.cards) {
            return Err("当前卡池不包含该预设卡组的全部卡牌".into());
        }
        return Ok(Some(deck.cards.clone()));
    }
    let candidates: Vec<&game_content::PresetDeck> = presets
        .iter()
        .filter(|deck| deck.class == class && usable(&deck.cards))
        .collect();
    if candidates.is_empty() {
        return Ok(None);
    }
    Ok(Some(
        candidates[(roll % candidates.len() as u64) as usize]
            .cards
            .clone(),
    ))
}
fn player_deck_for(
    content: &ContentCatalog,
    hero_class: Class,
    deck: Option<Vec<CardId>>,
    preset_id: Option<&str>,
    seed: u64,
) -> Result<Vec<CardId>, String> {
    if let Some(cards) = deck {
        if !game_engine::inspect_deck(content, hero_class, &cards).is_empty() {
            return Err("卡组不合法，无法开始对局".into());
        }
        return Ok(cards);
    }
    match preset_seat(content, hero_class, preset_id, seed)? {
        Some(cards) => Ok(cards),
        None => game_content::fixed_deck_for(&content.identity().release_id, hero_class),
    }
}
#[tauri::command]
fn list_saved_decks(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<SavedDeckView>, String> {
    load_saved_decks(&app, &state)
}
#[tauri::command]
fn save_deck(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    name: String,
    release_id: String,
    hero_class: Class,
    cards: Vec<CardId>,
) -> Result<Vec<SavedDeckView>, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 30 {
        return Err("卡组名称需为 1-30 个字符".into());
    }
    let content = state
        .catalogs
        .iter()
        .find(|c| c.identity().release_id == release_id)
        .ok_or("未知的历史内容清单")?;
    let issues = game_engine::inspect_deck(content, hero_class, &cards);
    if !issues.is_empty() {
        return Err("卡组不合法，无法保存".into());
    }
    let _ = app;
    let id = fresh_id()?;
    deck_commands::change(&state, |decks| {
        if decks.len() >= game_storage::MAX_DECKS {
            return Err("卡组数量已达上限，请先删除旧卡组".into());
        }
        decks.push(game_storage::SavedDeck {
            id,
            name: name.to_owned(),
            release_id,
            class: class_name(hero_class),
            cards: cards.into_iter().map(|card| card.0).collect(),
        });
        Ok(())
    })
}
#[tauri::command]
fn update_deck(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
    release_id: String,
    hero_class: Class,
    cards: Vec<CardId>,
) -> Result<Vec<SavedDeckView>, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 30 {
        return Err("卡组名称需为 1-30 个字符".into());
    }
    let content = state
        .catalogs
        .iter()
        .find(|c| c.identity().release_id == release_id)
        .ok_or("未知的历史内容清单")?;
    if !game_engine::inspect_deck(content, hero_class, &cards).is_empty() {
        return Err("卡组不合法，无法保存".into());
    }
    let _ = app;
    deck_commands::change(&state, |decks| {
        let deck = decks
            .iter_mut()
            .find(|deck| deck.id == id)
            .ok_or("未找到此卡组")?;
        if deck.release_id != release_id || deck.class != class_name(hero_class) {
            return Err("不能修改卡组所属的历史版本或职业".into());
        }
        deck.name = name.to_owned();
        deck.cards = cards.into_iter().map(|card| card.0).collect();
        Ok(())
    })
}
#[tauri::command]
fn delete_saved_deck(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Vec<SavedDeckView>, String> {
    let _ = app;
    deck_commands::change(&state, |decks| {
        decks.retain(|deck| deck.id != id);
        Ok(())
    })
}
#[tauri::command]
fn get_snapshot(state: tauri::State<'_, AppState>) -> Result<Option<Snapshot>, String> {
    let guard = state
        .controller
        .lock()
        .map_err(|_| "会话不可用，请重新启动应用".to_string())?;
    Ok(guard.session.as_ref().map(|s| s.snapshot(PlayerId::One)))
}
fn secret_random() -> Result<u64, String> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|_| "系统随机数不可用".to_string())?;
    Ok(u64::from_le_bytes(bytes))
}
fn fresh_id() -> Result<String, String> {
    Ok(format!(
        "{:016x}{:016x}",
        secret_random()?,
        secret_random()?
    ))
}
fn data_directory(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    // QA uses a fresh project-local directory. Release builds use the writable
    // directory chosen before WebView2 starts (normally app local data).
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("TAVERN_QA_DATA_DIR") {
        return Ok(path.into());
    }
    if let Some(path) = std::env::var_os("OLDAYS_DATA_DIR") {
        return Ok(path.into());
    }
    app.path().app_local_data_dir().map_err(|e| e.to_string())
}
fn install_session(
    state: &AppState,
    session: Session,
    setup: Option<battle_ai::Setup>,
) -> Result<Snapshot, String> {
    let content = catalog_for(&state.catalogs, &session.full_replay().release)?;
    let snapshot = session.snapshot(PlayerId::One);
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut guard = state
            .controller
            .lock()
            .map_err(|_| "会话不可用".to_string())?;
        if let Some(old) = guard.cancel.replace(cancel.clone()) {
            old.store(true, Ordering::Release);
        }
        guard.ai = battle_ai::Match::new(setup);
        guard.session = Some(session);
    }
    launch_computer(state.controller.clone(), content, cancel);
    Ok(snapshot)
}

#[derive(Serialize)]
struct FileReceipt {
    path: String,
    revision: String,
}
#[derive(Serialize)]
struct ReplayFrame {
    position: usize,
    total: usize,
    observation: game_model::PlayerObservation,
    events: Vec<game_model::PlayerEvent>,
}
fn replay_frame(cursor: &ReplayCursor, viewer: PlayerId) -> ReplayFrame {
    ReplayFrame {
        position: cursor.position(),
        total: cursor.total(),
        observation: cursor.observe(viewer),
        events: cursor.events(viewer).to_vec(),
    }
}
#[tauri::command]
async fn open_replay(
    current: Option<bool>,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<ReplayFrame, String> {
    let finished = if current.unwrap_or(false) {
        let guard = state
            .controller
            .lock()
            .map_err(|_| "会话不可用".to_string())?;
        let session = guard.session.as_ref().ok_or("请先开始对局")?;
        if session
            .snapshot(PlayerId::One)
            .observation
            .outcome
            .is_none()
        {
            return Err("对局尚未结束".into());
        }
        Some(session.full_replay().clone())
    } else {
        None
    };
    let path = data_directory(&app)?.join("last-replay.tavern.json");
    let catalogs = state.catalogs.clone();
    let storage = state.storage.clone();
    let playback = state.playback.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = storage.lock().map_err(|_| "存储不可用".to_string())?;
        let replay = match finished {
            Some(replay) => replay,
            None => {
                game_storage::load_with_catalogs(&path, game_storage::FileKind::Replay, &catalogs)
                    .map_err(|e| e.to_string())?
            }
        };
        let content = catalog_for(&catalogs, &replay.release)?;
        let cursor = ReplayCursor::new(replay, content).map_err(|e| e.to_string())?;
        let frame = replay_frame(&cursor, PlayerId::One);
        *playback.lock().map_err(|_| "回放不可用".to_string())? = Some(cursor);
        Ok(frame)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn seek_replay(
    position: usize,
    viewer: PlayerId,
    state: tauri::State<'_, AppState>,
) -> Result<ReplayFrame, String> {
    let playback = state.playback.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = playback.lock().map_err(|_| "回放不可用".to_string())?;
        let cursor = guard.as_mut().ok_or("请先打开回放")?;
        cursor.seek(position).map_err(|e| e.to_string())?;
        Ok(replay_frame(cursor, viewer))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn save_game(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<FileReceipt, String> {
    let path = data_directory(&app)?.join("quicksave.tavern.json");
    let replay = {
        let guard = state
            .controller
            .lock()
            .map_err(|_| "会话不可用".to_string())?;
        guard
            .session
            .as_ref()
            .ok_or("请先开始对局")?
            .full_replay()
            .clone()
    };
    let revision = replay.steps.len().to_string();
    let catalogs = state.catalogs.clone();
    let storage = state.storage.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = storage.lock().map_err(|_| "存储不可用".to_string())?;
        game_storage::save_with_catalogs(&path, &replay, game_storage::FileKind::Save, &catalogs)
            .map_err(|e| e.to_string())?;
        Ok(FileReceipt {
            path: path.to_string_lossy().into_owned(),
            revision,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn load_game(
    backup: bool,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Snapshot, String> {
    let primary = data_directory(&app)?.join("quicksave.tavern.json");
    let path = if backup {
        game_storage::backup_path(&primary)
    } else {
        primary
    };
    let catalogs = state.catalogs.clone();
    let storage = state.storage.clone();
    let id = fresh_id()?;
    let session = tauri::async_runtime::spawn_blocking(move || {
        let _guard = storage.lock().map_err(|_| "存储不可用".to_string())?;
        let replay =
            game_storage::load_with_catalogs(&path, game_storage::FileKind::Save, &catalogs)
                .map_err(|e| e.to_string())?;
        let content = catalog_for(&catalogs, &replay.release)?;
        Session::from_replay(id, content, replay).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    install_session(&state, session, None)
}

#[tauri::command]
async fn export_replay(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<FileReceipt, String> {
    let path = data_directory(&app)?.join("last-replay.tavern.json");
    let replay = {
        let guard = state
            .controller
            .lock()
            .map_err(|_| "会话不可用".to_string())?;
        guard
            .session
            .as_ref()
            .ok_or("请先开始对局")?
            .full_replay()
            .clone()
    };
    let revision = replay.steps.len().to_string();
    let catalogs = state.catalogs.clone();
    let storage = state.storage.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = storage.lock().map_err(|_| "存储不可用".to_string())?;
        game_storage::save_with_catalogs(&path, &replay, game_storage::FileKind::Replay, &catalogs)
            .map_err(|e| e.to_string())?;
        Ok(FileReceipt {
            path: path.to_string_lossy().into_owned(),
            revision,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
fn launch_computer(
    controller: Arc<Mutex<Controller>>,
    content: Arc<ContentCatalog>,
    cancel: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut agent = SearchAgent::default();
        let mut advisor = local_advisor::Advisor::configured();
        for _ in 0..3000 {
            if cancel.load(Ordering::Acquire) {
                break;
            }
            let (ticket, configured, model_only, delay, outlook) = loop {
                let Ok(guard) = controller.lock() else {
                    return;
                };
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                let Some(session) = guard.session.as_ref() else {
                    return;
                };
                if !session.timer().paused {
                    let Some(ticket) = guard.ai.ticket(session) else {
                        return;
                    };
                    let outlook = if guard.ai.setup.is_none() || guard.ai.hybrid() {
                        let seat = ticket.observation.viewer;
                        game_ai::strategy::Outlook::read(
                            &ticket.observation,
                            &content,
                            &session.deck_inventory(seat),
                            session.opponent_plays(seat),
                        )
                    } else {
                        Default::default()
                    };
                    break (
                        ticket,
                        guard.ai.setup.is_some(),
                        guard.ai.setup.is_some() && !guard.ai.hybrid(),
                        guard
                            .ai
                            .setup
                            .as_ref()
                            .and_then(|s| s.delay_ms)
                            .unwrap_or(1000),
                        outlook,
                    );
                }
                drop(guard);
                std::thread::sleep(std::time::Duration::from_millis(100));
            };
            let fallback = if model_only {
                None
            } else {
                agent
                    .desktop_with_outlook(&ticket.observation, &content, &cancel, outlook)
                    .or_else(|| {
                        ticket
                            .observation
                            .legal_actions
                            .iter()
                            .find(|a| matches!(a.action, Action::EndTurn))
                            .map(|a| a.action_id)
                    })
            };
            if cancel.load(Ordering::Acquire) {
                return;
            }
            let chosen = if !model_only && agent.winning_line() {
                // Don't let a remote suggestion override a finish found in every sample.
                fallback
            } else if configured {
                battle_ai::choose(
                    &controller,
                    &ticket,
                    &content,
                    if model_only {
                        &[]
                    } else {
                        agent.alternatives()
                    },
                    fallback,
                    &cancel,
                )
            } else {
                advisor
                    .as_mut()
                    .and_then(|a| {
                        let options = agent.alternatives();
                        a.suggest(
                            &ticket.observation,
                            &content,
                            &options[..options.len().min(4)],
                            &cancel,
                        )
                    })
                    .map(|id| {
                        SearchAgent::guard_suggestion(&ticket.observation, &content, id, fallback)
                    })
                    .or(fallback)
            };

            let Some(chosen) = chosen else {
                return;
            };
            // Leave time for the desktop's 400 ms snapshot poll and the action animation.
            // Mulligan is simultaneous and doesn't need the in-turn presentation delay.
            let mut remaining_ms: u64 = if ticket.observation.phase == game_model::Phase::Mulligan {
                200
            } else {
                delay
            };
            loop {
                let step = remaining_ms.min(100);
                std::thread::sleep(std::time::Duration::from_millis(step));
                let Ok(mut guard) = controller.lock() else {
                    return;
                };
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                let Some(session) = guard.session.as_mut() else {
                    return;
                };
                if session.timer().paused {
                    continue;
                }
                remaining_ms -= step;
                if remaining_ms != 0 {
                    continue;
                }
                if battle_ai::commit(session, &ticket, chosen).is_err() {
                    return;
                }
                break;
            }
        }
    });
}
#[test]
fn computer_waits_for_resume_and_leaves_time_to_see_each_move() {
    use std::time::{Duration, Instant};
    let content = Arc::new(game_content::naxx_classes_v2().unwrap());
    let classes = [Class::Mage, Class::Warrior];
    let config = GameConfig {
        seed: 6284,
        classes,
        decks: classes
            .map(|c| game_content::fixed_deck_for(game_content::NAXX_RELEASE, c).unwrap()),
    };
    let mut session = Session::new("timing".into(), content.clone(), config).unwrap();
    for (id, player) in PlayerId::ALL.into_iter().enumerate() {
        session
            .submit(
                player,
                Command {
                    protocol_version: 1,
                    game_id: "timing".into(),
                    request_id: format!("keep-{id}"),
                    expected_revision: session.snapshot(player).observation.revision,
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
    }
    let view = session.snapshot(PlayerId::One).observation;
    if view.active_player == PlayerId::One {
        session
            .submit(
                PlayerId::One,
                Command {
                    protocol_version: 1,
                    game_id: "timing".into(),
                    request_id: "pass".into(),
                    expected_revision: view.revision,
                    action: Action::EndTurn,
                },
            )
            .unwrap();
    }
    let initial = session.computer_ticket().unwrap().observation.revision;
    session.set_paused(true);
    let cancel = Arc::new(AtomicBool::new(false));
    let controller = Arc::new(Mutex::new(Controller {
        session: Some(session),
        ai: Default::default(),
        cancel: Some(cancel.clone()),
    }));
    launch_computer(controller.clone(), content, cancel.clone());
    let revision = || {
        controller
            .lock()
            .unwrap()
            .session
            .as_ref()
            .unwrap()
            .snapshot(PlayerId::One)
            .observation
            .revision
    };
    std::thread::sleep(Duration::from_millis(1150));
    assert_eq!(revision(), initial);
    let start = Instant::now();
    controller
        .lock()
        .unwrap()
        .session
        .as_mut()
        .unwrap()
        .set_paused(false);
    while revision() == initial && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    cancel.store(true, Ordering::Release);
    assert_ne!(revision(), initial);
    // One 100 ms tick may already be in progress when play resumes.
    assert!(start.elapsed() >= Duration::from_millis(890));
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum OpponentDeck {
    Cards(Vec<CardId>),
    Pool { presets: Vec<String> },
}

fn opponent_seat(
    content: &ContentCatalog,
    class: Option<Class>,
    choice: Option<OpponentDeck>,
    roll: u64,
    deck_roll: u64,
) -> Result<(Class, Vec<CardId>), String> {
    let release = &content.identity().release_id;
    if let Some(OpponentDeck::Pool { presets }) = &choice {
        let options: Vec<_> = deck_logic::live_presets(release)?
            .into_iter()
            .filter(|d| {
                class.is_none_or(|c| d.class == c)
                    && presets.contains(&format!("builtin-{release}-{}", d.id))
            })
            .collect();
        if options.is_empty() {
            return Err("没有符合该版本、职业和流派的对手卡组".into());
        }
        let deck = &options[(roll % options.len() as u64) as usize];
        return Ok((
            deck.class,
            player_deck_for(
                content,
                deck.class,
                Some(deck.cards.clone()),
                None,
                deck_roll,
            )?,
        ));
    }
    let cards = match choice {
        Some(OpponentDeck::Cards(cards)) if class.is_some() => Some(cards),
        Some(_) => return Err("指定卡组时请选择对手职业".into()),
        None => None,
    };
    let opponent = game_content::choose_opponent(release, class, roll)?;
    Ok((
        opponent,
        player_deck_for(content, opponent, cards, None, deck_roll)?,
    ))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn new_game(
    ai: Option<battle_ai::Setup>,
    hero_class: Class,
    release_id: Option<String>,
    deck: Option<Vec<CardId>>,
    opponent_class: Option<Class>,
    opponent_deck: Option<OpponentDeck>,
    preset_id: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<Snapshot, String> {
    if let Some(setup) = &ai {
        setup.validate()?;
    }
    if !hero_class.is_playable() {
        return Err("请选择一个职业".into());
    }
    let release_id = deck_logic::requested_release(release_id.as_deref());
    let content = state
        .catalogs
        .iter()
        .find(|c| c.identity().release_id == release_id)
        .cloned()
        .ok_or("未知的历史内容清单")?;
    let seed = secret_random()?;
    let player_deck = player_deck_for(&content, hero_class, deck, preset_id.as_deref(), seed)?;
    let (opponent, opponent_deck) = opponent_seat(
        &content,
        opponent_class,
        opponent_deck,
        secret_random()?,
        seed >> 7,
    )?;
    let config = GameConfig {
        seed,
        classes: [hero_class, opponent],
        decks: [player_deck, opponent_deck],
    };
    // Match ID comes from a separate random draw, not the game seed.
    let id = fresh_id()?;
    let session = Session::new(id, content, config).map_err(|e| e.to_string())?;
    install_session(&state, session, ai)
}
#[tauri::command]
fn validate_deck(
    release_id: String,
    hero_class: Class,
    cards: Vec<CardId>,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<DeckIssue>, String> {
    let content = state
        .catalogs
        .iter()
        .find(|c| c.identity().release_id == release_id)
        .ok_or("未知的历史内容清单")?;
    Ok(game_engine::inspect_deck(content, hero_class, &cards))
}
#[tauri::command]
async fn submit_action(command: Command, state: tauri::State<'_, AppState>) -> Result<Ack, String> {
    let (ack, needs_computer, cancel) = {
        let mut guard = state
            .controller
            .lock()
            .map_err(|_| "会话不可用".to_string())?;
        if guard.ai.duel() {
            return Err("模型内战仅可观战".into());
        }
        let session = guard.session.as_mut().ok_or("请先开始对局")?;
        let ack = session
            .submit(PlayerId::One, command)
            .map_err(|e| e.to_string())?;
        let pending = session.computer_ticket().is_some();
        let cancel = Arc::new(AtomicBool::new(false));
        if let Some(old) = guard.cancel.replace(cancel.clone()) {
            old.store(true, Ordering::Release);
        }
        (ack, pending, Some(cancel))
    };
    if needs_computer {
        if let Some(cancel) = cancel {
            let content = catalog_for(&state.catalogs, &ack.snapshot.observation.release)?;
            launch_computer(state.controller.clone(), content, cancel);
        }
    }
    Ok(ack)
}
/// Pick a writable data directory before Tauri/WebView2 starts. The normal
/// location is `%LOCALAPPDATA%\<identifier>`, but low-integrity or portable
/// launches may not be allowed to create it. Fall back to `data` next to the
/// executable, then the process temp directory. The chosen directory is used
/// for WebView2 and for saves/replays.
#[cfg(windows)]
fn prepare_data_dir(identifier: &str) -> Option<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Some(custom) = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER") {
        candidates.push(std::path::PathBuf::from(custom));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(std::path::PathBuf::from(local).join(identifier));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("data"));
        }
    }
    candidates.push(std::env::temp_dir().join(identifier));
    for dir in candidates {
        if std::fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let webview = dir.join("webview");
        if std::fs::create_dir_all(&webview).is_err() {
            continue;
        }
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &webview);
        std::env::set_var("OLDAYS_DATA_DIR", &dir);
        return Some(dir);
    }
    eprintln!("no writable data directory for {identifier}");
    None
}
#[cfg(not(windows))]
fn prepare_data_dir(_identifier: &str) -> Option<std::path::PathBuf> {
    None
}

pub fn run() {
    let catalogs = game_content::available_catalogs()
        .expect("embedded catalogs must validate")
        .into_iter()
        // Keep incomplete expansion batches in the simulator until the full pool is ready.
        .filter(|c| c.identity().release_id != "naxx-6284-classes-v1")
        // Exact-identity save loading can still resolve v1. New games
        // look up release_id and must encounter the current rules first.
        .chain(game_content::archived_catalogs().expect("archived catalogs"))
        .map(Arc::new)
        .collect();
    let context = tauri::generate_context!();
    let deck_library = deck_commands::capture_library(&context.config().identifier);
    prepare_data_dir(&context.config().identifier);
    tauri::Builder::default()
        .setup(|app| {
            if let Ok(root) = data_directory(app.handle()) {
                vault::init(root);
                chatgpt::restore();
            }
            Ok(())
        })
        .manage(AppState {
            controller: Arc::new(Mutex::new(Controller::default())),
            catalogs,
            deck_library,
            storage: Arc::new(Mutex::new(())),
            playback: Arc::new(Mutex::new(None)),
        })
        .invoke_handler(tauri::generate_handler![
            vault::model_preferences,
            battle_ai::battle_history,
            battle_ai::duel_view,
            chatgpt::plan_status,
            chatgpt::plan_login,
            chatgpt::plan_logout,
            battle_ai::battle_status,
            battle_ai::battle_control,
            deck_reader::deck_settings,
            deck_reader::suggest_deck,
            bootstrap,
            get_snapshot,
            new_game,
            list_saved_decks,
            deck_commands::deck_library_info,
            deck_commands::set_deck_directory,
            deck_commands::export_decks,
            deck_commands::deduplicate_decks,
            deck_commands::import_decks,
            deck_commands::open_deck_library_directory,
            save_deck,
            update_deck,
            delete_saved_deck,
            set_paused,
            poll_timer,
            validate_deck,
            submit_action,
            save_game,
            load_game,
            export_replay,
            open_replay,
            seek_replay
        ])
        .run(context)
        .expect("desktop application failed");
}

#[cfg(test)]
mod deck_tests {
    use super::*;
    use std::collections::BTreeSet;

    fn catalog() -> Vec<Arc<ContentCatalog>> {
        vec![Arc::new(game_content::classic_classes_v48().unwrap())]
    }

    #[test]
    fn opponent_selection_checks_cards_and_keeps_random_pool_in_release() {
        let content = game_content::gvg_classes_v1().unwrap();
        let deck = deck_logic::live_presets(game_content::GVG_RELEASE)
            .unwrap()
            .remove(0);
        let cards = || Some(OpponentDeck::Cards(deck.cards.clone()));
        assert_eq!(
            opponent_seat(&content, Some(deck.class), cards(), 0, 0).unwrap(),
            (deck.class, deck.cards.clone())
        );
        assert!(opponent_seat(&content, None, cards(), 0, 0).is_err());
        assert!(opponent_seat(&content, Some(Class::Mage), cards(), 0, 0).is_err());
        let pool = || {
            Some(OpponentDeck::Pool {
                presets: vec![format!("builtin-{}-{}", game_content::GVG_RELEASE, deck.id)],
            })
        };
        assert_eq!(
            opponent_seat(&content, None, pool(), 30, 1).unwrap().1,
            deck.cards
        );
        assert!(opponent_seat(&content, Some(Class::Mage), pool(), 0, 1).is_err());
        assert!(opponent_seat(
            &game_content::classic_classes_v48().unwrap(),
            None,
            pool(),
            0,
            1
        )
        .is_err());
    }
    #[test]
    fn gvg_saves_and_replays_resolve_the_exact_summon_rules() {
        use game_storage::{load_with_catalogs, save_with_catalogs, FileKind};
        let catalogs = [
            Arc::new(game_content::gvg_classes_v1().unwrap()),
            Arc::new(game_content::legacy_gvg_catalog().unwrap()),
        ];
        let path = temp_decks();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (index, content) in catalogs.iter().enumerate() {
            let classes = [Class::Hunter, Class::Warrior];
            let config = GameConfig {
                classes,
                seed: 7234,
                decks: classes.map(|class| player_deck_for(content, class, None, None, 0).unwrap()),
            };
            let mut game = game_engine::Game::new(content.clone(), config.clone()).unwrap();
            let mut replay = game_engine::FullReplay::new(&game, config).unwrap();
            replay
                .apply_and_record(&mut game, PlayerId::One, Action::Concede)
                .unwrap();
            for kind in [FileKind::Save, FileKind::Replay] {
                let path = path.with_file_name(format!("{kind:?}.json"));
                save_with_catalogs(&path, &replay, kind, &catalogs).unwrap();
                let loaded = load_with_catalogs(&path, kind, &catalogs).unwrap();
                let exact = catalog_for(&catalogs, &loaded.release).unwrap();
                assert_eq!(
                    loaded.replay(exact).unwrap().full_information_digest(),
                    game.full_information_digest()
                );
                assert!(loaded.replay(catalogs[1 - index].clone()).is_err());
            }
        }
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn retire_only_original_presets_once() {
        let catalogs = vec![
            Arc::new(game_content::classic_classes().unwrap()),
            Arc::new(game_content::naxx_classes_v2().unwrap()),
            Arc::new(game_content::gvg_classes_v1().unwrap()),
        ];
        let old = deck_logic::retired(&catalogs).unwrap();
        let new = deck_logic::seeds(&catalogs).unwrap();
        assert_eq!((old.len(), new.len()), (88, 63));
        let temp = temp_decks();
        let root = temp.parent().unwrap();
        let legacy = deck_logic::resolve_library(Some(root.to_owned()), vec![]).unwrap();
        let folders = game_storage::deck_library::DeckFolders::open(
            &legacy,
            &root.join("test-cn"),
            None,
            &old,
            |_| true,
        )
        .unwrap();
        let mut personal = old[0].clone();
        personal.id = "personal".into();
        folders
            .transaction(&old, |list| {
                list.push(personal.clone());
                list.iter_mut().find(|d| d.id == old[1].id).unwrap().name = "改名".into();
                list.iter_mut()
                    .find(|d| d.id == old[2].id)
                    .unwrap()
                    .cards
                    .reverse();
                Ok(())
            })
            .unwrap();
        folders.retire_presets("cn-ladder-v1", &old).unwrap();
        let after = folders.snapshot(&new).unwrap().decks;
        assert_eq!(after.len(), new.len() + 3);
        assert!(after.contains(&personal));
        assert!(after.iter().all(|d| !old.contains(d)));
        folders
            .transaction(&new, |list| {
                list.push(old[3].clone());
                Ok(())
            })
            .unwrap();
        folders.retire_presets("cn-ladder-v1", &old).unwrap();
        assert!(folders.snapshot(&new).unwrap().decks.contains(&old[3]));
    }
    #[test]
    fn workshop_decks_match_player_and_ai() {
        let content = Arc::new(game_content::gvg_classes_v1().unwrap());
        let decks = deck_logic::seeds(std::slice::from_ref(&content)).unwrap();
        assert_eq!(decks.len(), 27);
        verify_expansion_presets(&content, &decks);
    }

    fn verify_expansion_presets(content: &ContentCatalog, expansion: &[game_storage::SavedDeck]) {
        let release = &content.identity().release_id;
        let mut ids = BTreeSet::new();
        let mut lists = BTreeSet::new();
        for class in Class::ALL {
            let options: Vec<_> = expansion
                .iter()
                .filter(|deck| deck.class == deck_logic::class_name(class))
                .collect();
            if release == game_content::GVG_RELEASE {
                assert_eq!(options.len(), 3);
            } else {
                assert_eq!(options.len(), 2);
            }
            let fixed = player_deck_for(content, class, None, None, 0).unwrap();
            for (index, seed) in options.iter().enumerate() {
                assert_eq!(&seed.release_id, release);
                assert!(ids.insert(&seed.id));
                let mut sorted = seed.cards.clone();
                sorted.sort();
                assert!(lists.insert(sorted), "duplicate list {}", seed.name);
                let deck: Vec<_> = seed.cards.iter().map(|id| CardId(id.clone())).collect();
                if index == 0 {
                    assert_eq!(deck, fixed);
                }
                for roll in [index, index + options.len()] {
                    assert_eq!(
                        preset_seat(content, class, None, roll as u64)
                            .unwrap()
                            .unwrap(),
                        deck
                    );
                }
                let id = seed
                    .id
                    .strip_prefix(&format!("builtin-{release}-"))
                    .unwrap();
                assert_eq!(
                    player_deck_for(content, class, None, Some(id), 42).unwrap(),
                    deck
                );
                assert!(game_engine::inspect_deck(content, class, &deck).is_empty());
            }
        }
        assert!(preset_seat(content, Class::Mage, Some("classic-mage-freeze"), 0).is_err());
    }

    #[test]
    fn naxx_decks_match_player_ai_and_folder_import() {
        use game_storage::deck_library::{backup_bytes, DeckFolders};
        let content = Arc::new(game_content::naxx_classes_v2().unwrap());
        assert_eq!(content.identity().release_id, game_content::NAXX_RELEASE);
        let classic = deck_logic::seeds(&catalog()).unwrap();
        let mut catalogs = catalog();
        catalogs.push(content.clone());
        let all = deck_logic::seeds(&catalogs).unwrap();
        assert!(all.starts_with(&classic));
        let expansion = &all[classic.len()..];
        assert_eq!(expansion.len(), 18);
        verify_expansion_presets(&content, expansion);
        let temp = temp_decks();
        let root = temp.parent().unwrap();
        let old = deck_logic::resolve_library(Some(root.to_owned()), vec![]).unwrap();
        let folder = root.join("library");
        let library = DeckFolders::open(&old, &folder, None, &classic, |_| true).unwrap();
        let mut personal = expansion[0].clone();
        personal.id = "mine".into();
        personal.name = "我的牌组".into();
        library
            .transaction(&classic, |decks| {
                decks.push(personal.clone());
                Ok(())
            })
            .unwrap();
        // An existing nine-deck library receives only the new presets.
        let prior = &all[..classic.len() + 9];
        let first_install = library.snapshot(prior).unwrap();
        assert_eq!(first_install.decks.len(), prior.len() + 1);
        let seeded = library.snapshot(&all).unwrap();
        for deck in prior {
            assert!(seeded.decks.contains(deck));
        }
        assert_eq!(seeded.decks.len(), all.len() + 1);
        assert!(seeded.decks.contains(&personal));
        let backup = if let Some(path) = std::env::var_os("NAXX_TEST_BACKUP") {
            std::path::PathBuf::from(path)
        } else {
            std::fs::write(&temp, backup_bytes(expansion).unwrap()).unwrap();
            temp.clone()
        };
        assert_eq!(
            game_storage::deck_library::read_backup(&backup).unwrap(),
            expansion
        );
        library
            .transaction(&all, |decks| {
                decks.retain(|d| !expansion.contains(d));
                Ok(())
            })
            .unwrap();
        assert_eq!(
            library.snapshot(&all).unwrap().decks.len(),
            classic.len() + 1
        );
        let (first, _) = library.import(&backup, &classic).unwrap();
        assert_eq!((first.imported, first.skipped), (expansion.len(), 0));
        let (again, snapshot) = library.import(&backup, &all).unwrap();
        assert_eq!((again.imported, again.skipped), (0, expansion.len()));
        assert!(snapshot.decks.contains(&personal));
        // The published client can also import the full backup over the previous nine.
        library
            .transaction(&classic, |decks| {
                decks.retain(|d| !expansion[9..].contains(d));
                Ok(())
            })
            .unwrap();
        let (upgrade, upgraded) = library.import(&backup, &classic).unwrap();
        assert_eq!((upgrade.imported, upgrade.skipped), (9, 9));
        assert_eq!(upgraded.decks.len(), all.len() + 1);
        assert!(upgraded.decks.contains(&personal));
        drop(library);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn current_default_and_all_class_presets_preserve_explicit_history() {
        let current = game_content::classic_classes_v48().unwrap();
        assert_eq!(current.cards().len(), 460);
        assert_eq!(
            current.cards().values().filter(|c| c.collectible).count(),
            383
        );
        assert_eq!(
            current
                .cards()
                .values()
                .filter(|c| c.collectible && c.class == Class::Shaman)
                .count(),
            25
        );
        assert_eq!(current.identity().release_id, SEEDED_RELEASE);
        for class in Class::ALL {
            let fixed = game_content::fixed_deck_for(SEEDED_RELEASE, class).unwrap();
            assert!(game_engine::inspect_deck(&current, class, &fixed).is_empty());
        }
        for class in Class::ALL {
            let cards = player_deck_for(&current, class, None, None, 48).unwrap();
            assert!(game_engine::inspect_deck(&current, class, &cards).is_empty());
        }
        let history = game_content::classic_classes_v44().unwrap();
        let prior = game_content::classic_classes_v45().unwrap();
        for class in Class::ALL {
            let fixed = game_content::fixed_deck_for("classic-4944-classes-v45", class).unwrap();
            assert!(game_engine::inspect_deck(&prior, class, &fixed).is_empty());
        }
        let prior_v46 = game_content::classic_classes_v46().unwrap();
        for class in Class::ALL {
            let fixed = game_content::fixed_deck_for("classic-4944-classes-v46", class).unwrap();
            assert!(game_engine::inspect_deck(&prior_v46, class, &fixed).is_empty());
        }
        let catalogs = vec![
            Arc::new(current),
            Arc::new(prior_v46),
            Arc::new(prior),
            Arc::new(history),
        ];
        for content in &catalogs {
            assert_eq!(
                catalog_for(&catalogs, content.identity())
                    .unwrap()
                    .identity(),
                content.identity()
            );
        }
        let seeds = deck_logic::seeds(&catalogs).unwrap();
        assert_eq!(seeds.len(), 18);
        assert!(seeds.iter().all(|deck| deck.release_id == SEEDED_RELEASE));
    }

    fn temp_decks() -> std::path::PathBuf {
        std::env::temp_dir()
            .join(format!("oldays-deck-seed-test-{}", fresh_id().unwrap()))
            .join("decks.json")
    }

    #[test]
    fn explicit_deck_overrides_preset_and_invalid_decks_fail() {
        let content = game_content::classic_classes_v48().unwrap();
        let fixed = game_content::fixed_deck_for(SEEDED_RELEASE, Class::Warrior).unwrap();
        let selected = player_deck_for(
            &content,
            Class::Warrior,
            Some(fixed.clone()),
            Some("unknown"),
            9,
        )
        .unwrap();
        assert_eq!(selected, fixed);
        assert!(player_deck_for(&content, Class::Warrior, Some(vec![]), None, 0).is_err());
        assert!(player_deck_for(&content, Class::Warrior, None, Some("unknown"), 0).is_err());
        let preset = player_deck_for(
            &content,
            Class::Warrior,
            None,
            Some("cn-4944-warrior-17"),
            0,
        )
        .unwrap();
        assert_eq!(
            preset,
            deck_logic::live_presets(SEEDED_RELEASE)
                .unwrap()
                .into_iter()
                .find(|p| p.id == "cn-4944-warrior-17")
                .unwrap()
                .cards
        );
    }

    #[test]
    fn seed_is_idempotent_and_deleted_decks_do_not_return() {
        let path = temp_decks();
        let catalogs = catalog();
        let decks = load_and_seed_decks(&path, &catalogs).unwrap();
        assert_eq!(decks.len(), 18);
        assert!(decks.iter().all(|d| d.release_id == SEEDED_RELEASE
            && d.id.starts_with("builtin-classic-4944-classes-v48-")));
        assert_eq!(load_and_seed_decks(&path, &catalogs).unwrap(), decks);
        let mut remaining = decks.clone();
        remaining.remove(0);
        game_storage::save_decks(&path, &remaining).unwrap();
        assert_eq!(load_and_seed_decks(&path, &catalogs).unwrap(), remaining);
    }

    #[test]
    fn seed_rejects_corruption_and_never_displaces_full_library() {
        let path = temp_decks();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"broken json").unwrap();
        assert!(load_and_seed_decks(&path, &catalog()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"broken json");
        let template = deck_logic::live_presets(SEEDED_RELEASE).unwrap().remove(0);
        let full: Vec<_> = (0..game_storage::MAX_DECKS)
            .map(|i| game_storage::SavedDeck {
                id: format!("user-{i}"),
                name: "用户牌组".into(),
                release_id: SEEDED_RELEASE.into(),
                class: class_name(template.class),
                cards: template.cards.iter().map(|c| c.0.clone()).collect(),
            })
            .collect();
        game_storage::save_decks(&path, &full).unwrap();
        assert_eq!(load_and_seed_decks(&path, &catalog()).unwrap(), full);
        assert_eq!(game_storage::load_decks(&path).unwrap(), full);
    }
}
