//! Single-match serial command boundary, independent of desktop, transport, AI and IO.
use game_engine::{FullReplay, Game, GameConfig, ReplayStep};
use game_model::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub protocol_version: u32,
    pub game_id: String,
    pub request_id: String,
    pub expected_revision: String,
    pub action: Action,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventBatch {
    pub sequence: String,
    pub actor: PlayerId,
    pub events: Vec<PlayerEvent>,
}
/// Authoritative turn clock projected to clients. Deterministic replay never
/// reads it; an expiry becomes an ordinary recorded `TurnTimeout` action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TurnTimerView {
    pub remaining_ms: u64,
    pub limit_ms: u64,
    #[serde(default)]
    pub paused: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub game_id: String,
    pub observation: PlayerObservation,
    pub log: Vec<EventBatch>,
    pub computer_pending: bool,
    #[serde(default)]
    pub timer: TurnTimerView,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ack {
    pub accepted_revision: String,
    pub snapshot: Snapshot,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionError {
    InvalidProtocol,
    InvalidRequest,
    WrongGame,
    DuplicateConflict,
    StaleRevision,
    IllegalAction,
    Finished,
}
impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for SessionError {}

#[derive(Clone, Debug)]
pub struct AiTicket {
    pub game_id: String,
    pub revision: String,
    pub observation: PlayerObservation,
}
#[derive(Clone)]
struct Cached {
    command: Command,
    ack: Ack,
}

pub struct Session {
    id: String,
    game: Game,
    replay: FullReplay,
    logs: [VecDeque<EventBatch>; 2],
    opponent_plays: [BTreeMap<CardId, usize>; 2],
    catalog: Arc<ContentCatalog>,
    cache: BTreeMap<(PlayerId, String), Cached>,
    cache_order: VecDeque<(PlayerId, String)>,
    turn_started: Instant,
    frozen_remaining: Option<Duration>,
    manual_pause: bool,
    model_wait: bool,
    limit: Duration,
}
pub const DEFAULT_TURN_MS: u64 = 75_000;
pub const NOZDORMU_TURN_MS: u64 = 15_000;
pub const NOZDORMU_CARD: &str = "EX1_560";
/// Shared by the live clock and tests: any Nozdormu copy on either board
/// turns the whole table into 15 second turns.
fn limit_for_cards<'a>(cards: impl Iterator<Item = &'a CardId>) -> Duration {
    if cards.into_iter().any(|card| card.0 == NOZDORMU_CARD) {
        Duration::from_millis(NOZDORMU_TURN_MS)
    } else {
        Duration::from_millis(DEFAULT_TURN_MS)
    }
}
impl Session {
    /// Restore only by executing accepted commands and verifying every checkpoint.
    /// The new game ID prevents delayed commands from the former session being reused.
    pub fn from_replay(
        id: String,
        content: Arc<ContentCatalog>,
        replay: FullReplay,
    ) -> Result<Self, game_engine::RuleError> {
        replay.replay(content.clone())?;
        let mut session = Self::new(id, content, replay.config.clone())?;
        for (i, step) in replay.steps.iter().enumerate() {
            session
                .submit(
                    step.actor,
                    Command {
                        protocol_version: 1,
                        game_id: session.id.clone(),
                        request_id: format!("restore:{i}"),
                        expected_revision: step.request.expected_revision.clone(),
                        action: step.request.action.clone(),
                    },
                )
                .map_err(|_| game_engine::RuleError::InvalidReplay)?;
            if session.game.full_information_digest() != step.digest {
                return Err(game_engine::RuleError::InvalidReplay);
            }
        }
        // Old transport retries belong to the former session, not the restored match.
        session.cache.clear();
        session.cache_order.clear();
        Ok(session)
    }
    pub fn new(
        id: String,
        content: Arc<ContentCatalog>,
        config: GameConfig,
    ) -> Result<Self, game_engine::RuleError> {
        let game = Game::new(content.clone(), config.clone())?;
        let replay = FullReplay::new(&game, config)?;
        Ok(Self {
            id,
            game,
            replay,
            logs: std::array::from_fn(|_| VecDeque::new()),
            opponent_plays: Default::default(),
            catalog: content,
            cache: BTreeMap::new(),
            cache_order: VecDeque::new(),
            turn_started: Instant::now(),
            frozen_remaining: None,
            manual_pause: false,
            model_wait: false,
            limit: Duration::from_millis(DEFAULT_TURN_MS),
        })
    }
    /// Nozdormu turns the shared clock into a 15 second turn while any copy is
    /// on either board. The limit is recomputed on every committed action.
    fn turn_limit(&self) -> Duration {
        let view = self.game.observe(PlayerId::One);
        limit_for_cards(
            view.players
                .iter()
                .flat_map(|player| player.board.iter().map(|m| &m.card_id)),
        )
    }
    fn reset_turn_clock(&mut self) {
        self.limit = self.turn_limit();
        self.turn_started = Instant::now();
        self.frozen_remaining = None;
        self.manual_pause = false;
        self.model_wait = false;
    }
    pub fn timer(&self) -> TurnTimerView {
        let remaining = match self.frozen_remaining {
            Some(remaining) => remaining,
            None => self.limit.saturating_sub(self.turn_started.elapsed()),
        };
        TurnTimerView {
            remaining_ms: remaining.as_millis().min(u128::from(u64::MAX)) as u64,
            limit_ms: self.limit.as_millis() as u64,
            paused: self.manual_pause,
        }
    }
    pub fn set_paused(&mut self, paused: bool) {
        self.manual_pause = paused;
        self.sync_clock();
    }
    /// A pending model request freezes only the deadline, not the worker.
    pub fn set_model_wait(&mut self, waiting: bool) {
        self.model_wait = waiting;
        self.sync_clock();
    }
    pub fn model_waiting(&self) -> bool {
        self.model_wait
    }
    fn sync_clock(&mut self) {
        if self.manual_pause || self.model_wait {
            if self.frozen_remaining.is_none() {
                self.frozen_remaining =
                    Some(self.limit.saturating_sub(self.turn_started.elapsed()));
            }
        } else if let Some(remaining) = self.frozen_remaining.take() {
            self.turn_started = Instant::now() - (self.limit.saturating_sub(remaining));
        }
    }
    /// Transport tick: records a timeout only once the active player is out of
    /// time. The recorded action makes replay independent of the wall clock.
    pub fn expire_timeout(&mut self) -> Option<Snapshot> {
        if self.game.phase() != Phase::Playing || self.frozen_remaining.is_some() {
            return None;
        }
        if self.timer().remaining_ms > 0 {
            return None;
        }
        let actor = self.game.active_player();
        let command = Command {
            protocol_version: 1,
            game_id: self.id.clone(),
            request_id: format!("timeout:{}", self.game.revision()),
            expected_revision: self.game.revision(),
            action: Action::TurnTimeout,
        };
        self.submit(actor, command).ok().map(|ack| ack.snapshot)
    }
    pub fn opponent_plays(&self, viewer: PlayerId) -> &BTreeMap<CardId, usize> {
        &self.opponent_plays[viewer.index()]
    }

