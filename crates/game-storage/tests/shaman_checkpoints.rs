//! New v47 synthetic disk checkpoints; no player data, private state injection, or old QA.
//! SHAMAN-CONTRACT revision 1. Runtime outputs are evidence only after actual execution.
//! Every state comes from Game::new plus public legal Actions. Both-view evidence
//! is trusted test output, not policy input. No private engine-state injection.
use game_engine::{FullReplay, Game, GameConfig, ReplayStep};
use game_model::*;
use game_storage::{load, save, FileKind};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

const RELEASE: &str = "classic-4944-classes-v47";
const RULES: &str = "classic-slice-rules-v109";
const ENGINE: &str = "engine-slice-v109";
const SEED_TRIALS: u64 = 512;

fn catalog() -> Arc<ContentCatalog> {
    let content = Arc::new(game_content::classic_classes_v47().unwrap());
    assert_eq!(content.identity().release_id, RELEASE);
    assert_eq!(content.identity().ruleset_id, RULES);
    assert_eq!(content.cards().len(), 432);
    assert_eq!(
        content.cards().values().filter(|c| c.collectible).count(),
        357
    );
    content
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
}

fn run_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tools/shaman-next/storage");
        fs::create_dir_all(&parent).unwrap();
        let root = parent.join(format!("run-{}-{}", std::process::id(), stamp()));
        fs::create_dir(&root).expect("new isolated run directory, never reuse evidence");
        eprintln!("SHAMAN_STORAGE_ROOT {}", root.display());
        root
    })
}

fn write_new(path: &Path, value: &Value) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap();
    file.write_all(&serde_json::to_vec_pretty(value).unwrap())
        .unwrap();
    file.sync_all().unwrap();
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
            .expect("pending mulligan player")
    } else {
        game.active_player()
    }
}

fn play_action(view: &PlayerObservation, id: &str, target: Option<Target>) -> Option<Action> {
    view.legal_actions
        .iter()
        .find_map(|legal| match &legal.action {
            Action::PlayCard {
                card,
                target: actual,
                ..
            } if *actual == target
                && view
                    .hand
                    .iter()
                    .any(|c| c.handle == *card && c.card_id.0 == id) =>
            {
                Some(legal.action.clone())
            }
            _ => None,
        })
}

fn minion_target(view: &PlayerObservation, owner: PlayerId, id: &str) -> Target {
    Target::Minion(
        view.players[owner.index()]
            .board
            .iter()
            .find(|m| m.card_id.0 == id)
            .expect("public target body")
            .handle,
    )
}

#[derive(Clone)]
struct Rig {
    name: &'static str,
    content: Arc<ContentCatalog>,
    game: Game,
    replay: FullReplay,
}

impl Rig {
    fn new(name: &'static str, content: Arc<ContentCatalog>, config: GameConfig) -> Self {
        let game = Game::new(content.clone(), config.clone()).expect("legal constructed decks");
        let replay = FullReplay::new(&game, config).unwrap();
        assert_eq!(replay.semantics_version, ENGINE);
        Self {
            name,
            content,
            game,
            replay,
        }
    }

    fn fail(&self, message: &str) -> ! {
        let dir = run_root().join(format!("failure-{}-{}", self.name, stamp()));
        fs::create_dir(&dir).unwrap();
        write_new(
            &dir.join("legal-prefix.json"),
            &json!({
                "scope": "synthetic-offline-full-information-only", "message": message,
                "replay": self.replay, "both_observations": PlayerId::ALL.map(|p| self.game.observe(p)),
                "digest": self.game.full_information_digest(),
            }),
        );
        panic!("{message}; retained prefix={}", dir.display());
    }

