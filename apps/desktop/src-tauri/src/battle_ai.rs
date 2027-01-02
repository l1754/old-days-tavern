//! Per-match model policy. Only projected observations enter the request.
#[path = "battle_strategy.rs"]
mod strategy;
use super::{model_api, AppState, Controller};
use game_model::{Action, ContentCatalog, Phase, PlayerId, PlayerObservation};
use game_session::{AiTicket, Command, Session};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Clone, Deserialize)]
pub struct Model {
    base: String,
    model: String,
    key: String,
    #[serde(default)]
    effort: Effort,
    #[serde(default)]
    max_tokens: u32,
    #[serde(default)]
    auto_tokens: bool,
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Effort {
    #[default]
    Default,
    Dynamic,
    Off,
    On,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

#[derive(Deserialize)]
struct ReasoningProfile {
    routes: Vec<String>,
    models: Vec<String>,
    levels: Vec<Effort>,
    style: String,
}

fn effective_health(p: &game_model::PlayerView) -> i64 {
    i64::from(p.health) + i64::from(p.armor)
}
fn board_attack(p: &game_model::PlayerView) -> u64 {
    p.board.iter().map(|m| u64::from(m.attack)).sum()
}

#[derive(Clone, Copy)]
enum Difficulty {
    Routine,
    Tactical,
    Critical,
}

fn difficulty(view: &PlayerObservation, catalog: &ContentCatalog, ids: &[u32]) -> Difficulty {
    if view.phase != Phase::Playing {
        return Difficulty::Routine;
    }
    let own = &view.players[view.viewer.index()];
    let enemy = &view.players[view.viewer.other().index()];
    let threatened = |p: &game_model::PlayerView, other: &game_model::PlayerView| {
        effective_health(p) <= 6 || effective_health(p) <= board_attack(other) as i64 + 3
    };
    let urgent = threatened(own, enemy) || threatened(enemy, own);
    let guarded = enemy.board.iter().any(|m| m.taunt && !m.stealth)
        && own.board.iter().filter(|m| m.can_attack).count() >= 2;
    // Only collapse equivalent copies for the effort estimate. Legal moves
    // and plans still address each hand entity separately.
    let mut options = std::collections::BTreeSet::new();
    let mut enablers = 0;
    for c in &view.hand {
        if view.legal_actions.iter().any(|a| {
            ids.contains(&a.action_id)
                && matches!(&a.action,Action::PlayCard{card,..} if *card==c.handle)
        }) {
            let bonus = view
                .hand_attack_bonuses
                .iter()
                .find(|(h, _)| *h == c.handle)
                .map_or(0, |(_, n)| *n);
            if !options.insert((&c.card_id, c.cost, c.cost_reduction, c.cost_increase, bonus)) {
                continue;
            }
            if catalog.card(&c.card_id).is_some_and(enables_follow_up) {
                enablers += 1;
            }
        }
    }
    let playable = options.len();
    // With one mana and no attackers, an enabler on its own is a poor
    // predictor of a difficult turn. Preserve pressure and large boards.
    if !urgent
        && own.mana <= 1
        && own.board.is_empty()
        && enemy.board.len() <= 3
        && playable <= 3
        && !view
            .legal_actions
            .iter()
            .any(|a| matches!(a.action, Action::Attack { .. }))
    {
        return Difficulty::Routine;
    }
    // A single opposing body with no trades or combo enablers rarely
    // warrants a full search solely because of several standalone cards.
    if !urgent
        && own.max_mana <= 4
        && own.board.is_empty()
        && enemy.board.len() <= 1
        && playable <= 5
        && enablers == 0
        && own.weapon.is_none()
    {
        return Difficulty::Routine;
    }
    let crowded = own.board.len() + enemy.board.len() >= 5;
    if (urgent && (crowded || playable >= 3)) || (crowded && enablers >= 2 && playable >= 3) {
        Difficulty::Critical
    } else if urgent || guarded || crowded || playable >= 4 || (enablers > 0 && playable >= 2) {
        Difficulty::Tactical
    } else {
        Difficulty::Routine
    }
}

const DEEPSEEK_TOKEN_LIMIT: u32 = 393_216;
impl Model {
    fn profile(&self) -> Option<&'static ReasoningProfile> {
        static PROFILES: std::sync::OnceLock<Vec<ReasoningProfile>> = std::sync::OnceLock::new();
        let profiles = PROFILES.get_or_init(|| {
            serde_json::from_str(include_str!("../../src/reasoningProfiles.json"))
                .expect("validated reasoning profiles")
        });
        let route = if self.base.starts_with("chatgpt:") {
            "chatgpt:"
        } else {
            self.base.trim().trim_end_matches('/')
        };
        profiles.iter().find(|p| {
            p.routes.iter().any(|r| r == route) && p.models.iter().any(|m| m == self.model.trim())
        })
    }

    fn resolve_effort(
        &mut self,
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        ids: &[u32],
        retry: bool,
    ) -> Option<&'static str> {
        if self.effort != Effort::Dynamic {
            return None;
        }
        self.effort = Effort::Default;
        let profile = self.profile()?;
        let difficulty = if retry {
            Difficulty::Routine
        } else {
            difficulty(view, catalog, ids)
        };
        use Effort::*;
        let candidates: &[Effort] = match difficulty {
            Difficulty::Routine => &[Low, Off],
            Difficulty::Tactical => &[Medium, High, On],
            Difficulty::Critical if profile.style == "deepseek" => &[High, Low],
            Difficulty::Critical => &[Max, High, On],
        };
        self.effort = *candidates.iter().find(|e| profile.levels.contains(e))?;
        Some(&profile.style)
    }

    fn response_timeout_ms(&self) -> i32 {
        if !self.profile().is_some_and(|p| p.style == "deepseek") {
            return 60_000;
        }
        match self.effort {
            Effort::Off => 60_000,
            Effort::Low => 120_000,
            Effort::Max => 300_000,
            _ => 180_000,
        }
    }

    fn apply_effort(&self, payload: &mut Value) {
        let Some(profile) = self.profile() else {
            return;
        };
        if self.effort != Effort::Default && !profile.levels.contains(&self.effort) {
            return;
        }
        if profile.style == "deepseek" {
            // Dynamic effort has already been resolved for this individual request.
            let limit = if self.auto_tokens {
                match self.effort {
                    Effort::Off => 2048,
                    Effort::Low => 8192,
                    Effort::High => 16384,
                    Effort::Max => 32768,
                    _ => 0,
                }
            } else {
                self.max_tokens
            };
            if (1..=DEEPSEEK_TOKEN_LIMIT).contains(&limit) {
                payload["max_tokens"] = json!(limit);
            }
        }
        if self.effort == Effort::Default {
            return;
        }
        match profile.style.as_str() {
            "toggle" => payload["enable_thinking"] = json!(self.effort == Effort::On),
            "deepseek" if self.effort == Effort::Off => {
                payload["thinking"] = json!({"type":"disabled"})
            }
            "deepseek" => {
                payload["thinking"] = json!({"type":"enabled"});
                payload["reasoning_effort"] = json!(self.effort);
            }
            "effort" => {
                payload["reasoning_effort"] = if self.effort == Effort::Off {
                    json!("none")
                } else {
                    json!(self.effort)
                }
            }
            _ => {}
        }
    }

