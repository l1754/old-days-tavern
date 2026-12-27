//! Manifest-driven disk smoke scenarios. Complements mechanism-specific and random checkpoints.
use game_engine::{FullReplay, Game, GameConfig};
use game_model::*;
use game_storage::{load, save, FileKind};
use serde::Deserialize;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
struct Batch {
    release: String,
    ruleset: String,
    rng: String,
    checkpoints: Vec<Scenario>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Scenario {
    classes: [Class; 2],
    seed: u64,
    after: usize,
    resume: usize,
}

fn same(a: &Game, b: &Game) {
    assert_eq!(a.full_information_digest(), b.full_information_digest());
    for seat in PlayerId::ALL {
        assert_eq!(a.observe(seat), b.observe(seat));
        assert_eq!(a.legal_actions(seat), b.legal_actions(seat));
    }
}

fn action(game: &Game) -> (PlayerId, Action) {
    if game.phase() == Phase::Mulligan {
        let seat = PlayerId::ALL
            .into_iter()
            .find(|&p| {
                game.legal_actions(p)
                    .iter()
                    .any(|l| matches!(l.action, Action::Mulligan { .. }))
            })
            .unwrap();
        return (seat, Action::Mulligan { cards: vec![] });
    }
    let seat = game.active_player();
    let view = game.observe(seat);
    let next = view
        .legal_actions
        .iter()
        .find(|l| matches!(l.action, Action::PlayCard { .. }))
        .or_else(|| {
            view.legal_actions
                .iter()
                .find(|l| !matches!(l.action, Action::Concede))
        })
        .expect("no legal continuation");
    (seat, next.action.clone())
}

fn checkpoint(dir: &Path, catalog: Arc<ContentCatalog>, case: &Scenario) {
    assert!((1..=600).contains(&case.resume) && case.after <= 600);
    let config = GameConfig {
        seed: case.seed,
        classes: case.classes,
        decks: case.classes.map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        }),
    };
    let mut game = Game::new(catalog.clone(), config.clone()).unwrap();
    let mut replay = FullReplay::new(&game, config).unwrap();
    for _ in 0..case.after {
        let (seat, a) = action(&game);
        replay.apply_and_record(&mut game, seat, a).unwrap();
    }
    verify_disk(dir, catalog, game, replay, case.resume);
}

fn verify_disk(
    dir: &Path,
    catalog: Arc<ContentCatalog>,
    mut game: Game,
    mut replay: FullReplay,
    resume: usize,
) {
    fs::create_dir(dir).unwrap();
    let path = dir.join("checkpoint.save.json");
    save(&path, &replay, FileKind::Save, catalog.clone()).unwrap();
    let mut disk = load(&path, FileKind::Save, catalog.clone()).unwrap();
    assert_eq!(disk, replay);
    let mut restored = disk.replay(catalog.clone()).unwrap();
    same(&game, &restored);
    for _ in 0..resume {
        let (seat, a) = action(&game);
        let x = replay.apply_and_record(&mut game, seat, a.clone()).unwrap();
        let y = disk.apply_and_record(&mut restored, seat, a).unwrap();
        assert_eq!(x.events, y.events);
        same(&game, &restored);
        assert_eq!(disk, replay);
    }
    let path = dir.join("continued.replay.json");
    save(&path, &disk, FileKind::Replay, catalog.clone()).unwrap();
    let loaded = load(&path, FileKind::Replay, catalog.clone()).unwrap();
    assert_eq!(loaded, replay);
    same(&game, &loaded.replay(catalog).unwrap());
}

#[test]
fn naxx_token_survives_disk_and_classic_cannot_load_it() {
    check_expansion_disk(
        Arc::new(game_content::naxx_classes_v1().unwrap()),
        Class::Hunter,
        "FP1_002",
        |view| {
            view.players
                .iter()
                .any(|p| p.board.iter().any(|m| m.card_id.0 == "FP1_002t"))
        },
    );
}

#[test]
fn naxx_end_copy_survives_disk_and_classic_cannot_load_it() {
    check_expansion_disk(
        Arc::new(game_content::naxx_classes_v2().unwrap()),
        Class::Druid,
        "FP1_003",
        |view| {
            view.players.iter().any(|p| {
                p.board
                    .iter()
                    .any(|m| m.card_id.0 == "FP1_003" && m.copy_at_end)
            })
        },
    );
}

#[test]
fn workshop_spare_part_survives_disk() {
    check_expansion_disk(
        Arc::new(game_content::gvg_classes_v1().unwrap()),
        Class::Hunter,
        "GVG_082",
        |view| view.hand.iter().any(|c| c.card_id.0.starts_with("PART_")),
    );
}

#[test]
fn workshop_boom_bots_survive_disk() {
    check_expansion_disk(
        Arc::new(game_content::gvg_classes_v1().unwrap()),
        Class::Druid,
        "GVG_110",
        |view| {
            view.players
                .iter()
                .any(|p| p.board.iter().filter(|m| m.card_id.0 == "GVG_110t").count() == 2)
        },
    );
}