    fn step(&mut self, player: PlayerId, action: Action) -> [Vec<PlayerEvent>; 2] {
        if !self
            .game
            .legal_actions(player)
            .iter()
            .any(|a| a.action == action)
        {
            self.fail(&format!("selected action is not legal: {action:?}"));
        }
        let request = ActionRequest {
            expected_revision: self.game.revision(),
            action,
        };
        let transitions = match self.game.apply_for_both(player, request.clone()) {
            Ok(result) => result,
            Err(error) => self.fail(&format!("public legal apply failed: {error:?}")),
        };
        self.replay.steps.push(ReplayStep {
            actor: player,
            request,
            digest: self.game.full_information_digest(),
        });
        transitions.map(|transition| transition.events)
    }

    fn end(&mut self) {
        self.step(self.game.active_player(), Action::EndTurn);
    }

    fn turn(&mut self, player: PlayerId) {
        if self.game.active_player() != player {
            self.end();
        }
        assert_eq!(self.game.active_player(), player);
    }

    fn refresh(&mut self, player: PlayerId) {
        self.turn(player);
        self.end();
        self.end();
    }

    fn play(
        &mut self,
        player: PlayerId,
        id: &str,
        target: Option<Target>,
    ) -> [Vec<PlayerEvent>; 2] {
        self.turn(player);
        let action = match play_action(&self.game.observe(player), id, target) {
            Some(action) => action,
            None => self.fail(&format!("missing legal play {id}")),
        };
        self.step(player, action)
    }
}

// Legal 30-card deck, at most two nonlegendaries/one legendary. Harmless neutral
// filler is deterministic and cheap; it is never a fabricated hand/deck order.
fn deck(content: &ContentCatalog, class: Class, needed: &[&str], extra: &[&str]) -> Vec<CardId> {
    let mut result = vec![];
    for id in needed.iter().chain(extra.iter()) {
        let id = CardId::from(*id);
        if result.contains(&id) {
            continue;
        }
        let def = content.card(&id).expect("fixed source card");
        assert!(def.collectible && (def.class == class || def.class == Class::Neutral));
        result.push(id.clone());
        if def.rarity != Some(Rarity::Legendary) {
            result.push(id);
        }
    }
    let mut filler: Vec<_> = content
        .cards()
        .values()
        .filter(|c| {
            c.collectible
                && c.class == Class::Neutral
                && c.kind == CardKind::Minion
                && c.rarity != Some(Rarity::Legendary)
                && c.effects.is_empty()
                && c.deathrattle.is_empty()
                && c.start_of_turn.is_empty()
                && c.end_of_turn.is_empty()
        })
        .collect();
    filler.sort_by(|a, b| (a.cost, &a.id).cmp(&(b.cost, &b.id)));
    for def in filler {
        if result.contains(&def.id) {
            continue;
        }
        for _ in 0..2 {
            if result.len() < 30 {
                result.push(def.id.clone());
            }
        }
    }
    assert_eq!(result.len(), 30);
    result
}

fn prepared(
    name: &'static str,
    seed_start: u64,
    classes: [Class; 2],
    needed: [&[&str]; 2],
    extra: [&[&str]; 2],
    accept: impl Fn(&Rig) -> bool,
) -> Rig {
    let content = catalog();
    let decks = PlayerId::ALL.map(|p| {
        deck(
            &content,
            classes[p.index()],
            needed[p.index()],
            extra[p.index()],
        )
    });
    let mut last = None;
    for seed in seed_start..seed_start + SEED_TRIALS {
        let config = GameConfig {
            seed,
            classes,
            decks: decks.clone(),
        };
        let mut rig = Rig::new(name, content.clone(), config);
        for p in PlayerId::ALL {
            rig.step(p, Action::Mulligan { cards: vec![] });
        }
        for _ in 0..22 {
            if rig
                .game
                .observe(PlayerId::One)
                .players
                .iter()
                .all(|p| p.max_mana == 10)
            {
                break;
            }
            rig.end();
        }
        rig.turn(PlayerId::One);
        let ready = PlayerId::ALL.into_iter().zip(needed).all(|(p, ids)| {
            let hand = rig.game.observe(p).hand;
            ids.iter().all(|id| {
                hand.iter().filter(|c| c.card_id.0 == *id).count()
                    >= ids.iter().filter(|other| *other == id).count()
            })
        });
        if ready && accept(&rig) {
            write_new(
                &run_root().join(format!("selected-{}-seed-{seed}.json", rig.name)),
                &json!({"case": rig.name, "seed": seed, "seed_start": seed_start,
                    "seed_trials_budget": SEED_TRIALS, "needed": needed,
                    "legal_prefix": rig.replay, "release": rig.content.identity(),
                    "scope": "synthetic-offline-full-information-only"}),
            );
            return rig;
        }
        last = Some(rig);
    }
    last.unwrap()
        .fail("bounded seed search exhausted; no mechanism coverage claimed")
}

