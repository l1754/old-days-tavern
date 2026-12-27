//! Real isolated disk checkpoints. Policies consume only the acting observation.
//! Cross-player views/digests below are trusted offline assertions, never agent input.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{load, save, FileKind};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

const V43: &str = "classic-4944-classes-v43";
const V44: &str = "classic-4944-classes-v44";
const COMPLETE: [Class; 4] = [Class::Mage, Class::Warrior, Class::Druid, Class::Hunter];

#[derive(Clone, Copy, Debug)]
enum Kind {
    Mulligan,
    Secret,
    Tracking,
    Weapon,
    ReturnedCost,
    GrantedShield,
    Wisdom,
    PaladinSecret,
}

#[derive(Clone, Copy, Debug)]
struct Case {
    index: usize,
    seed: u64,
    classes: [Class; 2],
    kind: Kind,
    release: &'static str,
}

fn case(index: usize) -> Case {
    assert!(index < 23);
    let (kind, classes, release, seed) = match index {
        0..=3 => (
            Kind::Mulligan,
            [COMPLETE[index], COMPLETE[(index + 1) % 4]],
            V43,
            index as u64,
        ),
        4..=7 => (
            Kind::Secret,
            [Class::Hunter, COMPLETE[index - 4]],
            V43,
            index as u64,
        ),
        8..=11 => (
            Kind::Tracking,
            [Class::Hunter, COMPLETE[index - 8]],
            V43,
            index as u64,
        ),
        12..=15 => (
            Kind::Weapon,
            [Class::Warrior, COMPLETE[index - 12]],
            V43,
            index as u64,
        ),
        16..=19 => (
            Kind::ReturnedCost,
            [Class::Hunter, COMPLETE[index - 16]],
            V43,
            index as u64,
        ),
        20 => (Kind::GrantedShield, [Class::Paladin, Class::Mage], V44, 44),
        21 => (Kind::Wisdom, [Class::Paladin, Class::Warrior], V44, 45),
        22 => (Kind::PaladinSecret, [Class::Paladin, Class::Druid], V44, 46),
        _ => unreachable!(),
    };
    Case {
        index,
        seed,
        classes,
        kind,
        release,
    }
}

fn target(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Mulligan => None,
        Kind::Secret => Some("EX1_533"),
        Kind::Tracking => Some("DS1_184"),
        Kind::Weapon => Some("CS2_106"),
        Kind::ReturnedCost => Some("EX1_611"),
        Kind::GrantedShield => Some("EX1_371"),
        Kind::Wisdom => Some("EX1_363"),
        Kind::PaladinSecret => Some("EX1_130"),
    }
}

// Two copies per nonlegendary card; no authoritative state injection. A sorted
// pinned catalog supplies neutral bodies so every class can use the same policy.
fn deck(content: &ContentCatalog, special: Option<&str>) -> Vec<CardId> {
    let count = if special.is_some() { 14 } else { 15 };
    let mut ids: Vec<_> = content
        .cards()
        .values()
        .filter(|c| {
            c.collectible
                && c.class == Class::Neutral
                && c.kind == CardKind::Minion
                && c.cost <= 5
                && c.attack > 0
                && c.rarity != Some(Rarity::Legendary)
                && c.effects.is_empty()
                && c.deathrattle.is_empty()
                && c.end_of_turn.is_empty()
                && c.start_of_turn.is_empty()
                && !c.keywords.contains(&Keyword::Taunt)
                && !c.keywords.contains(&Keyword::CantAttack)
        })
        .take(count)
        .map(|c| c.id.clone())
        .collect();
    assert_eq!(
        ids.len(),
        count,
        "pinned catalog must supply enough neutral fixture bodies"
    );
    if let Some(id) = special {
        ids.push(id.into());
    }
    ids.into_iter().flat_map(|id| [id.clone(), id]).collect()
}

fn run_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tools/paladin-next/storage")
            .join(format!("run-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        root
    })
}

fn actor(game: &Game) -> PlayerId {
    if game.phase() == Phase::Mulligan {
        PlayerId::ALL
            .into_iter()
            .find(|p| {
                game.legal_actions(*p)
                    .iter()
                    .any(|a| matches!(a.action, Action::Mulligan { .. }))
            })
            .expect("pending mulligan actor")
    } else {
        game.active_player()
    }
}

fn matches_target(view: &PlayerObservation, action: &Action, id: &str) -> bool {
    matches!(action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==*card && c.card_id.0==id))
}

fn neutral_play(view: &PlayerObservation, content: &ContentCatalog) -> Option<Action> {
    view.legal_actions.iter().find(|l|matches!(&l.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==*card && content.card(&c.card_id).is_some_and(|d|d.kind==CardKind::Minion)))).map(|l|l.action.clone())
}

fn base_choice(view: &PlayerObservation) -> Option<Action> {
    if view.phase == Phase::Mulligan {
        return Some(Action::Mulligan { cards: vec![] });
    }
    view.tracking_candidates
        .first()
        .map(|c| Action::ChooseTracking { card: c.handle })
}