    pub fn snapshot(&self, viewer: PlayerId) -> Snapshot {
        Snapshot {
            game_id: self.id.clone(),
            observation: self.game.observe(viewer),
            log: self.logs[viewer.index()].iter().cloned().collect(),
            computer_pending: self.computer_ticket().is_some(),
            timer: self.timer(),
        }
    }
    pub fn computer_ticket(&self) -> Option<AiTicket> {
        let view = self.game.observe(PlayerId::Two);
        let ready = if view.phase == Phase::Mulligan {
            view.legal_actions
                .iter()
                .any(|a| matches!(a.action, Action::Mulligan { .. }))
        } else {
            view.phase == Phase::Playing && view.active_player == PlayerId::Two
        };
        ready.then(|| AiTicket {
            game_id: self.id.clone(),
            revision: view.revision.clone(),
            observation: view,
        })
    }
    pub fn submit(&mut self, actor: PlayerId, command: Command) -> Result<Ack, SessionError> {
        if command.protocol_version != 1 {
            return Err(SessionError::InvalidProtocol);
        }
        if command.game_id != self.id {
            return Err(SessionError::WrongGame);
        }
        if command.request_id.is_empty()
            || command.request_id.len() > 96
            || !command.request_id.is_ascii()
            || command.expected_revision.len() > 20
        {
            return Err(SessionError::InvalidRequest);
        }
        if let Action::Mulligan { cards } = &command.action {
            if cards.len() > 4 {
                return Err(SessionError::InvalidRequest);
            }
        }
        let key = (actor, command.request_id.clone());
        if let Some(cached) = self.cache.get(&key) {
            return if cached.command == command {
                Ok(cached.ack.clone())
            } else {
                Err(SessionError::DuplicateConflict)
            };
        }
        if command.expected_revision != self.game.revision() {
            return Err(SessionError::StaleRevision);
        }
        let request = ActionRequest {
            expected_revision: command.expected_revision.clone(),
            action: command.action.clone(),
        };
        let results = self
            .game
            .apply_for_both(actor, request.clone())
            .map_err(|e| match e {
                game_engine::RuleError::StaleRevision => SessionError::StaleRevision,
                game_engine::RuleError::Finished => SessionError::Finished,
                _ => SessionError::IllegalAction,
            })?;
        self.replay.steps.push(ReplayStep {
            actor,
            request,
            digest: self.game.full_information_digest(),
        });
        for p in PlayerId::ALL {
            let i = p.index();
            // Count accepted, viewer-projected events before the bounded log rolls over.
            for event in &results[i].events {
                if let PlayerEvent::Played { player, card, .. } = event {
                    if *player == p.other()
                        && self.catalog.card(card).is_some_and(|c| c.secret.is_none())
                    {
                        *self.opponent_plays[i].entry(card.clone()).or_default() += 1;
                    }
                }
            }
            self.logs[i].push_back(EventBatch {
                sequence: results[i].revision.clone(),
                actor,
                events: results[i].events.clone(),
            });
            if self.logs[i].len() > 128 {
                self.logs[i].pop_front();
            }
        }
        // Every accepted action starts a fresh turn clock for the new position.
        self.reset_turn_clock();
        let ack = Ack {
            accepted_revision: self.game.revision(),
            snapshot: self.snapshot(actor),
        };
        self.cache.insert(
            key.clone(),
            Cached {
                command,
                ack: ack.clone(),
            },
        );
        self.cache_order.push_back(key);
        if self.cache_order.len() > 256 {
            let old = self.cache_order.pop_front().unwrap();
            self.cache.remove(&old);
        }
        Ok(ack)
    }
    pub fn commit_computer(
        &mut self,
        ticket: &AiTicket,
        action_id: u32,
    ) -> Result<Ack, SessionError> {
        if ticket.game_id != self.id {
            return Err(SessionError::WrongGame);
        }
        if ticket.revision != self.game.revision() {
            return Err(SessionError::StaleRevision);
        }
        let action = ticket
            .observation
            .legal_actions
            .iter()
            .find(|a| a.action_id == action_id)
            .ok_or(SessionError::IllegalAction)?
            .action
            .clone();
        self.submit(
            PlayerId::Two,
            Command {
                protocol_version: 1,
                game_id: self.id.clone(),
                request_id: format!("ai:{}", ticket.revision),
                expected_revision: ticket.revision.clone(),
                action,
            },
        )
    }
    /// Opening and remaining copy counts for one seat, sorted independently of draw order.
    pub fn deck_inventory(
        &self,
        viewer: PlayerId,
    ) -> std::collections::BTreeMap<game_model::CardId, [usize; 2]> {
        let mut counts = std::collections::BTreeMap::new();
        for id in &self.replay.config.decks[viewer.index()] {
            counts.entry(id.clone()).or_insert([0, 0])[0] += 1;
        }
        for (id, remaining) in self.game.deck_counts(viewer) {
            counts.entry(id).or_insert([0, 0])[1] = remaining;
        }
        counts
    }