fn assert_private_projection(view: &PlayerObservation) {
    let value = serde_json::to_value(view).unwrap();
    for key in ["seed", "rng", "rng_state", "decks", "opponent_hand"] {
        assert!(value.get(key).is_none(), "private observation field {key}");
    }
    for player in value["players"].as_array().unwrap() {
        assert!(player.get("hand").is_none());
        assert!(player.get("deck").is_none());
        assert!(player.get("seed").is_none());
        assert!(player.get("rng").is_none());
    }
    assert_eq!(
        view.hand.len(),
        view.players[view.viewer.index()].hand_count
    );
    assert!(view.players[view.viewer.other().index()]
        .secrets
        .iter()
        .all(|s| s.card_id.is_none()));
}

fn assert_same(left: &Game, right: &Game) {
    assert_eq!(
        left.full_information_digest(),
        right.full_information_digest()
    );
    for viewer in PlayerId::ALL {
        let view = left.observe(viewer);
        assert_private_projection(&view);
        assert_eq!(view, right.observe(viewer));
        assert_eq!(left.legal_actions(viewer), right.legal_actions(viewer));
    }
}

// Save -> actual read -> load -> rebuild; then identical public actions/events
// on both games; then Replay -> actual read -> load -> full replay comparison.
fn checkpoint(
    rig: &mut Rig,
    label: &str,
    requested_continuations: usize,
    mut choose: impl FnMut(&PlayerObservation, usize) -> Action,
) -> Vec<[Vec<PlayerEvent>; 2]> {
    assert!(requested_continuations > 0);
    if rig.game.outcome().is_some() {
        rig.fail("finished before creating the required nonempty disk checkpoint");
    }
    let dir = run_root().join(format!(
        "{}-{label}-seed-{}-step-{:04}",
        rig.name,
        rig.replay.config.seed,
        rig.replay.steps.len()
    ));
    fs::create_dir(&dir).unwrap();
    write_new(
        &dir.join("requested.json"),
        &json!({"schema": 1, "checkpoint": label, "case": rig.name,
            "requested_checkpoints": 1, "completed_checkpoints": 0,
            "requested_continuations": requested_continuations,
            "seed_trials_budget": SEED_TRIALS, "contract_revision": 1,
            "test_source_sha256": format!("{:x}", Sha256::digest(include_bytes!("shaman_checkpoints.rs"))),
            "engine": ENGINE, "release": rig.content.identity(),
            "legal_prefix": rig.replay}),
    );
    let initial_digest = rig.game.full_information_digest();
    let initial_steps = rig.replay.steps.len();
    let before_views = PlayerId::ALL.map(|p| rig.game.observe(p));
    let save_path = dir.join("checkpoint.save.json");
    assert!(!save_path.exists());
    save(&save_path, &rig.replay, FileKind::Save, rig.content.clone()).unwrap();
    let save_bytes = fs::read(&save_path).expect("read bytes from real Save file");
    assert!(!save_bytes.is_empty());
    let envelope: Value = serde_json::from_slice(&save_bytes).unwrap();
    assert_eq!(envelope["format"], "classic-tavern-full-information");
    assert_eq!(envelope["payload"]["kind"], "Save");
    let mut disk_replay = load(&save_path, FileKind::Save, rig.content.clone()).unwrap();
    assert_eq!(disk_replay, rig.replay);
    let mut restored = disk_replay.replay(rig.content.clone()).unwrap();
    assert_same(&rig.game, &restored);
    let mut witnesses = vec![];
    let mut continuations = vec![];
    for offset in 0..requested_continuations {
        if rig.game.outcome().is_some() {
            rig.fail("finished before executing the required nonempty suffix");
        }
        let player = actor(&rig.game);
        let view = rig.game.observe(player);
        let action = choose(&view, offset);
        let request = ActionRequest {
            expected_revision: restored.revision(),
            action: action.clone(),
        };
        assert!(restored
            .legal_actions(player)
            .iter()
            .any(|a| a.action == action));
        let original_events = rig.step(player, action);
        let disk_events = restored
            .apply_for_both(player, request.clone())
            .unwrap()
            .map(|t| t.events);
        assert_eq!(
            original_events, disk_events,
            "{label}: both-player event streams"
        );
        let step = rig.replay.steps.last().unwrap().clone();
        assert_eq!(step.actor, player);
        assert_eq!(step.request, request);
        disk_replay.steps.push(step);
        assert_same(&rig.game, &restored);
        assert_eq!(disk_replay, rig.replay);
        continuations.push(json!({"actor": player, "request": request,
            "both_events": original_events, "digest": rig.game.full_information_digest()}));
        witnesses.push(original_events);
    }
    assert_eq!(continuations.len(), requested_continuations);
    let replay_path = dir.join("continued.replay.json");
    assert!(!replay_path.exists());
    save(
        &replay_path,
        &disk_replay,
        FileKind::Replay,
        rig.content.clone(),
    )
    .unwrap();
    let replay_bytes = fs::read(&replay_path).expect("read bytes from real Replay file");
    assert!(!replay_bytes.is_empty());
    let replay_envelope: Value = serde_json::from_slice(&replay_bytes).unwrap();
    assert_eq!(replay_envelope["payload"]["kind"], "Replay");
    let loaded = load(&replay_path, FileKind::Replay, rig.content.clone()).unwrap();
    assert_eq!(loaded, rig.replay);
    assert_same(&rig.game, &loaded.replay(rig.content.clone()).unwrap());
    assert_same(&rig.game, &rig.replay.replay(rig.content.clone()).unwrap());
    let summary = json!({"schema": 1, "scope": "synthetic-offline-full-information-only",
        "case": rig.name, "checkpoint": label, "release": rig.content.identity(),
        "requested_checkpoints": 1, "completed_checkpoints": 1, "completed_continuations": continuations.len(),
        "engine": ENGINE, "contract_revision": 1, "seed_trials_budget": SEED_TRIALS,
        "test_source_sha256": format!("{:x}", Sha256::digest(include_bytes!("shaman_checkpoints.rs"))),
        "seed": rig.replay.config.seed, "decks": rig.replay.config.decks,
        "checkpoint_steps": initial_steps, "checkpoint_digest": initial_digest,
        "both_checkpoint_observations": before_views,
        "actual_save_load": true, "actual_replay_load": true,
        "both_observations_and_legal_actions_equal": true,
        "requested_continuations": requested_continuations, "continued_actions": continuations.len(),
        "continuations": continuations, "final_digest": rig.game.full_information_digest(),
        "save": {"path": save_path, "bytes": save_bytes.len(), "sha256": format!("{:x}", Sha256::digest(&save_bytes))},
        "replay": {"path": replay_path, "bytes": replay_bytes.len(), "sha256": format!("{:x}", Sha256::digest(&replay_bytes))}});
    write_new(&dir.join("summary.json"), &summary);
    println!("SHAMAN_DISK_CHECKPOINT {summary}");
    witnesses
}