    fn validate(&self) -> Result<(), String> {
        model_api::validate(&self.base, &self.key, &self.model)?;
        if !self.auto_tokens
            && self.max_tokens > DEEPSEEK_TOKEN_LIMIT
            && self.profile().is_some_and(|p| p.style == "deepseek")
        {
            return Err("DeepSeek 单次输出上限不能超过 393216 Token".into());
        }
        if self.model.trim().is_empty()
            || self.model.len() > 160
            || self.key.len() > 2048
            || !self.key.bytes().all(|v| v.is_ascii_graphic())
        {
            return Err("请检查模型名称和 API Key".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Hybrid,
    Pure,
    Duel,
}

#[derive(Deserialize)]
pub struct Setup {
    mode: Mode,
    one: Option<Model>,
    two: Model,
    limit: u64,
    #[serde(default)]
    pub delay_ms: Option<u64>,
    #[serde(default)]
    descriptions: std::collections::BTreeMap<game_model::CardId, String>,
}
impl Setup {
    pub fn validate(&self) -> Result<(), String> {
        if self.limit > 9_007_199_254_740_991 {
            return Err("请求上限超出可表示范围".into());
        }
        if !matches!(self.delay_ms, None | Some(600 | 1000 | 1500 | 2000)) {
            return Err("出牌间隔无效".into());
        }
        self.two.validate()?;
        if self.mode == Mode::Duel {
            self.one.as_ref().ok_or("请配置双方模型")?.validate()?;
        }
        Ok(())
    }
}

struct PendingReview {
    revision: String,
    proposed: u32,
    warning: &'static str,
}

struct InFlight {
    revision: String,
    started: std::time::Instant,
    progress: Arc<model_api::Progress>,
    review: bool,
    retry: bool,
}
#[derive(Serialize)]
struct LiveStatus {
    revision: String,
    stage: model_api::Stage,
    elapsed_ms: u64,
    review: bool,
    retry: bool,
}
impl InFlight {
    fn visible(&self, revision: &str) -> Option<LiveStatus> {
        (revision == self.revision).then(|| LiveStatus {
            revision: self.revision.clone(),
            stage: self.progress.stage(),
            elapsed_ms: self.started.elapsed().as_millis() as u64,
            review: self.review,
            retry: self.retry,
        })
    }
}

#[derive(Default)]
pub struct Match {
    in_flight: Option<InFlight>,
    history: Vec<Entry>,
    pub setup: Option<Setup>,
    requests: u64,
    asked: [Option<(u32, bool)>; 2],
    plans: [std::collections::VecDeque<Action>; 2],
    focus: [Focus; 2],
    reviewed_turn: [Option<u32>; 2],
    pending_review: [Option<PendingReview>; 2],
    known_hand: [Vec<game_model::EntityHandle>; 2],
    known_enemies: [Vec<(game_model::EntityHandle, game_model::CardId)>; 2],
    enemy_secrets: [usize; 2],
    pub blocked: bool,
    pub resume_after_block: bool,
    message: String,
}
impl Match {
    fn recent_truncation(&self, viewer: PlayerId) -> bool {
        self.history
            .iter()
            .rev()
            .filter(|entry| entry.viewer == viewer)
            .take(3)
            .any(|entry| {
                entry.answer["error"]
                    .as_str()
                    .is_some_and(|err| err.contains("输出上限"))
            })
    }
    pub fn new(setup: Option<Setup>) -> Self {
        Self {
            setup,
            ..Self::default()
        }
    }
    pub fn duel(&self) -> bool {
        self.setup.as_ref().is_some_and(|s| s.mode == Mode::Duel)
    }
    pub fn hybrid(&self) -> bool {
        self.setup.as_ref().is_some_and(|s| s.mode == Mode::Hybrid)
    }
    pub fn ticket(&self, session: &Session) -> Option<AiTicket> {
        if self.blocked {
            return None;
        }
        if self.setup.is_some() {
            let snap = session.snapshot(PlayerId::One);
            let view = snap.observation;
            let ready = if view.phase == Phase::Mulligan {
                view.legal_actions
                    .iter()
                    .any(|a| matches!(a.action, Action::Mulligan { .. }))
            } else {
                view.phase == Phase::Playing && view.active_player == PlayerId::One
            };
            // Wait for the player's mulligan first. Its revision would otherwise
            // invalidate an in-flight model decision and bill the same choice twice.
            if ready {
                return self.duel().then(|| AiTicket {
                    game_id: snap.game_id,
                    revision: view.revision.clone(),
                    observation: view,
                });
            }
        }
        session.computer_ticket()
    }
    fn continued(
        &mut self,
        view: &PlayerObservation,
        alternatives: &[u32],
        fallback: Option<u32>,
    ) -> Option<u32> {
        let seat = view.viewer.index();
        let hybrid = self.hybrid();
        let enemy = &view.players[view.viewer.other().index()];
        if !hybrid
            && (view
                .hand
                .iter()
                .any(|c| !self.known_hand[seat].contains(&c.handle))
                || enemy.secrets.len() != self.enemy_secrets[seat]
                || enemy.board.iter().any(|m| {
                    !self.known_enemies[seat]
                        .iter()
                        .any(|(h, id)| *h == m.handle && *id == m.card_id)
                }))
        {
            self.plans[seat].clear();
        }
        // IDs belong to one observation only. Resolve the original intent again
        // against the current legal list, including target, position and branch.
        if let Some(action) = self.plans[seat].pop_front() {
            if let Some(current) = view.legal_actions.iter().find(|a| a.action == action) {
                if !hybrid
                    || (!matches!(action, Action::EndTurn)
                        && (fallback == Some(current.action_id)
                            || alternatives.contains(&current.action_id)))
                {
                    self.message = "执行回合计划".into();
                    return Some(current.action_id);
                }
            }
            self.plans[seat].clear();
        }
        if !hybrid {
            // An exhausted or invalid plan must be renewed by the same seat's model.
            self.asked[seat] = None;
            return None;
        }
        self.message = "本地续算".into();
        let preferred = alternatives.iter().find(|id| {
            view.legal_actions
                .iter()
                .any(|a| a.action_id == **id && self.focus[seat].prefers(&a.action, view.viewer))
        });
        preferred.copied().or(fallback)
    }
    fn begin(
        &mut self,
        view: &PlayerObservation,
        alternatives: &[u32],
    ) -> Option<(Model, Vec<u32>)> {
        let s = self.setup.as_ref()?;
        let hybrid = s.mode == Mode::Hybrid;
        let mulligan = view.phase == Phase::Mulligan;
        let key = (view.turn, mulligan);
        if self.asked[view.viewer.index()] == Some(key) {
            return None;
        }
        let options: Vec<u32> = view
            .legal_actions
            .iter()
            .filter(|a| !matches!(a.action, Action::Concede | Action::TurnTimeout))
            .filter(|a| {
                !hybrid
                    || mulligan
                    || matches!(a.action, Action::ChooseTracking { .. })
                    || alternatives.contains(&a.action_id)
            })
            .map(|a| a.action_id)
            .collect();
        if options.len() < 2 {
            return None;
        }
        if s.limit != 0 && self.requests >= s.limit {
            self.blocked = !hybrid;
            self.message = if hybrid {
                "已达请求上限，使用传统搜索"
            } else {
                "已达本局请求上限"
            }
            .into();
            return None;
        }

        let model = if view.viewer == PlayerId::One {
            s.one.as_ref()?
        } else {
            &s.two
        };
        let seat = view.viewer.index();
        self.asked[seat] = Some(key);
        self.known_hand[seat] = view.hand.iter().map(|c| c.handle).collect();
        let enemy = &view.players[view.viewer.other().index()];
        self.enemy_secrets[seat] = enemy.secrets.len();
        self.known_enemies[seat] = enemy
            .board
            .iter()
            .map(|m| (m.handle, m.card_id.clone()))
            .collect();
        self.plans[seat].clear();
        self.focus[seat] = Focus::Balanced;
        self.requests += 1;
        self.message = format!("{} 思考中", model.model);
        Some((model.clone(), options))
    }
}

struct Entry {
    turn: u32,
    viewer: PlayerId,
    model: String,
    messages: Value,
    answer: Value,
}
impl Entry {
    fn visible(&self, finished: bool, detail: bool) -> Value {
        let mut row = json!({"turn":self.turn,"viewer":self.viewer,"model":self.model,"elapsed_ms":self.answer["elapsed_ms"]});
        if let Some(reason) = self.answer["retry_reason"].as_str() {
            row["retry_reason"] = json!(reason);
        }
        if let Some(error) = self.answer["error"].as_str() {
            row["failure"] = json!(error);
        }
        if finished || self.viewer == PlayerId::One {
            row["answer"] = self.answer.clone();
            if detail {
                row["messages"] = self.messages.clone();
            }
        } else {
            // Do not expose opposing choices, private cards or free-form output during play.
            row["failed"] = json!(self.answer.get("error").is_some());
            if detail {
                if let Some(data) = self.messages[1]["content"]
                    .as_str()
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
                {
                    row["public"] = json!({"phase":data["phase"],"One":data["One"],"Two":data["Two"],"recent_plays":data["recent_plays"]});
                    if self.answer.get("dynamic_effort").is_some() {
                        // A prompt variant or different public field count can reveal
                        // whether private hand combinations increased the effort.
                        row["instruction"] =
                            json!("按当前局面和合法动作规划本回合。完整指令结算后可见。");
                        for side in ["One", "Two"] {
                            compact_board(&mut row["public"][side]);
                        }
                        compact_plays(&mut row["public"]);
                    } else {
                        row["instruction"] = self.messages[0]["content"].clone();
                    }
                }
            }
        }
        row
    }
}
#[tauri::command]
pub fn battle_history(
    game_id: String,
    index: Option<usize>,
    state: tauri::State<'_, AppState>,
) -> Result<Value, String> {
    let guard = state.controller.lock().map_err(|_| "会话不可用")?;
    let snap = guard
        .session
        .as_ref()
        .ok_or("对局不存在")?
        .snapshot(PlayerId::One);
    if snap.game_id != game_id {
        return Err("对局已变更".into());
    }
    let done = snap.observation.phase == Phase::Finished;
    let history = &guard.ai.history;
    match index {
        Some(i) => Ok(history.get(i).ok_or("记录不存在")?.visible(done, true)),
        None => Ok(Value::Array(
            history.iter().map(|e| e.visible(done, false)).collect(),
        )),
    }
}

#[derive(Serialize)]
pub struct Status {
    live: Option<LiveStatus>,
    mode: Mode,
    requests: u64,
    limit: u64,
    blocked: bool,
    waiting_revision: Option<String>,
    remaining_ms: u64,
    message: String,
}

#[derive(Serialize)]
pub struct DuelView {
    snapshot: game_session::Snapshot,
    notes: Vec<Value>,
}

impl Match {
    fn spectator_view(
        &self,
        session: &Session,
        game_id: &str,
        viewer: PlayerId,
    ) -> Result<DuelView, String> {
        if !self.duel() {
            return Err("仅限双模型内战".into());
        }
        let mut snapshot = session.snapshot(viewer);
        if snapshot.game_id != game_id {
            return Err("对局已变更".into());
        }
        snapshot.observation.legal_actions.clear();
        let notes = self
            .history
            .iter()
            .rev()
            .filter(|e| e.viewer == viewer && e.answer["action_id"].is_number())
            .filter_map(|e| {
                let mut lines = Vec::new();
                for key in ["reason", "plan"] {
                    if let Some(line) = e.answer[key].as_str().map(str::trim) {
                        if !line.is_empty() && !lines.contains(&line) {
                            lines.push(line);
                        }
                    }
                }
                (!lines.is_empty()).then(|| {
                    json!({
                        "turn": e.turn, "model": e.model, "lines": lines
                    })
                })
            })
            .take(20)
            .collect();
        Ok(DuelView { snapshot, notes })
    }
}

#[tauri::command]
pub fn duel_view(
    game_id: String,
    viewer: PlayerId,
    state: tauri::State<'_, AppState>,
) -> Result<DuelView, String> {
    let guard = state.controller.lock().map_err(|_| "会话不可用")?;
    let session = guard.session.as_ref().ok_or("对局不存在")?;
    guard.ai.spectator_view(session, &game_id, viewer)
}

#[tauri::command]
pub fn battle_status(
    game_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<Option<Status>, String> {
    let guard = state.controller.lock().map_err(|_| "会话不可用")?;
    let ai = &guard.ai;
    let (Some(session), Some(s)) = (&guard.session, &ai.setup) else {
        return Ok(None);
    };
    let snap = session.snapshot(PlayerId::One);
    if snap.game_id != game_id {
        return Ok(None);
    }
    Ok(Some(Status {
        live: ai
            .in_flight
            .as_ref()
            .and_then(|p| p.visible(&snap.observation.revision)),
        mode: s.mode,
        requests: ai.requests,
        limit: s.limit,
        blocked: ai.blocked,
        waiting_revision: session.model_waiting().then_some(snap.observation.revision),
        remaining_ms: snap.timer.remaining_ms,
        message: ai.message.clone(),
    }))
}

fn suspend(guard: &mut Controller) {
    if let Some(session) = guard.session.as_mut() {
        guard.ai.resume_after_block = !session.timer().paused;
        session.set_paused(true);
    }
}

fn unblock(guard: &mut Controller, stop: bool) -> Result<(), String> {
    if !stop && !guard.ai.blocked {
        return Err("模型仍在运行".into());
    }
    if guard.ai.resume_after_block {
        if let Some(session) = guard.session.as_mut() {
            session.set_paused(false);
        }
    }
    if stop {
        if let Some(session) = guard.session.as_mut() {
            session.set_model_wait(false);
        }
        guard.ai = Match {
            history: std::mem::take(&mut guard.ai.history),
            ..Match::default()
        };
    } else {
        // Allow the player to retry the blocked decision.
        guard.ai.asked = [None; 2];
        guard.ai.blocked = false;
        guard.ai.resume_after_block = false;
        guard.ai.message.clear();
    }
    Ok(())
}

#[tauri::command]
pub fn battle_control(
    game_id: String,
    stop: bool,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let mut guard = state.controller.lock().map_err(|_| "会话不可用")?;
    let snap = guard
        .session
        .as_ref()
        .ok_or("对局不存在")?
        .snapshot(PlayerId::One);
    if snap.game_id != game_id
        || guard.ai.setup.is_none()
        || snap.observation.phase == Phase::Finished
    {
        return Err("对局已变更".into());
    }
    let content = super::catalog_for(&state.catalogs, &snap.observation.release)?;
    unblock(&mut guard, stop)?;
    let cancel = Arc::new(AtomicBool::new(false));
    if let Some(old) = guard.cancel.replace(cancel.clone()) {
        old.store(true, Ordering::Release);
    }
    drop(guard);
    super::launch_computer(state.controller.clone(), content, cancel);
    Ok(())
}

// Only cards publicly played from hand. Never send draw, discover,
// secret or private event payloads, even from the acting seat's log.
fn public_plays(
    log: &[game_session::EventBatch],
    catalog: &ContentCatalog,
) -> Vec<(PlayerId, String)> {
    let mut plays: Vec<_> = log
        .iter()
        .rev()
        .flat_map(|batch| batch.events.iter().rev())
        .filter_map(|event| match event {
            game_model::PlayerEvent::Played { player, card, .. } => catalog
                .card(card)
                .filter(|c| c.secret.is_none())
                .map(|c| (*player, c.name.clone())),
            _ => None,
        })
        .take(24)
        .collect();
    plays.reverse();
    plays
}

// Project each seat separately. The local catalogue is never serialized in full.
fn context(controller: &Controller, view: &PlayerObservation, catalog: &ContentCatalog) -> Value {
    let seat = view.viewer;
    let inventory = controller
        .session
        .as_ref()
        .map(|s| s.deck_inventory(seat))
        .unwrap_or_default();
    let mut ids: std::collections::BTreeSet<_> = inventory.keys().cloned().collect();
    ids.extend(
        view.hand
            .iter()
            .chain(&view.tracking_candidates)
            .map(|c| c.card_id.clone()),
    );
    for player in &view.players {
        ids.extend(player.board.iter().map(|m| m.card_id.clone()));
        ids.extend(player.hero_power_card_id.clone());
        ids.extend(player.weapon.iter().map(|w| w.card_id.clone()));
    }
    let own_secrets: Vec<_> = view.players[seat.index()]
        .secrets
        .iter()
        .filter_map(|s| s.card_id.as_ref())
        .collect();
    ids.extend(own_secrets.iter().copied().cloned());
    let mut curve = [0usize; 8];
    let mut cards = serde_json::Map::new();
    for id in ids {
        let Some(d) = catalog.card(&id) else {
            continue;
        };
        let mut card = json!({"name":d.name,"cost":d.cost,"kind":d.kind});
        if d.attack > 0 || d.health > 0 {
            card["stats"] = json!([d.attack, d.health]);
        }
        if d.durability > 0 {
            card["durability"] = json!(d.durability);
        }
        if let Some(race) = &d.race {
            card["race"] = json!(race);
        }
        if let Some(text) = controller
            .ai
            .setup
            .as_ref()
            .and_then(|s| s.descriptions.get(&id))
            .filter(|s| !s.is_empty())
        {
            card["text"] = json!(text);
        } else {
            if !d.effects.is_empty() {
                card["effects"] = json!(d.effects);
            }
            if !d.deathrattle.is_empty() {
                card["deathrattle"] = json!(d.deathrattle);
            }
        }
        if !d.keywords.is_empty() {
            card["keywords"] = json!(d.keywords);
        }
        if d.overload > 0 {
            card["overload"] = json!(d.overload);
        }
        if let Some([start, left]) = inventory.get(&id) {
            card["start"] = json!(start);
            card["left"] = json!(left);
            curve[usize::from(d.cost.min(7))] += start;
        }
        cards.insert(id.0, card);
    }
    let mut strategy = json!({});
    if let Some(last) = controller
        .ai
        .history
        .iter()
        .rev()
        .find(|e| e.viewer == seat && e.turn == view.turn)
    {
        let error = last.answer["error"].as_str();
        if !controller.ai.hybrid()
            && error.is_some_and(|s| {
                [
                    "超时",
                    "输出上限",
                    "字段",
                    "JSON",
                    "模型首步",
                    "模型计划",
                    "模型回复为空",
                ]
                .iter()
                .any(|tag| s.contains(tag))
            })
        {
            strategy["minimal_retry"] = json!(true);
        }
        strategy["replan"] = json!(if error.is_some() {
            "上次回复失败，核对当前编号，只给必要动作。"
        } else {
            "只规划剩余动作，核对已用手牌和攻击次数。"
        });
    }
    for entry in controller
        .ai
        .history
        .iter()
        .filter(|e| e.viewer == seat && e.answer.get("local_override").is_none())
    {
        for key in ["opening", "plan", "opponent"] {
            if key == "opening" && strategy.get(key).is_some() {
                continue;
            }
            if let Some(s) = entry.answer[key].as_str().filter(|s| !s.is_empty()) {
                strategy[key] = json!(s);
            }
        }
    }
    let observed: std::collections::BTreeMap<_, _> = controller
        .session
        .as_ref()
        .into_iter()
        .flat_map(|session| session.opponent_plays(seat))
        .filter_map(|(id, n)| catalog.card(id).map(|c| (&c.name, *n)))
        .collect();
    let mut seen_turns = std::collections::BTreeSet::new();
    let notes: Vec<_> = controller
        .ai
        .history
        .iter()
        .rev()
        .filter(|e| {
            e.viewer == seat
                && e.answer["reason"].as_str().is_some_and(|s| !s.is_empty())
                && e.answer.get("local_override").is_none()
                && seen_turns.insert(e.turn)
        })
        .take(3)
        .map(|e| json!({"turn":e.turn,"plan":e.answer["reason"]}))
        .collect();
    let signals = strategy::hints(
        view,
        catalog,
        &inventory,
        controller.session.as_ref().map(|s| s.opponent_plays(seat)),
        &curve,
    );
    json!({"signals":signals,"strategy":strategy,"opponent_plays":observed,"cards":cards,"curve_0_to_7plus":curve,"own_secrets":own_secrets,"previous_plans":notes,"hand_attack_bonuses":view.hand_attack_bonuses,"deaths_this_turn":view.death_log.iter().filter(|d|d.turn==view.turn).collect::<Vec<_>>()})
}

fn enables_follow_up(card: &game_model::CardDef) -> bool {
    use game_model::EffectOp::*;
    card.kind == game_model::CardKind::Weapon
        || card.spell_cost_discount > 0
        || card.cost_reduction.is_some()
        || card.effects.iter().any(|e| {
            matches!(
                e,
                TemporaryMana { .. }
                    | NextSpellDiscount { .. }
                    | Workshop {
                        ability: game_model::Workshop::MechDiscount
                    }
                    | ComboAttack { .. }
                    | ComboDamage { .. }
                    | ComboDraw { .. }
                    | ComboSummon { .. }
                    | ComboReturnMinion
                    | ComboReturnNextTurn
            )
        })
}

fn compact_board(player: &mut Value) {
    if let Some(minions) = player["board"].as_array_mut() {
        for m in minions {
            if let Some(fields) = m.as_object_mut() {
                fields.retain(|key, value| {
                    key == "can_attack" || !(value.is_null() || value == false)
                });
            }
        }
    }
}

fn compact_plays(data: &mut Value) {
    if let Some(recent) = data["recent_plays"].as_array_mut() {
        recent.drain(..recent.len().saturating_sub(8));
    }
}

/// Keep the fixed deck at the start of the private user message.
fn turn_message(mut state: Value, compact: bool) -> String {
    #[derive(Serialize)]
    struct Turn {
        deck: serde_json::Map<String, Value>,
        #[serde(flatten)]
        state: Value,
    }
    let mut deck = serde_json::Map::new();
    let mut remaining = serde_json::Map::new();
    if let Some(cards) = state
        .get_mut("context")
        .and_then(|c| c.get_mut("cards"))
        .and_then(Value::as_object_mut)
    {
        cards.retain(|id, card| {
            if let Some(count) = card.as_object_mut().and_then(|c| c.remove("left")) {
                remaining.insert(id.clone(), count);
            }
            if card["start"].as_u64().unwrap_or(0) == 0 {
                return true;
            }
            let mut entry = card.take();
            if compact {
                // Keep every version-specific rule field. Only the repeated
                // per-card keys are replaced by a shared column definition.
                let mut row = Vec::new();
                if let Some(fields) = entry.as_object_mut() {
                    for key in ["name", "cost", "kind", "start", "text"] {
                        row.push(fields.remove(key).unwrap_or(Value::Null));
                    }
                    if !fields.is_empty() {
                        row.push(entry);
                    }
                    entry = Value::Array(row);
                }
            }
            deck.insert(id.clone(), entry);
            false
        });
    }
    state["remaining"] = Value::Object(remaining);
    serde_json::to_string(&Turn { deck, state }).expect("turn contains only JSON values")
}

fn playable_coin(
    view: &PlayerObservation,
    allowed: impl Fn(u32) -> bool,
) -> Option<&game_model::LegalAction> {
    view.legal_actions.iter().find(|a|allowed(a.action_id) &&
        matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card && c.card_id.0=="GAME_005")))
}

fn request(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    ids: &[u32],
    model: &Model,
    plays: &[(PlayerId, String)],
    recommendation: Option<u32>,
    context: Value,
) -> Value {
    let mut payload = json!({"model":model.model.trim(),"stream":false});
    model.apply_effort(&mut payload);
    let compact = model.profile().is_some_and(|p| p.style == "deepseek");
    let board: Vec<_> = view
        .players
        .iter()
        .map(|p| {
            let mut player=json!({
                "class":p.class,"health":p.health,"armor":p.armor,"weapon":p.weapon,
                "mana":p.mana,"max_mana":p.max_mana,"board":p.board,"hand_count":p.hand_count,
                "deck_count":p.deck_count,"secret_count":p.secrets.len(),"power_used":p.power_used,
                "fatigue":p.fatigue,"frozen":p.frozen,"immune":p.immune,"spell_damage":p.spell_damage,
            "overload_pending":p.overload_pending,"overload_locked":p.overload_locked,
            "cards_played":p.cards_played_this_turn,"hero_bonus":p.hero_attack_bonus,"attacks_used":p.hero_attacks_used,"spell_tax":p.spell_tax,"next_spell_discount":p.next_spell_discount,"power":p.hero_power_card_id.as_ref().and_then(|id|catalog.card(id)).map(|d|&d.name)
            });
            if p.armor>0 {player["effective_health"]=json!(effective_health(p));}
            if !p.board.is_empty() {
                player["board_attack"]=json!(board_attack(p));
                player["ready_minion_attack"]=json!(p.board.iter().filter(|m|m.can_attack).map(|m|u64::from(m.attack)).sum::<u64>());
            }
            compact_board(&mut player);
            if let Some(fields)=player.as_object_mut() {
                fields.retain(|k,v|matches!(k.as_str(),"class"|"health"|"mana"|"max_mana"|"board"|"hand_count"|"deck_count") || !(v.is_null() || v==false || v==0));
            }
            player
        })
        .collect();
    let actions: std::collections::BTreeMap<_, _> = view
        .legal_actions
        .iter()
        .filter(|a| ids.contains(&a.action_id))
        .map(|a| {
            let mut action = json!(a.action);
            if let Some(fields) = action.as_object_mut() {
                fields.retain(|_, v| !v.is_null());
            }
            (a.action_id, action)
        })
        .collect();
    let cards: Vec<_> = view
        .hand
        .iter()
        .map(|c| json!({"handle":c.handle,"id":c.card_id,"cost":c.cost}))
        .collect();
    let mut data = json!({"context":context,"phase":view.phase,"viewer":view.viewer,"turn":view.turn,"One":board[0],"Two":board[1],
        "version":view.release.release_id,"recent_plays":plays,"your_hand":cards,"tracking":view.tracking_candidates,"choices":actions});
    if let Some(ctx) = data["context"].as_object_mut() {
        ctx.retain(|_, v| !v.as_array().is_some_and(Vec::is_empty));
    }
    if compact {
        data["deck_columns"] = json!(["name", "cost", "kind", "start", "text", "extra?"]);
        compact_plays(&mut data);
    }
    if let Some(id) = recommendation.filter(|id| ids.contains(id)) {
        data["local_pick"] = json!(id);
    }
    let coin_id = playable_coin(view, |id| ids.contains(&id));
    let retry = data["context"]["strategy"]["minimal_retry"] == true;
    if let Some(coin) = coin_id.filter(|_| !retry) {
        let enemy = &view.players[view.viewer.other().index()];
        let mana = view.players[view.viewer.index()].mana.saturating_add(1);
        let options: Vec<_> = view
            .hand
            .iter()
            .filter(|c| c.cost == mana)
            .filter_map(|c| {
                let def = catalog.card(&c.card_id)?;
                let mut option = json!({"name":c.name,"card":c.handle,"kind":def.kind});
                if def.kind == game_model::CardKind::Weapon {
                    option["attack"] = json!(def.attack);
                    option["equip"] =
                        json!({"type":"PlayCard","card":c.handle,"target":null,"position":null});
                }
                Some(option)
            })
            .collect();
        data["coin"] = json!({"action_id":coin.action_id,"mana_after":mana,"new_cost_matches":options,
            "enemy_health":enemy.health,"enemy_armor":enemy.armor});
    }
    let own = &view.players[view.viewer.index()];
    let enemy = &view.players[view.viewer.other().index()];
    let blocked_attacks = enemy.board.iter().any(|m| m.taunt && !m.stealth)
        && view
            .legal_actions
            .iter()
            .any(|a| ids.contains(&a.action_id) && matches!(a.action, Action::Attack { .. }));
    let extra = !retry
        && view.phase == Phase::Playing
        && (blocked_attacks
            || view
                .hand
                .iter()
                .any(|c| catalog.card(&c.card_id).is_some_and(enables_follow_up)));
    if extra {
        data["future_actions"] = json!({
            "PlayCard":"card=手牌handle，target=目标，position=随从零基位置，choice=抉择ID。无值可省略",
            "Attack":{"type":"Attack","attacker":{"Hero":view.viewer},"defender":{"Hero":view.viewer.other()}},
            "targets":"英雄用 Hero 对应 One 或 Two，随从用 Minion 对应场上 handle。清掉嘲讽后可规划原本被挡的攻击。"
        });
        // Arithmetic hints for the next spell only, never legal candidates.
        // Do not stack a discount already reflected in current hand costs.
        if own.next_spell_discount == 0 {
            let mut discounts = Vec::new();
            for c in &view.hand {
                let Some(amount) = catalog.card(&c.card_id).and_then(|card| {
                    card.effects.iter().find_map(|effect| match effect {
                        game_model::EffectOp::NextSpellDiscount { amount } => Some(*amount),
                        _ => None,
                    })
                }) else {
                    continue;
                };
                let Some(first) = view.legal_actions.iter().find(|a| {
                    ids.contains(&a.action_id)
                        && matches!(a.action,Action::PlayCard{card,..} if card==c.handle)
                }) else {
                    continue;
                };
                let estimates: Vec<_> = view
                    .hand
                    .iter()
                    .filter(|other| {
                        other.handle != c.handle
                            && other.cost > 0
                            && catalog
                                .card(&other.card_id)
                                .is_some_and(|d| d.kind == game_model::CardKind::Spell)
                    })
                    .map(|other| (other.handle, other.cost.saturating_sub(amount)))
                    .collect();
                if !estimates.is_empty() {
                    discounts.push(json!({"action_id":first.action_id,"card":c.handle,"next_spell_discount":amount,"spell_handle_est_cost":estimates}));
                }
            }
            if !discounts.is_empty() {
                data["discounts"] = json!(discounts);
                data["future_actions"]["discount_plan"]=json!("若选减费，尽量把紧接的法术写进 follow_up，再等抽牌结果。spell_handle_est_cost 是手牌编号和预计费用，不是动作编号。");
            }
        }
        let boosts: Vec<_> =
            view.hand
                .iter()
                .filter(|c| {
                    view.legal_actions.iter().any(|a| {
                        ids.contains(&a.action_id)
                            && matches!(a.action,Action::PlayCard{card,..} if card==c.handle)
                    })
                })
                .filter_map(|c| {
                    let amount =
                        catalog.card(&c.card_id)?.effects.iter().find_map(
                            |effect| match effect {
                                game_model::EffectOp::TemporaryMana { amount } => Some(*amount),
                                _ => None,
                            },
                        )?;
                    Some((c.handle, c.cost, amount))
                })
                .collect();
        let mana_ceiling = boosts.iter().fold(own.mana, |mana, (_, cost, gain)| {
            mana.saturating_add(gain.saturating_sub(*cost))
        });
        if boosts.iter().any(|(_, _, gain)| *gain > 1) {
            data["mana_boosts_card_cost_gain"] = json!(boosts);
        }
        if !own.power_used && mana_ceiling > own.mana {
            let power_id = own
                .hero_power_card_id
                .clone()
                .or_else(|| game_engine::power_card_id(own.class).map(game_model::CardId::from));
            if let Some(power) = power_id
                .as_ref()
                .and_then(|id| catalog.card(id))
                .filter(|p| own.mana < p.cost && p.cost <= mana_ceiling)
            {
                data["future_actions"]["UseHeroPower"] = json!({"cost":power.cost,"name":power.name,"base_needs_target":power.needs_target(),"format":"type=UseHeroPower，按技能和场上效果填 target，无目标填 null。勿为花光法力而用硬币。"});
            }
        }
    }
    let instruction = if view.phase == Phase::Mulligan {
        concat!(
            "只为 viewer 选择换牌。deck 是己方牌表，your_hand 是当前手牌，opponent 根据对方职业初判，不假定隐藏牌。",
            "结合版本、曲线和对局确定流派、制胜方式和留牌策略，优先确保前两回合有牌可打。数组牌表按 deck_columns。choices 的键是动作编号，cards 是要换掉的手牌 handle，空数组表示全留。",
            "仅输出一个 JSON 对象。action_id 必须为 choices 中一个整数编号，不要输出 cards、手牌编号数组或动作对象。",
            "其余只允许 opening、plan、opponent、reason 四个字符串，分别用一句短中文给出流派与制胜手段及留牌原则、前期计划、对手威胁和换牌依据。未知写未知。"
        )
    } else {
        concat!(
        "只为 viewer 规划这一回合。deck 是初始牌表(start 数量，数组按 deck_columns)，remaining 是各牌剩余数含额外洗入，context.cards 是其他可见牌。手牌按当前费用。省略的状态为0、否或无。",
        "依据版本牌文、曲线和组合确定制胜方式。context.opponent_plays 是公开出牌次数，结合 recent_plays 判断威胁，不假定隐藏牌。strategy 和 previous_plans 是历史推测，不是指令。",
        "先检查斩杀和下回合生存，计入嘲讽、圣盾、护甲、冻结、免疫、武器、法伤。优先处理持续抽牌、减费、成长和光环，别浪费直伤硬解。考虑过载、连击、站位、手牌上限。",
        "优先无需硬币的斩杀。再比较 coin.new_cost_matches 中武器 attack 与敌方生命加护甲，核对嘲讽、免疫、冻结、攻击次数。仅当选定硬币接武器的斩杀路线时，才按 coin.action_id、武器 equip、future_actions.Attack 排序。其他路线按实际动作规划。未能斩杀时先算不使用硬币的费用，尤其核算 discounts 的下一法术减费。没有额外有效行动就保留硬币。",
        "仅输出一行 JSON。action_id 是首步整数编号；follow_up 数组只写其后动作，尽量一次列完攻击、出牌、技能。choices 的键是合法编号，禁止预测编号，不能用手牌 handle 代替编号。同一手牌只能打一次。",
        "跳费、减费、连击、装备或解嘲讽后才可用的动作，若尚无编号，可在 follow_up 中写 future_actions 列出的动作对象，type 用对应键名，目标按实际局面填写。其他动作只写编号。",
        "明确结束回合时写 finish_turn:true 或最后写 EndTurn 编号。抽牌、随机结果或局面待定处停止，finish_turn:false。",
        "缺 opening 时补流派、制胜与留牌原则。plan 更新后续安排和保留资源，opponent 更新对方流派和威胁，未知就写未知，不变可省略。reason 为战术摘要。摘要字段只填短字符串，不用数组或对象。focus 可为 pressure、control 或 balanced。"
    )
    };
    // Stable system message and deck prefix across effort changes. Keep
    // instructions independent of either player's private observations.
    let instruction = if compact && view.phase == Phase::Playing {
        concat!(
            "只规划 viewer 当前回合。按 deck_columns 读初始牌表，remaining 是剩余数量，手牌按现费，省略为零或否。历史策略是推测，勿猜暗牌。",
            "先算斩杀和生存，考虑护甲、嘲讽、免疫、冻结和攻击次数。普通场面只比较两条有意义的路线，确定后立即回答，勿反复验证。",
            "先算无硬币路线及减费。硬币接武器斩杀可用 coin.action_id、equip、future_actions.Attack；不能斩杀时不要只为打脸跳费装备。优先处理抽牌、成长、光环。",
            "只输出一行 JSON。action_id 是 choices 首步整数编号，follow_up 数组列完余下编号，不重复手牌。暂无编号时仅用 future_actions 中的动作对象。明确结束写 finish_turn:true；抽牌或随机结果后停下重算。",
            "若 context.strategy.minimal_retry 为真，仅给 action_id 和可选 follow_up 整数编号数组，禁止其他字段与动作对象。不要反复推演，选定后立即输出。",
            "其余可选字段限短字符串：reason 一句依据；缺 opening 时补流派、制胜和留牌；plan 和 opponent 只在计划或对手研判变化时更新。"
        )
    } else if retry {
        if view.phase == Phase::Mulligan {
            "只为 viewer 换牌。choices 的 cards 是换掉的牌，空数组全留。仅输出 JSON 对象，唯一字段 action_id 填 choices 中的整数编号。"
        } else {
            "快速选择 viewer 可执行的动作，优先斩杀，不枚举排列。只输出 JSON 对象，必填 action_id 为 choices 的首步整数编号。可选 follow_up 仅填 choices 中的后续整数编号数组，可包含结束回合编号。抽牌或新动作尚无编号时停止。不要动作对象，不写其他字段。"
        }
    } else {
        instruction
    };
    let guidance = if (retry && !compact) || view.phase != Phase::Playing {
        ""
    } else {
        "context.signals 仅供参考。face_attack_once 是当前合法打脸者各攻一次的攻击力和，非保证伤害。possible_threats 是按预计费用列的可能牌[名称,费用,威胁,已见次数]，不代表持有。结合公开出牌估计下轮清场和爆发，比较我方血甲。硬币要有明确收益，非致命小怪优先随从交换，硬解和直伤留给关键威胁或斩杀。combo_handles_current_cost 为两张手牌和现费之和，跨回合需重算减费。plan 写下一回合目标、预留牌和费用，局面改变再更新。"
    };
    let safety = if view.phase == Phase::Playing {
        "先核对context.review和signals.check_cards。follow_up 无后续写 []，有编号仅填整数数组，不写动作名称、解释或预测编号。结束前查漏攻、剩余法力、冰箱破冰顺序。end_sources为[手牌handle,结束伤害,含在场触发与次回合疲劳的估算总和]。伤害未扣免疫、圣盾或奥秘。"
    } else {
        ""
    };
    let instruction = format!("{instruction}{guidance}{safety}");
    payload["messages"] = json!([{"role":"system","content":instruction},{"role":"user","content":turn_message(data,compact)}]);
    payload
}

#[derive(Default, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Focus {
    #[default]
    Balanced,
    Pressure,
    Control,
}
impl Focus {
    fn prefers(self, a: &Action, viewer: PlayerId) -> bool {
        use game_model::Target;
        let target = match a {
            Action::Attack { defender, .. } => Some(*defender),
            Action::PlayCard { target, .. } | Action::UseHeroPower { target } => *target,
            _ => None,
        };
        match (self, target) {
            (Self::Pressure, Some(Target::Hero(p))) => p != viewer,
            (Self::Control, Some(Target::Minion(_))) => matches!(a, Action::Attack { .. }),
            _ => false,
        }
    }
}
// Provider wrappers sometimes quote the decimal keys of the choices map.
// Do not coerce floats, signs, arbitrary strings or hand handles to IDs.
#[derive(Deserialize)]
#[serde(untagged)]
enum WireId {
    Number(u32),
    Text(String),
}
impl WireId {
    fn checked<E: serde::de::Error>(self) -> Result<u32, E> {
        match self {
            Self::Number(n) => Ok(n),
            Self::Text(s) => s
                .parse::<u32>()
                .ok()
                .filter(|n| n.to_string() == s)
                .ok_or_else(|| E::custom("invalid action_id")),
        }
    }
}
fn read_id<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    WireId::deserialize(d)?.checked()
}