fn check_expansion_disk(
    catalog: Arc<game_model::ContentCatalog>,
    class: Class,
    source: &str,
    matches_checkpoint: impl Fn(&PlayerObservation) -> bool,
) {
    let classes = [class; 2];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap());
    for seed in 0..128 {
        let config = GameConfig {
            classes,
            decks: decks.clone(),
            seed,
        };
        let mut game = Game::new(catalog.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&game, config).unwrap();
        for seat in PlayerId::ALL {
            replay
                .apply_and_record(&mut game, seat, Action::Mulligan { cards: vec![] })
                .unwrap();
        }
        for _ in 0..20 {
            let seat = game.active_player();
            let view = game.observe(seat);
            let play = view.legal_actions.iter().find(|x| matches!(x.action,Action::PlayCard{card,..} if view.hand.iter().any(|c| c.handle==card && c.card_id.0==source)));
            let attack = view.legal_actions.iter().find(|x| {
                matches!(
                    x.action,
                    Action::Attack {
                        defender: Target::Minion(_),
                        ..
                    }
                )
            });
            let action = attack
                .or(play)
                .map(|x| x.action.clone())
                .unwrap_or(Action::EndTurn);
            replay.apply_and_record(&mut game, seat, action).unwrap();
            if matches_checkpoint(&game.observe(seat)) {
                let dir = std::env::temp_dir().join(format!(
                    "expansion-{source}-{}-{}",
                    std::process::id(),
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_nanos()
                ));
                let workshop = catalog.identity().release_id == game_content::GVG_RELEASE;
                verify_disk(&dir, catalog, game, replay, 6);
                if workshop {
                    assert!(load(
                        &dir.join("checkpoint.save.json"),
                        FileKind::Save,
                        Arc::new(game_content::naxx_classes_v2().unwrap())
                    )
                    .is_err());
                }
                assert!(load(
                    &dir.join("checkpoint.save.json"),
                    FileKind::Save,
                    Arc::new(game_content::classic_classes_v48().unwrap())
                )
                .is_err());
                return;
            }
        }
    }
    panic!("no matching checkpoint for {source}")
}

#[test]
fn v48_discount_and_turn_counter_survive_disk() {
    let catalog = Arc::new(game_content::classic_classes_v48().unwrap());
    let classes = [Class::Rogue, Class::Shaman];
    let decks = classes
        .map(|class| game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap());
    for seed in 0..128 {
        let config = GameConfig {
            classes,
            decks: decks.clone(),
            seed,
        };
        let mut game = Game::new(catalog.clone(), config.clone()).unwrap();
        let mut replay = FullReplay::new(&game, config).unwrap();
        for seat in PlayerId::ALL {
            replay
                .apply_and_record(&mut game, seat, Action::Mulligan { cards: vec![] })
                .unwrap();
        }
        let seat = PlayerId::One;
        if game.active_player() != seat {
            continue;
        }
        let v = game.observe(seat);
        let Some(prep) = v.hand.iter().find(|c| c.card_id.0 == "EX1_145") else {
            continue;
        };
        let play = v
            .legal_actions
            .iter()
            .find(|x| matches!(x.action,Action::PlayCard{card,..} if card==prep.handle))
            .unwrap();
        replay
            .apply_and_record(&mut game, seat, play.action.clone())
            .unwrap();
        let p = &game.observe(seat).players[0];
        assert_eq!((p.cards_played_this_turn, p.next_spell_discount), (1, 3));
        let dir = std::env::temp_dir().join(format!(
            "prep-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        verify_disk(&dir, catalog, game, replay, 6);
        return;
    }
    panic!("no preparation checkpoint");
}

#[test]
fn registered_batch_checkpoints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let out = root
        .join(".tools/batch-checkpoints")
        .join(format!("{}-{stamp}", std::process::id()));
    fs::create_dir_all(&out).unwrap();
    let catalogs = game_content::available_catalogs().unwrap();
    let mut paths: Vec<_> = fs::read_dir(root.join("content/batches"))
        .unwrap()
        .map(|p| p.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    for path in paths {
        let spec: Batch = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(path.file_stem().unwrap().to_str().unwrap(), spec.release);
        let catalog = catalogs
            .iter()
            .find(|c| c.identity().release_id == spec.release)
            .expect("unregistered batch");
        assert_eq!(catalog.identity().ruleset_id, spec.ruleset);
        assert_eq!(catalog.identity().rng_version, spec.rng);
        assert!(!spec.checkpoints.is_empty());
        for (i, case) in spec.checkpoints.iter().enumerate() {
            let dir = out.join(format!("{}-{i}", spec.release));
            eprintln!("{case:?} {}", dir.display());
            checkpoint(&dir, Arc::new(catalog.clone()), case);
            let mut rng = case.seed ^ 0x5eed4944;
            for sample in 0..4 {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                let random = Scenario {
                    seed: rng,
                    after: 2 + ((rng >> 32) % 14) as usize,
                    resume: 5,
                    classes: case.classes,
                };
                checkpoint(
                    &dir.join(format!("random-{sample}")),
                    Arc::new(catalog.clone()),
                    &random,
                );
            }
        }
    }
}