fn face_attack(attacker: Target) -> Action {
    Action::Attack {
        attacker,
        defender: Target::Hero(PlayerId::Two),
    }
}

fn body(view: &PlayerObservation, id: &str) -> MinionView {
    view.players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == id)
        .expect("required public body")
        .clone()
}

fn has_attack(view: &PlayerObservation, attacker: Target) -> bool {
    view.legal_actions
        .iter()
        .any(|a| matches!(a.action, Action::Attack { attacker: actual, .. } if actual == attacker))
}

#[test]
fn shaman_v47_overload_pending_locked_disk_cross_turn() {
    let mut rig = prepared(
        "overload",
        47_100,
        [Class::Shaman, Class::Warrior],
        [&["EX1_258", "EX1_238"], &[]],
        [&[], &[]],
        |_| true,
    );
    rig.play(PlayerId::One, "EX1_258", None);
    rig.play(PlayerId::One, "EX1_238", Some(Target::Hero(PlayerId::Two)));
    let view = rig.game.observe(PlayerId::One);
    assert_eq!(
        (
            view.players[0].overload_pending,
            view.players[0].overload_locked
        ),
        (1, 0)
    );
    assert_eq!(
        (body(&view, "EX1_258").attack, body(&view, "EX1_258").health),
        (3, 5)
    );
    checkpoint(&mut rig, "pending-before-next-owner-turn", 2, |_, _| {
        Action::EndTurn
    });
    let view = rig.game.observe(PlayerId::One);
    assert_eq!(
        (
            view.players[0].overload_pending,
            view.players[0].overload_locked
        ),
        (0, 1)
    );
    assert_eq!((view.players[0].max_mana, view.players[0].mana), (10, 9));
    checkpoint(&mut rig, "locked-before-following-owner-turn", 2, |_, _| {
        Action::EndTurn
    });
    let view = rig.game.observe(PlayerId::One);
    assert_eq!(
        (
            view.players[0].overload_pending,
            view.players[0].overload_locked,
            view.players[0].mana
        ),
        (0, 0, 10)
    );
}