    /// Explicit all-information export for storage; never deliver through normal observation IPC.
    pub fn full_replay(&self) -> &FullReplay {
        &self.replay
    }
}

#[cfg(test)]
mod priest_tests;

#[cfg(test)]
mod tests {
    use super::*;
    fn session(id: &str) -> Session {
        Session::new(
            id.into(),
            Arc::new(game_content::classic_slice().unwrap()),
            GameConfig {
                seed: 4944,
                classes: [Class::Mage, Class::Warrior],
                decks: [
                    game_content::fixed_deck(Class::Mage).unwrap(),
                    game_content::fixed_deck(Class::Warrior).unwrap(),
                ],
            },
        )
        .unwrap()
    }
    fn command(s: &Session, p: PlayerId, action: Action, id: &str) -> Command {
        Command {
            protocol_version: 1,
            game_id: s.id.clone(),
            request_id: id.into(),
            expected_revision: s.snapshot(p).observation.revision,
            action,
        }
    }
    #[test]
    fn played_counts_are_projected_once_and_restored() {
        let mut s = session("count");
        for p in PlayerId::ALL {
            let c = command(&s, p, Action::Mulligan { cards: vec![] }, "keep");
            s.submit(p, c).unwrap();
        }
        for _ in 0..16 {
            let p = s.game.active_player();
            let v = s.snapshot(p).observation;
            if let Some(a) = v
                .legal_actions
                .iter()
                .find(|a| matches!(a.action, Action::PlayCard { .. }))
            {
                let cmd = command(&s, p, a.action.clone(), "play");
                s.submit(p, cmd.clone()).unwrap();
                s.submit(p, cmd).unwrap();
                assert!(s.opponent_plays(p).is_empty());
                assert_eq!(s.opponent_plays(p.other()).values().sum::<usize>(), 1);
                let restored =
                    Session::from_replay("new".into(), s.catalog.clone(), s.full_replay().clone())
                        .unwrap();
                assert_eq!(restored.opponent_plays, s.opponent_plays);
                return;
            }
            let cmd = command(&s, p, Action::EndTurn, &format!("end{}", v.turn));
            s.submit(p, cmd).unwrap();
        }
        panic!("no playable fixture");
    }
    #[test]
    fn restored_session_keeps_observations_logs_and_continues_with_fresh_identity() {
        let mut original = session("before");
        for p in PlayerId::ALL {
            let c = command(&original, p, Action::Mulligan { cards: vec![] }, "keep");
            original.submit(p, c).unwrap();
        }
        let mut restored = Session::from_replay(
            "after".into(),
            Arc::new(game_content::classic_slice().unwrap()),
            original.full_replay().clone(),
        )
        .unwrap();
        for p in PlayerId::ALL {
            let a = original.snapshot(p);
            let b = restored.snapshot(p);
            assert_eq!(a.observation, b.observation);
            assert_eq!(a.log, b.log);
            assert_ne!(a.game_id, b.game_id);
        }
        let actor = original.game.active_player();
        let old = command(&original, actor, Action::EndTurn, "end");
        assert_eq!(
            restored.submit(actor, old.clone()),
            Err(SessionError::WrongGame)
        );
        let new = command(&restored, actor, Action::EndTurn, "end");
        original.submit(actor, old).unwrap();
        restored.submit(actor, new).unwrap();
        assert_eq!(
            original.game.full_information_digest(),
            restored.game.full_information_digest()
        );
    }
    #[test]
    fn duplicate_retry_and_conflict_after_revision_advanced() {
        let mut s = session("one");
        let c = command(
            &s,
            PlayerId::One,
            Action::Mulligan { cards: vec![] },
            "user-1",
        );
        let ack = s.submit(PlayerId::One, c.clone()).unwrap();
        let ticket = s.computer_ticket().unwrap();
        let id = ticket
            .observation
            .legal_actions
            .iter()
            .find(|a| matches!(a.action,Action::Mulligan{ref cards}if cards.is_empty()))
            .unwrap()
            .action_id;
        s.commit_computer(&ticket, id).unwrap();
        assert_eq!(s.submit(PlayerId::One, c.clone()).unwrap(), ack);
        let mut bad = c.clone();
        bad.action = Action::Concede;
        assert_eq!(
            s.submit(PlayerId::One, bad),
            Err(SessionError::DuplicateConflict)
        );
        let mut stale = c;
        stale.request_id = "new-id".into();
        assert_eq!(
            s.submit(PlayerId::One, stale),
            Err(SessionError::StaleRevision)
        );
        assert_eq!(s.replay.steps.len(), 2);
    }
    #[test]
    fn old_computer_result_and_cross_game_request_rejected() {
        let mut s = session("old");
        let ticket = s.computer_ticket().unwrap();
        let c = command(&s, PlayerId::One, Action::Concede, "concede");
        s.submit(PlayerId::One, c).unwrap();
        assert_eq!(
            s.commit_computer(&ticket, 0),
            Err(SessionError::StaleRevision)
        );
        let mut replacement = session("replacement");
        assert_eq!(
            replacement.commit_computer(&ticket, 0),
            Err(SessionError::WrongGame)
        );
    }
    #[test]
    fn dual_view_events_and_snapshot_never_contain_other_hand() {
        let mut s = session("game");
        for p in PlayerId::ALL {
            let c = command(&s, p, Action::Mulligan { cards: vec![] }, "keep");
            s.submit(p, c).unwrap();
        }
        let active = s.game.active_player();
        let c = command(&s, active, Action::EndTurn, "end");
        s.submit(active, c).unwrap();
        let drawn = active.other();
        for viewer in PlayerId::ALL {
            let snapshot = s.snapshot(viewer);
            let e = snapshot
                .log
                .last()
                .unwrap()
                .events
                .iter()
                .find_map(|e| {
                    if let PlayerEvent::Drawn { player, card, .. } = e {
                        (*player == drawn).then_some(card)
                    } else {
                        None
                    }
                })
                .unwrap();
            assert_eq!(e.is_some(), viewer == drawn);
            let value = serde_json::to_value(&snapshot).unwrap();
            assert!(value.get("seed").is_none());
            assert_eq!(snapshot.observation.viewer, viewer);
        }
        assert_eq!(
            s.full_replay()
                .replay(Arc::new(game_content::classic_slice().unwrap()))
                .unwrap()
                .full_information_digest(),
            s.game.full_information_digest()
        );
    }
    #[cfg(test)]
    mod timer_tests {
        use super::*;
        #[test]
        fn nozdormu_shrinks_every_turn_to_fifteen_seconds() {
            let empty: Vec<CardId> = Vec::new();
            assert_eq!(
                limit_for_cards(empty.iter()),
                Duration::from_millis(DEFAULT_TURN_MS)
            );
            let board = [CardId::from("EX1_560")];
            assert_eq!(
                limit_for_cards(board.iter()),
                Duration::from_millis(NOZDORMU_TURN_MS)
            );
            assert_eq!(NOZDORMU_TURN_MS, 15_000);
        }
        #[test]
        fn pause_freezes_remaining_time_and_resume_continues() {
            let content = Arc::new(game_content::classic_classes().unwrap());
            let deck =
                game_content::fixed_deck_for("classic-4944-classes-v22", Class::Mage).unwrap();
            let config = GameConfig {
                seed: 9,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck],
            };
            let mut session = Session::new("timer".into(), content, config).unwrap();
            for player in PlayerId::ALL {
                session
                    .submit(
                        player,
                        Command {
                            protocol_version: 1,
                            game_id: session.id.clone(),
                            request_id: format!("mulligan:{player:?}"),
                            expected_revision: session.game.revision(),
                            action: Action::Mulligan { cards: vec![] },
                        },
                    )
                    .unwrap();
            }
            session.turn_started = Instant::now() - Duration::from_secs(10);
            session.set_model_wait(true);
            let initial = session.timer().remaining_ms;
            session.turn_started = Instant::now() - Duration::from_secs(130);
            assert_eq!(session.timer().remaining_ms, initial);
            assert!(session.expire_timeout().is_none());
            assert!(!session.timer().paused);
            session.set_paused(true);
            session.set_paused(false);
            assert!(session.model_waiting());
            assert_eq!(session.timer().remaining_ms, initial);
            session.set_paused(true);
            session.set_model_wait(false);
            assert!(session.timer().paused);
            assert_eq!(session.timer().remaining_ms, initial);
            session.set_paused(false);
            assert!(session.timer().remaining_ms.abs_diff(initial) < 1000);
            session.set_paused(true);
            let frozen = session.timer().remaining_ms;
            std::thread::sleep(Duration::from_millis(30));
            assert_eq!(session.timer().remaining_ms, frozen);
            assert!(session.timer().paused);
            assert!(session.expire_timeout().is_none());
            session.set_paused(false);
            assert!(!session.timer().paused);
            assert!(session.timer().remaining_ms <= frozen);
        }
        #[test]
        fn expired_clock_records_a_timeout_action_and_advances_the_turn() {
            let content = Arc::new(game_content::classic_classes().unwrap());
            let deck =
                game_content::fixed_deck_for("classic-4944-classes-v22", Class::Mage).unwrap();
            let config = GameConfig {
                seed: 10,
                classes: [Class::Mage, Class::Mage],
                decks: [deck.clone(), deck],
            };
            let mut session = Session::new("timeout".into(), content, config).unwrap();
            for player in PlayerId::ALL {
                session
                    .submit(
                        player,
                        Command {
                            protocol_version: 1,
                            game_id: session.id.clone(),
                            request_id: format!("mulligan:{player:?}"),
                            expected_revision: session.game.revision(),
                            action: Action::Mulligan { cards: vec![] },
                        },
                    )
                    .unwrap();
            }
            let active = session.game.active_player();
            session.turn_started = Instant::now() - Duration::from_millis(DEFAULT_TURN_MS + 1_000);
            let snapshot = session.expire_timeout().expect("timeout due");
            assert_ne!(snapshot.observation.active_player, active);
            assert!(session
                .full_replay()
                .steps
                .iter()
                .any(|step| matches!(step.request.action, Action::TurnTimeout)));
            let replay = session.full_replay().clone();
            let content = game_content::classic_classes().unwrap();
            replay.replay(Arc::new(content)).unwrap();
        }
    }
}