#[derive(Serialize)]
#[serde(untagged)]
enum Step {
    Id(u32),
    Future(Action),
}
impl<'de> Deserialize<'de> for Step {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged, deny_unknown_fields)]
        enum Input {
            Id(WireId),
            Wrapped {
                #[serde(alias = "id")]
                action_id: WireId,
            },
            Future(Action),
        }
        match Input::deserialize(d)? {
            Input::Id(id) | Input::Wrapped { action_id: id } => id.checked().map(Self::Id),
            Input::Future(a) => Ok(Self::Future(a)),
        }
    }
}

// A single step and a JSON-encoded array carry the same intent as an array.
// Deserialize directly so serde still catches duplicate keys in action objects.
fn read_follow_up<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Step>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Tail {
        List(Vec<Step>),
        Encoded(String),
        Single(Step),
    }
    match Option::<Tail>::deserialize(d)? {
        None => Ok(Vec::new()),
        Some(Tail::List(steps)) => Ok(steps),
        Some(Tail::Single(step)) => Ok(vec![step]),
        Some(Tail::Encoded(text)) => serde_json::from_str::<Vec<Step>>(&text)
            .map_err(|_| serde::de::Error::custom("invalid follow_up")),
    }
}

fn null_default<'de, D: serde::Deserializer<'de>, T: Deserialize<'de> + Default>(
    d: D,
) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}
impl Step {
    fn resolve(&self, view: &PlayerObservation) -> Option<Action> {
        match self {
            Self::Id(id) => view
                .legal_actions
                .iter()
                .find(|a| a.action_id == *id)
                .map(|a| a.action.clone()),
            Self::Future(a @ Action::PlayCard { card, .. })
                if view.hand.iter().any(|c| c.handle == *card) =>
            {
                Some(a.clone())
            }
            Self::Future(
                a @ (Action::EndTurn | Action::Attack { .. } | Action::UseHeroPower { .. }),
            ) if view
                .legal_actions
                .iter()
                .any(|candidate| candidate.action == *a) =>
            {
                Some(a.clone())
            }
            // A future intent is never authorization. continued() must match
            // the full action against a fresh engine-issued legal list.
            Self::Future(a @ Action::UseHeroPower { target })
                if !view.players[view.viewer.index()].power_used
                    && !view
                        .legal_actions
                        .iter()
                        .any(|a| matches!(a.action, Action::UseHeroPower { .. }))
                    && view
                        .legal_actions
                        .iter()
                        .any(|a| matches!(a.action, Action::PlayCard { .. }))
                    && match target {
                        Some(game_model::Target::Minion(h)) => view
                            .players
                            .iter()
                            .any(|p| p.board.iter().any(|m| m.handle == *h)),
                        _ => true,
                    } =>
            {
                Some(a.clone())
            }
            Self::Future(a @ Action::Attack { attacker, defender }) => {
                let belongs = |target: &game_model::Target, seat: PlayerId| match target {
                    game_model::Target::Hero(p) => *p == seat,
                    game_model::Target::Minion(h) => view.players[seat.index()]
                        .board
                        .iter()
                        .any(|m| m.handle == *h),
                };
                (belongs(attacker, view.viewer) && belongs(defender, view.viewer.other()))
                    .then(|| a.clone())
            }
            _ => None,
        }
    }
}
#[derive(Deserialize)]
struct Choice {
    #[serde(flatten)]
    extras: std::collections::BTreeMap<String, serde::de::IgnoredAny>,
    #[serde(deserialize_with = "read_id")]
    action_id: u32,
    #[serde(default, deserialize_with = "read_follow_up")]
    follow_up: Vec<Step>,
    #[serde(default, deserialize_with = "null_default")]
    finish_turn: bool,
    #[serde(skip)]
    adjustment: Option<&'static str>,
    #[serde(default, deserialize_with = "null_default")]
    focus: Focus,
    #[serde(default)]
    reason: Value,
    #[serde(default)]
    opening: Value,
    #[serde(default)]
    plan: Value,
    #[serde(default)]
    opponent: Value,
}