#[test]
fn shaman_v47_far_sight_instance_discount_disk_then_play() {
    let mut rig = prepared(
        "far-sight",
        47_700,
        [Class::Shaman, Class::Warrior],
        [&["CS2_053"], &[]],
        [&["CS2_182", "CS2_200"], &[]],
        |rig| {
            let mut probe = rig.clone();
            probe.play(PlayerId::One, "CS2_053", None);
            let view = probe.game.observe(PlayerId::One);
            view.hand.iter().any(|c| {
                c.cost_reduction == 3
                    && probe.content.card(&c.card_id).is_some_and(|d| {
                        d.kind == CardKind::Minion && d.cost >= 3 && d.effects.is_empty()
                    })
                    && view.legal_actions.iter().any(|a| {
                        matches!(a.action, Action::PlayCard { card, target: None, .. } if card == c.handle)
                    })
            })
        },
    );
    checkpoint(&mut rig, "before-far-sight-draw", 1, |view, _| {
        play_action(view, "CS2_053", None).unwrap()
    });
    let before = rig.game.observe(PlayerId::One);
    let drawn = before
        .hand
        .iter()
        .find(|c| c.cost_reduction == 3)
        .unwrap()
        .clone();
    let printed = rig.content.card(&drawn.card_id).unwrap().cost;
    assert_eq!(drawn.cost, printed.saturating_sub(3));
    assert_eq!(
        before.hand.iter().filter(|c| c.cost_reduction != 0).count(),
        1
    );
    assert!(before
        .hand
        .iter()
        .filter(|c| c.card_id == drawn.card_id && c.handle != drawn.handle)
        .all(|c| c.cost_reduction == 0));
    checkpoint(&mut rig, "discounted-instance-before-play", 1, |view, _| {
        view.legal_actions.iter().find(|a| {
            matches!(a.action, Action::PlayCard { card, target: None, .. } if card == drawn.handle)
        }).unwrap().action.clone()
    });
    let after = rig.game.observe(PlayerId::One);
    assert_eq!(after.players[0].mana, before.players[0].mana - drawn.cost);
    assert_eq!(body(&after, &drawn.card_id.0).cost_reduction, 3);
    checkpoint(&mut rig, "played-discounted-instance", 2, |_, _| {
        Action::EndTurn
    });
}

