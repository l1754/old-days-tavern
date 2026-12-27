//! Synthetic offline disk evidence for v46; never reads a player save or old QA.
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

const RELEASE: &str = "classic-4944-classes-v46";
const RULES: &str = "classic-slice-rules-v108";
const ENGINE: &str = "engine-slice-v108";
const SEED_TRIALS: u64 = 512;

fn catalog() -> Arc<ContentCatalog> {
    let content = Arc::new(game_content::classic_classes_v46().unwrap());
    assert_eq!(content.identity().release_id, RELEASE);
    assert_eq!(content.identity().ruleset_id, RULES);
    assert_eq!(content.cards().len(), 405);
    assert_eq!(
        content.cards().values().filter(|c| c.collectible).count(),
        332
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
        let parent =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tools/warlock-next/storage");
        fs::create_dir_all(&parent).unwrap();
        let root = parent.join(format!("run-{}-{}", std::process::id(), stamp()));
        fs::create_dir(&root).expect("new isolated run directory, never reuse evidence");
        eprintln!("WARLOCK_STORAGE_ROOT {}", root.display());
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
    println!("WARLOCK_DISK_CHECKPOINT {summary}");
    witnesses
}

fn random_word(state: &mut u64) -> u64 {
    // Test-driver PRNG only, never the authoritative game RNG.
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
fn warlock_v46_random_real_disk_checkpoints_resume_both_views() {
    let content = catalog();
    let opponents = [
        Class::Mage,
        Class::Warrior,
        Class::Druid,
        Class::Hunter,
        Class::Paladin,
        Class::Priest,
        Class::Warlock,
        Class::Warlock,
    ];
    let mut count = 0;
    for (index, opponent) in opponents.into_iter().enumerate() {
        let seed = 46_000 + index as u64;
        let config = GameConfig {
            seed,
            classes: [Class::Warlock, opponent],
            decks: [
                game_content::fixed_deck_for(RELEASE, Class::Warlock).unwrap(),
                game_content::fixed_deck_for(RELEASE, opponent).unwrap(),
            ],
        };
        let mut rig = Rig::new("random", content.clone(), config);
        let mut driver = 0x46_c0_ff_ee_u64 ^ seed;
        for checkpoint_index in 0..3 {
            let gap = 1 + (random_word(&mut driver) % 3) as usize;
            for _ in 0..gap {
                if rig.game.outcome().is_some() {
                    rig.fail("random legal prefix finished before its required checkpoint");
                }
                let player = actor(&rig.game);
                let action = random_action(&rig.game.observe(player), &mut driver);
                rig.step(player, action);
            }
            checkpoint(
                &mut rig,
                &format!("random-{checkpoint_index}"),
                4,
                |view, _| random_action(view, &mut driver),
            );
            count += 1;
        }
    }
    assert_eq!(
        count, 24,
        "eight seeds times three nonempty real disk checkpoints"
    );
}

#[test]
fn warlock_v46_corruption_copy_real_disk_keeps_original_caster_anchor() {
    let mut rig = prepared(
        "corruption-copy",
        46_100,
        [Class::Warlock, Class::Warrior],
        [&["CS2_063", "EX1_564"], &["CS2_120"]],
        [&[], &[]],
        |_| true,
    );
    rig.play(PlayerId::Two, "CS2_120", None);
    rig.turn(PlayerId::One);
    let target = minion_target(&rig.game.observe(PlayerId::One), PlayerId::Two, "CS2_120");
    rig.play(PlayerId::One, "CS2_063", Some(target));
    let initial = rig.game.observe(PlayerId::One);
    assert_eq!(
        initial.players[1].board[0].corruption_casters,
        vec![PlayerId::One]
    );
    checkpoint(&mut rig, "marked-before-copy", 1, |view, _| {
        play_action(
            view,
            "EX1_564",
            Some(minion_target(view, PlayerId::Two, "CS2_120")),
        )
        .unwrap()
    });
    let copied = rig.game.observe(PlayerId::One);
    for p in PlayerId::ALL {
        assert_eq!(copied.players[p.index()].board.len(), 1);
        assert_eq!(copied.players[p.index()].board[0].card_id.0, "CS2_120");
        assert_eq!(
            copied.players[p.index()].board[0].corruption_casters,
            vec![PlayerId::One]
        );
    }
    checkpoint(&mut rig, "copy-before-noncaster-turn", 1, |_, _| {
        Action::EndTurn
    });
    assert_eq!(rig.game.active_player(), PlayerId::Two);
    assert!(rig
        .game
        .observe(PlayerId::Two)
        .players
        .iter()
        .all(|p| p.board.len() == 1));
    checkpoint(
        &mut rig,
        "both-survive-noncaster-before-caster-start",
        1,
        |_, _| Action::EndTurn,
    );
    assert_eq!(rig.game.active_player(), PlayerId::One);
    assert!(rig
        .game
        .observe(PlayerId::One)
        .players
        .iter()
        .all(|p| p.board.is_empty()));
}

#[test]
fn warlock_v46_power_overwhelming_copy_real_disk_expires_at_current_end() {
    let mut rig = prepared(
        "power-copy",
        46_200,
        [Class::Warlock, Class::Warrior],
        [&["CS2_120", "EX1_316", "EX1_564"], &[]],
        [&[], &[]],
        |_| true,
    );
    rig.play(PlayerId::One, "CS2_120", None);
    let target = minion_target(&rig.game.observe(PlayerId::One), PlayerId::One, "CS2_120");
    rig.play(PlayerId::One, "EX1_316", Some(target));
    let buffed = rig.game.observe(PlayerId::One).players[0].board[0].clone();
    assert!(buffed.expires_this_turn);
    assert_eq!((buffed.attack, buffed.health, buffed.max_health), (6, 7, 7));
    checkpoint(&mut rig, "buff-before-faceless-copy", 1, |view, _| {
        play_action(
            view,
            "EX1_564",
            Some(minion_target(view, PlayerId::One, "CS2_120")),
        )
        .unwrap()
    });
    let copied = rig.game.observe(PlayerId::One);
    assert_eq!(copied.players[0].board.len(), 2);
    assert!(copied.players[0]
        .board
        .iter()
        .all(|m| m.expires_this_turn && m.attack == 6 && m.health == 7));
    checkpoint(&mut rig, "two-expiring-bodies-before-end", 1, |_, _| {
        Action::EndTurn
    });
    assert!(rig.game.observe(PlayerId::One).players[0].board.is_empty());
}

fn make_hand_room(rig: &mut Rig) -> bool {
    while rig.game.observe(PlayerId::One).hand.len() > 8 {
        let view = rig.game.observe(PlayerId::One);
        let action = view
            .legal_actions
            .iter()
            .filter_map(|a| match &a.action {
                Action::PlayCard {
                    card, target: None, ..
                } => view
                    .hand
                    .iter()
                    .find(|c| c.handle == *card)
                    .filter(|c| {
                        rig.content
                            .card(&c.card_id)
                            .is_some_and(|d| d.class == Class::Neutral)
                    })
                    .map(|c| (c.cost, a.action.clone())),
                _ => None,
            })
            .min_by_key(|(cost, _)| *cost)
            .map(|(_, action)| action);
        let Some(action) = action else { return false };
        rig.step(PlayerId::One, action);
    }
    true
}

fn sense_real_probe(rig: &Rig) -> bool {
    let mut probe = rig.clone();
    if !make_hand_room(&mut probe) {
        return false;
    }
    let before = probe.game.observe(PlayerId::One);
    let Some(action) = play_action(&before, "EX1_317", None) else {
        return false;
    };
    let events = probe.step(PlayerId::One, action);
    let after = probe.game.observe(PlayerId::One);
    before.players[0].deck_count == after.players[0].deck_count + 2
        && events[0]
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    PlayerEvent::Drawn {
                        player: PlayerId::One,
                        card: Some(_),
                        ..
                    }
                )
            })
            .count()
            == 2
}