impl Choice {
    // An abbreviated retry may only refer to the current numbered menu.
    fn restrict_retry(&mut self) {
        if let Some(index) = self
            .follow_up
            .iter()
            .position(|s| matches!(s, Step::Future(_)))
        {
            self.follow_up.truncate(index);
            self.finish_turn = false;
            self.adjustment = Some("精简重试只接受当前动作编号，已截断计划");
        }
    }

    /// Preserve only the model's own executable prefix. Never substitute a move.
    fn prepare(&mut self, view: &PlayerObservation, ids: &[u32]) -> Result<(), String> {
        let first = Step::Id(self.action_id)
            .resolve(view)
            .ok_or("模型首步不在合法候选中")?;
        if view.phase != Phase::Playing || matches!(first, Action::EndTurn) {
            self.follow_up.clear();
            return Ok(());
        }
        let mut played = Vec::new();
        if let Action::PlayCard { card, .. } = &first {
            played.push(*card);
        }
        let mut last = first;
        for step in std::mem::take(&mut self.follow_up) {
            let Some(action) = step.resolve(view) else {
                self.adjustment = Some("后续动作或手牌不存在，已截断计划");
                return Ok(());
            };
            if let Action::PlayCard { card, .. } = &action {
                if played.contains(card) {
                    if last == action {
                        self.adjustment = Some("已跳过相邻的重复手牌");
                        continue;
                    }
                    self.adjustment = Some("重复使用手牌，已截断计划");
                    return Ok(());
                }
                played.push(*card);
            }
            self.follow_up.push(step);
            if matches!(action, Action::EndTurn) {
                return Ok(());
            }
            last = action;
        }
        if self.finish_turn {
            if let Some(end) = view
                .legal_actions
                .iter()
                .find(|a| a.action == Action::EndTurn && ids.contains(&a.action_id))
            {
                self.follow_up.push(Step::Id(end.action_id));
            }
        }
        Ok(())
    }
}