#[test]
fn shaman_v47_granted_windfury_preserves_spent_attack_disk() {
    let mut rig = prepared(
        "granted-windfury",
        48_300,
        [Class::Shaman, Class::Warrior],
        [&["CS2_182", "CS2_039"], &[]],
        [&[], &[]],
        |_| true,
    );
    rig.play(PlayerId::One, "CS2_182", None);
    rig.refresh(PlayerId::One);
    let target = minion_target(&rig.game.observe(PlayerId::One), PlayerId::One, "CS2_182");
    rig.step(PlayerId::One, face_attack(target));
    assert_eq!(
        body(&rig.game.observe(PlayerId::One), "CS2_182").attacks_used,
        1
    );
    assert!(!has_attack(&rig.game.observe(PlayerId::One), target));
    checkpoint(&mut rig, "one-attack-before-grant", 1, |view, _| {
        play_action(view, "CS2_039", Some(target)).unwrap()
    });
    let enchanted = body(&rig.game.observe(PlayerId::One), "CS2_182");
    assert!(enchanted.granted_windfury && enchanted.windfury);
    assert_eq!(enchanted.attacks_used, 1);
    checkpoint(
        &mut rig,
        "granted-with-one-spent-before-second",
        1,
        |_, _| face_attack(target),
    );
    let view = rig.game.observe(PlayerId::One);
    assert_eq!(body(&view, "CS2_182").attacks_used, 2);
    assert!(!has_attack(&view, target));
    checkpoint(&mut rig, "two-attacks-spent", 2, |_, _| Action::EndTurn);
}

#[test]
fn shaman_v47_doomhammer_weapon_replacement_keeps_global_attack_count_disk() {
    let mut rig = prepared(
        "doomhammer",
        48_900,
        [Class::Shaman, Class::Warrior],
        [&["EX1_567", "EX1_567", "EX1_247"], &[]],
        [&[], &[]],
        |_| true,
    );
    rig.play(PlayerId::One, "EX1_567", None);
    rig.refresh(PlayerId::One);
    rig.step(PlayerId::One, face_attack(Target::Hero(PlayerId::One)));
    assert_eq!(
        rig.game.observe(PlayerId::One).players[0].hero_attacks_used,
        1
    );
    checkpoint(&mut rig, "one-hammer-attack-before-axe", 1, |view, _| {
        play_action(view, "EX1_247", None).unwrap()
    });
    let view = rig.game.observe(PlayerId::One);
    assert_eq!(
        view.players[0].weapon.as_ref().unwrap().card_id.0,
        "EX1_247"
    );
    assert_eq!(view.players[0].hero_attacks_used, 1);
    assert!(!has_attack(&view, Target::Hero(PlayerId::One)));
    checkpoint(
        &mut rig,
        "spent-normal-weapon-before-second-hammer",
        1,
        |view, _| play_action(view, "EX1_567", None).unwrap(),
    );
    let view = rig.game.observe(PlayerId::One);
    assert_eq!(view.players[0].hero_attacks_used, 1);
    assert!(has_attack(&view, Target::Hero(PlayerId::One)));
    checkpoint(&mut rig, "second-hammer-one-spent", 1, |_, _| {
        face_attack(Target::Hero(PlayerId::One))
    });
    let view = rig.game.observe(PlayerId::One);
    assert_eq!(view.players[0].hero_attacks_used, 2);
    assert_eq!(view.players[0].weapon.as_ref().unwrap().durability, 7);
    assert!(!has_attack(&view, Target::Hero(PlayerId::One)));
    checkpoint(&mut rig, "second-hammer-two-spent", 1, |_, _| {
        Action::EndTurn
    });
}