fn setup_choice(view: &PlayerObservation, content: &ContentCatalog, case: Case) -> Action {
    if let Some(a) = base_choice(view) {
        return a;
    }
    if view.viewer == PlayerId::One {
        if let Some(id) = target(case.kind) {
            if let Some(l)=view.legal_actions.iter().find(|l| {
                if !matches_target(view,&l.action,id) {return false;}
                if matches!(case.kind,Kind::GrantedShield|Kind::Wisdom) {
                    return matches!(&l.action,Action::PlayCard{target:Some(Target::Minion(handle)),..} if view.players[0].board.iter().any(|m|m.handle==*handle));
                }
                true
            }) {return l.action.clone();}
        }
    }
    if matches!(case.kind, Kind::Weapon) && view.viewer == PlayerId::One {
        if let Some(l)=view.legal_actions.iter().find(|l|matches!(l.action,Action::Attack{attacker:Target::Hero(p),defender:Target::Hero(enemy)} if p==view.viewer && enemy==view.viewer.other())) {return l.action.clone();}
    }
    // Only the designated opponent attacks into the public enemy secret for
    // Freezing Trap. No opposing hand/secret identity is read by this policy.
    if matches!(case.kind, Kind::ReturnedCost)
        && view.viewer == PlayerId::Two
        && !view.players[0].secrets.is_empty()
    {
        if let Some(l) = view.legal_actions.iter().find(|l| {
            matches!(
                l.action,
                Action::Attack {
                    attacker: Target::Minion(_),
                    defender: Target::Hero(PlayerId::One)
                }
            )
        }) {
            return l.action.clone();
        }
    }
    // Cooperative trades free hand/board space, preventing an unseen target
    // card from being burnt. Never attack a hero during setup otherwise.
    if let Some(l) = view.legal_actions.iter().find(|l| {
        matches!(
            l.action,
            Action::Attack {
                defender: Target::Minion(_),
                ..
            }
        )
    }) {
        return l.action.clone();
    }
    neutral_play(view, content).unwrap_or(Action::EndTurn)
}

fn witnessed(game: &Game, replay: &FullReplay, kind: Kind) -> bool {
    let own = game.observe(PlayerId::One);
    match kind {
        Kind::Mulligan => own.phase == Phase::Mulligan && replay.steps.len() == 1,
        Kind::Secret | Kind::PaladinSecret => !own.players[0].secrets.is_empty(),
        Kind::Tracking => own.tracking_candidates.len() == 3,
        Kind::Weapon => own.players[0]
            .weapon
            .as_ref()
            .is_some_and(|w| w.card_id.0 == "CS2_106" && w.durability == 1),
        Kind::ReturnedCost => game
            .observe(PlayerId::Two)
            .hand
            .iter()
            .any(|c| c.cost_increase == 2),
        Kind::GrantedShield => own.players[0]
            .board
            .iter()
            .any(|m| m.granted_divine_shield && m.divine_shield),
        Kind::Wisdom => own.players[0]
            .board
            .iter()
            .any(|m| m.wisdom_casters.contains(&PlayerId::One)),
    }
}

fn build(case: Case, content: Arc<ContentCatalog>, dir: &Path) -> (Game, FullReplay) {
    let config = GameConfig {
        seed: case.seed,
        classes: case.classes,
        decks: [deck(&content, target(case.kind)), deck(&content, None)],
    };
    let mut game = Game::new(content.clone(), config.clone()).unwrap();
    let mut replay = FullReplay::new(&game, config).unwrap();
    for _ in 0..400 {
        if witnessed(&game, &replay, case.kind) {
            return (game, replay);
        }
        if game.outcome().is_some() {
            break;
        }
        let p = actor(&game);
        let action = setup_choice(&game.observe(p), &content, case);
        replay.apply_and_record(&mut game, p, action).unwrap();
    }
    fs::write(dir.join("setup-failure.json"),serde_json::to_vec_pretty(&json!({"case":format!("{case:?}"),"replay":replay,"digest":game.full_information_digest()})).unwrap()).unwrap();
    panic!(
        "fixed checkpoint not reached in 400 legal actions: {case:?}; evidence={}",
        dir.display()
    );
}

fn assert_same(left: &Game, right: &Game) {
    assert_eq!(
        left.full_information_digest(),
        right.full_information_digest()
    );
    for p in PlayerId::ALL {
        assert_eq!(left.observe(p), right.observe(p));
        assert_eq!(left.legal_actions(p), right.legal_actions(p));
    }
}

fn continuation(view: &PlayerObservation, content: &ContentCatalog) -> Action {
    if let Some(a) = base_choice(view) {
        return a;
    }
    view.legal_actions.iter().find(|l|matches!(l.action,Action::Attack{defender:Target::Hero(p),..} if p==view.viewer.other())).map(|l|l.action.clone())
        .or_else(||neutral_play(view,content)).unwrap_or(Action::EndTurn)
}