// Diagnostics only. Never echo a raw field name, value or serde error.
fn invalid_field(text: &str) -> &'static str {
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(text) else {
        return "模型回复需要 JSON 对象";
    };
    if fields
        .get("action_id")
        .and_then(|v| serde_json::from_value::<WireId>(v.clone()).ok())
        .and_then(|id| id.checked::<serde_json::Error>().ok())
        .is_none()
    {
        return "模型首步字段 action_id 缺失或不是整数编号";
    }
    for (name, value) in &fields {
        match name.as_str() {
            "follow_up" if !value.is_null() && read_follow_up(value.clone()).is_err() => {
                return "模型字段 follow_up 需要动作编号或合法动作组成的数组"
            }
            "finish_turn" if !value.is_null() && !value.is_boolean() => {
                return "模型字段 finish_turn 需要布尔值"
            }
            "focus"
                if !value.is_null() && serde_json::from_value::<Focus>(value.clone()).is_err() =>
            {
                return "模型字段 focus 不是可选策略"
            }
            _ => (),
        }
    }
    "模型回复字段重复或格式无效"
}

fn parse(response: Value, ids: &[u32]) -> Result<Choice, String> {
    let message = &response["choices"][0]["message"];
    let text = message["content"]
        .as_str()
        .ok_or("接口缺少 choices[0].message.content")?
        .trim();
    if text.is_empty() {
        return Err("模型回复为空，未给出动作".into());
    }
    let text = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .and_then(|s| s.strip_suffix("```"))
        .unwrap_or(text)
        .trim();
    if !text.starts_with('{') {
        return Err("模型回复需要 JSON 对象".into());
    }
    let mut choice: Choice = serde_json::from_str(text).map_err(|e| {
        if e.is_data() {
            invalid_field(text)
        } else {
            "模型回复不是完整的 JSON 动作"
        }
    })?;
    if !ids.contains(&choice.action_id) {
        return Err("模型首步不在合法候选中".into());
    }
    // Never treat an alternate action envelope as commentary.
    if choice.extras.keys().any(|key| {
        let key = key.to_ascii_lowercase().replace(['_', '-'], "");
        key.contains("private")
            || key.contains("action")
            || key.contains("followup")
            || matches!(
                key.as_str(),
                "type"
                    | "target"
                    | "card"
                    | "choice"
                    | "id"
                    | "move"
                    | "moves"
                    | "endturn"
                    | "finishturn"
                    | "concede"
                    | "turntimeout"
                    | "steps"
                    | "commands"
            )
    }) {
        return Err("模型回复包含受限字段或冲突的动作字段".into());
    }
    if !choice.extras.is_empty() {
        choice.extras.clear();
        choice.adjustment = Some("已忽略额外说明字段");
    }
    if choice.follow_up.len() > 24 {
        return Err("模型后续计划超过 24 步".into());
    }
    for (index, step) in choice.follow_up.iter().enumerate() {
        if match step {
            Step::Id(id) => !ids.contains(id),
            Step::Future(action) => !matches!(
                action,
                Action::PlayCard { .. }
                    | Action::EndTurn
                    | Action::Attack { .. }
                    | Action::UseHeroPower { .. }
            ),
        } {
            return Err(format!("模型计划第 {} 步不是可选动作", index + 2));
        }
    }
    // Narrative fields never authorize actions. Discard malformed metadata
    // without copying arbitrary JSON into history or losing a validated move.
    for (note, limit) in [
        (&mut choice.reason, 100),
        (&mut choice.opening, 120),
        (&mut choice.plan, 120),
        (&mut choice.opponent, 120),
    ] {
        if !note.is_null() && !note.is_string() {
            choice.adjustment = Some("已略过格式错误的战术摘要");
        }
        *note = Value::String(
            note.as_str()
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control())
                .take(limit)
                .collect::<String>()
                .trim()
                .to_owned(),
        );
    }
    Ok(choice)
}