#[test]
fn shaman_v47_stacked_ancestral_spirits_disk_death_fresh_copies() {
    let mut rig = prepared(
        "ancestral-death",
        49_500,
        [Class::Shaman, Class::Mage],
        [&["CS2_182", "CS2_038", "CS2_038", "CS2_039"], &["CS2_029"]],
        [&[], &[]],
        |_| true,
    );
    rig.play(PlayerId::One, "CS2_182", None);
    let target = minion_target(&rig.game.observe(PlayerId::One), PlayerId::One, "CS2_182");
    rig.play(PlayerId::One, "CS2_038", Some(target));
    checkpoint(&mut rig, "one-ancestral-before-stack", 1, |view, _| {
        play_action(view, "CS2_038", Some(target)).unwrap()
    });
    assert_eq!(
        body(&rig.game.observe(PlayerId::One), "CS2_182").ancestral_spirits,
        2
    );
    rig.play(PlayerId::One, "CS2_039", Some(target));
    assert!(body(&rig.game.observe(PlayerId::One), "CS2_182").granted_windfury);
    rig.turn(PlayerId::Two);
    checkpoint(
        &mut rig,
        "two-ancestral-before-lethal-fireball",
        1,
        |view, _| {
            play_action(
                view,
                "CS2_029",
                Some(minion_target(view, PlayerId::One, "CS2_182")),
            )
            .unwrap()
        },
    );
    let view = rig.game.observe(PlayerId::One);
    assert_eq!(view.players[0].board.len(), 2);
    for copy in &view.players[0].board {
        assert_eq!(copy.card_id.0, "CS2_182");
        assert_eq!((copy.attack, copy.health, copy.max_health), (4, 5, 5));
        assert_eq!(copy.ancestral_spirits, 0);
        assert!(!copy.granted_windfury);
        assert_ne!(Target::Minion(copy.handle), target);
    }
    checkpoint(&mut rig, "two-fresh-copies-after-death", 2, |_, _| {
        Action::EndTurn
    });
}

#[test]
fn shaman_v47_ancestral_windfury_silence_and_hex_clear_disk() {
    // Independent legal games let each operation clear a nonzero stacked marker.
    for (name, seed, clear_id, label) in [
        ("ancestral-silence", 50_100, "EX1_245", "before-earth-shock"),
        ("ancestral-hex", 50_700, "EX1_246", "before-hex"),
    ] {
        let mut rig = prepared(
            name,
            seed,
            [Class::Shaman, Class::Warrior],
            [&["CS2_182", "CS2_038", "CS2_038", "CS2_039", clear_id], &[]],
            [&[], &[]],
            |_| true,
        );
        rig.play(PlayerId::One, "CS2_182", None);
        let target = minion_target(&rig.game.observe(PlayerId::One), PlayerId::One, "CS2_182");
        rig.play(PlayerId::One, "CS2_038", Some(target));
        rig.play(PlayerId::One, "CS2_038", Some(target));
        rig.play(PlayerId::One, "CS2_039", Some(target));
        rig.refresh(PlayerId::One);
        let enchanted = body(&rig.game.observe(PlayerId::One), "CS2_182");
        assert_eq!(enchanted.ancestral_spirits, 2);
        assert!(enchanted.granted_windfury);
        checkpoint(&mut rig, label, 1, |view, _| {
            play_action(view, clear_id, Some(target)).unwrap()
        });
        let view = rig.game.observe(PlayerId::One);
        assert_eq!(view.players[0].board.len(), 1);
        let cleared = &view.players[0].board[0];
        assert_eq!(cleared.ancestral_spirits, 0);
        assert!(!cleared.granted_windfury && !cleared.windfury);
        if clear_id == "EX1_245" {
            assert!(cleared.silenced);
            assert_eq!(cleared.card_id.0, "CS2_182");
            assert_eq!(cleared.health, 4);
        } else {
            assert_eq!(cleared.card_id.0, "hexfrog");
            assert_eq!((cleared.attack, cleared.health), (0, 1));
            assert!(cleared.taunt);
        }
        checkpoint(&mut rig, "cleared-enchantments", 2, |_, _| Action::EndTurn);
    }
}