fn checkpoint(index: usize) {
    let case = case(index);
    let content = Arc::new(if case.release == V43 {
        game_content::classic_classes_v43().unwrap()
    } else {
        game_content::classic_classes_v44().unwrap()
    });
    assert_eq!(content.identity().release_id, case.release);
    let dir = run_root().join(format!("checkpoint-{index:02}-seed-{}", case.seed));
    fs::create_dir(&dir).unwrap();
    let (mut game, mut replay) = build(case, content.clone(), &dir);
    assert!(witnessed(&game, &replay, case.kind));
    let initial_digest = game.full_information_digest();
    let initial_steps = replay.steps.len();
    let save_path = dir.join("checkpoint.save.json");
    save(&save_path, &replay, FileKind::Save, content.clone()).unwrap();
    // This is an actual filesystem read; no encode/decode-only substitute.
    let bytes = fs::read(&save_path).unwrap();
    assert!(!bytes.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(envelope["format"], "classic-tavern-full-information");
    assert_eq!(envelope["payload"]["kind"], "Save");
    let mut disk_replay = load(&save_path, FileKind::Save, content.clone()).unwrap();
    assert_eq!(disk_replay, replay);
    let mut restored = disk_replay.replay(content.clone()).unwrap();
    assert_same(&game, &restored);
    assert!(witnessed(&restored, &disk_replay, case.kind));
    let mut resumed = 0;
    for _ in 0..24 {
        if game.outcome().is_some() {
            break;
        }
        let p = actor(&game);
        let action = continuation(&game.observe(p), &content);
        let first = replay
            .apply_and_record(&mut game, p, action.clone())
            .unwrap();
        let second = disk_replay
            .apply_and_record(&mut restored, p, action)
            .unwrap();
        assert_eq!(first.events, second.events);
        assert_same(&game, &restored);
        assert_eq!(replay, disk_replay);
        resumed += 1;
    }
    assert!(resumed > 0, "no continuation must not pass");
    let replay_path = dir.join("continued.replay.json");
    save(
        &replay_path,
        &disk_replay,
        FileKind::Replay,
        content.clone(),
    )
    .unwrap();
    let replay_bytes = fs::read(&replay_path).unwrap();
    let loaded = load(&replay_path, FileKind::Replay, content.clone()).unwrap();
    assert_eq!(loaded, disk_replay);
    assert_same(&game, &loaded.replay(content.clone()).unwrap());
    assert_same(&game, &replay.replay(content.clone()).unwrap());
    let summary = json!({"index":case.index,"seed":case.seed,"classes":case.classes,"kind":format!("{:?}",case.kind),"release":content.identity(),"decks":replay.config.decks,"checkpoint_steps":initial_steps,"checkpoint_digest":initial_digest,"mechanism_witness":true,"actual_save_load":true,"both_observations_equal":true,"continued_actions":resumed,"continued_events_equal":true,"continued_digest":game.full_information_digest(),"full_replay_equal":true,"save_path":save_path,"save_bytes":bytes.len(),"save_sha256":format!("{:x}",Sha256::digest(&bytes)),"replay_path":replay_path,"replay_bytes":replay_bytes.len(),"replay_sha256":format!("{:x}",Sha256::digest(&replay_bytes))});
    fs::write(
        dir.join("summary.json"),
        serde_json::to_vec_pretty(&summary).unwrap(),
    )
    .unwrap();
    println!("READINESS_DISK_CHECKPOINT {}", summary);
}

macro_rules! cases {($($name:ident => $id:expr),* $(,)?) => {$ (#[test] fn $name() {checkpoint($id);})*};}
cases! {
    readiness_v43_00_mage_mulligan => 0, readiness_v43_01_warrior_mulligan => 1,
    readiness_v43_02_druid_mulligan => 2, readiness_v43_03_hunter_mulligan => 3,
    readiness_v43_04_secret_mage => 4, readiness_v43_05_secret_warrior => 5,
    readiness_v43_06_secret_druid => 6, readiness_v43_07_secret_hunter => 7,
    readiness_v43_08_tracking_mage => 8, readiness_v43_09_tracking_warrior => 9,
    readiness_v43_10_tracking_druid => 10, readiness_v43_11_tracking_hunter => 11,
    readiness_v43_12_weapon_mage => 12, readiness_v43_13_weapon_warrior => 13,
    readiness_v43_14_weapon_druid => 14, readiness_v43_15_weapon_hunter => 15,
    readiness_v43_16_returned_cost_mage => 16, readiness_v43_17_returned_cost_warrior => 17,
    readiness_v43_18_returned_cost_druid => 18, readiness_v43_19_returned_cost_hunter => 19,
    readiness_v44_20_granted_shield => 20, readiness_v44_21_wisdom => 21,
    readiness_v44_22_paladin_secret => 22,
}