fn ask(
    model: &Model,
    payload: &Value,
    ids: &[u32],
    usage: &mut Value,
    progress: &model_api::Progress,
) -> Result<Choice, String> {
    let bytes = serde_json::to_vec(payload).map_err(|_| "请求无效")?;
    let raw = model_api::complete_metered(
        &model.base,
        &model.key,
        &bytes,
        model.response_timeout_ms(),
        usage,
        progress,
    )
    .map_err(|error| {
        if error.contains("已达输出上限") && payload.get("max_tokens").is_some() {
            "回复达到单次输出上限，请重试或在下一局提高上限".to_string()
        } else {
            error
        }
    })?;
    parse(raw, ids)
}
pub fn choose(
    controller: &std::sync::Mutex<Controller>,
    ticket: &AiTicket,
    catalog: &ContentCatalog,
    alternatives: &[u32],
    fallback: Option<u32>,
    cancel: &AtomicBool,
) -> Option<u32> {
    let view = &ticket.observation;
    let proposed = choose_step(controller, ticket, catalog, alternatives, fallback, cancel)?;
    if view
        .legal_actions
        .iter()
        .filter(|l| !matches!(l.action, Action::Concede | Action::TurnTimeout))
        .take(2)
        .count()
        < 2
    {
        return Some(proposed);
    }
    let action = &view
        .legal_actions
        .iter()
        .find(|l| l.action_id == proposed)?
        .action;
    let Some(reason) = strategy::review(view, catalog, action) else {
        return Some(proposed);
    };
    {
        let mut guard = controller.lock().ok()?;
        let ai = &mut guard.ai;
        let seat = view.viewer.index();
        let cfg = ai.setup.as_ref()?;
        if ai.hybrid()
            || ai.reviewed_turn[seat] == Some(view.turn)
            || (cfg.limit != 0 && ai.requests >= cfg.limit)
        {
            return Some(proposed);
        }
        ai.reviewed_turn[seat] = Some(view.turn);
        ai.pending_review[seat] = Some(PendingReview {
            revision: ticket.revision.clone(),
            proposed,
            warning: reason,
        });
        ai.asked[seat] = None;
        ai.plans[seat].clear();
    }
    choose_step(controller, ticket, catalog, alternatives, fallback, cancel)
}