#[test]
fn shaman_v47_lightning_storm_disk_rng_continues_identically() {
    let mut rig = prepared(
        "storm-rng",
        51_300,
        [Class::Shaman, Class::Warrior],
        [&["EX1_259", "EX1_259"], &["CS2_182", "CS2_200"]],
        [&[], &[]],
        |_| true,
    );
    rig.play(PlayerId::Two, "CS2_182", None);
    rig.play(PlayerId::Two, "CS2_200", None);
    rig.turn(PlayerId::One);
    let before = rig.game.observe(PlayerId::One).players[1].board.clone();
    assert_eq!(before.len(), 2);
    checkpoint(&mut rig, "before-first-random-storm", 1, |view, _| {
        play_action(view, "EX1_259", None).unwrap()
    });
    let after = rig.game.observe(PlayerId::One).players[1].board.clone();
    assert_eq!(after.len(), 2);
    for (original, damaged) in before.iter().zip(&after) {
        assert_eq!(original.handle, damaged.handle);
        assert!([2, 3].contains(&(original.health - damaged.health)));
    }
    // The saved prefix has already consumed authoritative RNG. The suffix
    // consumes it again, not merely a deterministic EndTurn-only continuation.
    checkpoint(
        &mut rig,
        "after-random-storm-before-next-rng",
        3,
        |view, index| {
            if index < 2 {
                Action::EndTurn
            } else {
                play_action(view, "EX1_259", None).unwrap()
            }
        },
    );
    checkpoint(&mut rig, "after-second-random-storm", 2, |_, _| {
        Action::EndTurn
    });
}

fn random_word(state: &mut u64) -> u64 {
    // Driver RNG only; authoritative game RNG remains inaccessible.
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn random_action(view: &PlayerObservation, state: &mut u64) -> Action {
    let candidates: Vec<_> = view
        .legal_actions
        .iter()
        .filter(|a| !matches!(a.action, Action::Concede | Action::TurnTimeout))
        .collect();
    assert!(!candidates.is_empty());
    candidates[(random_word(state) as usize) % candidates.len()]
        .action
        .clone()
}

#[test]
fn shaman_v47_random_real_disk_checkpoints_resume_both_views() {
    let content = catalog();
    let opponents = [
        Class::Mage,
        Class::Warrior,
        Class::Druid,
        Class::Hunter,
        Class::Paladin,
        Class::Priest,
        Class::Warlock,
        Class::Shaman,
    ];
    let mut completed = 0;
    for (index, opponent) in opponents.into_iter().enumerate() {
        let seed = 47_000 + index as u64;
        let config = GameConfig {
            seed,
            classes: [Class::Shaman, opponent],
            decks: [
                game_content::fixed_deck_for(RELEASE, Class::Shaman).unwrap(),
                game_content::fixed_deck_for(RELEASE, opponent).unwrap(),
            ],
        };
        let mut rig = Rig::new("random", content.clone(), config);
        let mut driver = 0x47_c0_ff_ee_u64 ^ seed;
        for index in 0..3 {
            for _ in 0..1 + (random_word(&mut driver) % 3) {
                if rig.game.outcome().is_some() {
                    rig.fail("random prefix ended before requested checkpoint");
                }
                let player = actor(&rig.game);
                let action = random_action(&rig.game.observe(player), &mut driver);
                rig.step(player, action);
            }
            checkpoint(&mut rig, &format!("random-{index}"), 4, |view, _| {
                random_action(view, &mut driver)
            });
            completed += 1;
        }
    }
    assert_eq!(completed, 24);
    println!("SHAMAN_RANDOM_COMPLETED requested=24 completed={completed} continuations=96");
}