fn assert_discarded(events: &[Vec<PlayerEvent>; 2], count: usize) {
    let identities = events.each_ref().map(|stream| {
        stream
            .iter()
            .filter_map(|event| match event {
                PlayerEvent::Discarded {
                    player: PlayerId::One,
                    card,
                    ..
                } => Some(card.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(identities[0].len(), count);
    assert_eq!(
        identities[0], identities[1],
        "only actually discarded identities are public"
    );
}

#[test]
fn warlock_v46_sense_demons_and_soulfire_real_disk_preserves_hidden_inventory() {
    let mut rig = prepared(
        "sense-real-discard",
        46_300,
        [Class::Warlock, Class::Warrior],
        [&["EX1_317", "EX1_308"], &[]],
        [&["CS2_065", "EX1_319", "EX1_306"], &[]],
        sense_real_probe,
    );
    assert!(make_hand_room(&mut rig));
    let before = rig.game.observe(PlayerId::One);
    let events = rig.play(PlayerId::One, "EX1_317", None);
    let after = rig.game.observe(PlayerId::One);
    assert_eq!(
        before.players[0].deck_count,
        after.players[0].deck_count + 2
    );
    let drawn: Vec<_> = events[0]
        .iter()
        .filter_map(|event| match event {
            PlayerEvent::Drawn {
                player: PlayerId::One,
                card: Some(id),
                ..
            } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(drawn.len(), 2);
    assert!(drawn
        .iter()
        .all(|id| rig.content.card(id).unwrap().race == Some(Race::Demon)));
    assert_eq!(
        events[1]
            .iter()
            .filter(|event| matches!(
                event,
                PlayerEvent::Drawn {
                    player: PlayerId::One,
                    card: None,
                    ..
                }
            ))
            .count(),
        2
    );
    assert!(!events[1].iter().any(|event| matches!(
        event,
        PlayerEvent::Drawn {
            player: PlayerId::One,
            card: Some(_),
            ..
        }
    )));
    let hand_before = after.hand.len();
    let suffix = checkpoint(
        &mut rig,
        "after-private-two-demon-draw-before-soulfire",
        1,
        |view, _| play_action(view, "EX1_308", Some(Target::Hero(PlayerId::Two))).unwrap(),
    );
    assert_discarded(&suffix[0], 1);
    assert_eq!(rig.game.observe(PlayerId::One).hand.len(), hand_before - 2);
    checkpoint(
        &mut rig,
        "after-public-one-discard-private-remainder",
        1,
        |_, _| Action::EndTurn,
    );
}

#[test]
fn warlock_v46_sense_fallback_and_doomguard_real_disk_preserves_random_discard() {
    let mut rig = prepared(
        "sense-fallback-discard-two",
        46_400,
        [Class::Warlock, Class::Warrior],
        [&["EX1_317", "EX1_310", "EX1_310"], &[]],
        [&[], &[]],
        |candidate| {
            let mut probe = candidate.clone();
            make_hand_room(&mut probe)
                && play_action(&probe.game.observe(PlayerId::One), "EX1_317", None).is_some()
        },
    );
    assert!(make_hand_room(&mut rig));
    let before = rig.game.observe(PlayerId::One);
    let events = rig.play(PlayerId::One, "EX1_317", None);
    let after = rig.game.observe(PlayerId::One);
    assert_eq!(before.players[0].deck_count, after.players[0].deck_count);
    assert_eq!(before.players[0].fatigue, after.players[0].fatigue);
    assert_eq!(
        after
            .hand
            .iter()
            .filter(|c| c.card_id.0 == "EX1_317t")
            .count(),
        2
    );
    assert_eq!(
        events[0]
            .iter()
            .filter(|event| matches!(event, PlayerEvent::Created {
        player: PlayerId::One, card: Some(id)
    } if id.0 == "EX1_317t"))
            .count(),
        2
    );
    assert_eq!(
        events[1]
            .iter()
            .filter(|event| matches!(
                event,
                PlayerEvent::Created {
                    player: PlayerId::One,
                    card: None
                }
            ))
            .count(),
        2
    );
    checkpoint(
        &mut rig,
        "private-created-imps-before-next-turn",
        2,
        |_, _| Action::EndTurn,
    );
    let hand_before = rig.game.observe(PlayerId::One).hand.len();
    let suffix = checkpoint(&mut rig, "before-doomguard-discard-two", 1, |view, _| {
        play_action(view, "EX1_310", None).unwrap()
    });
    assert_discarded(&suffix[0], 2);
    assert_eq!(rig.game.observe(PlayerId::One).hand.len(), hand_before - 3);
    assert!(rig.game.observe(PlayerId::One).players[0]
        .board
        .iter()
        .any(|m| m.card_id.0 == "EX1_310"));
}

fn assert_jaraxxus(view: &PlayerObservation) {
    let player = &view.players[0];
    assert_eq!(player.class, Class::Warlock);
    assert_eq!(player.hero_card_id, Some("EX1_323h".into()));
    assert_eq!(player.hero_max_health, Some(15));
    assert_eq!(player.hero_race, Some(Race::Demon));
    assert_eq!(player.hero_power_card_id, Some("EX1_tk33".into()));
    assert!(player.board.iter().all(|m| m.card_id.0 != "EX1_323"));
}

#[test]
fn warlock_v46_jaraxxus_real_disk_keeps_fatigue_power_cap_and_weapon() {
    let mut rig = prepared(
        "jaraxxus-fatigue",
        46_500,
        [Class::Warlock, Class::Priest],
        [
            &["EX1_323", "EX1_315", "EX1_315", "CS2_061", "EX1_620"],
            &[],
        ],
        [&[], &[]],
        |_| true,
    );
    rig.play(PlayerId::One, "EX1_315", None);
    rig.play(PlayerId::One, "EX1_315", None);
    rig.refresh(PlayerId::One);
    // Keep the legal hand and board intact; normal turn-start draws exhaust the
    // deck and produce fatigue. No persisted/private field is assigned by tests.
    for _ in 0..80 {
        let view = rig.game.observe(PlayerId::One);
        if rig.game.active_player() == PlayerId::One && view.players[0].fatigue > 0 {
            break;
        }
        rig.end();
    }
    assert_eq!(rig.game.active_player(), PlayerId::One);
    let before_tap = rig.game.observe(PlayerId::One);
    assert_eq!(before_tap.players[0].deck_count, 0);
    assert_eq!(before_tap.players[0].fatigue, 1);
    rig.step(PlayerId::One, Action::UseHeroPower { target: None });
    let before = rig.game.observe(PlayerId::One);
    assert_eq!(before.players[0].fatigue, 2);
    assert!(before.players[0].power_used);
    let replacement = checkpoint(
        &mut rig,
        "old-power-used-fatigue-two-before-replace",
        1,
        |view, _| play_action(view, "EX1_323", None).unwrap(),
    );
    assert!(replacement[0][0]
        .iter()
        .any(|event| matches!(event, PlayerEvent::HeroReplaced {
        player: PlayerId::One, hero, hero_power, health: 15, max_health: 15, race: Race::Demon,
    } if hero.0 == "EX1_323h" && hero_power.0 == "EX1_tk33")));
    let replaced = rig.game.observe(PlayerId::One);
    assert_jaraxxus(&replaced);
    assert_eq!(replaced.players[0].health, 15);
    assert_eq!(replaced.players[0].fatigue, 2);
    assert!(!replaced.players[0].power_used);
    assert_eq!(replaced.players[0].armor, 0);
    let weapon = replaced.players[0].weapon.as_ref().unwrap();
    assert_eq!(weapon.card_id.0, "EX1_323w");
    assert_eq!((weapon.attack, weapon.durability), (3, 8));
    assert_eq!(
        replaced
            .hand
            .iter()
            .find(|c| c.card_id.0 == "EX1_620")
            .unwrap()
            .cost,
        16
    );
    checkpoint(&mut rig, "new-hero-before-refreshed-inferno", 1, |_, _| {
        Action::UseHeroPower { target: None }
    });
    let inferno = rig.game.observe(PlayerId::One);
    assert_jaraxxus(&inferno);
    assert!(inferno.players[0].power_used);
    let token = inferno.players[0]
        .board
        .iter()
        .find(|m| m.card_id.0 == "EX1_tk34")
        .unwrap();
    assert_eq!((token.attack, token.health), (6, 6));
    checkpoint(&mut rig, "inferno-before-blood-fury-attack", 1, |_, _| {
        Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
        }
    });
    let attacked = rig.game.observe(PlayerId::One);
    assert_eq!(attacked.players[0].weapon.as_ref().unwrap().durability, 7);
    assert_eq!(attacked.players[0].hero_attacks_used, 1);
    checkpoint(&mut rig, "used-weapon-before-opponent-turn", 1, |_, _| {
        Action::EndTurn
    });
    assert_eq!(rig.game.active_player(), PlayerId::Two);
    checkpoint(
        &mut rig,
        "full-fifteen-before-priest-heal-cap",
        1,
        |_, _| Action::UseHeroPower {
            target: Some(Target::Hero(PlayerId::One)),
        },
    );
    assert_eq!(rig.game.observe(PlayerId::One).players[0].health, 15);
    checkpoint(&mut rig, "fatigue-two-before-next-empty-draw", 1, |_, _| {
        Action::EndTurn
    });
    let fatigued = rig.game.observe(PlayerId::One);
    assert_jaraxxus(&fatigued);
    assert_eq!(fatigued.players[0].fatigue, 3);
    assert_eq!(fatigued.players[0].health, 12);
    assert_eq!(fatigued.players[0].weapon.as_ref().unwrap().durability, 7);
    assert_eq!(
        fatigued
            .hand
            .iter()
            .find(|c| c.card_id.0 == "EX1_620")
            .unwrap()
            .cost,
        13
    );
    checkpoint(&mut rig, "fatigued-hero-before-drain-life", 1, |view, _| {
        play_action(view, "CS2_061", Some(Target::Hero(PlayerId::Two))).unwrap()
    });
    assert_eq!(rig.game.observe(PlayerId::One).players[0].health, 14);
    checkpoint(
        &mut rig,
        "healed-replacement-before-continuing",
        1,
        |_, _| Action::EndTurn,
    );
}