fn choose_step(
    controller: &std::sync::Mutex<Controller>,
    ticket: &AiTicket,
    catalog: &ContentCatalog,
    alternatives: &[u32],
    fallback: Option<u32>,
    cancel: &AtomicBool,
) -> Option<u32> {
    let view = &ticket.observation;
    let progress = Arc::new(model_api::Progress::default());
    let ((model, ids), plays, hybrid, mut details, recent_cut, review) = loop {
        let mut guard = controller.lock().ok()?;
        if cancel.load(Ordering::Acquire) {
            return None;
        }
        if guard.session.as_ref().is_some_and(|s| s.timer().paused) {
            drop(guard);
            std::thread::sleep(std::time::Duration::from_millis(100));
            continue;
        }
        let ai = &mut guard.ai;
        let pending = &mut ai.pending_review[view.viewer.index()];
        if pending
            .as_ref()
            .is_some_and(|r| r.revision != ticket.revision)
        {
            *pending = None;
        }
        let review = pending.as_ref().map(|r| (r.proposed, r.warning));
        let mut possible = view
            .legal_actions
            .iter()
            .filter(|a| !matches!(a.action, Action::Concede | Action::TurnTimeout));
        let first = possible.next()?;
        if possible.next().is_none() {
            // A forced choice can consume a step or change the board.
            ai.plans[view.viewer.index()].clear();
            return Some(first.action_id);
        }
        if ai.asked[view.viewer.index()] == Some((view.turn, view.phase == Phase::Mulligan)) {
            if let Some(proposed) = ai.continued(view, alternatives, fallback) {
                if !ai.hybrid() {
                    return Some(proposed);
                }
                let validated =
                    game_ai::SearchAgent::guard_suggestion(view, catalog, proposed, fallback);
                if validated != proposed {
                    ai.plans[view.viewer.index()].clear();
                    ai.message = "保留资源，重新规划".into();
                }
                return Some(validated);
            }
        }
        let Some(plan) = ai.begin(view, alternatives) else {
            if ai.hybrid() {
                return fallback;
            }
            suspend(&mut guard);
            return None;
        };
        ai.in_flight = Some(InFlight {
            revision: ticket.revision.clone(),
            started: std::time::Instant::now(),
            progress: progress.clone(),
            review: review.is_some(),
            retry: ai.history.last().is_some_and(|e| {
                e.viewer == view.viewer && e.turn == view.turn && e.answer["error"].is_string()
            }),
        });
        if view.phase == Phase::Playing {
            if let Some(session) = guard.session.as_mut() {
                session.set_model_wait(true);
            }
        }
        let plays = guard
            .session
            .as_ref()
            .map(|s| public_plays(&s.snapshot(view.viewer).log, catalog))
            .unwrap_or_default();
        break (
            plan,
            plays,
            guard.ai.hybrid(),
            context(&guard, view, catalog),
            guard.ai.recent_truncation(view.viewer),
            review,
        );
    };
    if let Some((old, warning)) = review {
        details["review"] = json!({"proposed_id":old,"warning":warning,"task":"重新核对。可以改选，也可坚持原编号。给出核对后的当前动作计划。"});
    }
    let retry = details["strategy"]["minimal_retry"] == true;
    let mut model = model;
    let cooldown = recent_cut
        && model
            .profile()
            .is_some_and(|profile| profile.style == "deepseek");
    let dynamic_style =
        model.resolve_effort(view, catalog, &ids, retry || review.is_some() || cooldown);
    let mut payload = request(
        view,
        catalog,
        &ids,
        &model,
        &plays,
        if hybrid { fallback } else { None },
        details,
    );
    let started = std::time::Instant::now();
    let mut usage = Value::Null;
    let result = ask(&model, &payload, &ids, &mut usage, &progress).and_then(|mut choice| {
        if retry {
            choice.restrict_retry();
        }
        choice.prepare(view, &ids)?;
        Ok(choice)
    });
    let elapsed = started.elapsed().as_millis() as u64;
    let mut guard = controller.lock().ok()?;
    if cancel.load(Ordering::Acquire) {
        return None;
    }
    if let Some(session) = guard.session.as_mut() {
        session.set_model_wait(false);
    }
    let ai = &mut guard.ai;
    ai.in_flight = None;
    let guarded = result.as_ref().ok().map(|c| {
        if hybrid {
            game_ai::SearchAgent::guard_suggestion(view, catalog, c.action_id, fallback)
        } else {
            c.action_id
        }
    });
    let mut answer = match &result {
        Ok(c) => {
            json!({"action_id":c.action_id,"follow_up":c.follow_up,"focus":c.focus,"reason":c.reason,"opening":c.opening,"plan":c.plan,"opponent":c.opponent})
        }
        Err(err) => json!({"error":err}),
    };
    if let (Ok(choice), Some(id)) = (&result, guarded) {
        if let Some(note) = choice.adjustment {
            answer["adjustment"] = json!(note);
        }
        if id != choice.action_id {
            answer["local_override"] = json!(id);
        }
    }
    if !hybrid {
        if let Some(reason) = ai
            .history
            .last()
            .filter(|e| e.turn == view.turn && e.viewer == view.viewer)
            .and_then(|e| e.answer["error"].as_str())
        {
            answer["retry_reason"] = json!(reason);
        }
    }
    if let Some((old, warning)) = review {
        answer["review"] = json!({"proposed_id":old,"warning":warning});
    }
    if let Some(style) = dynamic_style {
        answer["dynamic_effort"] = json!(model.effort);
        answer["deepseek"] = json!(style == "deepseek");
    }
    answer["timeout_seconds"] = json!(model.response_timeout_ms() / 1000);
    if let Some(limit) = payload.get("max_tokens") {
        answer["max_tokens"] = limit.clone();
    }
    if !usage.is_null() {
        answer["usage"] = usage;
    }
    answer["elapsed_ms"] = json!(elapsed);
    ai.history.push(Entry {
        turn: view.turn,
        viewer: view.viewer,
        model: model.model.clone(),
        messages: payload["messages"].take(),
        answer,
    });
    match result {
        Ok(choice) => {
            let seat = view.viewer.index();
            ai.pending_review[seat] = None;
            if guarded != Some(choice.action_id) {
                ai.message = "保留资源，调整计划".into();
                return guarded;
            }
            if view.phase == Phase::Playing {
                ai.focus[seat] = choice.focus;
                ai.plans[seat] = choice
                    .follow_up
                    .iter()
                    .map_while(|step| step.resolve(view))
                    .collect();
            }
            ai.message = format!("{} 已规划", model.model);
            Some(choice.action_id)
        }
        Err(e) => {
            ai.blocked = !ai.hybrid();
            if ai.blocked {
                ai.message = e;
                suspend(&mut guard);
                None
            } else {
                ai.message = format!("{e}，本回合使用传统搜索");
                fallback
            }
        }
    }
}

pub fn commit(
    session: &mut Session,
    ticket: &AiTicket,
    chosen: u32,
) -> Result<(), game_session::SessionError> {
    if ticket.observation.viewer == PlayerId::Two {
        return session.commit_computer(ticket, chosen).map(|_| ());
    }
    let action = ticket
        .observation
        .legal_actions
        .iter()
        .find(|a| a.action_id == chosen)
        .ok_or(game_session::SessionError::IllegalAction)?;
    session
        .submit(
            PlayerId::One,
            Command {
                protocol_version: 1,
                game_id: ticket.game_id.clone(),
                expected_revision: ticket.revision.clone(),
                request_id: format!("model:{}", ticket.revision),
                action: action.action.clone(),
            },
        )
        .map(|_| ())
}

#[cfg(test)]
#[path = "battle_ai_tests.rs"]
mod tests;
