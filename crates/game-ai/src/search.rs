use super::*;
use game_engine::{Game, HiddenHypothesis};
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct SearchConfig {
    pub depth: u8,
    pub beam: usize,
    pub samples: usize,
}
impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            depth: 3,
            beam: 6,
            samples: 3,
        }
    }
}
/// The exact branch that prevented any complete search sample.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchFallbackReason {
    TrackingChoice,
    NonSearchPhase,
    ZeroBudget,
    NoRankedActions,
    HypothesisUnavailable,
    ReconstructionFailed(String),
    RootActionRejected(String),
    BudgetExhausted,
    Cancelled,
}
/// Per-choose observations, accumulated across every sample, independently of fallback.
/// Zero counters are meaningful only when `observed` is true. No hidden snapshot or seed is stored.
#[derive(Clone, Debug, Default)]
pub struct SearchDiagnostics {
    pub observed: bool,
    pub hypothesis_attempts: usize,
    pub hypothesis_unavailable: usize,
    pub reconstruction_attempts: usize,
    pub reconstruction_failures: usize,
    pub root_attempts: usize,
    pub root_rejections: usize,
    pub descendant_attempts: usize,
    pub descendant_rejections: usize,
    pub reason_counts: std::collections::BTreeMap<String, usize>,
    pub witnesses: Vec<SearchDiagnosticWitness>,
}

/// A rejected candidate/request, not evidence of an authoritative-game illegal action.
#[derive(Clone, Debug)]
pub struct SearchDiagnosticWitness {
    pub reason: &'static str,
    pub rule_error: Option<String>,
    pub sample: usize,
    pub revision: String,
    pub actor: PlayerId,
    pub action: Option<Action>,
    pub depth: Option<u8>,
}

#[derive(Clone, Copy)]
enum DiagnosticStage {
    HypothesisUnavailable,
    ReconstructionFailed,
    RootActionRejected,
    DescendantActionRejected,
}

impl SearchDiagnostics {
    fn rejected(
        &mut self,
        stage: DiagnosticStage,
        sample: usize,
        view: &PlayerObservation,
        action: Option<Action>,
        depth: Option<u8>,
        error: Option<&game_engine::RuleError>,
    ) {
        let (reason, count) = match stage {
            DiagnosticStage::HypothesisUnavailable => {
                ("hypothesis_unavailable", &mut self.hypothesis_unavailable)
            }
            DiagnosticStage::ReconstructionFailed => {
                ("reconstruction_failed", &mut self.reconstruction_failures)
            }
            DiagnosticStage::RootActionRejected => {
                ("root_action_rejected", &mut self.root_rejections)
            }
            DiagnosticStage::DescendantActionRejected => (
                "descendant_action_rejected",
                &mut self.descendant_rejections,
            ),
        };
        *count += 1;
        let rule_error = error.map(|error| format!("{error:?}"));
        let key = rule_error
            .as_ref()
            .map_or_else(|| reason.to_owned(), |error| format!("{reason}:{error}"));
        *self.reason_counts.entry(key).or_default() += 1;
        self.witnesses.push(SearchDiagnosticWitness {
            reason,
            rule_error,
            sample,
            revision: view.revision.clone(),
            actor: view.active_player,
            action,
            depth,
        });
    }
}

#[derive(Clone, Debug, Default)]
pub struct SearchReport {
    pub fallback_reason: Option<SearchFallbackReason>,
    pub nodes: usize,
    pub samples: usize,
    pub used_fallback: bool,
    pub cancelled: bool,
    pub diagnostics: SearchDiagnostics,
}
impl SearchReport {
    fn mark_search_success(&mut self) {
        self.used_fallback = false;
        self.fallback_reason = None;
    }
}

pub struct SearchAgent {
    winning_line: bool,
    alternatives: Vec<u32>,
    config: SearchConfig,
    report: SearchReport,
}
impl Default for SearchAgent {
    fn default() -> Self {
        Self::new(SearchConfig::default())
    }
}
impl SearchAgent {
    pub fn new(mut config: SearchConfig) -> Self {
        config.depth = config.depth.clamp(1, 6);
        config.beam = config.beam.clamp(1, 12);
        config.samples = config.samples.clamp(1, 8);
        Self {
            config,
            report: SearchReport::default(),
            alternatives: Vec::new(),
            winning_line: false,
        }
    }
    /// Competitive legal root IDs, best first. Empty on fallback or a decisive line.
    /// Valid only for the exact observation supplied to the last choose().
    pub fn alternatives(&self) -> &[u32] {
        &self.alternatives
    }
    /// Keep a costly move only when search itself prefers it. Used for external suggestions.
    pub fn guard_suggestion(
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        chosen: u32,
        best: Option<u32>,
    ) -> u32 {
        let Some(best) = best else { return chosen };
        if chosen == best {
            return chosen;
        }
        let Some(legal) = view.legal_actions.iter().find(|a| a.action_id == chosen) else {
            return best;
        };
        if tempo::cost(view, catalog, &legal.action) >= 3. {
            best
        } else {
            chosen
        }
    }
    /// Every sampled position found a win. This does not reveal the actual hidden state.
    pub fn winning_line(&self) -> bool {
        self.winning_line
    }

    /// Interactive budget. Reserve enough nodes for the entire beam, including
    /// EndTurn, instead of truncating the later replies of each root.
    pub fn desktop_choice(
        &mut self,
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        cancelled: &AtomicBool,
    ) -> Option<u32> {
        self.desktop_with_outlook(view, catalog, cancelled, strategy::Outlook::default())
    }

    pub fn desktop_with_outlook(
        &mut self,
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        cancelled: &AtomicBool,
        outlook: strategy::Outlook,
    ) -> Option<u32> {
        if !tactical_search(catalog) {
            return self.choose(
                view,
                catalog,
                &SearchBudget {
                    max_candidates: 512,
                    cancelled,
                },
            );
        }
        let prior = self.config;
        self.config = if view.legal_actions.len() <= 5 {
            SearchConfig {
                depth: 4,
                beam: 4,
                samples: 3,
            }
        } else {
            SearchConfig {
                depth: 3,
                beam: 8,
                samples: 3,
            }
        };
        let choice = self.search(
            view,
            catalog,
            &SearchBudget {
                max_candidates: 2600,
                cancelled,
            },
            Some(outlook),
        );
        self.config = prior;
        if view.phase == Phase::Mulligan && !cancelled.load(Ordering::Relaxed) {
            return opening(view, catalog, outlook).or(choice);
        }
        choice
    }
    pub fn last_report(&self) -> &SearchReport {
        &self.report
    }
}

// Score the cards kept together. Search for a playable opening rather than
// treating three expensive duplicates as three independent keeps.
fn opening(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    outlook: strategy::Outlook,
) -> Option<u32> {
    let coin = view.hand.len() >= 4;
    view.legal_actions
        .iter()
        .filter_map(|a| {
            let Action::Mulligan { cards } = &a.action else {
                return None;
            };
            let mut value = 0_i32;
            let mut early = 0;
            let mut curve = [false; 4];
            let mut seen = std::collections::BTreeSet::new();
            for c in view.hand.iter().filter(|c| !cards.contains(&c.handle)) {
                let def = catalog.card(&c.card_id)?;
                let tempo = matches!(def.kind, CardKind::Minion | CardKind::Weapon);
                let cost = usize::from(c.cost);
                if cost <= 2 && tempo {
                    early += 1;
                }
                if cost < 4 && tempo {
                    curve[cost] = true;
                }
                value += match cost {
                    0..=2 if tempo => 6,
                    0..=2 => 2,
                    3 if tempo => 1,
                    3 => -2,
                    4 if coin && tempo => -3,
                    _ => -8,
                };
                value += outlook.keep(&c.card_id.0);
                if !seen.insert(&c.card_id) {
                    value -= if tempo && cost <= 2 { 3 } else { 5 };
                }
            }
            if curve[3] && early == 0 && !coin {
                value -= 5;
            }
            if curve[1] && curve[2] {
                value += 3;
            }
            if early > 0 && curve[3] {
                value += 3;
            }
            if early == 0 && view.hand.len().saturating_sub(cards.len()) > 1 {
                value -= 4;
            }
            Some((value, std::cmp::Reverse(a.action_id)))
        })
        .max()
        .map(|(_, id)| id.0)
}

// Independent deterministic sampler; never seeded from the authoritative game RNG.
struct Sampler(u64);
impl Sampler {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        x ^ (x >> 31)
    }
    fn card(&mut self, pool: &mut Vec<CardId>) -> Option<CardId> {
        if pool.is_empty() {
            return None;
        }
        let bound = pool.len() as u64;
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let value = self.next();
            if value >= threshold {
                return Some(pool.swap_remove((value % bound) as usize));
            }
        }
    }
}
/// The two public Claw forms consume the collectible mother's deck slot,
/// never a separate constructed choice. Other generated forms keep their own ID.
fn constructed_board_identity(id: &CardId) -> CardId {
    match id.0.as_str() {
        "EX1_165t1" | "EX1_165t2" => "EX1_165".into(),
        _ => id.clone(),
    }
}

/// Conservative allowance for *currently visible* generated board bodies.
/// A production count derived from the original deck is not an upper bound:
/// Sneed can summon itself, and revived generators can trigger repeatedly.
/// Nor can an allowance depend on living sources or a resettable turn counter.
/// Hidden deck/hand inventory remains finite; only existing board slots can be
/// explained as generated when this catalog supports such a source. This is a
/// deliberately broad provenance assumption, not a reconstructed match history.
fn priest_source_reachable(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    predicate: fn(&EffectOp) -> bool,
) -> bool {
    if !priest::enabled(catalog) {
        return false;
    }
    PlayerId::ALL.into_iter().any(|owner| {
        let class = view.players[owner.index()].class;
        let mut reachable: Vec<CardId> = game_engine::deck_rules(catalog, class)
            .map(|rules| rules.choices.into_iter().map(|c| c.card_id).collect())
            .unwrap_or_default();
        reachable.extend(game_engine::generated_hand_choices(catalog, class).unwrap_or_default());
        reachable
            .iter()
            .filter_map(|id| catalog.card(id))
            .any(|source| source.effects.iter().any(predicate))
    })
}

fn generated_slack(
    catalog: &ContentCatalog,
    rules: &game_model::DeckRules,
    view: &PlayerObservation,
    side: usize,
) -> usize {
    let ancestral_source = shaman::enabled(catalog)
        && game_engine::ancestral_spirit_source_is_reachable(catalog, view).unwrap_or(false);
    let generation_supported = ancestral_source
        || rules.choices.iter().any(|choice| {
            catalog.card(&choice.card_id).is_some_and(|def| {
                priest_source_reachable(view, catalog, |op| {
                    matches!(
                        op,
                        EffectOp::SummonCopyEnemyDeckMinion { .. }
                            | EffectOp::ControlChosenEnemyMinion { .. }
                    )
                }) || def.deathrattle.iter().any(|effect| {
                    matches!(
                        effect,
                        EffectOp::SummonRandomMinion { .. } | EffectOp::TakeControl
                    )
                }) || def
                    .end_of_turn
                    .iter()
                    .any(|effect| matches!(effect, EffectOp::SummonMinionsDiedThisTurn))
            })
        });
    if !generation_supported {
        return 0;
    }
    view.players[side]
        .board
        .iter()
        .filter(|minion| {
            rules
                .choices
                .iter()
                .any(|choice| choice.card_id == minion.card_id)
        })
        .count()
}

fn hypothesis(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    sample: usize,
) -> Option<HiddenHypothesis> {
    if view
        .players
        .iter()
        .any(|p| p.deck_count > 30 || p.hand_count > 10 || p.board.len() > 7)
    {
        return None;
    }
    if view.hand.len() != view.players[view.viewer.index()].hand_count {
        return None;
    }
    if view.hand.iter().any(|card| {
        catalog
            .card(&card.card_id)
            .is_some_and(|def| matches!(def.kind, CardKind::Hero | CardKind::HeroPower))
    }) {
        return None;
    }
    // Observable turn/revision and sample index determine repeatable guesses, not real identities.
    let mut rng = Sampler(
        view.revision
            .parse::<u64>()
            .ok()?
            .wrapping_mul(0x517cc1b727220a95)
            ^ (sample as u64).wrapping_mul(0x94d049bb133111eb)
            ^ u64::from(view.turn),
    );
    // Hidden cards consume the deck builder's allowed copies, and a visible card
    // outside the choices must be a summoned token that never was in a deck.
    // A random summon can also put a *constructible* body into play without a
    // deck slot, so only current board slots get a bounded allowance for generated bodies
    // (see `generated_slack`). Only current visible zones are known here; no
    // authority deck/history input.
    let mut pools: [Vec<CardId>; 2] = [Vec::new(), Vec::new()];
    let mut generated_hands: [Vec<CardId>; 2] = [Vec::new(), Vec::new()];
    // Copied known slots are a bounded exception, never a deck-card pool.
    let priest_copying = priest_source_reachable(view, catalog, |op| {
        matches!(
            op,
            EffectOp::CopyRandomEnemyHandCard
                | EffectOp::CopyEnemyDeckCards { .. }
                | EffectOp::SummonCopyEnemyDeckMinion { .. }
        )
    });
    let copying_supported = priest_copying
        || catalog.cards().values().any(|c| {
            c.collectible
                && c.spell_cast_copy_to_opponent > 0
                && (c.class == Class::Neutral || view.players.iter().any(|p| p.class == c.class))
        });
    let copyable_spell = |id: &CardId| {
        copying_supported
            && catalog.card(id).is_some_and(|c| {
                c.kind == CardKind::Spell || (priest_copying && c.kind == CardKind::Minion)
            })
    };
    let mut copied_slots = [0usize; 2];
    let mut deck_sizes = [0; 2];
    let mut opponent_secrets = Vec::new();
    let mut slack = [0usize; 2];
    let mut constructed = [
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    ];
    for owner in PlayerId::ALL {
        let i = owner.index();
        let rules = game_engine::deck_rules(catalog, view.players[i].class).ok()?;
        generated_hands[i] =
            game_engine::generated_hand_choices_for_view(catalog, view.players[i].class, view)
                .ok()?;
        deck_sizes[i] = usize::from(rules.required_size);
        slack[i] = generated_slack(catalog, &rules, view, i);
        let mut remaining: std::collections::BTreeMap<_, _> = rules
            .choices
            .into_iter()
            .map(|choice| (choice.card_id, choice.max_copies))
            .collect();
        constructed[i] = remaining.keys().cloned().collect();
        // Constructible held cards consume inventory. Generated token weapons
        // are public but never occupied a constructed deck slot.
        let held = view
            .hand
            .iter()
            .filter(|_| owner == view.viewer)
            .filter(|c| !generated_hands[i].contains(&c.card_id))
            .map(|c| &c.card_id)
            .chain(view.players[i].weapon.iter().map(|w| &w.card_id));
        for id in held {
            // The opening Coin is not one of the thirty constructed cards.
            if id.0 == "GAME_005" {
                continue;
            }
            // A summoned token cannot exhaust a constructed copy because it
            // was never a deck card. Everything else must fit the budget.
            if !constructed[i].contains(id) {
                if copyable_spell(id) {
                    copied_slots[i] += 1;
                }
                continue;
            }
            let count = remaining.get_mut(id)?;
            if *count > 0 {
                *count -= 1;
            } else if copyable_spell(id) {
                // Original copies were consumed first; only this observed excess slot
                // is credited to Cho. Weapons and board bodies never use this credit.
                copied_slots[i] += 1;
            } else {
                return None;
            }
        }
        let mut active = std::collections::BTreeSet::new();
        if view.players[i].secrets.len() > 5 {
            return None;
        }
        for secret in &view.players[i].secrets {
            let id = if owner == view.viewer {
                secret.card_id.clone()?
            } else {
                if secret.card_id.is_some() {
                    return None;
                }
                let mut candidates: Vec<_> = remaining
                    .iter()
                    .filter(|(id, count)| {
                        **count > 0
                            && !active.contains(*id)
                            && catalog.card(id).is_some_and(|c| c.secret.is_some())
                    })
                    .map(|(id, _)| id.clone())
                    .collect();
                if candidates.is_empty() && copying_supported {
                    // A class with no native secrets can still hold a copied one.
                    // Guess only from immutable reachable spells, never hidden identities.
                    candidates = catalog
                        .cards()
                        .values()
                        .filter(|c| {
                            c.collectible
                                && c.secret.is_some()
                                && copyable_spell(&c.id)
                                && !active.contains(&c.id)
                        })
                        .map(|c| c.id.clone())
                        .collect();
                }
                let id = rng.card(&mut candidates)?;
                opponent_secrets.push(id.clone());
                id
            };
            if catalog.card(&id)?.secret.is_none() || !active.insert(id.clone()) {
                return None;
            }
            match remaining.get_mut(&id) {
                Some(count) if *count > 0 => *count -= 1,
                _ if copyable_spell(&id) => copied_slots[i] += 1,
                _ => return None,
            }
        }
        // Board bodies normally come from the deck, but up to `slack` of them
        // may have been generated by a random summon instead.
        let mut generated = 0usize;
        for id in view.players[i]
            .board
            .iter()
            .map(|m| constructed_board_identity(&m.card_id))
        {
            if !constructed[i].contains(&id) {
                continue;
            }
            match remaining.get_mut(&id) {
                Some(count) if *count > 0 => *count -= 1,
                _ if generated < slack[i] => generated += 1,
                _ => return None,
            }
        }
        pools[i] = remaining
            .into_iter()
            .flat_map(|(id, count)| std::iter::repeat_n(id, usize::from(count)))
            .collect();
    }
    let opponent = view.viewer.other().index();
    let first = if view.turn % 2 == 1 {
        view.active_player
    } else {
        view.active_player.other()
    };
    let public = &view.players[opponent];
    let opponent_total = public.deck_count
        + public.hand_count
        + public.secrets.len()
        + public
            .board
            .iter()
            .filter(|m| constructed[opponent].contains(&constructed_board_identity(&m.card_id)))
            .count()
        + usize::from(
            public
                .weapon
                .as_ref()
                .is_some_and(|w| constructed[opponent].contains(&w.card_id)),
        );
    let second_has_hidden_coin = view.viewer.other() != first && public.hand_count > 0;
    // A never-acting second player necessarily holds the Coin. Later snapshots
    // have no event memory, so alternate presence/absence as explicit guesses.
    let coin = second_has_hidden_coin
        && (view.turn == 1
            || opponent_total == deck_sizes[opponent] + 1
            || sample.is_multiple_of(2));
    let generated_slots = if generated_hands[opponent].is_empty() {
        0
    } else {
        public.hand_count
    };
    if opponent_total
        > deck_sizes[opponent]
            + usize::from(coin)
            + slack[opponent]
            + generated_slots
            + copied_slots[opponent]
    {
        return None;
    }
    let own = &view.players[view.viewer.index()];
    let own_total = own.deck_count
        + own.secrets.len()
        + own
            .board
            .iter()
            .filter(|m| {
                constructed[view.viewer.index()].contains(&constructed_board_identity(&m.card_id))
            })
            .count()
        + usize::from(
            own.weapon
                .as_ref()
                .is_some_and(|w| constructed[view.viewer.index()].contains(&w.card_id)),
        )
        + view
            .hand
            .iter()
            .filter(|c| {
                c.card_id.0 != "GAME_005"
                    && !generated_hands[view.viewer.index()].contains(&c.card_id)
            })
            .count();
    if own_total
        > deck_sizes[view.viewer.index()]
            + slack[view.viewer.index()]
            + copied_slots[view.viewer.index()]
    {
        return None;
    }
    let mut decks = [Vec::new(), Vec::new()];
    for i in 0..2 {
        for _ in 0..view.players[i].deck_count {
            decks[i].push(rng.card(&mut pools[i])?);
        }
    }
    let mut opponent_hand = Vec::new();
    if coin {
        opponent_hand.push("GAME_005".into());
    }
    for _ in usize::from(coin)..view.players[opponent].hand_count {
        if !generated_hands[opponent].is_empty()
            && (pools[opponent].is_empty() || rng.next().is_multiple_of(4))
        {
            let index = (rng.next() % generated_hands[opponent].len() as u64) as usize;
            opponent_hand.push(generated_hands[opponent][index].clone());
        } else {
            opponent_hand.push(rng.card(&mut pools[opponent])?);
        }
    }
    Some(HiddenHypothesis {
        opponent_secrets,
        decks,
        opponent_hand,

        simulation_seed: rng.next(),
    })
}
// The archived development slices pin historical action traces. New search
// behavior starts with the three full pools shipped together in 0.60.19.
fn tactical_search(catalog: &ContentCatalog) -> bool {
    game_model::classic_rules_level(&catalog.identity().ruleset_id) >= 111
}
fn evaluate(view: &PlayerObservation, catalog: &ContentCatalog, me: PlayerId) -> f64 {
    if let Some(outcome) = view.outcome {
        return match outcome {
            Outcome::Draw => 0.,
            Outcome::Winner(p) => {
                if p == me {
                    1e6
                } else {
                    -1e6
                }
            }
        };
    }
    let value = |p: &PlayerView| {
        f64::from(p.health) * 0.7
            + f64::from(p.armor) * 0.45
            + p.hand_count as f64 * 2.2
            + if p.hero_attacks_used == 0 && !p.frozen {
                f64::from(p.hero_attack_bonus) * 1.4
            } else {
                0.
            }
            + p.board
                .iter()
                .map(|m| {
                    let factor = catalog
                        .card(&m.card_id)
                        .map_or(1., |def| attack_value_factor(def, m.silenced));
                    f64::from(m.attack) * factor * 1.6
                        + if !m.silenced
                            && catalog
                                .card(&m.card_id)
                                .is_some_and(|c| c.friendly_summon_charge_max_attack > 0)
                        {
                            2.
                        } else {
                            0.
                        }
                        + f64::from(m.spell_damage) * 2.
                        + if !m.silenced
                            && catalog
                                .card(&m.card_id)
                                .is_some_and(|c| c.spell_cast_add_card.is_some())
                        {
                            3.
                        } else {
                            0.
                        }
                        + if m.stealth { 1.5 } else { 0. }
                        + if m.elusive { 1.2 } else { 0. }
                        + if m.poisonous { 2.5 } else { 0. }
                        + if m.windfury {
                            f64::from(m.attack) * factor * 0.9
                        } else {
                            0.
                        }
                        + f64::from(m.health) * 1.1
                        + warlock::board_value(catalog, m)
                        + shaman::board_value(catalog, m)
                        + if m.taunt { 1.2 } else { 0. }
                        + if m.divine_shield { 2. } else { 0. }
                        + if m.minimum_health_one {
                            f64::from(m.attack).min(8.) * 0.35
                        } else {
                            0.
                        }
                        - if m.frozen {
                            f64::from(m.attack) * factor * 0.6
                        } else {
                            0.
                        }
                })
                .sum::<f64>()
            + p.weapon.as_ref().map_or(0., |w| {
                weapon_units(catalog, &w.card_id, w.attack, w.durability) * 0.8
            })
            + f64::from(p.mana) * 0.05
            + shaman::pending_value(catalog, p)
    };
    let material = value(&view.players[me.index()]) - value(&view.players[me.other().index()]);
    if tactical_search(catalog) && exposed(view, catalog, me) {
        material - 32.
    } else {
        material
    }
}

#[cfg(test)]
mod secret_sampling_tests {
    use super::*;
    #[test]
    fn active_secrets_share_inventory_and_both_public_views_search_without_authority() {
        let catalog = std::sync::Arc::new(game_content::tgt_ice_barrier().unwrap());
        let mut decks: [Vec<CardId>; 2] = std::array::from_fn(|_| vec!["EX1_289".into(); 2]);
        for deck in &mut decks {
            for c in game_engine::deck_rules(&catalog, Class::Mage)
                .unwrap()
                .choices
            {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
        }
        for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                game_engine::GameConfig {
                    seed,
                    classes: [Class::Mage; 2],
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for p in PlayerId::ALL {
                g.apply(
                    p,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            if !g
                .observe(PlayerId::One)
                .hand
                .iter()
                .any(|c| c.card_id.0 == "EX1_289")
            {
                continue;
            }
            while g.active_player() != PlayerId::One || g.observe(PlayerId::One).players[0].mana < 3
            {
                let p = g.active_player();
                g.apply(
                    p,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::EndTurn,
                    },
                )
                .unwrap();
            }
            let v = g.observe(PlayerId::One);
            let play=v.legal_actions.iter().find(|a| matches!(a.action,Action::PlayCard{card,..} if v.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_289"))).unwrap().action.clone();
            g.apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: play,
                },
            )
            .unwrap();
            for _ in 0..2 {
                let viewer = g.active_player();
                let v = g.observe(viewer);
                for sample in 0..12 {
                    let h = hypothesis(&v, &catalog, sample).unwrap();
                    let repeated = hypothesis(&v, &catalog, sample).unwrap();
                    assert_eq!(h.opponent_secrets, repeated.opponent_secrets);
                    assert_eq!(h.decks, repeated.decks);
                    let i = PlayerId::One.index();
                    let hand_count = if viewer == PlayerId::One {
                        v.hand.iter().filter(|c| c.card_id.0 == "EX1_289").count()
                    } else {
                        h.opponent_hand.iter().filter(|c| c.0 == "EX1_289").count()
                    };
                    assert!(
                        h.decks[i].iter().filter(|c| c.0 == "EX1_289").count() + hand_count < 2
                    );
                    assert_eq!(
                        h.opponent_secrets.len(),
                        usize::from(viewer == PlayerId::Two)
                    );
                    assert_eq!(
                        Game::from_hypothesis(catalog.clone(), &v, h)
                            .unwrap()
                            .observe(viewer),
                        v
                    );
                }
                let cancelled = std::sync::atomic::AtomicBool::new(false);
                let mut search = SearchAgent::default();
                let chosen = search.choose(
                    &v,
                    &catalog,
                    &SearchBudget {
                        max_candidates: 64,
                        cancelled: &cancelled,
                    },
                );
                assert!(v.legal_actions.iter().any(|a| Some(a.action_id) == chosen));
                assert!(!search.last_report().used_fallback);
                let mut bad = v.clone();
                bad.players[0]
                    .secrets
                    .push(bad.players[0].secrets[0].clone());
                assert!(hypothesis(&bad, &catalog, 0).is_none());
                g.apply(
                    viewer,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::EndTurn,
                    },
                )
                .unwrap();
            }
            return;
        }
        panic!("no bounded initial secret case");
    }
}
// Conservative public-board warning, never a terminal result. Ignore future
// draws, power damage and unreliable attacks through taunts or freeze.
fn exposed(view: &PlayerObservation, catalog: &ContentCatalog, defender: PlayerId) -> bool {
    let own = &view.players[defender.index()];
    let enemy = &view.players[defender.other().index()];
    let now = view.active_player != defender;
    if (now && own.immune)
        || own
            .board
            .iter()
            .any(|m| m.taunt && !m.stealth && !m.expires_this_turn)
    {
        return false;
    }
    let mut pressure = 0u64;
    if !enemy.frozen && (!now || enemy.hero_attacks_used == 0) {
        pressure += enemy.weapon.as_ref().map_or(0, |w| u64::from(w.attack));
    }
    for m in &enemy.board {
        if m.frozen
            || (now && !m.can_attack)
            || (!now && (m.expires_this_turn || !m.temporary_control.is_empty()))
            || (!m.silenced
                && catalog
                    .card(&m.card_id)
                    .is_some_and(|c| c.keywords.contains(&Keyword::CantAttack)))
        {
            continue;
        }
        let swings = if m.windfury { 2u8 } else { 1 };
        let attack = if now {
            m.attack
        } else {
            m.attack.saturating_sub(m.temporary_attack_bonus)
        };
        pressure += u64::from(attack)
            * u64::from(swings.saturating_sub(if now { m.attacks_used } else { 0 }));
    }
    pressure >= u64::from(own.health.max(0) as u32) + u64::from(own.armor)
}

// Use legal attacks to order candidate lines. Redirects, triggers, secrets
// and actual wins are still resolved exclusively by Game::apply.
fn pressure_order(view: &PlayerObservation, catalog: &ContentCatalog, actions: &mut [LegalAction]) {
    let opponent = view.viewer.other();
    let p = &view.players[opponent.index()];
    if p.immune || !p.secrets.is_empty() {
        return;
    }
    let face = |a: &LegalAction| match a.action {
        Action::Attack {
            attacker,
            defender: Target::Hero(h),
        } if h == opponent => character(view, attacker).2,
        _ => 0,
    };
    let life = u64::from(p.health.max(0) as u32) + u64::from(p.armor);
    let swings = actions.iter().map(|a| u64::from(face(a))).sum::<u64>();
    if swings >= life {
        actions.sort_by_key(|a| std::cmp::Reverse(face(a)));
        return;
    }
    // Score short direct-spell sequences before placement pruning can hide
    // a low-scoring first move. A frozen-target payoff needs its setup first.
    let own = &view.players[view.viewer.index()];
    let spells: Vec<_> = actions
        .iter()
        .filter_map(|a| {
            let Action::PlayCard {
                card,
                target: Some(Target::Hero(h)),
                ..
            } = a.action
            else {
                return None;
            };
            if h != opponent {
                return None;
            }
            let slot = view.hand.iter().find(|c| c.handle == card)?;
            let def = catalog.card(&slot.card_id)?;
            if def.kind != CardKind::Spell {
                return None;
            }
            let (amount, freeze, conditional) = match def.effects.as_slice() {
                [EffectOp::Damage {
                    target: EffectTarget::Chosen,
                    amount,
                }] => (*amount, false, false),
                [EffectOp::Damage {
                    target: EffectTarget::Chosen,
                    amount,
                }, EffectOp::Freeze {
                    target: EffectTarget::Chosen,
                }] => (*amount, true, false),
                [EffectOp::FreezeOrDamageIfFrozen { amount }] => (*amount, true, true),
                _ => return None,
            };
            Some((
                a.action_id,
                card,
                u16::from(slot.cost),
                u64::from(amount) + u64::from(own.spell_damage),
                freeze,
                conditional,
            ))
        })
        .collect();
    let mut best = None;
    for &(id, card, cost, amount, freeze, conditional) in &spells {
        let hit = if !conditional || p.frozen { amount } else { 0 };
        let priority = if hit >= life {
            3
        } else if hit + swings >= life {
            2
        } else if spells
            .iter()
            .any(|&(_, other, price, extra, _, needs_freeze)| {
                other != card
                    && cost + price <= u16::from(own.mana)
                    && (!needs_freeze || freeze || p.frozen)
                    && hit + extra + swings >= life
            })
        {
            1
        } else {
            0
        };
        if priority > best.map_or(0, |(rank, _)| rank) {
            best = Some((priority, id));
        }
    }
    if let Some((_, id)) = best {
        actions.sort_by_key(|a| a.action_id != id);
    }
}

fn ranked(view: &PlayerObservation, catalog: &ContentCatalog, beam: usize) -> Vec<LegalAction> {
    let mut actions: Vec<_> = view
        .legal_actions
        .iter()
        .filter(|a| !matches!(a.action, Action::Concede | Action::EndTurn))
        .cloned()
        .collect();
    // Heuristic placement pruning, not a claim of full equivalence. Replacing
    // a deathrattle weapon can kill/summon bodies during this play, so preserve
    // those battlecry placements before the ordinary beam budget is applied.
    let weapon_rattle = view.players[view.viewer.index()]
        .weapon
        .as_ref()
        .and_then(|weapon| catalog.card(&weapon.card_id))
        .is_some_and(|def| !def.deathrattle.is_empty());
    let adjacency_sensitive = catalog.cards().values().any(|c| {
        c.effects.iter().any(|e| {
            matches!(
                e,
                EffectOp::DamageAndFreezeAdjacent { .. }
                    | EffectOp::GrantAdjacentTaunt { .. }
                    | EffectOp::ConsumeAdjacentMinions
            )
        })
    });
    let mut placements = Vec::new();
    actions.retain(|a| {
        if let Action::PlayCard {
            card,
            target,
            position: Some(_),
            ..
        } = a.action
        {
            // Any future Cone can distinguish ordinary placement layouts.
            // Preserve positions before the ordinary heuristic beam budget.
            if adjacency_sensitive {
                return true;
            }
            let target_removal_battlecry = view
                .hand
                .iter()
                .find(|c| c.handle == card)
                .and_then(|c| catalog.card(&c.card_id))
                .is_some_and(|def| {
                    def.effects.iter().any(|e| {
                        matches!(
                            e,
                            EffectOp::GainAttackAndDamage { .. }
                                | EffectOp::DestroyMinionWithAttackAtLeast { .. }
                                | EffectOp::DestroyEnemyTauntMinion
                        )
                    })
                });
            let target_rattle = target_removal_battlecry
                && match target {
                    Some(Target::Minion(handle)) => view
                        .players
                        .iter()
                        .flat_map(|p| &p.board)
                        .find(|m| m.handle == handle)
                        .is_some_and(|m| {
                            !m.silenced
                                && catalog
                                    .card(&m.card_id)
                                    .is_some_and(|def| !def.deathrattle.is_empty())
                        }),
                    _ => false,
                };
            // A dying target may summon next to the inserted battlecry body.
            // Keep these positions before ordinary heuristic deduplication.
            if target_removal_battlecry && target_rattle {
                return true;
            }
            if weapon_rattle
                && view
                    .hand
                    .iter()
                    .find(|c| c.handle == card)
                    .and_then(|c| catalog.card(&c.card_id))
                    .is_some_and(|def| {
                        def.effects
                            .iter()
                            .any(|e| matches!(e, EffectOp::EquipWeapon { .. }))
                    })
            {
                return true;
            }
            if placements.contains(&(card, target)) {
                false
            } else {
                placements.push((card, target));
                true
            }
        } else {
            true
        }
    });
    actions.sort_by(|a, b| {
        score(view, catalog, &b.action)
            .total_cmp(&score(view, catalog, &a.action))
            .then_with(|| a.action_id.cmp(&b.action_id))
    });
    if tactical_search(catalog) {
        pressure_order(view, catalog, &mut actions);
    }
    if tactical_search(catalog) && actions.len() > beam {
        // Keep the highest-scoring position per card/target/branch in the
        // first pass. Position-sensitive alternatives use the remaining slots.
        let mut seen = std::collections::BTreeSet::new();
        let (mut distinct, rest): (Vec<_>, Vec<_>) = actions.into_iter().partition(|a| {
            if let Action::PlayCard {
                card,
                target,
                position: Some(_),
                ref choice,
            } = a.action
            {
                let target_key = match target {
                    None => None,
                    Some(Target::Hero(p)) => Some((true, p.index() as u32)),
                    Some(Target::Minion(h)) => Some((false, h.0)),
                };
                seen.insert((card.0, target_key, choice.clone()))
            } else {
                true
            }
        });
        distinct.extend(rest);
        actions = distinct;
    }
    actions.truncate(beam);
    if let Some(end) = view
        .legal_actions
        .iter()
        .find(|a| matches!(a.action, Action::EndTurn))
    {
        actions.push(end.clone());
    }
    actions
}
// Put a different tactical option before another placement of the same play.
#[derive(PartialEq, Eq)]
enum Line {
    Pressure,
    Trade,
    Develop,
    Power,
    Setup,
}
fn line(view: &PlayerObservation, catalog: &ContentCatalog, action: &Action) -> Line {
    match action {
        Action::Attack {
            defender: Target::Hero(_),
            ..
        } => Line::Pressure,
        Action::Attack { .. } => Line::Trade,
        Action::UseHeroPower { .. } => Line::Power,
        Action::PlayCard {
            target: Some(Target::Hero(h)),
            ..
        } if *h != view.viewer => Line::Pressure,
        Action::PlayCard {
            target: Some(Target::Minion(h)),
            ..
        } if view.players[view.viewer.other().index()]
            .board
            .iter()
            .any(|m| m.handle == *h) =>
        {
            Line::Trade
        }
        Action::PlayCard { card, .. }
            if view
                .hand
                .iter()
                .find(|s| s.handle == *card)
                .and_then(|s| catalog.card(&s.card_id))
                .is_some_and(|d| matches!(d.kind, CardKind::Minion | CardKind::Weapon)) =>
        {
            Line::Develop
        }
        _ => Line::Setup,
    }
}
fn diverse(
    view: &PlayerObservation,
    catalog: &ContentCatalog,
    order: impl IntoIterator<Item = LegalAction>,
) -> Vec<LegalAction> {
    let mut roles = Vec::new();
    let mut first = Vec::new();
    let mut rest = Vec::new();
    let mut positions = Vec::new();
    let mut seen = Vec::new();
    for item in order {
        let role = line(view, catalog, &item.action);
        if let Action::PlayCard {
            card,
            target,
            ref choice,
            ..
        } = item.action
        {
            let key = (card, target, choice.clone());
            if seen.contains(&key) {
                positions.push(item);
                continue;
            }
            seen.push(key);
        }
        if roles.contains(&role) {
            rest.push(item)
        } else {
            roles.push(role);
            first.push(item)
        }
    }
    first.extend(rest);
    first.extend(positions);
    first
}
struct Search<'a> {
    catalog: &'a ContentCatalog,
    config: SearchConfig,
    budget: &'a SearchBudget<'a>,
    nodes: usize,
    me: PlayerId,
    diagnostics: &'a mut SearchDiagnostics,
    sample: usize,
}
impl Search<'_> {
    fn reconstruct(
        &mut self,
        view: &PlayerObservation,
        hidden: HiddenHypothesis,
    ) -> Result<Game, game_engine::RuleError> {
        self.diagnostics.reconstruction_attempts += 1;
        #[cfg(test)]
        let captured_hidden = invaliddeck_repro_tests::clone_if_enabled(&hidden);
        let result = Game::from_hypothesis(Arc::new(self.catalog.clone()), view, hidden);
        if let Err(error) = &result {
            #[cfg(test)]
            invaliddeck_repro_tests::record_failure(view, captured_hidden, self.sample, error);
            self.diagnostics.rejected(
                DiagnosticStage::ReconstructionFailed,
                self.sample,
                view,
                None,
                None,
                Some(error),
            );
        }
        result
    }

    fn apply_counted(
        &mut self,
        game: &mut Game,
        actor: PlayerId,
        view: &PlayerObservation,
        action: Action,
        depth: Option<u8>,
    ) -> Result<(), game_engine::RuleError> {
        let stage = if depth.is_some() {
            self.diagnostics.descendant_attempts += 1;
            DiagnosticStage::DescendantActionRejected
        } else {
            self.diagnostics.root_attempts += 1;
            DiagnosticStage::RootActionRejected
        };
        let result = game
            .apply(
                actor,
                ActionRequest {
                    expected_revision: view.revision.clone(),
                    action: action.clone(),
                },
            )
            .map(|_| ());
        if let Err(error) = &result {
            self.diagnostics
                .rejected(stage, self.sample, view, Some(action), depth, Some(error));
        }
        result
    }

    fn exhausted(&self) -> bool {
        self.nodes >= self.budget.max_candidates || self.budget.cancelled.load(Ordering::Relaxed)
    }
    // A small, separate slice of each root's quota for same-turn finishes.
    // No guessed damage totals count as wins. Secrets and redirects still resolve in Game.
    fn finish(&mut self, game: &Game, left: u8, cap: usize) -> Option<u8> {
        if let Some(outcome) = game.outcome() {
            return (outcome == Outcome::Winner(self.me)).then_some(left);
        }
        if game.active_player() != self.me || left == 0 || self.nodes >= cap || self.exhausted() {
            return None;
        }
        let view = game.observe(self.me);
        let foe = self.me.other();
        let mut options: Vec<_> = view
            .legal_actions
            .iter()
            .filter_map(|a| {
                let priority = match a.action {
                    Action::Attack {
                        defender: Target::Hero(h),
                        ..
                    } if h == foe => 0,
                    Action::PlayCard {
                        target: Some(Target::Hero(h)),
                        card,
                        ..
                    } if h == foe => {
                        let def = self
                            .catalog
                            .card(&view.hand.iter().find(|s| s.handle == card)?.card_id)?;
                        if def
                            .effects
                            .iter()
                            .any(|e| matches!(e, EffectOp::FreezeOrDamageIfFrozen { .. }))
                            && !view.players[foe.index()].frozen
                        {
                            4
                        } else {
                            1
                        }
                    }
                    Action::UseHeroPower {
                        target: Some(Target::Hero(h)),
                    } if h == foe => 2,
                    Action::PlayCard { card, .. }
                        if view
                            .hand
                            .iter()
                            .find(|s| s.handle == card)
                            .and_then(|s| self.catalog.card(&s.card_id))
                            .is_some_and(|d| {
                                d.effects
                                    .iter()
                                    .any(|e| matches!(e, EffectOp::TemporaryMana { .. }))
                            }) =>
                    {
                        3
                    }
                    _ => return None,
                };
                Some((priority, a))
            })
            .collect();
        options.sort_by_key(|(priority, _)| *priority);
        for (_, legal) in options {
            if self.nodes >= cap || self.exhausted() {
                break;
            }
            let mut next = game.clone();
            self.nodes += 1;
            if self
                .apply_counted(&mut next, self.me, &view, legal.action.clone(), Some(left))
                .is_ok()
            {
                if let Some(remaining) = self.finish(&next, left - 1, cap) {
                    return Some(remaining);
                }
            }
        }
        None
    }
    fn descend(
        &mut self,
        game: &Game,
        depth: u8,
        investment: tempo::Investment,
    ) -> (f64, Option<Action>) {
        let actor = game.active_player();
        let view = game.observe(actor);
        if let Some(Outcome::Winner(winner)) = view.outcome {
            let win = 1e6
                + if tactical_search(self.catalog) {
                    f64::from(depth)
                } else {
                    0.
                };
            return (if winner == self.me { win } else { -win }, None);
        }
        // At the search horizon, don't count unspent mana or a discount
        // that expires on EndTurn as a realized tempo gain.
        let pending = actor == self.me && investment.pending(&view.players[actor.index()]);
        if depth == 0 || view.phase == Phase::Finished || self.exhausted() {
            let loss = if pending && view.phase != Phase::Finished {
                4.
            } else {
                0.
            };
            return (evaluate(&view, self.catalog, self.me) - loss, None);
        }
        let mut follow = None;
        let maximizing = actor == self.me;
        let mut best = if maximizing {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
        for legal in ranked(&view, self.catalog, self.config.beam) {
            if self.exhausted() {
                break;
            }
            self.nodes += 1;
            let mut next = game.clone();
            let expired = pending && legal.action == Action::EndTurn;
            if self
                .apply_counted(&mut next, actor, &view, legal.action.clone(), Some(depth))
                .is_err()
            {
                continue;
            }
            let (mut value, _) = self.descend(
                &next,
                depth - 1,
                if pending && !expired {
                    investment
                } else {
                    tempo::Investment::None
                },
            );
            if expired && value.abs() < 10000. && next.outcome().is_none() {
                value -= 4.;
            }
            if (maximizing && value > best) || (!maximizing && value < best) {
                best = value;
                follow = Some(legal.action);
            }
        }
        if best.is_finite() {
            (best, follow)
        } else {
            (evaluate(&view, self.catalog, self.me), None)
        }
    }
}
impl Agent for SearchAgent {
    fn choose(
        &mut self,
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        budget: &SearchBudget<'_>,
    ) -> Option<u32> {
        self.search(view, catalog, budget, None)
    }
}
impl SearchAgent {
    fn search(
        &mut self,
        view: &PlayerObservation,
        catalog: &ContentCatalog,
        budget: &SearchBudget<'_>,
        outlook: Option<strategy::Outlook>,
    ) -> Option<u32> {
        let interactive = outlook.is_some();
        self.alternatives.clear();
        self.winning_line = false;
        self.report = SearchReport::default();
        self.report.diagnostics.observed = true;
        if budget.cancelled.load(Ordering::Relaxed) {
            self.report.cancelled = true;
            self.report.fallback_reason = Some(SearchFallbackReason::Cancelled);
            return None;
        }
        let fallback = HeuristicAgent.choose(
            view,
            catalog,
            &SearchBudget {
                max_candidates: 20_000,
                cancelled: budget.cancelled,
            },
        );
        self.report.used_fallback = true;
        // Private deck selections are already known to this viewer; do not
        // reconstruct them as a guessed hidden-deck state for lookahead.
        if !view.tracking_candidates.is_empty() {
            self.report.fallback_reason = Some(SearchFallbackReason::TrackingChoice);
            return fallback;
        }
        if view.phase != Phase::Playing || view.active_player != view.viewer {
            self.report.fallback_reason = Some(SearchFallbackReason::NonSearchPhase);
            return fallback;
        }
        if budget.max_candidates == 0 {
            self.report.fallback_reason = Some(SearchFallbackReason::ZeroBudget);
            return fallback;
        }
        let roots = if interactive && view.legal_actions.len() > self.config.beam {
            let mut broad = ranked(view, catalog, self.config.beam * 2);
            let end = broad
                .last()
                .is_some_and(|a| a.action == Action::EndTurn)
                .then(|| broad.pop())
                .flatten();
            let mut shortlist = diverse(view, catalog, broad);
            shortlist.truncate(self.config.beam);
            shortlist.extend(end);
            shortlist
        } else {
            ranked(view, catalog, self.config.beam)
        };
        if roots.is_empty() {
            self.report.fallback_reason = Some(SearchFallbackReason::NoRankedActions);
            return fallback;
        }
        let mut totals = vec![0.; roots.len()];
        let mut wins = vec![0usize; roots.len()];
        let mut deferred = vec![0usize; roots.len()];
        let mut completed = 0;
        let mut search = Search {
            catalog,
            config: self.config,
            budget,
            nodes: 0,
            me: view.viewer,
            diagnostics: &mut self.report.diagnostics,
            sample: 0,
        };
        // Divide the total budget fairly across root actions and samples. Partial samples are discarded.
        for sample in 0..self.config.samples {
            if search.exhausted() {
                self.report.fallback_reason = Some(SearchFallbackReason::BudgetExhausted);
                break;
            }
            search.sample = sample;
            search.diagnostics.hypothesis_attempts += 1;
            let Some(hidden) = hypothesis(view, catalog, sample) else {
                search.diagnostics.rejected(
                    DiagnosticStage::HypothesisUnavailable,
                    sample,
                    view,
                    None,
                    None,
                    None,
                );
                self.report.fallback_reason = Some(SearchFallbackReason::HypothesisUnavailable);
                break;
            };
            #[cfg(test)]
            priest_tests::matrix_candidate_started(sample, view, &hidden);
            let game = match search.reconstruct(view, hidden) {
                Ok(game) => game,
                Err(error) => {
                    #[cfg(test)]
                    priest_tests::matrix_candidate_rejected(&format!("{error:?}"));
                    self.report.fallback_reason = Some(SearchFallbackReason::ReconstructionFailed(
                        format!("{error:?}"),
                    ));
                    break;
                }
            };
            let mut values = Vec::new();
            for legal in &roots {
                if search.exhausted() {
                    self.report.fallback_reason = Some(SearchFallbackReason::BudgetExhausted);
                    break;
                }
                search.nodes += 1;
                let mut next = game.clone();
                if let Err(error) =
                    search.apply_counted(&mut next, view.viewer, view, legal.action.clone(), None)
                {
                    self.report.fallback_reason = Some(SearchFallbackReason::RootActionRejected(
                        format!("{error:?}"),
                    ));
                    break;
                }
                // Reserve at least one node for each remaining root, so a single branch cannot starve all roots.
                let remaining_roots = roots.len() - values.len() - 1;
                let available =
                    (budget.max_candidates - search.nodes).saturating_sub(remaining_roots);
                let quota = available
                    / (remaining_roots + 1)
                    / self.config.samples.saturating_sub(sample).max(1);
                let local_budget = SearchBudget {
                    max_candidates: quota,
                    cancelled: budget.cancelled,
                };
                let mut local = Search {
                    catalog,
                    config: self.config,
                    budget: &local_budget,
                    nodes: 0,
                    me: view.viewer,
                    diagnostics: &mut *search.diagnostics,
                    sample,
                };
                let direct = match legal.action {
                    Action::Attack {
                        defender: Target::Hero(h),
                        ..
                    }
                    | Action::PlayCard {
                        target: Some(Target::Hero(h)),
                        ..
                    }
                    | Action::UseHeroPower {
                        target: Some(Target::Hero(h)),
                    } => h != view.viewer,
                    Action::PlayCard { card, .. } => view
                        .hand
                        .iter()
                        .find(|s| s.handle == card)
                        .and_then(|s| catalog.card(&s.card_id))
                        .is_some_and(|d| {
                            d.effects
                                .iter()
                                .any(|e| matches!(e, EffectOp::TemporaryMana { .. }))
                        }),
                    _ => false,
                };
                let finish = if interactive && direct && quota >= 48 {
                    local.finish(&next, 7, 12)
                } else {
                    None
                };
                values.push(match finish {
                    Some(left) => 1e6 + f64::from(left),
                    None => {
                        let investment = if interactive {
                            tempo::Investment::for_play(view, catalog, &legal.action)
                        } else {
                            tempo::Investment::None
                        };
                        // Paying for setup consumes a ply. Compare it to lines
                        // with the same number of productive moves, keeping the
                        // original per-root quota by narrowing the follow-ups.
                        let setup = investment.active();
                        if setup {
                            local.config.beam = if self.config.depth == 3 { 3 } else { 2 };
                        }
                        let (score, follow) = local.descend(
                            &next,
                            self.config.depth - 1 + u8::from(setup),
                            investment,
                        );
                        if investment.defer(view, catalog, follow.as_ref()) {
                            deferred[values.len()] += 1;
                        }
                        score
                    }
                });
                search.nodes += local.nodes;
            }
            if values.len() != roots.len() {
                break;
            }
            for ((total, won), value) in totals.iter_mut().zip(&mut wins).zip(values) {
                if value >= 1e6 {
                    *won += 1;
                }
                *total += value;
            }
            completed += 1;
        }
        self.report.nodes = search.nodes;
        self.report.samples = completed;
        self.report.cancelled = budget.cancelled.load(Ordering::Relaxed);
        if self.report.cancelled {
            self.report.fallback_reason = Some(SearchFallbackReason::Cancelled);
            return None;
        }
        if completed == 0 {
            return fallback;
        }
        self.report.mark_search_success();
        if let Some(plan) = outlook {
            let danger = exposed(view, catalog, view.viewer);
            for (score, root) in totals.iter_mut().zip(&roots) {
                if score.abs() < 10000.0 {
                    let adjustment = if danger {
                        0.
                    } else {
                        plan.preference(view, catalog, &root.action)
                    };
                    *score +=
                        (adjustment - tempo::cost(view, catalog, &root.action)) * completed as f64;
                }
            }
        }
        // Exclude premature setup from both local and hybrid options.
        // Never veto a terminal line or decide from a partial sample.
        if interactive
            && completed == self.config.samples
            && totals
                .iter()
                .zip(&deferred)
                .any(|(score, skip)| *score > -10000. && skip * 2 <= completed)
        {
            for (total, skip) in totals.iter_mut().zip(deferred) {
                if total.abs() < 10000. {
                    // A fresh decision follows the Coin. Discount uncertain
                    // payoffs even if only one sample would waste it.
                    if skip * 2 > completed {
                        *total = f64::NEG_INFINITY;
                    } else {
                        *total -= 4. * skip as f64;
                    }
                }
            }
        }
        let index = totals
            .iter()
            .enumerate()
            .max_by(|(ia, a), (ib, b)| a.total_cmp(b).then_with(|| ib.cmp(ia)))?
            .0;
        self.winning_line = completed == self.config.samples && wins[index] == completed;
        if tactical_search(catalog)
            && completed == self.config.samples
            && totals[index].abs() < 10_000.
            && !matches!(roots[index].action, Action::EndTurn)
            && !exposed(view, catalog, view.viewer)
        {
            let mut close: Vec<_> = (0..roots.len())
                .filter(|&i| {
                    !matches!(
                        roots[i].action,
                        Action::EndTurn | Action::Concede | Action::TurnTimeout
                    ) && totals[index] - totals[i]
                        <= completed as f64 * if interactive { 2.5 } else { 1.25 }
                        && (!interactive
                            || i == index
                            || tempo::cost(view, catalog, &roots[i].action) < 3.)
                })
                .collect();
            close.sort_by(|&a, &b| totals[b].total_cmp(&totals[a]));
            if close.len() >= 2 {
                if interactive {
                    let candidates =
                        diverse(view, catalog, close.into_iter().map(|i| roots[i].clone()));
                    self.alternatives
                        .extend(candidates.into_iter().take(6).map(|a| a.action_id));
                } else {
                    self.alternatives
                        .extend(close.into_iter().take(4).map(|i| roots[i].action_id));
                }
            }
        }
        Some(roots[index].action_id)
    }
}

#[cfg(test)]
mod diagnostics_tests;
#[cfg(test)]
mod invaliddeck_repro_tests;
#[cfg(test)]
mod paladin_tests;
#[cfg(test)]
mod priest_tests;
#[cfg(test)]
mod shaman_tests;
#[cfg(test)]
mod warlock_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use game_engine::GameConfig;

    #[test]
    fn v41_freezing_cost_checkpoint_rebuilds_and_searches_without_fallback() {
        let catalog = Arc::new(game_content::classic_classes_v41().unwrap());
        let cancelled = std::sync::atomic::AtomicBool::new(false);
        for seed in 0..32 {
            let classes = [Class::Hunter; 2];
            let config = GameConfig {
                seed,
                classes,
                decks: classes
                    .map(|c| game_content::fixed_deck_for("classic-4944-classes-v41", c).unwrap()),
            };
            let mut game = Game::new(catalog.clone(), config).unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..300 {
                let active = game.active_player();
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
                                attacker: Target::Minion(_),
                                ..
                            }
                        )
                    })
                } else {
                    None
                };
                let minion = if view.players[active.index()].board.len() < 2 {
                    view.legal_actions.iter().find(|l|matches!(l.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&catalog.card(&c.card_id).unwrap().kind==CardKind::Minion)))
                } else {
                    None
                };
                let action = attack
                    .or(freeze)
                    .or(minion)
                    .map_or(Action::EndTurn, |l| l.action.clone());
                game.apply(
                    active,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action,
                    },
                )
                .unwrap();
                let view = game.observe(game.active_player());
                if view.hand.iter().any(|c| c.cost_increase > 0) {
                    for seed in 0..3 {
                        let hidden = hypothesis(&view, &catalog, seed).unwrap();
                        let rebuilt =
                            Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                        assert_eq!(rebuilt.observe(view.viewer), view);
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|l| Some(l.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    return;
                }
            }
        }
        panic!("legal game must reach returned cost checkpoint");
    }
    #[test]
    fn naxx_search_plays_a_two_drop_with_deathrattle() {
        check_naxx_drop(
            Arc::new(game_content::naxx_classes_v1().unwrap()),
            "FP1_002",
            2,
        );
    }

    #[test]
    fn naxx_search_plays_webspinner_on_turn_one() {
        check_naxx_drop(
            Arc::new(game_content::naxx_classes_v2().unwrap()),
            "FP1_011",
            1,
        );
    }

    fn check_naxx_drop(catalog: Arc<game_model::ContentCatalog>, expected: &str, mana: u8) {
        let classes = [Class::Hunter; 2];
        let decks = classes.map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        });
        let cancelled = std::sync::atomic::AtomicBool::new(false);
        for seed in 0..64 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    classes,
                    decks: decks.clone(),
                    seed,
                },
            )
            .unwrap();
            for seat in PlayerId::ALL {
                game.apply(
                    seat,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..2 * (mana - 1) {
                game.apply(
                    game.active_player(),
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::EndTurn,
                    },
                )
                .unwrap();
            }
            let seat = game.active_player();
            let view = game.observe(seat);
            let Some(spider) = view.hand.iter().find(|c| c.card_id.0 == expected) else {
                continue;
            };
            if view
                .hand
                .iter()
                .any(|c| c.handle != spider.handle && c.cost <= mana)
            {
                continue;
            }
            let mut agent = SearchAgent::default();
            let chosen = agent.choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 128,
                    cancelled: &cancelled,
                },
            );
            let action = view
                .legal_actions
                .iter()
                .find(|l| Some(l.action_id) == chosen)
                .unwrap()
                .action
                .clone();
            assert!(!agent.last_report().used_fallback);
            assert!(
                matches!(action,Action::PlayCard{card,..} if card==spider.handle),
                "{seed}: {action:?}"
            );
            game.apply(
                seat,
                ActionRequest {
                    expected_revision: game.revision(),
                    action,
                },
            )
            .unwrap();
            assert!(game.observe(seat).players[seat.index()]
                .board
                .iter()
                .any(|m| m.card_id.0 == expected));
            return;
        }
        panic!("no search scenario for {expected}")
    }

    #[test]
    fn v42_bow_durability_checkpoint_rebuilds_and_searches_without_fallback() {
        let catalog = Arc::new(game_content::classic_classes_v42().unwrap());
        let cancelled = std::sync::atomic::AtomicBool::new(false);
        for seed in 0..32 {
            let classes = [Class::Hunter; 2];
            let config = GameConfig {
                seed,
                classes,
                decks: classes
                    .map(|c| game_content::fixed_deck_for("classic-4944-classes-v42", c).unwrap()),
            };
            let mut game = Game::new(catalog.clone(), config).unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..300 {
                let active = game.active_player();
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
                                attacker: Target::Minion(_),
                                ..
                            }
                        )
                    })
                } else {
                    None
                };
                let minion = if view.players[active.index()].board.len() < 2 {
                    view.legal_actions.iter().find(|l|matches!(l.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&catalog.card(&c.card_id).unwrap().kind==CardKind::Minion)))
                } else {
                    None
                };
                let action = attack
                    .or(bow)
                    .or(freeze)
                    .or(minion)
                    .map_or(Action::EndTurn, |l| l.action.clone());
                game.apply(
                    active,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action,
                    },
                )
                .unwrap();
                let view = game.observe(game.active_player());
                if view.players.iter().any(|p| {
                    p.weapon
                        .as_ref()
                        .is_some_and(|w| w.card_id.0 == "EX1_536" && w.durability > 2)
                }) {
                    for seed in 0..3 {
                        let hidden = hypothesis(&view, &catalog, seed).unwrap();
                        let rebuilt =
                            Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                        assert_eq!(rebuilt.observe(view.viewer), view);
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|l| Some(l.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    return;
                }
            }
        }
        panic!("legal game must reach bow durability checkpoint");
    }
    #[test]
    fn v29_visible_claw_forms_consume_only_mother_inventory() {
        let catalog = game_content::classic_classes_v29().unwrap();
        let rules = game_engine::deck_rules(&catalog, Class::Druid).unwrap();
        assert!(rules.choices.iter().any(|c| c.card_id.0 == "EX1_165"));
        for form in ["EX1_165t1", "EX1_165t2"] {
            assert!(!rules.choices.iter().any(|c| c.card_id.0 == form));
            assert_eq!(
                constructed_board_identity(&form.into()),
                CardId::from("EX1_165")
            );
        }
        assert_eq!(
            constructed_board_identity(&"EX1_178".into()),
            CardId::from("EX1_178")
        );
    }

    fn end_turn(game: &mut Game) {
        let actor = game.active_player();
        game.apply(
            actor,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::EndTurn,
            },
        )
        .unwrap();
    }

    fn play(game: &mut Game, id: &str, position: Option<u8>) {
        let actor = game.active_player();
        let card = game
            .observe(actor)
            .hand
            .iter()
            .find(|c| c.card_id.0 == id)
            .expect("card in hand")
            .handle;
        game.apply(
            actor,
            ActionRequest {
                expected_revision: game.revision(),
                action: Action::PlayCard {
                    card,
                    target: None,
                    position,
                    choice: None,
                },
            },
        )
        .unwrap();
    }

    /// Sylvanas trades into the warrior's shredder, so the deathrattle hands the
    /// mage a body that was never one of its thirty deck cards.
    fn mage_steals_the_shredder(
        catalog: &Arc<ContentCatalog>,
        seed: u64,
    ) -> Option<PlayerObservation> {
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        });
        let mut game = Game::new(
            catalog.clone(),
            GameConfig {
                seed,
                classes,
                decks,
            },
        )
        .unwrap();
        for p in PlayerId::ALL {
            game.apply(
                p,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        let holds = |game: &Game, p: PlayerId, id: &str| {
            game.observe(p).hand.iter().any(|c| c.card_id.0 == id)
        };
        let affordable = |game: &Game, p: PlayerId, cost: u8| {
            let view = game.observe(p);
            view.players[p.index()].mana >= cost
        };
        // Draw order comes from the shuffle, so wait for each playable instead of
        // assuming it arrived with the opening hand.
        let mut ready = false;
        for _ in 0..30 {
            if game.active_player() == PlayerId::One
                && affordable(&game, PlayerId::One, 6)
                && holds(&game, PlayerId::One, "EX1_016")
            {
                ready = true;
                break;
            }
            end_turn(&mut game);
        }
        if !ready {
            return None;
        }
        play(&mut game, "EX1_016", Some(0));
        end_turn(&mut game);
        let mut ready = false;
        for _ in 0..30 {
            if game.active_player() == PlayerId::Two
                && affordable(&game, PlayerId::Two, 8)
                && holds(&game, PlayerId::Two, "GVG_114")
            {
                ready = true;
                break;
            }
            end_turn(&mut game);
        }
        if !ready {
            return None;
        }
        play(&mut game, "GVG_114", Some(0));
        end_turn(&mut game);
        let view = game.observe(PlayerId::One);
        if view.players[0].board.len() != 1 || view.players[1].board.len() != 1 {
            return None;
        }
        let transition = game
            .apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::Attack {
                        attacker: Target::Minion(view.players[0].board[0].handle),
                        defender: Target::Minion(view.players[1].board[0].handle),
                    },
                },
            )
            .ok()?;
        assert!(transition
            .events
            .iter()
            .any(|e| matches!(e, PlayerEvent::ControlChanged { .. })));
        let view = game.observe(PlayerId::One);
        assert_eq!(view.players[0].board.len(), 1, "the shredder changed sides");
        assert!(view.players[1].board.is_empty());
        Some(view)
    }

    #[test]
    fn legal_blademaster_self_damage_then_group_heal_rebuilds_for_both_players() {
        let catalog = Arc::new(game_content::tgt_blademaster().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = ["CS2_181", "CS2_181", "DS1_055", "DS1_055"]
                .into_iter()
                .map(Into::into)
                .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancelled = AtomicBool::new(false);
        let verify = |g: &Game| {
            let v = g.observe(g.active_player());
            for seed in 0..3 {
                let h = hypothesis(&v, &catalog, seed).unwrap();
                assert_eq!(
                    Game::from_hypothesis(catalog.clone(), &v, h)
                        .unwrap()
                        .observe(v.viewer),
                    v
                );
            }
            let mut search = SearchAgent::default();
            let c = search.choose(
                &v,
                &catalog,
                &SearchBudget {
                    max_candidates: 64,
                    cancelled: &cancelled,
                },
            );
            assert!(v.legal_actions.iter().any(|a| Some(a.action_id) == c));
            assert!(!search.last_report().used_fallback);
        };
        let mut checked = false;
        'seeds: for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut injured = false;
            for _ in 0..60 {
                if g.phase() != Phase::Playing {
                    break;
                }
                let actor = g.active_player();
                let v = g.observe(actor);
                let id = if injured { "DS1_055" } else { "CS2_181" };
                let play = if actor == PlayerId::One {
                    v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0==id))).map(|a|a.action.clone())
                } else {
                    None
                };
                if let Some(action) = play {
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action,
                        },
                    )
                    .unwrap();
                    let after = g.observe(actor);
                    let m = after.players[0]
                        .board
                        .iter()
                        .find(|m| m.card_id.0 == "CS2_181")
                        .unwrap();
                    assert_eq!(m.health, if injured { 5 } else { 3 });
                    assert_eq!(m.attack, 4);
                    verify(&g);
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action: Action::EndTurn,
                        },
                    )
                    .unwrap();
                    verify(&g);
                    if injured {
                        checked = true;
                        break 'seeds;
                    }
                    injured = true;
                } else {
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action: Action::EndTurn,
                        },
                    )
                    .unwrap();
                }
            }
        }
        assert!(
            checked,
            "legal self damage then healing checkpoint required"
        );
    }
    #[test]
    fn legal_auctioneer_spell_draw_rebuilds_and_searches_without_private_state() {
        let catalog = Arc::new(game_content::tgt_auctioneer().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = vec!["EX1_095".into(), "EX1_095".into()];
            if class == Class::Warrior {
                d.extend([CardId::from("EX1_607"), CardId::from("EX1_607")]);
            }
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancelled = AtomicBool::new(false);
        let mut checked = false;
        'seeds: for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..60 {
                if g.phase() != Phase::Playing {
                    break;
                }
                let actor = g.active_player();
                let v = g.observe(actor);
                let own = v.players[actor.index()]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_095")
                    .map(|m| m.handle);
                let spell=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:Some(Target::Minion(h)),..}if Some(h)==own&&v.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_607"))).map(|a|a.action.clone());
                if let Some(action) = spell {
                    let n = v.players[actor.index()].deck_count;
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action,
                        },
                    )
                    .unwrap();
                    assert_eq!(g.observe(actor).players[actor.index()].deck_count, n - 1);
                    for _ in 0..2 {
                        let view = g.observe(g.active_player());
                        for seed in 0..3 {
                            let h = hypothesis(&view, &catalog, seed).unwrap();
                            assert_eq!(
                                Game::from_hypothesis(catalog.clone(), &view, h)
                                    .unwrap()
                                    .observe(view.viewer),
                                view
                            );
                        }
                        let mut search = SearchAgent::default();
                        let choice = search.choose(
                            &view,
                            &catalog,
                            &SearchBudget {
                                max_candidates: 64,
                                cancelled: &cancelled,
                            },
                        );
                        assert!(view
                            .legal_actions
                            .iter()
                            .any(|a| Some(a.action_id) == choice));
                        assert!(!search.last_report().used_fallback);
                        g.apply(
                            view.viewer,
                            ActionRequest {
                                expected_revision: g.revision(),
                                action: Action::EndTurn,
                            },
                        )
                        .unwrap();
                    }
                    checked = true;
                    break 'seeds;
                }
                let action=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_095"))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        assert!(checked, "legal spell-trigger draw checkpoint required");
    }
    #[test]
    fn legal_acolyte_damage_and_draw_rebuild_for_both_viewers() {
        legal_self_damage_rebuild(Arc::new(game_content::tgt_acolyte().unwrap()), "EX1_007", 3);
    }
    #[test]
    fn legal_gurubashi_permanent_attack_rebuild_for_both_viewers() {
        legal_self_damage_rebuild(
            Arc::new(game_content::tgt_gurubashi().unwrap()),
            "EX1_399",
            7,
        );
    }
    #[test]
    fn legal_tauren_and_buffed_chicken_rebuild_and_search() {
        legal_self_damage_rebuild(
            Arc::new(game_content::tgt_enrage_bodies().unwrap()),
            "EX1_390",
            3,
        );
        legal_self_damage_rebuild(
            Arc::new(game_content::tgt_enrage_bodies().unwrap()),
            "EX1_009",
            1,
        );
    }
    #[test]
    fn legal_group_heal_keeps_permanent_attack_and_rebuilds_both_players() {
        legal_self_damage_rebuild(
            Arc::new(game_content::tgt_group_heal().unwrap()),
            "EX1_399",
            7,
        );
    }
    fn legal_self_damage_rebuild(catalog: Arc<ContentCatalog>, card_id: &str, _health: i32) {
        let group_heal = catalog.card(&"DS1_055".into()).is_some();
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let mut deck: Vec<CardId> = vec![card_id.into(), card_id.into()];
            if group_heal {
                deck.extend([CardId::from("DS1_055"), CardId::from("DS1_055")]);
            }
            if card_id == "EX1_009" {
                deck.extend([CardId::from("EX1_019"), CardId::from("EX1_019")]);
            }
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        let mut verified = false;
        'seeds: for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..40 {
                if g.phase() != Phase::Playing {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let damaged = view.players.iter().any(|p| {
                    p.board.iter().any(|m| {
                        m.card_id.0 == card_id && i64::from(m.health) < i64::from(m.max_health)
                    })
                });
                let healer=view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="DS1_055"))).map(|a|a.action.clone());
                if damaged && (!group_heal || (actor == PlayerId::One && healer.is_some())) {
                    if group_heal {
                        g.apply(
                            actor,
                            ActionRequest {
                                expected_revision: g.revision(),
                                action: healer.unwrap(),
                            },
                        )
                        .unwrap();
                        let after = g.observe(actor);
                        let m = after.players[0]
                            .board
                            .iter()
                            .find(|m| m.card_id.0 == card_id)
                            .unwrap();
                        assert_eq!(m.health, 7);
                        assert!(m.attack >= 5);
                    }
                    for viewer in PlayerId::ALL {
                        if viewer != actor {
                            continue;
                        }
                        let v = g.observe(viewer);
                        for seed in 0..3 {
                            let h = hypothesis(&v, &catalog, seed).unwrap();
                            assert_eq!(
                                Game::from_hypothesis(catalog.clone(), &v, h)
                                    .unwrap()
                                    .observe(viewer),
                                v
                            );
                        }
                        let mut search = SearchAgent::default();
                        let choice = search.choose(
                            &v,
                            &catalog,
                            &SearchBudget {
                                max_candidates: 64,
                                cancelled: &cancelled,
                            },
                        );
                        assert!(v.legal_actions.iter().any(|a| Some(a.action_id) == choice));
                        assert!(!search.last_report().used_fallback);
                    }
                    verified = true;
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action: Action::EndTurn,
                        },
                    )
                    .unwrap();
                    if g.active_player() != actor {
                        let v = g.observe(g.active_player());
                        for seed in 0..3 {
                            let h = hypothesis(&v, &catalog, seed).unwrap();
                            assert_eq!(
                                Game::from_hypothesis(catalog.clone(), &v, h)
                                    .unwrap()
                                    .observe(v.viewer),
                                v
                            );
                        }
                    }
                    break 'seeds;
                }
                let acolyte = view
                    .players
                    .iter()
                    .flat_map(|p| p.board.iter())
                    .find(|m| m.card_id.0 == card_id)
                    .map(|m| m.handle);
                let action=view.legal_actions.iter().find(|a|matches!(a.action,Action::UseHeroPower{target:Some(Target::Minion(h))} if Some(h)==acolyte && view.players.iter().flat_map(|p|p.board.iter()).any(|m|m.handle==h&&m.health>1)))
                  .or_else(||view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:Some(Target::Minion(h)),..} if Some(h)==acolyte && view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_019"))))
                  .or_else(||view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==card_id))))
                  .map(|a|a.action.clone()).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        assert!(
            verified,
            "a legal damaged self-trigger body checkpoint was required"
        );
    }
    #[test]
    fn a_stolen_body_keeps_hidden_sampling_working() {
        let catalog = Arc::new(game_content::tgt_control().unwrap());
        let view = [7u64, 11, 4944, 3, 21]
            .into_iter()
            .find_map(|seed| mage_steals_the_shredder(&catalog, seed))
            .expect("a seed where both playables reach the hand in time");
        for sample in 0..4 {
            let hidden = hypothesis(&view, &catalog, sample).expect("sampling survives the steal");
            assert_copy_limits(&view, &hidden, &catalog);
            let simulated = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
            assert_eq!(simulated.observe(PlayerId::One), view);
        }
    }

    #[test]
    fn empty_boards_do_not_reserve_phantom_generated_inventory() {
        let control = game_content::tgt_control().unwrap();
        let drawback = game_content::tgt_drawback().unwrap();
        let slack = |catalog: &ContentCatalog, class: Class| {
            let classes = [class, Class::Warrior];
            let decks = classes
                .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
            let game = Game::new(
                Arc::new(catalog.clone()),
                GameConfig {
                    seed: 1,
                    classes,
                    decks,
                },
            )
            .unwrap();
            let view = game.observe(PlayerId::One);
            generated_slack(
                catalog,
                &game_engine::deck_rules(catalog, class).unwrap(),
                &view,
                0,
            )
        };
        // Possible sources do not add cards to any hidden zone. The allowance
        // only explains bodies already visible on a board.
        assert_eq!(slack(&drawback, Class::Mage), 0);
        assert_eq!(slack(&control, Class::Mage), 0);
        assert_eq!(slack(&control, Class::Warrior), 0);
        let pair = game_content::tgt_pair().unwrap();
        assert_eq!(slack(&pair, Class::Mage), 0);
        assert_eq!(slack(&pair, Class::Warrior), 0);
    }
    #[test]
    fn generated_legendary_board_survives_turn_reset_and_lost_revival_source() {
        let catalog = Arc::new(game_content::tgt_resurrect().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let mut game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 2,
                classes,
                decks: classes.map(|class| {
                    game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
                }),
            },
        )
        .unwrap();
        for actor in PlayerId::ALL {
            game.apply(
                actor,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        let actor = game.active_player();
        let side = actor.index();
        let mut view = game.observe(actor);
        let def = catalog.card(&CardId::from("GVG_114")).unwrap();
        // A boundary observation with seven generated copies while the one
        // constructed copy remains in hand. Repeated Sneed/revival effects can
        // generate more than one body per original deck card. No live Kel or
        // current-turn death counter is needed for those bodies to persist.
        view.players[side].deck_count -= 1;
        view.players[side].hand_count += 1;
        view.hand.push(game_model::CardView {
            cost_reduction: 0,
            cost_increase: 0,
            handle: EntityHandle(900),
            card_id: def.id.clone(),
            name: def.name.clone(),
            cost: def.cost,
        });
        view.players[side].board = (0..7)
            .map(|i| game_model::MinionView {
                cost_reduction: 0,
                granted_windfury: false,
                copy_at_end: false,
                ancestral_spirits: 0,
                temporary_control: Vec::new(),
                cost_increase: 0,
                original_owner: None,
                nightmare_casters: Vec::new(),
                corruption_casters: Vec::new(),
                granted_divine_shield: false,
                wisdom_casters: Vec::new(),
                marked_attack_bonus: None,
                marked_attack_reduction: None,
                forest_deathrattles: 0,
                expires_this_turn: false,
                minimum_health_one: false,
                granted_charge: false,
                granted_taunt: false,
                control_changed_this_turn: false,
                handle: EntityHandle(1000 + i),
                card_id: def.id.clone(),
                name: def.name.clone(),
                attack: u32::from(def.attack),
                temporary_attack_bonus: 0,
                immune_this_turn: false,
                set_max_health: None,
                marked_health_bonus: None,
                marked_health_reduction: None,
                aura_attack_bonus: 0,
                aura_health_bonus: 0,
                health: i32::from(def.health),
                max_health: u32::from(def.health),
                play_order: i + 1,
                attacks_used: 0,
                can_attack: false,
                frozen: true,
                silenced: false,
                summoning_sick: false,
                summoned_this_turn: false,
                taunt: false,
                windfury: false,
                stealth: false,
                concealed_until: None,
                elusive: false,
                poisonous: false,
                spell_damage: 0,
                divine_shield: false,
            })
            .collect();
        assert_eq!(view.minions_died_this_turn, 0);
        for sample in 0..4 {
            let hidden = hypothesis(&view, &catalog, sample)
                .expect("persistent generated bodies must not exhaust constructed copies");
            assert!(
                !hidden.decks[side].iter().any(|id| id == &def.id),
                "the one constructed legendary is already in hand"
            );
            let simulated = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
            assert_eq!(simulated.observe(actor), view);
            let mut agent = SearchAgent::default();
            let cancelled = AtomicBool::new(false);
            let chosen = agent.choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 32,
                    cancelled: &cancelled,
                },
            );
            assert!(view
                .legal_actions
                .iter()
                .any(|action| Some(action.action_id) == chosen));
            assert!(!agent.last_report().used_fallback);
        }
        let mut duplicate = view.hand.last().unwrap().clone();
        duplicate.handle = EntityHandle(901);
        view.hand.push(duplicate);
        view.players[side].hand_count += 1;
        view.players[side].deck_count -= 1;
        assert!(
            hypothesis(&view, &catalog, 0).is_none(),
            "generated board allowance cannot legalize duplicate legendary hand cards"
        );
    }

    #[test]
    fn generated_weapon_keeps_sampling_finite_without_any_generated_body_allowance() {
        let original = game_content::classic_equip().unwrap();
        let mut definitions = original.cards().clone();
        // Explicit subset fixture: no random summons, steals or revival can
        // accidentally mask a generated weapon as an extra board allowance.
        for def in definitions.values_mut() {
            def.deathrattle.clear();
            def.end_of_turn.clear();
        }
        let catalog = Arc::new(
            ContentCatalog::checked_parts(
                original.manifest().clone(),
                definitions,
                "test-no-body-generation".into(),
            )
            .unwrap(),
        );
        let classes = [Class::Warrior; 2];
        let decks = classes.map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        });
        let mut observed = None;
        for seed in 0..64 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..8 {
                let view = game.observe(game.active_player());
                if view.viewer == PlayerId::One
                    && view.players[0].mana >= 4
                    && view.hand.iter().any(|c| c.card_id.0 == "EX1_398")
                {
                    play(&mut game, "EX1_398", Some(0));
                    observed = Some(game.observe(PlayerId::One));
                    break;
                }
                end_turn(&mut game);
            }
            if observed.is_some() {
                break;
            }
        }
        let view = observed.expect("a seed equips before hand burns or fatigue");
        assert_eq!(
            view.players[0].weapon.as_ref().unwrap().card_id.0,
            "EX1_398t"
        );
        let rules = game_engine::deck_rules(&catalog, Class::Warrior).unwrap();
        assert_eq!(generated_slack(&catalog, &rules, &view, 0), 0);
        for sample in 0..4 {
            let hidden = hypothesis(&view, &catalog, sample)
                .expect("non-constructible weapon uses no deck slot");
            assert!(!hidden
                .decks
                .iter()
                .flatten()
                .chain(hidden.opponent_hand.iter())
                .any(|id| id.0 == "EX1_398t"));
            let simulated = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
            assert_eq!(simulated.observe(PlayerId::One), view);
        }
    }

    #[test]
    fn mirror_tokens_rebuild_for_both_players_without_entering_hidden_inventory() {
        let catalog = Arc::new(game_content::classic_class_spells().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        });
        let mut checkpoint = None;
        for seed in 0..32 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..12 {
                let view = game.observe(game.active_player());
                let ready = view.viewer == PlayerId::One
                    && view.legal_actions.iter().any(|a| match a.action {
                        Action::PlayCard { card, .. } => view
                            .hand
                            .iter()
                            .any(|c| c.handle == card && c.card_id.0 == "CS2_027"),
                        _ => false,
                    });
                if ready {
                    play(&mut game, "CS2_027", None);
                    checkpoint = Some(game);
                    break;
                }
                end_turn(&mut game);
            }
            if checkpoint.is_some() {
                break;
            }
        }
        let mut game = checkpoint.expect("bounded public-action mirror checkpoint");
        for viewer in PlayerId::ALL {
            if game.active_player() != viewer {
                end_turn(&mut game);
            }
            let view = game.observe(viewer);
            assert_eq!(view.players[0].board.len(), 2);
            for sample in 0..4 {
                let hidden = hypothesis(&view, &catalog, sample)
                    .expect("token should not consume inventory");
                assert!(!hidden
                    .decks
                    .iter()
                    .flatten()
                    .chain(hidden.opponent_hand.iter())
                    .any(|id| id.0 == "CS2_mirror"));
                let rebuilt = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                assert_eq!(rebuilt.observe(viewer), view);
            }
        }
    }

    #[test]
    fn spell_trigger_value_and_hidden_rebuild_use_public_buffed_body() {
        let catalog = Arc::new(game_content::classic_spell_trigger().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let mut checkpoint = None;
        for seed in 0..32 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..24 {
                let view = game.observe(game.active_player());
                if view.viewer == PlayerId::One {
                    if view.players[0]
                        .board
                        .iter()
                        .any(|m| m.card_id.0 == "NEW1_012" && m.attack > 1)
                    {
                        checkpoint = Some(game);
                        break;
                    }
                    let has_wyrm = view.players[0]
                        .board
                        .iter()
                        .any(|m| m.card_id.0 == "NEW1_012");
                    let action = view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard {
                            card, target: None, ..
                        } => view
                            .hand
                            .iter()
                            .find(|c| c.handle == card)
                            .and_then(|c| catalog.card(&c.card_id))
                            .filter(|d| {
                                if has_wyrm {
                                    d.kind == CardKind::Spell
                                } else {
                                    d.id.0 == "NEW1_012"
                                }
                            })
                            .map(|_| a.action.clone()),
                        _ => None,
                    });
                    if let Some(action) = action {
                        game.apply(
                            PlayerId::One,
                            ActionRequest {
                                expected_revision: game.revision(),
                                action,
                            },
                        )
                        .unwrap();
                        continue;
                    }
                }
                end_turn(&mut game);
            }
            if checkpoint.is_some() {
                break;
            }
        }
        let game = checkpoint.expect("bounded accepted-action Wyrm spell checkpoint");
        let mut view = game.observe(PlayerId::One);
        let spell = catalog.card(&"CS2_027".into()).unwrap();
        let source = catalog.card(&"NEW1_012".into()).unwrap();
        assert_eq!(crate::spell_cast_value(&view, &catalog, spell), 1.5);
        assert_eq!(crate::spell_cast_value(&view, &catalog, source), 0.);
        for sample in 0..3 {
            let hidden = hypothesis(&view, &catalog, sample).unwrap();
            let rebuilt = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
            assert_eq!(rebuilt.observe(PlayerId::One), view);
        }
        view.players[0]
            .board
            .iter_mut()
            .find(|m| m.card_id.0 == "NEW1_012")
            .unwrap()
            .silenced = true;
        assert_eq!(crate::spell_cast_value(&view, &catalog, spell), 0.);
    }

    #[test]
    fn discounted_hand_and_free_actions_survive_public_hypothesis_search() {
        let catalog = Arc::new(game_content::classic_cost_aura().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let mut checkpoint = None;
        for seed in 0..64 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..24 {
                let view = game.observe(game.active_player());
                if view.viewer == PlayerId::One {
                    if view.players[0]
                        .board
                        .iter()
                        .any(|m| m.card_id.0 == "EX1_608")
                        && view
                            .hand
                            .iter()
                            .any(|c| c.card_id.0 == "CS2_027" && c.cost == 0)
                    {
                        checkpoint = Some(game);
                        break;
                    }
                    let action = view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard { card, .. }
                            if view
                                .hand
                                .iter()
                                .any(|c| c.handle == card && c.card_id.0 == "EX1_608") =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    });
                    if let Some(action) = action {
                        game.apply(
                            PlayerId::One,
                            ActionRequest {
                                expected_revision: game.revision(),
                                action,
                            },
                        )
                        .unwrap();
                        continue;
                    }
                }
                end_turn(&mut game);
            }
            if checkpoint.is_some() {
                break;
            }
        }
        let mut game = checkpoint.expect("bounded discounted hand checkpoint");
        for viewer in PlayerId::ALL {
            if game.active_player() != viewer {
                end_turn(&mut game);
            }
            let view = game.observe(viewer);
            for sample in 0..3 {
                let hidden = hypothesis(&view, &catalog, sample).unwrap();
                let rebuilt = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                assert_eq!(rebuilt.observe(viewer), view);
            }
            let mut agent = SearchAgent::default();
            let cancelled = AtomicBool::new(false);
            let action = agent.choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 32,
                    cancelled: &cancelled,
                },
            );
            assert!(view
                .legal_actions
                .iter()
                .any(|a| Some(a.action_id) == action));
            assert!(!agent.last_report().used_fallback);
        }
    }

    #[test]
    fn water_elemental_public_freeze_survives_hypothesis_and_search() {
        let catalog = Arc::new(game_content::classic_water_elemental().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let mut checkpoint = None;
        for seed in 0..64 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..24 {
                let view = game.observe(game.active_player());
                if view.viewer == PlayerId::One {
                    if view.players[1].frozen {
                        checkpoint = Some(game);
                        break;
                    }
                    if let Some(action) = view.legal_actions.iter().find(|a| {
                        matches!(
                            a.action,
                            Action::Attack {
                                defender: Target::Hero(PlayerId::Two),
                                ..
                            }
                        )
                    }) {
                        let action = action.action.clone();
                        game.apply(
                            PlayerId::One,
                            ActionRequest {
                                expected_revision: game.revision(),
                                action,
                            },
                        )
                        .unwrap();
                        continue;
                    }
                    let action = view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard { card, .. }
                            if view
                                .hand
                                .iter()
                                .any(|c| c.handle == card && c.card_id.0 == "CS2_033") =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    });
                    if let Some(action) = action {
                        game.apply(
                            PlayerId::One,
                            ActionRequest {
                                expected_revision: game.revision(),
                                action,
                            },
                        )
                        .unwrap();
                        continue;
                    }
                }
                end_turn(&mut game);
            }
            if checkpoint.is_some() {
                break;
            }
        }
        let mut game = checkpoint.expect("bounded water elemental checkpoint");
        for viewer in PlayerId::ALL {
            if game.active_player() != viewer {
                end_turn(&mut game);
            }
            let view = game.observe(viewer);
            for sample in 0..3 {
                let hidden = hypothesis(&view, &catalog, sample).unwrap();
                let rebuilt = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                assert_eq!(rebuilt.observe(viewer), view);
            }
            let mut agent = SearchAgent::default();
            let cancelled = AtomicBool::new(false);
            let action = agent.choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 32,
                    cancelled: &cancelled,
                },
            );
            assert!(view
                .legal_actions
                .iter()
                .any(|a| Some(a.action_id) == action));
            assert!(!agent.last_report().used_fallback);
        }
    }

    #[test]
    fn weapon_deathrattle_battlecry_placements_survive_pre_beam_pruning() {
        let catalog = game_content::tgt_equip().unwrap();
        let classes = [Class::Warrior; 2];
        let game = Game::new(
            Arc::new(catalog.clone()),
            GameConfig {
                seed: 7,
                classes,
                decks: classes.map(|class| {
                    game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
                }),
            },
        )
        .unwrap();
        let mut view = game.observe(PlayerId::One);
        let def = catalog.card(&"EX1_398".into()).unwrap();
        view.hand = vec![CardView {
            cost_reduction: 0,
            cost_increase: 0,
            handle: EntityHandle(900),
            card_id: def.id.clone(),
            name: def.name.clone(),
            cost: def.cost,
        }];
        view.legal_actions = (0..2)
            .map(|position| LegalAction {
                action_id: u32::from(position),
                action: Action::PlayCard {
                    card: EntityHandle(900),
                    target: None,
                    position: Some(position),
                    choice: None,
                },
            })
            .collect();
        view.players[0].weapon = Some(game_model::WeaponView {
            upgrades: 0,
            attack_deficit: 0,
            card_id: "FP1_021".into(),
            attack: 4,
            durability: 2,
            play_order: 1,
        });
        assert_eq!(ranked(&view, &catalog, 10).len(), 2);
        view.players[0].weapon = None;
        assert_eq!(ranked(&view, &catalog, 10).len(), 1);
    }

    #[test]
    fn rarity_metadata_fix_preserves_observation_only_search_decisions() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.39-class-minion.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let old = Arc::new(game_content::tgt_class_minion().unwrap());
        let corrected = Arc::new(game_content::tgt_class_minion_v2().unwrap());
        let mut old_game = replay.replay(old.clone()).unwrap();
        let corrected_envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.40-rarity-fix.json"
        ))
        .unwrap();
        assert_eq!(
            corrected_envelope["checksum"],
            "sha256:06814814765d98868fad626a348091a98ff73ea2b26f4395071418b793ceaa89"
        );
        let corrected_replay: game_engine::FullReplay =
            serde_json::from_value(corrected_envelope["payload"]["replay"].clone()).unwrap();
        assert_eq!(replay.config, corrected_replay.config);
        assert_eq!(
            replay
                .steps
                .iter()
                .map(|s| (&s.actor, &s.request))
                .collect::<Vec<_>>(),
            corrected_replay
                .steps
                .iter()
                .map(|s| (&s.actor, &s.request))
                .collect::<Vec<_>>()
        );
        let mut new_game = corrected_replay.replay(corrected.clone()).unwrap();
        let cancelled = AtomicBool::new(false);
        for actor in PlayerId::ALL {
            let before = [
                old_game.full_information_digest(),
                new_game.full_information_digest(),
            ];
            let mut old_agent = SearchAgent::default();
            let mut new_agent = SearchAgent::default();
            let budget = SearchBudget {
                max_candidates: 128,
                cancelled: &cancelled,
            };
            let old_choice = old_agent
                .choose(&old_game.observe(actor), &old, &budget)
                .unwrap();
            let new_choice = new_agent
                .choose(&new_game.observe(actor), &corrected, &budget)
                .unwrap();
            assert_eq!(old_choice, new_choice);
            assert!(
                !old_agent.last_report().used_fallback && !new_agent.last_report().used_fallback
            );
            assert_eq!(
                [
                    old_game.full_information_digest(),
                    new_game.full_information_digest()
                ],
                before
            );
            if actor == PlayerId::One {
                for game in [&mut old_game, &mut new_game] {
                    game.apply(
                        actor,
                        ActionRequest {
                            expected_revision: game.revision(),
                            action: Action::EndTurn,
                        },
                    )
                    .unwrap();
                }
            }
        }
    }

    #[test]
    fn actual_desktop_cross_class_control_remains_searchable_for_both_players() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.39-class-minion.json"
        ))
        .unwrap();
        assert_eq!(
            envelope["checksum"],
            "sha256:09752cf47e780b50bf2374636c9fa0065f0d5364eb1fe5258101f87f01c9bfe6"
        );
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_class_minion().unwrap());
        let mut actual = replay.replay(catalog.clone()).unwrap();
        let cancelled = AtomicBool::new(false);
        for expected_actor in PlayerId::ALL {
            assert_eq!(actual.active_player(), expected_actor);
            let view = actual.observe(expected_actor);
            assert_eq!(view.players[0].board[0].card_id.0, "NEW1_011");
            assert_eq!(view.players[0].class, Class::Mage);
            let before = actual.full_information_digest();
            for sample in 0..4 {
                let hidden = hypothesis(&view, &catalog, sample).unwrap();
                let simulation = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                assert_eq!(simulation.observe(expected_actor), view);
            }
            let mut agent = SearchAgent::default();
            let chosen = agent
                .choose(
                    &view,
                    &catalog,
                    &SearchBudget {
                        max_candidates: 128,
                        cancelled: &cancelled,
                    },
                )
                .unwrap();
            assert!(view
                .legal_actions
                .iter()
                .any(|action| action.action_id == chosen));
            assert!(!agent.last_report().used_fallback);
            assert_eq!(actual.full_information_digest(), before);
            if expected_actor == PlayerId::One {
                actual
                    .apply(
                        expected_actor,
                        ActionRequest {
                            expected_revision: view.revision,
                            action: Action::EndTurn,
                        },
                    )
                    .unwrap();
            }
        }
    }

    #[test]
    fn actual_desktop_cleave_is_searchable_before_and_after_random_damage() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.47-cleave.json"
        ))
        .unwrap();
        assert_eq!(
            envelope["checksum"],
            "sha256:8bf3ada4e8b430be8b8b906735a71235d801c91768804ba4ee1915f3e91fa1a1"
        );
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_cleave().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config.clone()).unwrap();
        let cancelled = AtomicBool::new(false);
        let mut witnessed = 0;
        for step in replay.steps.iter().map(Some).chain(std::iter::once(None)) {
            if game.phase() == Phase::Playing {
                let view = game.observe(game.active_player());
                if view.hand.iter().any(|c| c.card_id.0 == "CS2_114")
                    && view.players[view.viewer.other().index()].board.len() >= 2
                {
                    let cleave=view.legal_actions.iter().find(|a| matches!(a.action,Action::PlayCard {card,..} if view.hand.iter().any(|c| c.handle==card && c.card_id.0=="CS2_114"))).unwrap();
                    assert!(
                        score(&view, &catalog, &cleave.action)
                            > score(&view, &catalog, &Action::EndTurn)
                    );
                    witnessed += 1;
                }
                for sample in 0..3 {
                    let hidden = hypothesis(&view, &catalog, sample).unwrap();
                    let simulated = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                    assert_eq!(simulated.observe(view.viewer), view);
                }
                let mut search = SearchAgent::default();
                let choice = search.choose(
                    &view,
                    &catalog,
                    &SearchBudget {
                        max_candidates: 32,
                        cancelled: &cancelled,
                    },
                );
                assert!(view
                    .legal_actions
                    .iter()
                    .any(|a| Some(a.action_id) == choice));
                assert!(!search.last_report().used_fallback);
            }
            if let Some(step) = step {
                game.apply(step.actor, step.request.clone()).unwrap();
                assert_eq!(game.full_information_digest(), step.digest);
            }
        }
        assert!(witnessed > 0);
        assert_eq!(
            game.full_information_digest(),
            replay.replay(catalog).unwrap().full_information_digest()
        );
    }

    #[test]
    fn actual_desktop_battle_rage_uses_public_damage_for_draw_search() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.48-battle-rage.json"
        ))
        .unwrap();
        assert_eq!(
            envelope["checksum"],
            "sha256:0bdb9e3bb7a6adeefc6ba23754fb132eb4309d9c6f8a5aa2642bd061be27ca89"
        );
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_battle_rage().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config.clone()).unwrap();
        let cancelled = AtomicBool::new(false);
        let mut witnessed = 0;
        for step in replay.steps.iter().map(Some).chain(std::iter::once(None)) {
            if game.phase() == Phase::Playing {
                let view = game.observe(game.active_player());
                if view.hand.iter().any(|c| c.card_id.0 == "EX1_392")
                    && (usize::from(view.players[view.viewer.index()].health < 30)
                        + view.players[view.viewer.index()]
                            .board
                            .iter()
                            .filter(|m| m.health < i32::try_from(m.max_health).unwrap_or(i32::MAX))
                            .count())
                        >= 2
                {
                    let rage=view.legal_actions.iter().find(|a| matches!(a.action,Action::PlayCard {card,..} if view.hand.iter().any(|c| c.handle==card && c.card_id.0=="EX1_392"))).unwrap();
                    assert!(
                        score(&view, &catalog, &rage.action)
                            > score(&view, &catalog, &Action::EndTurn)
                    );
                    witnessed += 1;
                }
                for sample in 0..3 {
                    let hidden = hypothesis(&view, &catalog, sample).unwrap();
                    let simulated = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                    assert_eq!(simulated.observe(view.viewer), view);
                }
                let mut search = SearchAgent::default();
                let choice = search.choose(
                    &view,
                    &catalog,
                    &SearchBudget {
                        max_candidates: 32,
                        cancelled: &cancelled,
                    },
                );
                assert!(view
                    .legal_actions
                    .iter()
                    .any(|a| Some(a.action_id) == choice));
                assert!(!search.last_report().used_fallback);
            }
            if let Some(step) = step {
                game.apply(step.actor, step.request.clone()).unwrap();
                assert_eq!(game.full_information_digest(), step.digest);
            }
        }
        assert!(witnessed > 0);
        assert_eq!(
            game.full_information_digest(),
            replay.replay(catalog).unwrap().full_information_digest()
        );
    }

    #[test]
    fn damage_trigger_public_gains_survive_finite_sampling_search_and_placement_pruning() {
        let catalog = Arc::new(game_content::classic_damage_triggers().unwrap());
        let classes = [Class::Warrior; 2];
        let decks = classes.map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        });
        let mut checkpoint = None;
        for seed in 0..64 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..80 {
                if game.outcome().is_some() {
                    break;
                }
                let actor = game.active_player();
                let view = game.observe(actor);
                if view
                    .players
                    .iter()
                    .flat_map(|p| &p.board)
                    .any(|m| m.card_id.0 == "EX1_604" && m.attack > 2)
                {
                    checkpoint = Some(game);
                    break;
                }
                let action = ["EX1_402", "EX1_604", "EX1_400"]
                    .into_iter()
                    .find_map(|id| {
                        if id == "EX1_400"
                            && !view
                                .players
                                .iter()
                                .flat_map(|p| &p.board)
                                .any(|m| m.card_id.0 == "EX1_604")
                        {
                            return None;
                        }
                        view.legal_actions.iter().find_map(|a| match a.action {
                            Action::PlayCard { card, .. }
                                if view
                                    .hand
                                    .iter()
                                    .any(|c| c.handle == card && c.card_id.0 == id) =>
                            {
                                Some(a.action.clone())
                            }
                            _ => None,
                        })
                    });
                if let Some(action) = action {
                    game.apply(
                        actor,
                        ActionRequest {
                            expected_revision: game.revision(),
                            action,
                        },
                    )
                    .unwrap();
                } else {
                    end_turn(&mut game);
                }
            }
            if checkpoint.is_some() {
                break;
            }
        }
        let mut game = checkpoint.expect("bounded trigger-gain checkpoint");
        for viewer in PlayerId::ALL {
            if game.active_player() != viewer {
                end_turn(&mut game);
            }
            let view = game.observe(viewer);
            for sample in 0..3 {
                let hidden = hypothesis(&view, &catalog, sample).unwrap();
                let rebuilt = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                assert_eq!(rebuilt.observe(viewer), view);
            }
            let cancelled = AtomicBool::new(false);
            let mut agent = SearchAgent::default();
            let choice = agent.choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 32,
                    cancelled: &cancelled,
                },
            );
            assert!(view
                .legal_actions
                .iter()
                .any(|a| Some(a.action_id) == choice));
            assert!(!agent.last_report().used_fallback);
        }
        // New triggers depend on play_order and positive hits, never slots.
        // They do not remove or summon bodies, so ordinary position pruning
        // retains its existing scope; weapon replacement exceptions stay intact.
        let mut view = game.observe(game.active_player());
        view.hand.push(CardView {
            cost_reduction: 0,
            cost_increase: 0,
            handle: EntityHandle(9999),
            card_id: "EX1_604".into(),
            name: "Frothing".into(),
            cost: 3,
        });
        view.legal_actions = (0..3)
            .map(|position| LegalAction {
                action_id: u32::from(position),
                action: Action::PlayCard {
                    card: EntityHandle(9999),
                    target: None,
                    position: Some(position),
                    choice: None,
                },
            })
            .collect();
        assert_eq!(ranked(&view, &catalog, 10).len(), 1);
    }

    #[test]
    fn actual_desktop_damage_trigger_history_rebuilds_and_searches_each_checkpoint() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        assert_eq!(
            envelope["checksum"],
            "sha256:a6fb8cd66e023452f699bb648dbc940a26eaae38a4e55d4de641affb8c417e3c"
        );
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_damage_triggers().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config.clone()).unwrap();
        let cancelled = AtomicBool::new(false);
        let mut witnessed = false;
        for step in replay.steps.iter().map(Some).chain(std::iter::once(None)) {
            if game.phase() == Phase::Playing {
                let view = game.observe(game.active_player());
                witnessed |= view.players[0].armor == 2
                    && view.players[0]
                        .board
                        .iter()
                        .any(|m| m.card_id.0 == "EX1_604" && m.attack == 4);
                for sample in 0..3 {
                    let hidden = hypothesis(&view, &catalog, sample).unwrap();
                    let simulated = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                    assert_eq!(simulated.observe(view.viewer), view);
                }
                let mut search = SearchAgent::default();
                let choice = search.choose(
                    &view,
                    &catalog,
                    &SearchBudget {
                        max_candidates: 32,
                        cancelled: &cancelled,
                    },
                );
                assert!(view
                    .legal_actions
                    .iter()
                    .any(|a| Some(a.action_id) == choice));
                assert!(!search.last_report().used_fallback);
            }
            if let Some(step) = step {
                game.apply(step.actor, step.request.clone()).unwrap();
                assert_eq!(game.full_information_digest(), step.digest);
            }
        }
        assert!(witnessed);
        assert_eq!(
            game.full_information_digest(),
            replay.replay(catalog).unwrap().full_information_digest()
        );
    }

    #[test]
    fn conditional_damage_decisions_rebuild_public_resources_and_search_before_and_after_casts() {
        let catalog = Arc::new(game_content::tgt_conditional_damage().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let cancelled = AtomicBool::new(false);
        let mut witnessed = [false; 2];
        for seed in 0..32 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut armor_prepared = false;
            for _ in 0..100 {
                if game.outcome().is_some() {
                    break;
                }
                let actor = game.active_player();
                let view = game.observe(actor);
                let conditional = if actor == PlayerId::One {
                    view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard { card, target, .. } => {
                            view.hand.iter().find(|c| c.handle == card).and_then(|c| {
                                if c.card_id.0 == "EX1_410" {
                                    Some((0, a.action.clone()))
                                } else if c.card_id.0 == "EX1_408"
                                    && target == Some(Target::Hero(PlayerId::Two))
                                {
                                    Some((1, a.action.clone()))
                                } else {
                                    None
                                }
                            })
                        }
                        _ => None,
                    })
                } else {
                    None
                };
                let armor =
                    if actor == PlayerId::One && !armor_prepared && view.players[0].mana >= 3 {
                        view.legal_actions
                            .iter()
                            .find(|a| matches!(a.action, Action::UseHeroPower { .. }))
                            .map(|a| a.action.clone())
                    } else {
                        None
                    };
                if let Some(action) = armor {
                    armor_prepared = true;
                    game.apply(
                        actor,
                        ActionRequest {
                            expected_revision: game.revision(),
                            action,
                        },
                    )
                    .unwrap();
                    continue;
                }
                if let Some((index, action)) = conditional {
                    for snapshot in 0..2 {
                        let view = game.observe(actor);
                        for sample in 0..3 {
                            let hidden = hypothesis(&view, &catalog, sample).unwrap();
                            let rebuilt =
                                Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                            assert_eq!(rebuilt.observe(actor), view);
                        }
                        let mut search = SearchAgent::default();
                        let choice = search.choose(
                            &view,
                            &catalog,
                            &SearchBudget {
                                max_candidates: 32,
                                cancelled: &cancelled,
                            },
                        );
                        assert!(view
                            .legal_actions
                            .iter()
                            .any(|a| Some(a.action_id) == choice));
                        assert!(!search.last_report().used_fallback);
                        if snapshot == 0 {
                            game.apply(
                                actor,
                                ActionRequest {
                                    expected_revision: game.revision(),
                                    action: action.clone(),
                                },
                            )
                            .unwrap();
                        }
                    }
                    witnessed[index] = true;
                    if witnessed.iter().all(|w| *w) {
                        return;
                    }
                    continue;
                }
                // Populate legal minion targets without using hidden cards.
                let body = if view.players[actor.index()].board.len() < 2 {
                    view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard {
                            card,
                            position: Some(_),
                            ..
                        } if view.hand.iter().any(|c| {
                            c.handle == card
                                && catalog
                                    .card(&c.card_id)
                                    .is_some_and(|d| d.kind == CardKind::Minion && d.cost <= 3)
                        }) =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    })
                } else {
                    None
                };
                let action = body.unwrap_or(Action::EndTurn);
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("Missing conditional spell checkpoints: {witnessed:?}");
    }

    #[test]
    fn slam_survival_draw_keeps_finite_hypotheses_and_search_legal_on_both_sides_of_resolution() {
        let catalog = Arc::new(game_content::tgt_slam().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let cancelled = AtomicBool::new(false);
        for seed in 0..32 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..100 {
                if game.outcome().is_some() {
                    break;
                }
                let actor = game.active_player();
                let view = game.observe(actor);
                let action = if actor == PlayerId::One && view.players[0].deck_count > 1 {
                    view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard {
                            card,
                            target: Some(Target::Minion(handle)),
                            ..
                        } if view
                            .hand
                            .iter()
                            .any(|c| c.handle == card && c.card_id.0 == "EX1_391")
                            && view.players.iter().flat_map(|p| &p.board).any(|m| {
                                m.handle == handle
                                    && (m.divine_shield
                                        || m.health > 2 + i32::from(view.players[0].spell_damage))
                            }) =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    })
                } else {
                    None
                };
                if let Some(action) = action {
                    for stage in 0..2 {
                        let view = game.observe(actor);
                        for sample in 0..3 {
                            let hidden = hypothesis(&view, &catalog, sample).unwrap();
                            let rebuilt =
                                Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                            assert_eq!(rebuilt.observe(actor), view);
                        }
                        let mut search = SearchAgent::default();
                        let choice = search.choose(
                            &view,
                            &catalog,
                            &SearchBudget {
                                max_candidates: 32,
                                cancelled: &cancelled,
                            },
                        );
                        assert!(view
                            .legal_actions
                            .iter()
                            .any(|a| Some(a.action_id) == choice));
                        assert!(!search.last_report().used_fallback);
                        if stage == 0 {
                            game.apply(
                                actor,
                                ActionRequest {
                                    expected_revision: game.revision(),
                                    action: action.clone(),
                                },
                            )
                            .unwrap();
                        }
                    }
                    return;
                }
                let body = if view.players[actor.index()].board.len() < 4 {
                    view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard {
                            card,
                            position: Some(_),
                            ..
                        } if view.hand.iter().any(|c| {
                            c.handle == card
                                && catalog.card(&c.card_id).is_some_and(|d| {
                                    d.kind == CardKind::Minion
                                        && d.cost <= 4
                                        && d.effects.is_empty()
                                })
                        }) =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    })
                } else {
                    None
                };
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: body.unwrap_or(Action::EndTurn),
                    },
                )
                .unwrap();
            }
        }
        panic!("No bounded Slam survival checkpoint");
    }

    #[test]
    fn attack_damage_battlecry_keeps_positions_for_an_unsilenced_target_deathrattle() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.49-damage-triggers.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_rage_buff().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            game.apply(step.actor, step.request).unwrap();
        }
        let mut view = game.observe(PlayerId::One);
        let target = view.players[0].board[0].handle;
        view.players[0].board[0].card_id = "EX1_110".into();
        view.players[0].board[0].health = 1;
        view.hand.push(CardView {
            cost_reduction: 0,
            cost_increase: 0,
            handle: EntityHandle(9999),
            card_id: "EX1_603".into(),
            name: "Taskmaster".into(),
            cost: 2,
        });
        view.legal_actions = (0..3)
            .map(|position| LegalAction {
                action_id: u32::from(position),
                action: Action::PlayCard {
                    card: EntityHandle(9999),
                    target: Some(Target::Minion(target)),
                    position: Some(position),
                    choice: None,
                },
            })
            .collect();
        assert_eq!(ranked(&view, &catalog, 10).len(), 3);
        view.players[0].board[0].silenced = true;
        assert_eq!(ranked(&view, &catalog, 10).len(), 1);
    }

    #[test]
    fn post_silence_enchantment_from_legal_spells_and_battlecries_rebuilds_and_searches() {
        let catalog = Arc::new(game_content::tgt_rage_buff().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &[
                    "EX1_604", "EX1_604", "EX1_607", "EX1_607", "EX1_603", "EX1_603",
                ]
            } else {
                &["CS2_203", "CS2_203", "EX1_048", "EX1_048"]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for option in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == option.card_id).count()
                        < usize::from(option.max_copies)
                {
                    deck.push(option.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        let mut witnessed = [false; 2];
        for seed in 0..64 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..100 {
                if game.outcome().is_some() {
                    break;
                }
                let actor = game.active_player();
                let view = game.observe(actor);
                let berserker = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_604" && m.health > 1);
                let buff = if actor == PlayerId::One {
                    berserker.filter(|m| m.silenced).and_then(|body| {
                        view.legal_actions.iter().find_map(|a| match a.action {
                            Action::PlayCard {
                                card,
                                target: Some(Target::Minion(handle)),
                                ..
                            } if handle == body.handle => {
                                view.hand.iter().find(|c| c.handle == card).and_then(|c| {
                                    match c.card_id.0.as_str() {
                                        "EX1_607" => Some((0, a.action.clone())),
                                        "EX1_603" => Some((1, a.action.clone())),
                                        _ => None,
                                    }
                                })
                            }
                            _ => None,
                        })
                    })
                } else {
                    None
                };
                if let Some((index, action)) = buff {
                    game.apply(
                        actor,
                        ActionRequest {
                            expected_revision: game.revision(),
                            action,
                        },
                    )
                    .unwrap();
                    let view = game.observe(actor);
                    assert!(view.players[0]
                        .board
                        .iter()
                        .any(|m| m.card_id.0 == "EX1_604" && m.silenced && m.attack >= 4));
                    for sample in 0..3 {
                        let hidden = hypothesis(&view, &catalog, sample).unwrap();
                        let rebuilt =
                            Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                        assert_eq!(rebuilt.observe(actor), view);
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 32,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    witnessed[index] = true;
                    if witnessed.iter().all(|v| *v) {
                        return;
                    }
                    continue;
                }
                let action = if actor == PlayerId::One && berserker.is_none() {
                    view.legal_actions.iter().find_map(|a| match a.action {
                        Action::PlayCard { card, .. }
                            if view
                                .hand
                                .iter()
                                .any(|c| c.handle == card && c.card_id.0 == "EX1_604") =>
                        {
                            Some(a.action.clone())
                        }
                        _ => None,
                    })
                } else if actor == PlayerId::Two {
                    berserker.filter(|m| !m.silenced).and_then(|body| {
                        view.legal_actions.iter().find_map(|a| match a.action {
                            Action::PlayCard {
                                card,
                                target: Some(Target::Minion(handle)),
                                ..
                            } if handle == body.handle
                                && view.hand.iter().any(|c| {
                                    c.handle == card
                                        && ["CS2_203", "EX1_048"].contains(&c.card_id.0.as_str())
                                }) =>
                            {
                                Some(a.action.clone())
                            }
                            _ => None,
                        })
                    })
                } else {
                    None
                };
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: action.unwrap_or(Action::EndTurn),
                    },
                )
                .unwrap();
            }
        }
        panic!("Missing post-silence buff checkpoint: {witnessed:?}");
    }

    #[test]
    fn enrage_and_full_healing_from_legal_actions_rebuild_without_double_attack() {
        let catalog = Arc::new(game_content::tgt_enrage().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let mut deck: Vec<CardId> = if class == Class::Warrior {
                [
                    "EX1_414", "EX1_393", "EX1_393", "EX1_607", "EX1_607", "EX1_011", "EX1_011",
                ]
                .iter()
                .map(|id| (*id).into())
                .collect()
            } else {
                vec![]
            };
            for option in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == option.card_id).count()
                        < usize::from(option.max_copies)
                {
                    deck.push(option.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..64 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut wounded = false;
            for _ in 0..100 {
                if game.outcome().is_some() {
                    break;
                }
                let actor = game.active_player();
                let view = game.observe(actor);
                let grom = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_414");
                let mut stage = None;
                let action = if actor == PlayerId::One {
                    view.legal_actions.iter().find_map(|a| {
                        let Action::PlayCard { card, target, .. } = &a.action else {
                            return None;
                        };
                        let id = &view.hand.iter().find(|c| c.handle == *card)?.card_id.0;
                        if id == "EX1_414" && grom.is_none() {
                            return Some(a.action.clone());
                        }
                        if let Some(body) = grom {
                            if *target == Some(Target::Minion(body.handle))
                                && ((!wounded && id == "EX1_607" && body.health == 9)
                                    || (wounded && id == "EX1_011" && body.health == 8))
                            {
                                stage = Some(wounded);
                                return Some(a.action.clone());
                            }
                        }
                        if grom.is_none() && id == "EX1_393" {
                            return Some(a.action.clone());
                        }
                        None
                    })
                } else {
                    None
                }
                .unwrap_or(Action::EndTurn);
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action,
                    },
                )
                .unwrap();
                if let Some(healed) = stage {
                    let view = game.observe(actor);
                    let body = view.players[0]
                        .board
                        .iter()
                        .find(|m| m.card_id.0 == "EX1_414")
                        .unwrap();
                    assert_eq!(
                        (body.attack, body.health),
                        if healed { (6, 9) } else { (12, 8) }
                    );
                    for seed in 0..3 {
                        let hidden = hypothesis(&view, &catalog, seed).unwrap();
                        let rebuilt =
                            Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                        assert_eq!(rebuilt.observe(actor), view);
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 32,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    if healed {
                        return;
                    }
                    wounded = true;
                }
            }
        }
        panic!("no legal wounded and full-heal Grommash checkpoints");
    }

    #[test]
    fn ice_lance_freeze_and_damage_checkpoints_use_only_public_state_in_search() {
        let catalog = Arc::new(game_content::tgt_ice_lance().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            let mut deck: Vec<CardId> = if class == Class::Mage {
                vec!["CS2_031".into(), "CS2_031".into()]
            } else {
                vec![]
            };
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..70 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let cast = if actor == PlayerId::One
                    && (view.players[1].frozen
                        || (view
                            .hand
                            .iter()
                            .filter(|c| c.card_id.0 == "CS2_031")
                            .count()
                            == 2
                            && view.players[0].mana >= 2))
                {
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:Some(Target::Hero(PlayerId::Two)),..} if view.hand.iter().any(|c|c.handle==card && c.card_id.0=="CS2_031"))).map(|a|a.action.clone())
                } else {
                    None
                };
                let damage = cast.is_some() && view.players[1].frozen;
                let action = cast.clone().unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
                if cast.is_some() {
                    let view = g.observe(actor);
                    assert!(view.players[1].frozen);
                    for seed in 0..3 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 32,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    if damage {
                        assert_eq!(view.players[1].health, 26);
                        return;
                    }
                }
            }
        }
        panic!("no same-turn legal double Ice Lance");
    }

    #[test]
    fn actual_enrage_ice_lance_and_milestone_replays_rebuild_and_search_each_checkpoint() {
        let catalog = Arc::new(game_content::tgt_ice_lance().unwrap());
        let cancelled = AtomicBool::new(false);
        for bytes in [
            include_str!(
                "../../game-storage/tests/fixtures/desktop-0.50-warrior-resource-combo.json"
            ),
            include_str!("../../game-storage/tests/fixtures/desktop-dev-enrage.json"),
            include_str!("../../game-storage/tests/fixtures/desktop-dev-ice-lance.json"),
        ] {
            let e: serde_json::Value = serde_json::from_str(bytes).unwrap();
            let replay: game_engine::FullReplay =
                serde_json::from_value(e["payload"]["replay"].clone()).unwrap();
            let mut g = Game::new(catalog.clone(), replay.config.clone()).unwrap();
            for step in &replay.steps {
                g.apply(step.actor, step.request.clone()).unwrap();
                assert_eq!(g.full_information_digest(), step.digest);
                if g.phase() != Phase::Playing {
                    continue;
                }
                let view = g.observe(g.active_player());
                for seed in 0..3 {
                    let h = hypothesis(&view, &catalog, seed).unwrap();
                    assert_eq!(
                        Game::from_hypothesis(catalog.clone(), &view, h)
                            .unwrap()
                            .observe(view.viewer),
                        view
                    );
                }
                let mut search = SearchAgent::default();
                let choice = search.choose(
                    &view,
                    &catalog,
                    &SearchBudget {
                        max_candidates: 32,
                        cancelled: &cancelled,
                    },
                );
                assert!(view
                    .legal_actions
                    .iter()
                    .any(|a| Some(a.action_id) == choice));
                assert!(!search.last_report().used_fallback);
            }
            assert_eq!(
                g.full_information_digest(),
                replay
                    .replay(catalog.clone())
                    .unwrap()
                    .full_information_digest()
            );
        }
    }

    #[test]
    fn legal_missiles_with_spell_power_keep_finite_sampling_and_search_before_and_after() {
        let catalog = Arc::new(game_content::tgt_arcane_missiles().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Mage {
                &["EX1_277", "EX1_277", "CS2_142", "CS2_142"]
            } else {
                &[
                    "FP1_002", "FP1_002", "EX1_008", "EX1_008", "EX1_402", "EX1_402", "EX1_604",
                    "EX1_604",
                ]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let missile = if actor == PlayerId::One
                    && view.players[0].spell_damage > 0
                    && view.players[1].board.len() >= 2
                {
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:None,..} if view.hand.iter().any(|c|c.handle==card && c.card_id.0=="EX1_277"))).map(|a|a.action.clone())
                } else {
                    None
                };
                if let Some(action) = missile {
                    for after in [false, true] {
                        if after {
                            g.apply(
                                actor,
                                ActionRequest {
                                    expected_revision: g.revision(),
                                    action: action.clone(),
                                },
                            )
                            .unwrap();
                        }
                        let view = g.observe(actor);
                        for seed in 0..3 {
                            let h = hypothesis(&view, &catalog, seed).unwrap();
                            assert_eq!(
                                Game::from_hypothesis(catalog.clone(), &view, h)
                                    .unwrap()
                                    .observe(actor),
                                view
                            );
                        }
                        let mut search = SearchAgent::default();
                        let choice = search.choose(
                            &view,
                            &catalog,
                            &SearchBudget {
                                max_candidates: 32,
                                cancelled: &cancelled,
                            },
                        );
                        assert!(view
                            .legal_actions
                            .iter()
                            .any(|a| Some(a.action_id) == choice));
                        assert!(!search.last_report().used_fallback);
                    }
                    return;
                }
                let action=view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card && if actor==PlayerId::One {c.card_id.0=="CS2_142" && view.players[0].spell_damage==0}else{["FP1_002","EX1_008","EX1_402","EX1_604"].contains(&c.card_id.0.as_str())}))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal spell-power missiles checkpoint");
    }

    #[test]
    fn adjacent_taunt_alone_keeps_position_variants_without_cone_of_cold() {
        let e: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.54-giants.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(e["payload"]["replay"].clone()).unwrap();
        let source = Arc::new(game_content::tgt_adjacent_taunt().unwrap());
        let mut g = Game::new(source.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut view = g.observe(PlayerId::One);
        view.hand[0].card_id = "CS2_231".into();
        let card = view.hand[0].handle;
        view.legal_actions = (0..3)
            .map(|position| LegalAction {
                action_id: u32::from(position),
                action: Action::PlayCard {
                    card,
                    target: None,
                    position: Some(position),
                    choice: None,
                },
            })
            .collect();
        // Synthetic catalog variants isolate position pruning, not a game setup.
        for keep_grant in [true, false] {
            let mut cards = source.cards().clone();
            cards.retain(|_, c| {
                !c.effects.iter().any(|e| {
                    matches!(e, EffectOp::DamageAndFreezeAdjacent { .. })
                        || (!keep_grant && matches!(e, EffectOp::GrantAdjacentTaunt { .. }))
                })
            });
            let mut manifest = source.manifest().clone();
            manifest.card_ids = cards.keys().cloned().collect();
            let catalog =
                ContentCatalog::checked_parts(manifest, cards, "ranking-only".into()).unwrap();
            assert_eq!(
                ranked(&view, &catalog, 10).len(),
                if keep_grant { 3 } else { 1 }
            );
        }
    }
    #[test]
    fn granted_taunt_is_rejected_in_old_rules_or_without_a_grant_source() {
        let e: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.54-giants.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(e["payload"]["replay"].clone()).unwrap();
        let old = game_content::tgt_giants().unwrap();
        let mut manifest = old.manifest().clone();
        manifest.ruleset_id = "tgt-slice-rules-v58".into();
        let no_source =
            ContentCatalog::checked_parts(manifest, old.cards().clone(), "no-grant-source".into())
                .unwrap();
        for catalog in [old, no_source] {
            let catalog = Arc::new(catalog);
            let mut g = Game::new(catalog.clone(), replay.config.clone()).unwrap();
            for step in &replay.steps {
                g.apply(step.actor, step.request.clone()).unwrap();
            }
            let mut view = g.observe(PlayerId::One);
            view.players[0].board[0].granted_taunt = true;
            view.players[0].board[0].taunt = true;
            let h = hypothesis(&view, &catalog, 1).unwrap();
            assert!(Game::from_hypothesis(catalog, &view, h).is_err());
        }
    }
    #[test]
    fn legal_adjacent_taunt_and_argus_then_silence_regrant_rebuild_and_search_both_views() {
        let catalog = Arc::new(game_content::tgt_adjacent_taunt().unwrap());
        let classes = [Class::Mage; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = [
                "EX1_058", "EX1_058", "EX1_093", "EX1_093", "CS2_203", "CS2_203", "CS2_231",
                "CS2_231",
            ]
            .into_iter()
            .map(Into::into)
            .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..512 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage > 0 {
                    assert_eq!(
                        view.players[0]
                            .board
                            .iter()
                            .filter(|m| m.granted_taunt)
                            .count(),
                        [0, 2, 3, 2, 3][stage]
                    );
                    if stage == 4 {
                        assert!(
                            view.players[0].board[0].silenced
                                && view.players[0].board[0].granted_taunt
                        );
                        let mut bad = view.clone();
                        bad.players[0].board[0].granted_taunt = false;
                        let h = hypothesis(&bad, &catalog, 1).unwrap();
                        assert!(Game::from_hypothesis(catalog.clone(), &bad, h).is_err());
                    }
                    for sample in 0..2 {
                        let h = hypothesis(&view, &catalog, sample).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut agent = SearchAgent::default();
                    let choice = agent.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!agent.last_report().used_fallback);
                    if stage == 4 {
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    }
                }
                let desired = if actor == PlayerId::One {
                    if stage == 0 && view.players[0].board.len() < 2 {
                        Some(("CS2_231", view.players[0].board.len() as u8, None, false))
                    } else if stage == 0
                        && view.players[0].mana == 10
                        && view
                            .hand
                            .iter()
                            .filter(|c| c.card_id.0 == "EX1_058")
                            .count()
                            == 2
                        && ["EX1_093", "CS2_203"]
                            .iter()
                            .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
                    {
                        Some(("EX1_058", 1, None, true))
                    } else if stage == 1 {
                        Some(("EX1_093", 2, None, true))
                    } else if stage == 2 {
                        Some((
                            "CS2_203",
                            4,
                            Some(Target::Minion(view.players[0].board[0].handle)),
                            true,
                        ))
                    } else if stage == 3 {
                        Some(("EX1_058", 1, None, true))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let action=desired.and_then(|(id,p,t,advance)|view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target,position:Some(position), ..}if position==p&&target==t&&view.hand.iter().any(|c|c.handle==card&&c.card_id.0==id))).map(|a|{if advance{stage+=1;}a.action.clone()})).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no bounded legal adjacent taunt/silence/regrant sequence");
    }
    #[test]
    fn adjacency_catalog_preserves_plain_minion_positions_before_beam_pruning() {
        let e: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-dev-enrage.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(e["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_cone_of_cold().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut view = g.observe(PlayerId::One);
        // Public action variants isolate ranking, not an authoritative game setup.
        view.hand[0].card_id = "CS2_231".into();
        view.hand[0].cost = 0;
        let card = view.hand[0].handle;
        view.legal_actions = (0..3)
            .map(|position| LegalAction {
                action_id: u32::from(position),
                action: Action::PlayCard {
                    card,
                    target: None,
                    position: Some(position),
                    choice: None,
                },
            })
            .collect();
        assert_eq!(ranked(&view, &catalog, 10).len(), 3);
        assert_eq!(ranked(&view, &catalog, 2).len(), 2);
        assert_eq!(
            ranked(&view, &game_content::tgt_arcane_missiles().unwrap(), 10).len(),
            1
        );
    }
    #[test]
    fn legal_cone_with_spell_power_rebuilds_neighbors_and_deathrattle_body_for_search() {
        let catalog = Arc::new(game_content::tgt_cone_of_cold().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Mage {
                &["EX1_275", "EX1_275", "CS2_142", "CS2_142"]
            } else {
                &[
                    "EX1_556", "EX1_556", "EX1_010", "EX1_010", "NEW1_023", "NEW1_023", "CS2_200",
                    "CS2_200",
                ]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let cone = if actor == PlayerId::One
                    && view.players[0].spell_damage > 0
                    && view.players[1].board.len() >= 3
                {
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:Some(Target::Minion(handle)),..} if view.hand.iter().any(|c|c.handle==card && c.card_id.0=="EX1_275") && view.players[1].board.iter().any(|m|m.handle==handle && m.card_id.0=="EX1_556"))).map(|a|a.action.clone())
                } else {
                    None
                };
                if let Some(action) = cone {
                    for after in [false, true] {
                        if after {
                            g.apply(
                                actor,
                                ActionRequest {
                                    expected_revision: g.revision(),
                                    action: action.clone(),
                                },
                            )
                            .unwrap();
                        }
                        let view = g.observe(actor);
                        for seed in 0..3 {
                            let h = hypothesis(&view, &catalog, seed).unwrap();
                            assert_eq!(
                                Game::from_hypothesis(catalog.clone(), &view, h)
                                    .unwrap()
                                    .observe(actor),
                                view
                            );
                        }
                        let mut search = SearchAgent::default();
                        let choice = search.choose(
                            &view,
                            &catalog,
                            &SearchBudget {
                                max_candidates: 64,
                                cancelled: &cancelled,
                            },
                        );
                        assert!(view
                            .legal_actions
                            .iter()
                            .any(|a| Some(a.action_id) == choice));
                        assert!(!search.last_report().used_fallback);
                    }
                    return;
                }
                let action=view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card && if actor==PlayerId::One{c.card_id.0=="CS2_142" && view.players[0].spell_damage==0}else{["EX1_556","EX1_010","NEW1_023","CS2_200"].contains(&c.card_id.0.as_str())}))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal Cone checkpoint");
    }

    #[test]
    fn legal_gorehowl_attacks_rebuild_reduced_and_zero_weapon_for_both_viewers() {
        let catalog = Arc::new(game_content::tgt_gorehowl().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &["EX1_411", "EX1_411"]
            } else {
                &[
                    "CS2_027", "CS2_027", "EX1_405", "EX1_405", "FP1_007", "FP1_007",
                ]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut equipped = false;
            let mut saw_other = false;
            for _ in 0..140 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if equipped
                    && view.players[0]
                        .weapon
                        .as_ref()
                        .is_some_and(|w| w.attack < 7)
                {
                    for seed in 0..3 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    if actor == PlayerId::Two {
                        saw_other = true;
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    if actor == PlayerId::One
                        && view.players[0].weapon.as_ref().unwrap().attack == 0
                    {
                        assert!(saw_other);
                        assert!(!view.legal_actions.iter().any(|a| matches!(
                            a.action,
                            Action::Attack {
                                attacker: Target::Hero(_),
                                ..
                            }
                        )));
                        return;
                    }
                }
                let action=if actor==PlayerId::One{view.legal_actions.iter().find(|a|matches!(a.action,Action::Attack{attacker:Target::Hero(_),defender:Target::Minion(_)})).map(|a|a.action.clone()).or_else(||if equipped{None}else{view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_411"))).map(|a|{equipped=true;a.action.clone()})})}else{view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&["CS2_027","EX1_405","FP1_007"].contains(&c.card_id.0.as_str())))).map(|a|a.action.clone())}.unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal zero-attack Gorehowl checkpoint");
    }

    #[test]
    fn profiles_without_transform_or_windfury_still_reject_two_spent_attacks() {
        let catalog = Arc::new(game_content::classic_slice().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let mut g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 3,
                classes,
                decks: classes.map(|class| game_content::fixed_deck(class).unwrap()),
            },
        )
        .unwrap();
        for actor in PlayerId::ALL {
            g.apply(
                actor,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        for _ in 0..80 {
            let actor = g.active_player();
            let view = g.observe(actor);
            if !view.players[actor.index()].board.is_empty() {
                let hidden = hypothesis(&view, &catalog, 1).unwrap();
                assert_eq!(
                    Game::from_hypothesis(catalog.clone(), &view, hidden)
                        .unwrap()
                        .observe(actor),
                    view
                );
                let hidden = hypothesis(&view, &catalog, 1).unwrap();
                let mut bad = view.clone();
                bad.players[actor.index()].board[0].attacks_used = 2;
                assert!(Game::from_hypothesis(catalog, &bad, hidden).is_err());
                return;
            }
            let action=view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().find(|c|c.handle==card).and_then(|c|catalog.card(&c.card_id)).is_some_and(|c|c.kind==game_model::CardKind::Minion))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn);
            g.apply(
                actor,
                ActionRequest {
                    expected_revision: g.revision(),
                    action,
                },
            )
            .unwrap();
        }
        panic!("no ordinary minion checkpoint");
    }

    #[test]
    fn legal_windfury_twice_then_full_heal_and_transform_preserves_public_attack_history() {
        let cancelled = AtomicBool::new(false);
        for (catalog, id, conditional) in [
            (
                Arc::new(game_content::tgt_raging_worgen().unwrap()),
                "EX1_412",
                true,
            ),
            (
                Arc::new(game_content::tgt_black_knight().unwrap()),
                "EX1_021",
                false,
            ),
        ] {
            let classes = [Class::Warrior, Class::Mage];
            let decks = classes.map(|class| {
                let wanted: Vec<&str> = if class == Class::Warrior {
                    vec![
                        id, id, "CS2_103", "CS2_103", "EX1_607", "EX1_607", "CS2_117", "CS2_117",
                    ]
                } else {
                    vec!["CS2_022", "CS2_022"]
                };
                let mut deck: Vec<CardId> = wanted.into_iter().map(Into::into).collect();
                for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                    while deck.len() < 30
                        && deck.iter().filter(|id| **id == c.card_id).count()
                            < usize::from(c.max_copies)
                    {
                        deck.push(c.card_id.clone());
                    }
                }
                deck
            });
            let mut completed = false;
            'seeds: for seed in 0..256 {
                let mut g = Game::new(
                    catalog.clone(),
                    GameConfig {
                        seed,
                        classes,
                        decks: decks.clone(),
                    },
                )
                .unwrap();
                for actor in PlayerId::ALL {
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action: Action::Mulligan { cards: vec![] },
                        },
                    )
                    .unwrap();
                }
                let mut stage = 0;
                let mut two_ready = false;
                for _ in 0..100 {
                    if g.outcome().is_some() {
                        break;
                    }
                    let actor = g.active_player();
                    let view = g.observe(actor);
                    let body = view.players[0]
                        .board
                        .iter()
                        .find(|m| m.card_id.0 == id || m.card_id.0 == "CS2_tk1");
                    if actor == PlayerId::Two {
                        two_ready = view.hand.iter().any(|c| c.card_id.0 == "CS2_022")
                            && view.players[1].mana >= 4;
                    }
                    if stage >= 1 {
                        for sample in 0..3 {
                            let hidden = hypothesis(&view, &catalog, sample).unwrap();
                            let rebuilt = Game::from_hypothesis(catalog.clone(), &view, hidden)
                                .unwrap_or_else(|e| {
                                    panic!(
                                        "{id} stage{stage} public attack history rejected: {e:?}"
                                    )
                                });
                            assert_eq!(rebuilt.observe(actor), view);
                        }
                        let mut search = SearchAgent::default();
                        let choice = search.choose(
                            &view,
                            &catalog,
                            &SearchBudget {
                                max_candidates: 64,
                                cancelled: &cancelled,
                            },
                        );
                        assert!(view
                            .legal_actions
                            .iter()
                            .any(|a| Some(a.action_id) == choice));
                        assert!(!search.last_report().used_fallback);
                    }
                    if conditional && stage == 3 {
                        let m = body.unwrap();
                        assert_eq!(m.attacks_used, 1);
                        assert!(!m.windfury);
                        assert!(!m.can_attack);
                        let gain = super::super::enrage_change(
                            &view,
                            &catalog,
                            Target::Minion(m.handle),
                            1,
                            0,
                        );
                        let mut fresh = view.clone();
                        fresh.players[0]
                            .board
                            .iter_mut()
                            .find(|b| b.handle == m.handle)
                            .unwrap()
                            .attacks_used = 0;
                        assert!(
                            gain > super::super::enrage_change(
                                &fresh,
                                &catalog,
                                Target::Minion(m.handle),
                                1,
                                0
                            )
                        );
                        let opponent = g.observe(PlayerId::Two);
                        let enemy = opponent.players[0]
                            .board
                            .iter()
                            .find(|m| m.card_id.0 == id)
                            .unwrap();
                        assert!(
                            super::super::enrage_change(
                                &opponent,
                                &catalog,
                                Target::Minion(enemy.handle),
                                1,
                                0
                            ) < 0.
                        );
                    }
                    if conditional && stage == 4 {
                        let m = body.unwrap();
                        assert!(m.windfury);
                        assert!(m.can_attack);
                        assert!(
                            super::super::enrage_change(
                                &view,
                                &catalog,
                                Target::Minion(m.handle),
                                0,
                                3
                            ) < -1.5
                        );
                    }
                    if stage == 6 {
                        let mut bad = view.clone();
                        bad.players[0]
                            .board
                            .iter_mut()
                            .find(|m| m.card_id.0 == id)
                            .unwrap()
                            .windfury = conditional;
                        let hidden = hypothesis(&view, &catalog, 91).unwrap();
                        assert!(
                            Game::from_hypothesis(catalog.clone(), &bad, hidden).is_err(),
                            "forged windfury must be rejected"
                        );
                    }
                    if stage == 6 {
                        let m = body.unwrap();
                        assert_eq!(m.attacks_used, 2);
                        assert_eq!(m.windfury, !conditional);
                        assert_eq!(m.health, i32::try_from(m.max_health).unwrap());
                        assert!(!m.can_attack);
                    }
                    if stage == 8 {
                        let mut bad = view.clone();
                        bad.players[0]
                            .board
                            .iter_mut()
                            .find(|m| m.card_id.0 == "CS2_tk1")
                            .unwrap()
                            .attacks_used = 3;
                        let hidden = hypothesis(&view, &catalog, 92).unwrap();
                        assert!(
                            Game::from_hypothesis(catalog.clone(), &bad, hidden).is_err(),
                            "transformation does not allow a third historical attack"
                        );
                    }
                    if stage == 8 {
                        let m = body.unwrap();
                        assert_eq!(m.card_id.0, "CS2_tk1");
                        assert_eq!(m.attacks_used, 2);
                        assert!(!m.windfury);
                        assert!(!m.can_attack);
                        completed = true;
                        break 'seeds;
                    }
                    let action=if actor==PlayerId::One {
                        if stage==0 && !(two_ready&&view.players[0].mana==10&&[id,"CS2_103","EX1_607","CS2_117"].iter().all(|id|view.hand.iter().any(|c|c.card_id.0==*id))){None}
                        else if stage==2||stage==4 {
                            view.legal_actions.iter().find(|a|matches!(a.action,Action::Attack{attacker:Target::Minion(h),defender:Target::Hero(PlayerId::Two)}if h==body.unwrap().handle)).map(|a|{stage+=1;a.action.clone()})
                        }else if stage==6{stage=7;Some(Action::EndTurn)}
                        else if stage<6 {
                            let wanted=match stage{0=>id,1=>"CS2_103",3=>"EX1_607",_=>"CS2_117"};let target=if stage==0{None}else{body.map(|m|Target::Minion(m.handle))};view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:t,..}if t==target&&view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|{stage+=1;a.action.clone()})
                        }else{None}
                    }else if stage==7 {
                        let target=body.map(|m|Target::Minion(m.handle));view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:t,..}if t==target&&view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS2_022"))).map(|a|{stage=8;a.action.clone()})
                    }else{None}.unwrap_or(Action::EndTurn);
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action,
                        },
                    )
                    .unwrap();
                }
            }
            assert!(
                completed,
                "no legal full-heal then transform history for {id}"
            );
        }
    }

    #[test]
    fn legal_hunter_and_knight_deathrattle_targets_keep_placements_and_public_search() {
        let catalog = Arc::new(game_content::tgt_black_knight().unwrap());
        let classes = [Class::Warrior; 2];
        let decks = [0, 1].map(|side| {
            let wanted: &[&str] = if side == 0 {
                &[
                    "EX1_002", "EX1_005", "EX1_005", "EX1_607", "EX1_607", "CS2_179", "CS2_179",
                ]
            } else {
                &["FP1_012", "FP1_012"]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, Class::Warrior)
                .unwrap()
                .choices
            {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        // Isolate the new deathrattle placement guard from the broader Cone
        // heuristic using a checked analysis-only catalog. Real play stays on
        // the unmodified historical catalog.
        let mut cards = catalog.cards().clone();
        cards.get_mut(&"EX1_275".into()).unwrap().effects = vec![EffectOp::Damage {
            amount: 1,
            target: game_model::EffectTarget::Chosen,
        }];
        let no_cone = ContentCatalog::checked_parts(
            catalog.manifest().clone(),
            cards,
            "synthetic-no-adjacency".into(),
        )
        .unwrap();
        for seed in 0..512 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..140 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let belcher = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_012");
                let slime = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "FP1_012t");
                if actor == PlayerId::One && stage == 2 {
                    assert_eq!(belcher.unwrap().attack, 7);
                    let ranked = ranked(&view, &no_cone, usize::MAX);
                    for id in ["EX1_005", "EX1_002"] {
                        let handle = view.hand.iter().find(|c| c.card_id.0 == id).unwrap().handle;
                        let legal = view
                            .legal_actions
                            .iter()
                            .filter(|a| matches!(a.action,Action::PlayCard{card,..}if card==handle))
                            .count();
                        assert_eq!(legal, 2);
                        assert_eq!(
                            ranked
                                .iter()
                                .filter(
                                    |a| matches!(a.action,Action::PlayCard{card,..}if card==handle)
                                )
                                .count(),
                            legal
                        );
                    }
                }
                if (actor == PlayerId::One && stage >= 2) || stage == 4 {
                    for sample in 0..3 {
                        let hidden = hypothesis(&view, &catalog, sample).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, hidden)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    if stage == 3 {
                        assert!(belcher.is_none());
                        assert!(slime.unwrap().taunt);
                    }
                    if stage == 4 {
                        assert!(view.players[1].board.is_empty());
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    }
                }
                let action=if actor==PlayerId::Two {
                    if view.players[1].board.is_empty()&&stage<3{view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="FP1_012"))).map(|a|a.action.clone())}else{None}
                }else if view.players[0].board.is_empty(){
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS2_179"))).map(|a|a.action.clone())
                }else if stage<4 {
                    let ready=stage!=0||(belcher.is_some()&&view.players[0].mana>=9&&view.hand.iter().filter(|c|c.card_id.0=="EX1_607").count()>=2&&["EX1_005","EX1_002"].iter().all(|id|view.hand.iter().any(|c|c.card_id.0==*id)));
                    if ready{let wanted=match stage{0|1=>"EX1_607",2=>"EX1_005",_=>"EX1_002"};let target=if stage<3{belcher.map(|m|Target::Minion(m.handle))}else{slime.map(|m|Target::Minion(m.handle))};view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:t,..}if t==target&&view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|{stage+=1;a.action.clone()})}else{None}
                }else{None}.unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal double Inner Rage hunter/knight checkpoint");
    }

    #[test]
    fn legal_hunter_uses_dynamic_attack_and_both_owners_before_and_after_destroy() {
        let catalog = Arc::new(game_content::tgt_big_game_hunter().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &["EX1_067", "CS2_103", "CS2_103", "EX1_005", "EX1_005"]
            } else {
                &["EX1_561"]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..256 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..120 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let commander = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_067");
                let enemy = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_561");
                if stage == 3 || stage == 4 {
                    for sample in 0..3 {
                        let hidden = hypothesis(&view, &catalog, sample).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, hidden)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    assert_eq!(commander.unwrap().attack, 8);
                    assert!(commander.unwrap().divine_shield);
                    if stage == 4 {
                        assert!(enemy.is_none());
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    } else {
                        let choices=view.legal_actions.iter().filter(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_005"))).collect::<Vec<_>>();
                        let own=choices.iter().find(|a|matches!(a.action,Action::PlayCard{target:Some(Target::Minion(h)),..}if h==commander.unwrap().handle)).unwrap();
                        let other=choices.iter().find(|a|matches!(a.action,Action::PlayCard{target:Some(Target::Minion(h)),..}if h==enemy.unwrap().handle)).unwrap();
                        assert!(
                            super::super::score(&view, &catalog, &other.action)
                                > super::super::score(&view, &catalog, &own.action)
                        );
                    }
                }
                let action=if actor==PlayerId::Two {
                    if enemy.is_none(){view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:Some(Target::Hero(PlayerId::One)),..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_561"))).map(|a|a.action.clone())}else{None}
                }else if stage<4 {
                    let ready=stage!=1||(enemy.is_some() && view.players[0].mana>=9 && view.hand.iter().filter(|c|c.card_id.0=="CS2_103").count()>=2 && view.hand.iter().any(|c|c.card_id.0=="EX1_005"));
                    if ready {
                        let wanted=match stage{0=>"EX1_067",1|2=>"CS2_103",_=>"EX1_005"};let target=if stage==0{None}else if stage<3{commander.map(|m|Target::Minion(m.handle))}else{enemy.map(|m|Target::Minion(m.handle))};
                        view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target:t,..}if t==target&&view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|{stage+=1;a.action.clone()})
                    }else{None}
                }else{None}.unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal double Charge hunter checkpoint");
    }

    #[test]
    fn legal_alexstrasza_hero_targets_and_set_health_rebuild_for_both_viewers() {
        let catalog = Arc::new(game_content::tgt_alexstrasza().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..32 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut cast = false;
            let mut seen = [false; 2];
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let plays=view.legal_actions.iter().filter(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_561"))).collect::<Vec<_>>();
                if cast || (actor == PlayerId::One && !plays.is_empty()) {
                    for sample in 0..3 {
                        let hidden = hypothesis(&view, &catalog, sample).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, hidden)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    if cast {
                        assert_eq!(view.players[1].health, 15);
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    } else {
                        assert_eq!(plays.len(), 2);
                        for player in PlayerId::ALL {
                            assert!(plays.iter().any(|a|matches!(a.action,Action::PlayCard{target:Some(Target::Hero(p)),..}if p==player)));
                        }
                        let op = game_model::EffectOp::SetHeroHealth { health: 15 };
                        assert!(
                            super::super::effect_score(
                                &view,
                                &op,
                                Some(Target::Hero(PlayerId::Two))
                            ) > super::super::effect_score(
                                &view,
                                &op,
                                Some(Target::Hero(PlayerId::One))
                            )
                        );
                        let mut low = view.clone();
                        low.players[0].health = 1;
                        low.players[1].health = 15;
                        assert!(
                            super::super::effect_score(
                                &low,
                                &op,
                                Some(Target::Hero(PlayerId::One))
                            ) > super::super::effect_score(
                                &low,
                                &op,
                                Some(Target::Hero(PlayerId::Two))
                            )
                        );
                    }
                }
                let action = if actor == PlayerId::One && !cast {
                    plays
                        .iter()
                        .find(|a| {
                            matches!(
                                a.action,
                                Action::PlayCard {
                                    target: Some(Target::Hero(PlayerId::Two)),
                                    ..
                                }
                            )
                        })
                        .map(|a| {
                            cast = true;
                            a.action.clone()
                        })
                } else {
                    None
                }
                .unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal Alexstrasza checkpoint");
    }

    #[test]
    fn legal_commander_shield_before_and_after_combat_rebuilds_for_both_players() {
        let catalog = Arc::new(game_content::tgt_shield_bodies().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..32 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut seen = [[false; 2]; 2];
            let mut attacked = false;
            for _ in 0..120 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let commander = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_067");
                let crusader = view.players[1]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_020");
                if let (Some(c), Some(d)) = (commander, crusader) {
                    assert_eq!((c.divine_shield, d.divine_shield), (!attacked, !attacked));
                    for sample in 0..3 {
                        let hidden = hypothesis(&view, &catalog, sample).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, hidden)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    seen[usize::from(attacked)][actor.index()] = true;
                    if seen == [[true, true], [true, true]] {
                        return;
                    }
                }
                let wanted = if actor == PlayerId::One {
                    "EX1_067"
                } else {
                    "EX1_020"
                };
                let action=if view.players[actor.index()].board.is_empty(){
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|a.action.clone())
                }else if actor==PlayerId::One && !attacked && seen[0]==[true,true]{
                    commander.zip(crusader).and_then(|(c,d)|view.legal_actions.iter().find(|a|matches!(a.action,Action::Attack{attacker:Target::Minion(h),defender:Target::Minion(t)}if h==c.handle&&t==d.handle))).map(|a|{attacked=true;a.action.clone()})
                }else{None}.unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal commander shield sample");
    }

    #[test]
    fn legal_generated_second_thalnos_rebuilds_and_searches_for_both_players() {
        let catalog = Arc::new(game_content::tgt_thalnos().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            let mut deck: Vec<CardId> = if class == Class::Mage {
                ["EX1_012", "GVG_096", "GVG_096", "CS2_024", "CS2_024"]
                    .into_iter()
                    .map(Into::into)
                    .collect()
            } else {
                vec![]
            };
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..256 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..120 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let board = &view.players[0].board;
                if stage == 3 {
                    if board.iter().filter(|m| m.card_id.0 == "EX1_012").count() != 2 {
                        break;
                    }
                    assert_eq!(
                        board.iter().map(|m| u32::from(m.spell_damage)).sum::<u32>(),
                        2
                    );
                    for sample in 0..3 {
                        let h = hypothesis(&view, &catalog, sample).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    seen[actor.index()] = true;
                    if seen == [true, true] {
                        return;
                    }
                }
                let action = if actor == PlayerId::One && stage < 3 {
                    let wanted = ["EX1_012", "GVG_096", "CS2_024"][stage];
                    let target = board.iter().find(|m| m.card_id.0 == "GVG_096").map(|m| Target::Minion(m.handle));
                    view.legal_actions.iter().find(|a| matches!(a.action, Action::PlayCard { card, target: t, .. } if view.hand.iter().any(|c| c.handle == card && c.card_id.0 == wanted) && (stage != 2 || t == target))).map(|a| { stage += 1; a.action.clone() })
                } else { None }.unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal Shredder generated second Thalnos checkpoint");
    }

    #[test]
    fn legal_cleric_after_rampage_rebuilds_non_multiple_of_three_health_for_both_viewers() {
        let catalog = Arc::new(game_content::tgt_shattered_sun().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let cancelled = AtomicBool::new(false);
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &[
                    "CS2_104", "CS2_104", "EX1_607", "EX1_607", "EX1_393", "EX1_393", "EX1_019",
                    "EX1_019",
                ]
            } else {
                &["CS2_231", "CS2_231"]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..120 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage > 0 {
                    let m = view.players[0]
                        .board
                        .iter()
                        .find(|m| m.card_id.0 == "EX1_393")
                        .unwrap();
                    assert_eq!(
                        (m.attack, m.health, m.max_health),
                        if stage == 1 { (10, 5, 6) } else { (11, 6, 7) }
                    );
                    for seed in 0..3 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    if stage == 2 {
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    }
                }
                let action=if actor==PlayerId::One&&stage<2{
                    let amani=view.players[0].board.iter().find(|m|m.card_id.0=="EX1_393");let wanted=match amani{None=>"EX1_393",Some(m)if m.health==3&&m.max_health==3=>"EX1_607",Some(m)if m.max_health==3=>"CS2_104",Some(_)=>"EX1_019"};
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted)&&(wanted=="EX1_393"||target==amani.map(|m|Target::Minion(m.handle))))).map(|a|{if wanted=="CS2_104"{stage=1;}else if wanted=="EX1_019"{stage=2;}a.action.clone()})
                }else{None}.unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal Cleric plus Rampage sample");
    }

    #[test]
    fn legal_rampage_enrage_and_opponent_public_health_rebuild_and_search() {
        let catalog = Arc::new(game_content::tgt_rampage().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &[
                    "CS2_104", "CS2_104", "EX1_607", "EX1_607", "EX1_393", "EX1_393",
                ]
            } else {
                &["CS2_231", "CS2_231"]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut buffed = false;
            let mut seen = [false; 2];
            for _ in 0..120 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if buffed {
                    let m = view.players[0]
                        .board
                        .iter()
                        .find(|m| m.card_id.0 == "EX1_393" && m.max_health > 3)
                        .unwrap();
                    assert_eq!(m.max_health, 6);
                    assert_eq!(m.health, 5);
                    assert_eq!(m.attack, 10);
                    for seed in 0..3 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    seen[actor.index()] = true;
                    if seen == [true, true] {
                        return;
                    }
                }
                let action=if actor==PlayerId::One&&!buffed {
                    let amani=view.players[0].board.iter().find(|m|m.card_id.0=="EX1_393");
                    let wanted=match amani {None=>"EX1_393",Some(m) if m.health==3=>"EX1_607",Some(_)=>"CS2_104"};
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted)&&(wanted=="EX1_393"||target==amani.map(|m|Target::Minion(m.handle))))).map(|a|{if wanted=="CS2_104"{buffed=true;}a.action.clone()})
                }else{None}.unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal Rampage sample");
    }

    #[test]
    fn legal_charge_and_opponent_grants_rebuild_across_turns_and_search() {
        let catalog = Arc::new(game_content::tgt_charge_spell().unwrap());
        let classes = [Class::Warrior; 2];
        let decks = classes.map(|class| {
            let mut deck: Vec<CardId> = [
                "CS2_103", "CS2_103", "CS2_231", "CS2_231", "EX1_008", "EX1_008",
            ]
            .into_iter()
            .map(Into::into)
            .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut seen = [false; 2];
            let mut cast = false;
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if cast {
                    assert!(view
                        .players
                        .iter()
                        .any(|p| p.board.iter().any(|m| m.granted_charge)));
                    for seed in 0..3 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    seen[actor.index()] = true;
                    if seen == [true, true] {
                        return;
                    }
                }
                let action=view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS2_103"))).map(|a|{cast=true;a.action.clone()}).or_else(||if view.players[actor.index()].board.is_empty(){view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&["CS2_231","EX1_008"].contains(&c.card_id.0.as_str())))).map(|a|a.action.clone())}else{None}).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal public Charge grant scenario");
    }

    #[test]
    fn legal_brawl_before_and_after_rebuilds_and_searches_without_fallback() {
        let catalog = Arc::new(game_content::tgt_brawl().unwrap());
        let classes = [Class::Warrior, Class::Warrior];
        let decks = classes.map(|class| {
            let mut deck: Vec<CardId> = [
                "EX1_407", "EX1_407", "CS2_231", "CS2_231", "EX1_008", "EX1_008", "EX1_556",
                "EX1_556",
            ]
            .into_iter()
            .map(Into::into)
            .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                let brawl=view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_407"))).map(|a|a.action.clone());
                if let Some(action) = brawl {
                    for after in [false, true] {
                        if after {
                            g.apply(
                                actor,
                                ActionRequest {
                                    expected_revision: g.revision(),
                                    action: action.clone(),
                                },
                            )
                            .unwrap();
                        }
                        let view = g.observe(actor);
                        for seed in 0..3 {
                            let h = hypothesis(&view, &catalog, seed).unwrap();
                            assert_eq!(
                                Game::from_hypothesis(catalog.clone(), &view, h)
                                    .unwrap()
                                    .observe(actor),
                                view
                            );
                        }
                        let mut search = SearchAgent::default();
                        let choice = search.choose(
                            &view,
                            &catalog,
                            &SearchBudget {
                                max_candidates: 64,
                                cancelled: &cancelled,
                            },
                        );
                        assert!(view
                            .legal_actions
                            .iter()
                            .any(|a| Some(a.action_id) == choice));
                        assert!(!search.last_report().used_fallback);
                    }
                    return;
                }
                let action=view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&["CS2_231","EX1_008","EX1_556"].contains(&c.card_id.0.as_str())))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal Brawl sample");
    }

    #[test]
    fn actual_desktop_new_mechanics_rebuild_and_search_every_checkpoint() {
        let cancelled = AtomicBool::new(false);
        for (bytes, catalog) in [
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-commanding-warsong.json"
                ),
                Arc::new(game_content::tgt_commanding_shout().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-upgrade.json"),
                Arc::new(game_content::tgt_upgrade().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-heroic-strike.json"),
                Arc::new(game_content::tgt_heroic_strike().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-0.55-watcher-coldlight.json"
                ),
                Arc::new(game_content::tgt_watcher().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-0.55-warrior-full.json"),
                Arc::new(game_content::tgt_watcher().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-adjacent-hand.json"),
                Arc::new(game_content::tgt_adjacent_taunt().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-0.54-warrior-full.json"),
                Arc::new(game_content::tgt_giants().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-0.54-giants.json"),
                Arc::new(game_content::tgt_giants().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-questing.json"),
                Arc::new(game_content::tgt_questing().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-control-charge-fix.json"
                ),
                Arc::new(game_content::tgt_control_charge_fix().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-weapon-cost.json"),
                Arc::new(game_content::tgt_dread_corsair().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-conditional-weapon.json"
                ),
                Arc::new(game_content::tgt_corsair().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-self-battlecry-stats.json"
                ),
                Arc::new(game_content::tgt_bloodsail_raider().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-battlecry-summon.json"),
                Arc::new(game_content::tgt_battlecry_summon().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-0.53-warrior-full.json"),
                Arc::new(game_content::tgt_self_damage_decks().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-spell-draw-self-battlecry.json"
                ),
                Arc::new(game_content::tgt_blademaster().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-friendly-group-heal.json"
                ),
                Arc::new(game_content::tgt_group_heal().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-acolyte-self-damage.json"
                ),
                Arc::new(game_content::tgt_gurubashi().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-gurubashi-self-damage.json"
                ),
                Arc::new(game_content::tgt_gurubashi().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-0.52-warrior-full.json"),
                Arc::new(game_content::tgt_raging_worgen().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-worgen-full-heal.json"),
                Arc::new(game_content::tgt_raging_worgen().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-removal-battlecries.json"
                ),
                Arc::new(game_content::tgt_raging_worgen().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-alex-group.json"),
                Arc::new(game_content::tgt_alexstrasza().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-mage-spells.json"),
                Arc::new(game_content::tgt_gorehowl().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-gorehowl-zero.json"),
                Arc::new(game_content::tgt_gorehowl().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-dev-brawl-charge.json"),
                Arc::new(game_content::tgt_charge_spell().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-health-high-silence.json"
                ),
                Arc::new(game_content::tgt_shattered_sun().unwrap()),
            ),
            (
                include_str!(
                    "../../game-storage/tests/fixtures/desktop-dev-health-low-silence.json"
                ),
                Arc::new(game_content::tgt_shattered_sun().unwrap()),
            ),
            (
                include_str!("../../game-storage/tests/fixtures/desktop-0.51-warrior-full.json"),
                Arc::new(game_content::tgt_shattered_sun().unwrap()),
            ),
        ] {
            let envelope: serde_json::Value = serde_json::from_str(bytes).unwrap();
            let replay: game_engine::FullReplay =
                serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
            let mut game = Game::new(catalog.clone(), replay.config.clone()).unwrap();
            for step in replay.steps.iter().map(Some).chain(std::iter::once(None)) {
                if game.phase() == Phase::Playing {
                    let view = game.observe(game.active_player());
                    for seed in 0..3 {
                        let hidden = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, hidden)
                                .unwrap()
                                .observe(view.viewer),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 32,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                }
                if let Some(step) = step {
                    game.apply(step.actor, step.request.clone()).unwrap();
                    assert_eq!(game.full_information_digest(), step.digest);
                }
            }
        }
    }

    #[test]
    fn actual_debug_desktop_five_card_combo_stays_searchable_at_every_checkpoint() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-dev-warrior-resource-combo.json"
        ))
        .unwrap();
        assert_eq!(
            envelope["checksum"],
            "sha256:658777def72240f0cc0e97b30e100997832e34636fb423a0fc25bd1b48969b74"
        );
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_rage_buff().unwrap());
        let mut game = Game::new(catalog.clone(), replay.config.clone()).unwrap();
        let cancelled = AtomicBool::new(false);
        let mut saw_post_silence_attack = false;
        for step in replay.steps.iter().map(Some).chain(std::iter::once(None)) {
            if game.phase() == Phase::Playing {
                let view = game.observe(game.active_player());
                saw_post_silence_attack |= view.players[0]
                    .board
                    .iter()
                    .any(|m| m.card_id.0 == "EX1_604" && m.silenced && m.attack == 6);
                for sample in 0..3 {
                    let hidden = hypothesis(&view, &catalog, sample).unwrap();
                    let rebuilt = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                    assert_eq!(rebuilt.observe(view.viewer), view);
                }
                let mut search = SearchAgent::default();
                let choice = search.choose(
                    &view,
                    &catalog,
                    &SearchBudget {
                        max_candidates: 32,
                        cancelled: &cancelled,
                    },
                );
                assert!(view
                    .legal_actions
                    .iter()
                    .any(|a| Some(a.action_id) == choice));
                assert!(!search.last_report().used_fallback);
            }
            if let Some(step) = step {
                game.apply(step.actor, step.request.clone()).unwrap();
                assert_eq!(game.full_information_digest(), step.digest);
            }
        }
        assert!(saw_post_silence_attack);
        assert_eq!(
            game.full_information_digest(),
            replay.replay(catalog).unwrap().full_information_digest()
        );
    }

    #[test]
    fn actual_desktop_revival_history_stays_searchable_at_every_checkpoint() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.37-resurrect.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_resurrect().unwrap());
        let expected = replay.replay(catalog.clone()).unwrap();
        let mut game = Game::new(catalog.clone(), replay.config.clone()).unwrap();
        let mut after_revival = 0;
        for step in &replay.steps {
            game.apply(step.actor, step.request.clone()).unwrap();
            assert_eq!(game.full_information_digest(), step.digest);
            if game.phase() != Phase::Playing {
                continue;
            }
            let actor = game.active_player();
            let view = game.observe(actor);
            let before = game.full_information_digest();
            for sample in 0..3 {
                let hidden = hypothesis(&view, &catalog, sample).unwrap();
                let simulation = Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                assert_eq!(simulation.observe(actor), view);
            }
            if !view.death_log.is_empty() && view.minions_died_this_turn == 0 {
                after_revival += 1;
            }
            assert_eq!(game.full_information_digest(), before);
        }
        assert!(
            after_revival > 0,
            "exercise a later turn with persistent death history"
        );
        assert_eq!(
            game.full_information_digest(),
            expected.full_information_digest()
        );
    }

    #[test]
    fn visible_allowance_does_not_depend_on_a_resettable_death_counter() {
        let catalog = Arc::new(game_content::tgt_resurrect().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let game = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 2,
                classes,
                decks,
            },
        )
        .unwrap();
        let rules = game_engine::deck_rules(&catalog, Class::Mage).unwrap();
        let mut view = game.observe(PlayerId::One);
        // An empty board needs no generated-body allowance.
        assert_eq!(generated_slack(&catalog, &rules, &view, 0), 0);
        // Deaths alone change nothing while no trigger is in play.
        view.minions_died_this_turn = 3;
        assert_eq!(generated_slack(&catalog, &rules, &view, 0), 0);
        // One visible constructible body needs at most one provenance slot.
        view.players[0].board.push(game_model::MinionView {
            cost_reduction: 0,
            granted_windfury: false,
            copy_at_end: false,
            ancestral_spirits: 0,
            temporary_control: Vec::new(),
            cost_increase: 0,
            original_owner: None,
            nightmare_casters: Vec::new(),
            corruption_casters: Vec::new(),
            granted_divine_shield: false,
            wisdom_casters: Vec::new(),
            marked_attack_bonus: None,
            marked_attack_reduction: None,
            forest_deathrattles: 0,
            expires_this_turn: false,
            minimum_health_one: false,
            granted_charge: false,
            granted_taunt: false,
            control_changed_this_turn: false,
            poisonous: false,
            play_order: 1,
            handle: game_model::EntityHandle(900),
            card_id: "FP1_013".into(),
            name: "克尔苏加德".into(),
            attack: 6,
            temporary_attack_bonus: 0,
            immune_this_turn: false,
            set_max_health: None,
            marked_health_bonus: None,
            marked_health_reduction: None,
            aura_attack_bonus: 0,
            aura_health_bonus: 0,
            health: 8,
            max_health: 8,
            taunt: false,
            windfury: false,
            stealth: false,
            concealed_until: None,
            elusive: false,
            spell_damage: 0,
            divine_shield: false,
            frozen: false,
            attacks_used: 0,
            summoning_sick: true,
            summoned_this_turn: true,
            can_attack: false,
            silenced: false,
        });
        assert_eq!(generated_slack(&catalog, &rules, &view, 0), 1);
        view.minions_died_this_turn = 0;
        view.players[0].board[0].silenced = true;
        assert_eq!(generated_slack(&catalog, &rules, &view, 0), 1);
        // The opponent's board does not widen our own allowance.
        assert_eq!(generated_slack(&catalog, &rules, &view, 1), 0);
    }

    fn opening() -> (Arc<ContentCatalog>, Game) {
        let content = Arc::new(game_content::classic_slice().unwrap());
        let mut game = Game::new(
            content.clone(),
            GameConfig {
                seed: 4944,
                classes: [Class::Mage, Class::Warrior],
                decks: [
                    game_content::fixed_deck(Class::Mage).unwrap(),
                    game_content::fixed_deck(Class::Warrior).unwrap(),
                ],
            },
        )
        .unwrap();
        for p in PlayerId::ALL {
            let revision = game.revision();
            game.apply(
                p,
                ActionRequest {
                    expected_revision: revision,
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        (content, game)
    }
    fn assert_copy_limits(
        view: &PlayerObservation,
        hidden: &HiddenHypothesis,
        catalog: &ContentCatalog,
    ) {
        for owner in PlayerId::ALL {
            let i = owner.index();
            let generated_hand =
                game_engine::generated_hand_choices(catalog, view.players[i].class).unwrap();
            let rules = game_engine::deck_rules(catalog, view.players[i].class).unwrap();
            // Even with hand generation, every deck slot stays constructed.
            let mut deck_counts = std::collections::BTreeMap::<CardId, usize>::new();
            for id in &hidden.decks[i] {
                *deck_counts.entry(id.clone()).or_default() += 1;
            }
            for (id, count) in deck_counts {
                let choice = rules
                    .choices
                    .iter()
                    .find(|c| c.card_id == id)
                    .expect("hidden deck cannot contain generated foreign cards");
                assert!(count <= usize::from(choice.max_copies));
            }
            let mut counts = std::collections::BTreeMap::<CardId, usize>::new();
            let ids = hidden.decks[i]
                .iter()
                .chain(
                    hidden
                        .opponent_hand
                        .iter()
                        .filter(|id| owner != view.viewer && !generated_hand.contains(id)),
                )
                .chain(
                    view.hand
                        .iter()
                        .filter(|_| owner == view.viewer)
                        .filter(|c| !generated_hand.contains(&c.card_id))
                        .map(|c| &c.card_id),
                )
                .chain(view.players[i].board.iter().map(|m| &m.card_id))
                .chain(view.players[i].weapon.iter().map(|w| &w.card_id));
            for id in ids {
                if id.0 != "GAME_005" {
                    *counts.entry(id.clone()).or_default() += 1;
                }
            }
            // Random summons can add constructible bodies beyond the deck budget.
            let slack = generated_slack(catalog, &rules, view, i);
            for (id, count) in counts {
                // Summoned tokens are not deck-builder choices and have no
                // constructed copy budget to respect.
                let Some(choice) = rules.choices.iter().find(|c| c.card_id == id) else {
                    continue;
                };
                assert!(
                    count <= usize::from(choice.max_copies) + slack,
                    "{owner:?}: {id:?} has {count} copies"
                );
            }
        }
    }

    #[test]
    fn hidden_samples_respect_shared_copy_limits_across_all_catalogs_and_visible_zones() {
        let cancel = AtomicBool::new(false);
        let mut observations = 0;
        let mut saw_board = false;
        let mut saw_weapon = false;
        let mut saw_coin = false;
        for catalog in game_content::available_catalogs().unwrap() {
            let catalog = Arc::new(catalog);
            let classes = [Class::Mage, Class::Warrior];
            let decks = classes.map(|class| {
                game_content::fixed_deck_for(&catalog.identity().release_id, class).unwrap()
            });
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed: 4944,
                    classes,
                    decks,
                },
            )
            .unwrap();
            for owner in PlayerId::ALL {
                game.apply(
                    owner,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..150 {
                if game.phase() == Phase::Finished {
                    break;
                }
                let actor = game.active_player();
                let view = game.observe(actor);
                let before = game.full_information_digest();
                saw_board |= view.players.iter().any(|p| !p.board.is_empty());
                saw_weapon |= view.players.iter().any(|p| p.weapon.is_some());
                saw_coin |= view.hand.iter().any(|c| c.card_id.0 == "GAME_005");
                for sample in 0..3 {
                    let hidden = hypothesis(&view, &catalog, sample).unwrap();
                    assert_copy_limits(&view, &hidden, &catalog);
                    let repeated = hypothesis(&view, &catalog, sample).unwrap();
                    assert_eq!(hidden.decks, repeated.decks);
                    assert_eq!(hidden.opponent_hand, repeated.opponent_hand);
                    assert_eq!(hidden.simulation_seed, repeated.simulation_seed);
                    let independent =
                        Game::from_hypothesis(catalog.clone(), &view, hidden).unwrap();
                    assert_eq!(independent.observe(actor), view);
                }
                assert_eq!(game.full_information_digest(), before);
                observations += 1;
                let id = HeuristicAgent
                    .choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 20_000,
                            cancelled: &cancel,
                        },
                    )
                    .unwrap();
                let action = view
                    .legal_actions
                    .iter()
                    .find(|a| a.action_id == id)
                    .unwrap()
                    .action
                    .clone();
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: view.revision,
                        action,
                    },
                )
                .unwrap();
            }
        }
        assert!(observations > 500);
        assert!(saw_board && saw_weapon && saw_coin);
    }

    #[test]
    fn visible_legendaries_exhaust_their_single_copy_in_hidden_sampling() {
        let catalog = Arc::new(game_content::tgt_legendary().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..64 {
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let view = game.observe(game.active_player());
            for card in &view.hand {
                if catalog.card(&card.card_id).unwrap().rarity != Some(Rarity::Legendary) {
                    continue;
                }
                seen.insert(card.card_id.clone());
                for sample in 0..3 {
                    let hidden = hypothesis(&view, &catalog, sample).unwrap();
                    assert_copy_limits(&view, &hidden, &catalog);
                    assert!(!hidden.decks[view.viewer.index()].contains(&card.card_id));
                    assert_eq!(
                        Game::from_hypothesis(catalog.clone(), &view, hidden)
                            .unwrap()
                            .observe(view.viewer),
                        view
                    );
                }
            }
        }
        assert_eq!(seen.len(), 2);
    }

    #[test]
    fn random_summons_allow_extra_constructible_bodies() {
        let content = Arc::new(game_content::tgt_random_summon().unwrap());
        let older = Arc::new(game_content::tgt_polymorph().unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes
            .map(|c| game_content::fixed_deck_for(&content.identity().release_id, c).unwrap());
        let mut game = Game::new(
            content.clone(),
            GameConfig {
                seed: 4944,
                classes,
                decks,
            },
        )
        .unwrap();
        for actor in PlayerId::ALL {
            game.apply(
                actor,
                ActionRequest {
                    expected_revision: game.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        // Three copies of a two-copy card on the board: only a random summon can
        // explain the third body.
        let mut view = game.observe(game.active_player());
        let opponent = view.viewer.other().index();
        let def = content.card(&CardId::from("CS2_120")).unwrap();
        for extra in 0..3u32 {
            view.players[opponent].board.push(MinionView {
                cost_reduction: 0,
                granted_windfury: false,
                copy_at_end: false,
                ancestral_spirits: 0,
                temporary_control: Vec::new(),
                cost_increase: 0,
                original_owner: None,
                nightmare_casters: Vec::new(),
                corruption_casters: Vec::new(),
                granted_divine_shield: false,
                wisdom_casters: Vec::new(),
                marked_attack_bonus: None,
                marked_attack_reduction: None,
                forest_deathrattles: 0,
                expires_this_turn: false,
                minimum_health_one: false,
                granted_charge: false,
                granted_taunt: false,
                control_changed_this_turn: false,
                poisonous: false,
                play_order: 9 + extra,
                handle: EntityHandle(900_001 + extra),
                card_id: "CS2_120".into(),
                name: def.name.clone(),
                attack: u32::from(def.attack),
                temporary_attack_bonus: 0,
                immune_this_turn: false,
                set_max_health: None,
                marked_health_bonus: None,
                marked_health_reduction: None,
                aura_attack_bonus: 0,
                aura_health_bonus: 0,
                health: i32::from(def.health),
                max_health: u32::from(def.health),
                taunt: false,
                windfury: false,
                stealth: false,
                concealed_until: None,
                elusive: false,
                spell_damage: 0,
                divine_shield: false,
                frozen: false,
                attacks_used: 0,
                summoning_sick: true,
                summoned_this_turn: true,
                silenced: false,
                can_attack: false,
            });
        }
        // The two real copies left the deck, so only one body is generated.
        view.players[opponent].deck_count -= 2;
        let hidden = hypothesis(&view, &content, 0).expect("a generated body may exceed copies");
        assert_copy_limits(&view, &hidden, &content);
        // Without any random-summon card the same board is impossible.
        assert!(hypothesis(&view, &older, 0).is_none());
        let slack_of = |catalog: &ContentCatalog, class: Class| {
            let rules = game_engine::deck_rules(catalog, class).unwrap();
            generated_slack(catalog, &rules, &view, opponent)
        };
        assert_eq!(slack_of(&content, Class::Warrior), 3);
        assert_eq!(slack_of(&older, Class::Warrior), 0);
        // Adding sources does not enlarge the number of visible board slots.
        let wider = game_content::tgt_random_summon2().unwrap();
        assert_eq!(slack_of(&wider, Class::Warrior), 3);
        // Deathlord summons from the deck, so it adds no generation slack.
        let drawback = game_content::tgt_drawback().unwrap();
        assert_eq!(slack_of(&drawback, Class::Warrior), 3);
    }

    #[test]
    fn visible_summon_tokens_stay_out_of_constructed_inventory() {
        for catalog in [
            game_content::classic_summon().unwrap(),
            game_content::tgt_summon().unwrap(),
        ] {
            let catalog = Arc::new(catalog);
            let token = if catalog.identity().release_id.starts_with("classic") {
                "skele21"
            } else {
                "FP1_002t"
            };
            let classes = [Class::Mage, Class::Warrior];
            let decks = classes
                .map(|c| game_content::fixed_deck_for(&catalog.identity().release_id, c).unwrap());
            let mut game = Game::new(
                catalog.clone(),
                GameConfig {
                    seed: 26,
                    classes,
                    decks,
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: game.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let view = game.observe(game.active_player());
            let mut view = view;
            let minion = |id: &str, handle: u32| {
                let def = catalog.card(&CardId::from(id)).unwrap();
                MinionView {
                    cost_reduction: 0,
                    granted_windfury: false,
                    copy_at_end: false,
                    ancestral_spirits: 0,
                    temporary_control: Vec::new(),
                    cost_increase: 0,
                    original_owner: None,
                    nightmare_casters: Vec::new(),
                    corruption_casters: Vec::new(),
                    granted_divine_shield: false,
                    wisdom_casters: Vec::new(),
                    marked_attack_bonus: None,
                    marked_attack_reduction: None,
                    forest_deathrattles: 0,
                    expires_this_turn: false,
                    minimum_health_one: false,
                    granted_charge: false,
                    granted_taunt: false,
                    control_changed_this_turn: false,
                    poisonous: false,
                    play_order: 1,
                    handle: EntityHandle(handle),
                    card_id: id.into(),
                    name: def.name.clone(),
                    attack: u32::from(def.attack),
                    temporary_attack_bonus: 0,
                    immune_this_turn: false,
                    set_max_health: None,
                    marked_health_bonus: None,
                    marked_health_reduction: None,
                    aura_attack_bonus: 0,
                    aura_health_bonus: 0,
                    health: i32::from(def.health),
                    max_health: u32::from(def.health),
                    taunt: false,
                    windfury: false,
                    stealth: false,
                    concealed_until: None,
                    elusive: false,
                    spell_damage: 0,
                    divine_shield: false,
                    frozen: false,
                    attacks_used: 0,
                    summoning_sick: true,
                    summoned_this_turn: true,
                    silenced: false,
                    can_attack: false,
                }
            };
            // The token is public board state yet was never a deck card, and
            // the spiderling pairs up into two bodies from one constructed card.
            view.players[view.viewer.index()]
                .board
                .push(minion(token, 900_001));
            view.players[view.viewer.other().index()]
                .board
                .push(minion(token, 900_002));
            for sample in 0..3 {
                let hidden = hypothesis(&view, &catalog, sample)
                    .expect("visible tokens must not exhaust the constructed pool");
                assert_copy_limits(&view, &hidden, &catalog);
                assert!(hidden
                    .decks
                    .iter()
                    .flatten()
                    .chain(hidden.opponent_hand.iter())
                    .all(|c| c.0 != token));
                assert_eq!(
                    hypothesis(&view, &catalog, sample).unwrap().decks,
                    hidden.decks
                );
            }
            // Guard: three visible copies of a two-copy card still signal an
            // impossible construction and must not be excused as tokens.
            for i in 0..3 {
                view.players[view.viewer.other().index()]
                    .board
                    .push(minion("EX1_556", 910_000 + i));
            }
            assert!(hypothesis(&view, &catalog, 0).is_none());
        }
    }

    #[test]
    fn coin_is_a_separate_second_player_hand_hypothesis_never_a_deck_card() {
        let (catalog, game) = opening();
        for viewer in PlayerId::ALL {
            let mut view = game.observe(viewer);
            view.viewer = viewer;
            view.active_player = viewer;
            view.turn = 1;
            let other = viewer.other().index();
            view.players[other].deck_count = 26;
            view.players[other].hand_count = 5;
            for sample in 0..4 {
                let hidden = hypothesis(&view, &catalog, sample).unwrap();
                assert_eq!(
                    hidden
                        .opponent_hand
                        .iter()
                        .filter(|c| c.0 == "GAME_005")
                        .count(),
                    1
                );
                assert!(hidden.decks.iter().flatten().all(|c| c.0 != "GAME_005"));
                assert_copy_limits(&view, &hidden, &catalog);
            }
            view.turn = 3;
            view.players[other].deck_count = 25;
            assert!(hypothesis(&view, &catalog, 0)
                .unwrap()
                .opponent_hand
                .iter()
                .any(|c| c.0 == "GAME_005"));
            assert!(hypothesis(&view, &catalog, 1)
                .unwrap()
                .opponent_hand
                .iter()
                .all(|c| c.0 != "GAME_005"));
            view.turn = 2; // The opponent is now the inferred first player.
            assert!(hypothesis(&view, &catalog, 0)
                .unwrap()
                .opponent_hand
                .iter()
                .all(|c| c.0 != "GAME_005"));
            view.players[other].deck_count = 26;
            assert!(hypothesis(&view, &catalog, 0).is_none());
        }
    }

    #[test]
    fn impossible_copy_evidence_and_exhausted_pools_use_legal_fallback() {
        let (catalog, game) = opening();
        let mut view = game.observe(game.active_player());
        let own = view.viewer.index();
        view.hand = (1..=3)
            .map(|i| CardView {
                cost_reduction: 0,
                cost_increase: 0,
                handle: EntityHandle(100 + i),
                card_id: "CS2_182".into(),
                name: "Yeti".into(),
                cost: 4,
            })
            .collect();
        view.players[own].hand_count = 3;
        assert!(hypothesis(&view, &catalog, 0).is_none());
        let cancel = AtomicBool::new(false);
        let mut agent = SearchAgent::default();
        let choice = agent
            .choose(
                &view,
                &catalog,
                &SearchBudget {
                    max_candidates: 512,
                    cancelled: &cancel,
                },
            )
            .unwrap();
        assert!(agent.last_report().used_fallback);
        assert!(view.legal_actions.iter().any(|a| a.action_id == choice));
        let mut rng = Sampler(1);
        let mut pool = vec![CardId::from("CS2_182")];
        assert_eq!(rng.card(&mut pool), Some("CS2_182".into()));
        assert_eq!(rng.card(&mut pool), None);
    }

    #[test]
    fn node_limits_cancellation_fallback_and_repeatable_choices() {
        let (content, game) = opening();
        let view = game.observe(game.active_player());
        let before = game.full_information_digest();
        let cancel = AtomicBool::new(false);
        let mut agent = SearchAgent::default();
        for limit in [0, 1, 2, 7, 32, 128, 512] {
            let budget = SearchBudget {
                max_candidates: limit,
                cancelled: &cancel,
            };
            let first = agent.choose(&view, &content, &budget).unwrap();
            let report = agent.last_report().clone();
            assert!(view.legal_actions.iter().any(|a| a.action_id == first));
            assert!(report.nodes <= limit);
            assert_eq!(agent.choose(&view, &content, &budget), Some(first));
            if limit == 0 {
                assert!(report.used_fallback);
            }
            if limit == 512 {
                assert!(!report.used_fallback);
                assert!(report.samples > 0);
            }
        }
        assert_eq!(game.full_information_digest(), before);
        cancel.store(true, Ordering::Relaxed);
        assert_eq!(
            agent.choose(
                &view,
                &content,
                &SearchBudget {
                    max_candidates: 512,
                    cancelled: &cancel
                }
            ),
            None
        );
        assert!(agent.last_report().cancelled);
    }
    #[test]
    fn hundred_search_against_baseline_matches_finish_without_illegal_actions() {
        let content = Arc::new(game_content::classic_slice().unwrap());
        let cancel = AtomicBool::new(false);
        let mut used_search = 0;
        for seed in 0..100 {
            let mut game = Game::new(
                content.clone(),
                GameConfig {
                    seed,
                    classes: [Class::Mage, Class::Warrior],
                    decks: [
                        game_content::fixed_deck(Class::Mage).unwrap(),
                        game_content::fixed_deck(Class::Warrior).unwrap(),
                    ],
                },
            )
            .unwrap();
            let mut search = SearchAgent::new(SearchConfig {
                depth: 2,
                beam: 3,
                samples: 2,
            });
            let mut baseline = HeuristicAgent;
            for _ in 0..1500 {
                if game.phase() == Phase::Finished {
                    break;
                }
                let actor = if game.phase() == Phase::Mulligan {
                    PlayerId::ALL
                        .into_iter()
                        .find(|p| {
                            game.legal_actions(*p)
                                .iter()
                                .any(|a| matches!(a.action, Action::Mulligan { .. }))
                        })
                        .unwrap()
                } else {
                    game.active_player()
                };
                let view = game.observe(actor);
                let budget = SearchBudget {
                    max_candidates: 48,
                    cancelled: &cancel,
                };
                let id = if actor == PlayerId::ALL[(seed % 2) as usize] {
                    let id = search.choose(&view, &content, &budget);
                    if !search.last_report().used_fallback {
                        used_search += 1;
                    }
                    id
                } else {
                    baseline.choose(&view, &content, &budget)
                }
                .unwrap();
                let action = view
                    .legal_actions
                    .iter()
                    .find(|a| a.action_id == id)
                    .unwrap()
                    .action
                    .clone();
                game.apply(
                    actor,
                    ActionRequest {
                        expected_revision: view.revision,
                        action,
                    },
                )
                .unwrap();
            }
            assert_eq!(game.phase(), Phase::Finished, "seed {seed}");
        }
        assert!(used_search > 100);
    }
    #[test]
    fn legal_battlecry_summon_rebuilds_both_views_and_searches_with_generated_tokens() {
        for (catalog, id) in [
            (game_content::classic_battlecry_summon().unwrap(), "CS2_196"),
            (game_content::classic_battlecry_summon().unwrap(), "EX1_025"),
            (
                game_content::tgt_battlecry_summon_bodies().unwrap(),
                "EX1_506",
            ),
            (
                game_content::tgt_battlecry_summon_bodies().unwrap(),
                "CS2_151",
            ),
        ] {
            assert_legal_summon_views(Arc::new(catalog), id);
        }
    }
    fn assert_legal_summon_views(catalog: Arc<ContentCatalog>, id: &str) {
        let classes = [Class::Mage, Class::Warrior];
        let decks = classes.map(|class| {
            let mut deck: Vec<CardId> = vec![id.into(), id.into()];
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancel = AtomicBool::new(false);
        for seed in 0..64 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut summoned = false;
            let mut observed = [false; 2];
            for _ in 0..80 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if summoned {
                    for sample in 0..2 {
                        let hidden = hypothesis(&view, &catalog, sample).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, hidden)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancel,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    observed[actor.index()] = true;
                    if observed == [true, true] {
                        return;
                    }
                }
                let action=view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==id))).map(|a|{summoned=true;a.action.clone()}).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal generated-token checkpoint");
    }
    #[test]
    fn legal_frostwolf_keeps_historical_buff_after_other_friendly_dies_in_both_views() {
        let catalog = Arc::new(game_content::tgt_frostwolf().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &[
                    "CS2_231", "CS2_231", "CS2_226", "CS2_226", "EX1_400", "EX1_400",
                ]
            } else {
                &[]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancel = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage == 3 {
                    let b = &view.players[0].board;
                    assert_eq!(b.len(), 1);
                    assert_eq!((b[0].attack, b[0].health, b[0].max_health), (5, 4, 5));
                    for seed in 0..2 {
                        let hidden = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, hidden)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancel,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    seen[actor.index()] = true;
                    if seen == [true, true] {
                        return;
                    }
                }
                let wanted = match stage {
                    0 => "CS2_231",
                    1 => "CS2_226",
                    2 => "EX1_400",
                    _ => "",
                };
                let action = if actor == PlayerId::One {
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|{stage+=1;a.action.clone()}).unwrap_or(Action::EndTurn)
                } else {
                    Action::EndTurn
                };
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal Frostwolf historical buff checkpoint");
    }
    #[test]
    fn legal_raider_uses_damaged_gorehowl_and_keeps_bonus_after_weapon_replacement() {
        let catalog = Arc::new(game_content::tgt_bloodsail_raider().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &[
                    "EX1_411", "EX1_411", "NEW1_018", "NEW1_018", "CS2_106", "CS2_106",
                ]
            } else {
                &["CS2_231", "CS2_231"]
            };
            let mut deck: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while deck.len() < 30
                    && deck.iter().filter(|id| **id == c.card_id).count()
                        < usize::from(c.max_copies)
                {
                    deck.push(c.card_id.clone());
                }
            }
            deck
        });
        let cancel = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage == 4 {
                    assert_eq!(view.players[0].board[0].attack, 8);
                    assert_eq!(view.players[0].weapon.as_ref().unwrap().attack, 3);
                    for seed in 0..2 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancel,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    seen[actor.index()] = true;
                    if seen == [true, true] {
                        return;
                    }
                }
                let action = if actor == PlayerId::Two {
                    if view.players[1].board.is_empty() {
                        view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS2_231"))).map(|a|a.action.clone()).unwrap_or(Action::EndTurn)
                    } else {
                        Action::EndTurn
                    }
                } else if stage == 1 {
                    view.legal_actions
                        .iter()
                        .find(|a| {
                            matches!(
                                a.action,
                                Action::Attack {
                                    attacker: Target::Hero(PlayerId::One),
                                    defender: Target::Minion(_)
                                }
                            )
                        })
                        .map(|a| {
                            stage = 2;
                            a.action.clone()
                        })
                        .unwrap_or(Action::EndTurn)
                } else {
                    let wanted = match stage {
                        0 => "EX1_411",
                        2 => "NEW1_018",
                        3 => "CS2_106",
                        _ => "",
                    };
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|{stage+=1;a.action.clone()}).unwrap_or(Action::EndTurn)
                };
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal Raider current-weapon snapshot checkpoint");
    }
    #[test]
    fn legal_deckhand_weapon_break_removes_charge_and_rebuilds_both_active_views() {
        let catalog = Arc::new(game_content::tgt_deckhand().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &["CS2_146", "CS2_146", "CS2_106", "CS2_106"]
            } else {
                &[]
            };
            let mut d: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancel = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            let mut charged = false;
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage >= 3 {
                    let body = &view.players[0].board[0];
                    if stage == 3 {
                        assert_eq!(actor, PlayerId::One);
                        assert!(body.can_attack);
                        assert!(!body.summoning_sick);
                        charged = true;
                    }
                    if stage == 4 && actor == PlayerId::One {
                        assert!(view.players[0].weapon.is_none());
                        assert!(!body.can_attack);
                        assert!(body.summoning_sick);
                        let mut bad = view.clone();
                        bad.players[0].board[0].summoning_sick = false;
                        let h = hypothesis(&bad, &catalog, 1).unwrap();
                        assert!(Game::from_hypothesis(catalog.clone(), &bad, h).is_err());
                    }
                    for seed in 0..2 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancel,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    if stage == 4 {
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            assert!(charged);
                            return;
                        }
                    }
                }
                let action = if actor != PlayerId::One {
                    Action::EndTurn
                } else if stage == 1 || stage == 3 {
                    view.legal_actions
                        .iter()
                        .find(|a| {
                            matches!(
                                a.action,
                                Action::Attack {
                                    attacker: Target::Hero(PlayerId::One),
                                    defender: Target::Hero(PlayerId::Two)
                                }
                            )
                        })
                        .map(|a| {
                            stage += 1;
                            a.action.clone()
                        })
                        .unwrap_or(Action::EndTurn)
                } else if stage == 2 && view.players[0].hero_attacks_used > 0 {
                    Action::EndTurn
                } else {
                    let wanted = match stage {
                        0 => "CS2_106",
                        2 => "CS2_146",
                        _ => "",
                    };
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|{stage+=1;a.action.clone()}).unwrap_or(Action::EndTurn)
                };
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal conditional charge toggle checkpoint");
    }
    #[test]
    fn legal_corsair_partial_then_last_deathsbite_durability_rebuilds_and_searches_both_views() {
        let catalog = Arc::new(game_content::tgt_corsair().unwrap());
        let classes = [Class::Warrior; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = ["NEW1_025", "NEW1_025", "FP1_021", "CS2_231", "CS2_231"]
                .into_iter()
                .map(Into::into)
                .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancel = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            let mut prepared_weapon = false;
            let mut prepared_minion = false;
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage > 0 {
                    if stage == 1 {
                        assert_eq!(view.players[1].weapon.as_ref().unwrap().durability, 1);
                    } else {
                        assert!(view.players[1].weapon.is_none());
                        assert_eq!(view.players[0].board.len(), 2);
                        assert!(view.players[0]
                            .board
                            .iter()
                            .all(|m| m.card_id.0 == "NEW1_025" && m.health == 1));
                        assert_eq!(
                            view.minions_died_this_turn,
                            if actor == PlayerId::One { 1 } else { 0 }
                        );
                    }
                    for seed in 0..2 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancel,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    if stage == 2 {
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    }
                }
                let wanted = if actor == PlayerId::Two {
                    if !prepared_weapon {
                        "FP1_021"
                    } else if !prepared_minion {
                        "CS2_231"
                    } else {
                        ""
                    }
                } else if stage < 2
                    && prepared_weapon
                    && prepared_minion
                    && (stage == 1
                        || view
                            .hand
                            .iter()
                            .filter(|c| c.card_id.0 == "NEW1_025")
                            .count()
                            == 2)
                {
                    "NEW1_025"
                } else {
                    ""
                };
                let action=view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted))).map(|a|{if actor==PlayerId::One{stage+=1;}else if wanted=="FP1_021"{prepared_weapon=true;}else{prepared_minion=true;}a.action.clone()}).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal Corsair durability and deathrattle checkpoint");
    }
    #[test]
    fn legal_dread_corsair_weapon_break_reprices_hand_and_rejects_forged_cost() {
        let catalog = Arc::new(game_content::tgt_dread_corsair().unwrap());
        let classes = [Class::Warrior, Class::Mage];
        let decks = classes.map(|class| {
            let wanted: &[&str] = if class == Class::Warrior {
                &["NEW1_022", "NEW1_022", "CS2_106", "CS2_106"]
            } else {
                &[]
            };
            let mut d: Vec<CardId> = wanted.iter().map(|id| (*id).into()).collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancel = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..80 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage > 0 {
                    if actor == PlayerId::One {
                        let c = view
                            .hand
                            .iter()
                            .find(|c| c.card_id.0 == "NEW1_022")
                            .unwrap();
                        assert_eq!(c.cost, if stage == 3 { 4 } else { 1 });
                        let mut bad = view.clone();
                        bad.hand
                            .iter_mut()
                            .find(|c| c.card_id.0 == "NEW1_022")
                            .unwrap()
                            .cost = 0;
                        let h = hypothesis(&bad, &catalog, 1).unwrap();
                        assert!(Game::from_hypothesis(catalog.clone(), &bad, h).is_err());
                    }
                    for seed in 0..2 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancel,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    if stage == 3 {
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    }
                }
                let action = if actor != PlayerId::One {
                    Action::EndTurn
                } else if stage == 1 || stage == 2 {
                    view.legal_actions
                        .iter()
                        .find(|a| {
                            matches!(
                                a.action,
                                Action::Attack {
                                    attacker: Target::Hero(PlayerId::One),
                                    defender: Target::Hero(PlayerId::Two)
                                }
                            )
                        })
                        .map(|a| {
                            stage += 1;
                            a.action.clone()
                        })
                        .unwrap_or(Action::EndTurn)
                } else if stage == 0 && view.hand.iter().any(|c| c.card_id.0 == "NEW1_022") {
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS2_106"))).map(|a|{stage=1;a.action.clone()}).unwrap_or(Action::EndTurn)
                } else {
                    Action::EndTurn
                };
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal dynamic weapon discount checkpoint");
    }
    #[test]
    fn watcher_valuation_keeps_defensive_value_and_restores_active_threat_after_silence() {
        let e: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-0.54-giants.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(e["payload"]["replay"].clone()).unwrap();
        let catalog = Arc::new(game_content::tgt_watcher().unwrap());
        let mut g = Game::new(catalog.clone(), replay.config).unwrap();
        for step in replay.steps {
            g.apply(step.actor, step.request).unwrap();
        }
        let mut view = g.observe(PlayerId::One);
        // Public fixture variants isolate valuation rather than authority state.
        let m = &mut view.players[0].board[0];
        m.card_id = "EX1_045".into();
        m.attack = 4;
        m.health = 5;
        m.max_health = 5;
        m.silenced = false;
        let restricted = evaluate(&view, &catalog, PlayerId::One);
        let mut empty = view.clone();
        empty.players[0].board.remove(0);
        assert!(restricted > evaluate(&empty, &catalog, PlayerId::One));
        view.players[0].board[0].silenced = true;
        assert!(evaluate(&view, &catalog, PlayerId::One) > restricted);
    }
    fn heroic_strike_ready_game() -> (Arc<ContentCatalog>, Game) {
        ready_spell_game(
            Arc::new(game_content::tgt_heroic_strike().unwrap()),
            "CS2_105",
        )
    }
    fn ready_spell_game(catalog: Arc<ContentCatalog>, spell: &str) -> (Arc<ContentCatalog>, Game) {
        let classes = [Class::Warrior; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = vec![spell.into(), spell.into()];
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..50 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let v = g.observe(actor);
                if actor == PlayerId::One
                    && v.players[0].mana >= 4
                    && v.hand.iter().filter(|c| c.card_id.0 == spell).count() == 2
                {
                    return (catalog, g);
                }
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::EndTurn,
                    },
                )
                .unwrap();
            }
        }
        panic!("no legal bounded spell case for {spell}")
    }
    #[test]
    fn legal_heroic_strike_stack_and_expiry_rebuild_search_and_use_full_unarmed_damage() {
        let (catalog, mut g) = heroic_strike_ready_game();
        let cancelled = AtomicBool::new(false);
        for amount in [4, 8] {
            let v = g.observe(PlayerId::One);
            let action=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS2_105"))).unwrap().action.clone();
            g.apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action,
                },
            )
            .unwrap();
            let v = g.observe(PlayerId::One);
            assert_eq!(v.players[0].hero_attack_bonus, amount);
            assert_eq!(
                g.observe(PlayerId::Two).players[0].hero_attack_bonus,
                amount
            );
            assert_eq!(character(&v, Target::Hero(PlayerId::One)).2, amount);
            let h = hypothesis(&v, &catalog, 1).unwrap();
            assert_eq!(
                Game::from_hypothesis(catalog.clone(), &v, h)
                    .unwrap()
                    .observe(PlayerId::One),
                v
            );
            let mut agent = SearchAgent::default();
            let choice = agent.choose(
                &v,
                &catalog,
                &SearchBudget {
                    max_candidates: 64,
                    cancelled: &cancelled,
                },
            );
            assert!(v.legal_actions.iter().any(|a| Some(a.action_id) == choice));
            assert!(!agent.last_report().used_fallback);
        }
        let v = g.observe(PlayerId::One);
        let attack = Action::Attack {
            attacker: Target::Hero(PlayerId::One),
            defender: Target::Hero(PlayerId::Two),
        };
        let hp = v.players[1].health;
        g.apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: attack,
            },
        )
        .unwrap();
        assert_eq!(g.observe(PlayerId::One).players[1].health, hp - 8);
        g.apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::EndTurn,
            },
        )
        .unwrap();
        let v = g.observe(PlayerId::Two);
        assert_eq!(v.players[0].hero_attack_bonus, 0);
        let h = hypothesis(&v, &catalog, 1).unwrap();
        assert_eq!(
            Game::from_hypothesis(catalog, &v, h)
                .unwrap()
                .observe(PlayerId::Two),
            v
        );
    }
    #[test]
    fn heroic_strike_forged_bonus_is_rejected_and_frozen_or_spent_hero_has_no_immediate_buff_value()
    {
        let (catalog, g) = heroic_strike_ready_game();
        let v = g.observe(PlayerId::One);
        for (owner, bonus) in [(0, 12), (0, 2), (1, 4)] {
            let mut bad = v.clone();
            bad.players[owner].hero_attack_bonus = bonus;
            let h = hypothesis(&bad, &catalog, 1).unwrap();
            assert!(Game::from_hypothesis(catalog.clone(), &bad, h).is_err());
        }
        let effect = EffectOp::GainHeroAttackThisTurn { amount: 4 };
        assert!(effect_score(&v, &effect, None) > 0.);
        let mut spent = v.clone();
        spent.players[0].hero_attacks_used = 1;
        assert_eq!(effect_score(&spent, &effect, None), 0.);
        spent.players[0].hero_attacks_used = 0;
        spent.players[0].frozen = true;
        assert_eq!(effect_score(&spent, &effect, None), 0.);
        let mut lethal = v.clone();
        lethal.players[1].health = 4;
        assert_eq!(effect_score(&lethal, &effect, None), 1e6);
    }
    #[test]
    fn heroic_strike_negative_gorehowl_debt_is_public_rebuildable_and_bounded() {
        let (catalog, mut g) = heroic_strike_ready_game();
        let before = g.observe(PlayerId::One);
        let action=before.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if before.hand.iter().any(|c|c.handle==card&&c.card_id.0=="CS2_105"))).unwrap().action.clone();
        g.apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action,
            },
        )
        .unwrap();
        let mut view = g.observe(PlayerId::One);
        view.players[0].weapon = Some(WeaponView {
            upgrades: 0,
            card_id: "EX1_411".into(),
            attack: 0,
            attack_deficit: 1,
            durability: 1,
            play_order: 1,
        });
        view.players[0].hero_attack_bonus = 4;
        let h = hypothesis(&view, &catalog, 1).unwrap();
        let sim = Game::from_hypothesis(catalog.clone(), &view, h).unwrap();
        assert_eq!(sim.observe(PlayerId::One), view);
        assert_eq!(character(&view, Target::Hero(PlayerId::One)).2, 4);
        for (attack, deficit) in [(0, 3), (1, 1)] {
            let mut bad = view.clone();
            let w = bad.players[0].weapon.as_mut().unwrap();
            w.attack = attack;
            w.attack_deficit = deficit;
            let h = hypothesis(&bad, &catalog, 1).unwrap();
            assert!(Game::from_hypothesis(catalog.clone(), &bad, h).is_err());
        }
    }
    fn upgraded_game() -> (Arc<ContentCatalog>, Game) {
        let (catalog, mut g) =
            ready_spell_game(Arc::new(game_content::tgt_upgrade().unwrap()), "EX1_409");
        for expected in [(1, 3, 0), (2, 4, 1)] {
            let v = g.observe(PlayerId::One);
            let action=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_409"))).unwrap().action.clone();
            g.apply(
                PlayerId::One,
                ActionRequest {
                    expected_revision: g.revision(),
                    action,
                },
            )
            .unwrap();
            let v = g.observe(PlayerId::One);
            let w = v.players[0].weapon.as_ref().unwrap();
            assert_eq!((w.attack, w.durability, w.upgrades), expected);
            let h = hypothesis(&v, &catalog, 1).unwrap();
            assert_eq!(
                Game::from_hypothesis(catalog.clone(), &v, h)
                    .unwrap()
                    .observe(PlayerId::One),
                v
            );
        }
        (catalog, g)
    }
    #[test]
    fn legal_upgrade_generated_weapon_and_permanent_stats_rebuild_search_and_reject_forgery() {
        let (catalog, mut g) = upgraded_game();
        let v = g.observe(PlayerId::One);
        assert_eq!(upgrade_score(&v, &catalog, &"EX1_409t".into()), 7.);
        for (attack, durability, upgrades) in [(2, 4, 3), (3, 4, 1), (2, 5, 1), (3, 5, 2)] {
            let mut bad = v.clone();
            let w = bad.players[0].weapon.as_mut().unwrap();
            w.attack = attack;
            w.durability = durability;
            w.upgrades = upgrades;
            let h = hypothesis(&bad, &catalog, 1).unwrap();
            assert!(Game::from_hypothesis(catalog.clone(), &bad, h).is_err());
        }
        let cancelled = AtomicBool::new(false);
        let mut agent = SearchAgent::default();
        let choice = agent.choose(
            &v,
            &catalog,
            &SearchBudget {
                max_candidates: 64,
                cancelled: &cancelled,
            },
        );
        assert!(v.legal_actions.iter().any(|a| Some(a.action_id) == choice));
        assert!(!agent.last_report().used_fallback);
        g.apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action: Action::EndTurn,
            },
        )
        .unwrap();
        let v = g.observe(PlayerId::Two);
        let h = hypothesis(&v, &catalog, 1).unwrap();
        assert_eq!(
            Game::from_hypothesis(catalog, &v, h)
                .unwrap()
                .observe(PlayerId::Two),
            v
        );
    }
    #[test]
    fn upgrade_public_bonus_and_negative_gorehowl_debt_rebuild_without_guessing_displayed_zero() {
        let (catalog, g) = upgraded_game();
        let mut v = g.observe(PlayerId::One);
        v.players[0].weapon = Some(WeaponView {
            card_id: "EX1_411".into(),
            attack: 0,
            attack_deficit: 1,
            upgrades: 1,
            durability: 2,
            play_order: 1,
        });
        v.players[0].hero_attack_bonus = 4;
        let h = hypothesis(&v, &catalog, 1).unwrap();
        assert_eq!(
            Game::from_hypothesis(catalog.clone(), &v, h)
                .unwrap()
                .observe(PlayerId::One),
            v
        );
        assert_eq!(upgrade_score(&v, &catalog, &"EX1_409t".into()), 0.);
        v.players[0].weapon.as_mut().unwrap().attack_deficit = 0;
        assert!(upgrade_score(&v, &catalog, &"EX1_409t".into()) > 0.);
    }
    #[test]
    fn legal_warsong_low_attack_grant_and_high_attack_raider_rebuild_and_search_both_turns() {
        let catalog = Arc::new(game_content::tgt_warsong().unwrap());
        let classes = [Class::Warrior; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = [
                "EX1_084", "EX1_084", "CS2_231", "CS2_231", "CS2_106", "CS2_106", "NEW1_018",
                "NEW1_018",
            ]
            .into_iter()
            .map(Into::into)
            .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..80 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let v = g.observe(actor);
                if stage >= 2 {
                    let w = v.players[0]
                        .board
                        .iter()
                        .find(|m| m.card_id.0 == "CS2_231")
                        .unwrap();
                    assert!(w.granted_charge);
                    assert_eq!(w.attack, 1);
                    let h = hypothesis(&v, &catalog, 1).unwrap();
                    assert_eq!(
                        Game::from_hypothesis(catalog.clone(), &v, h)
                            .unwrap()
                            .observe(actor),
                        v
                    );
                    let mut agent = SearchAgent::default();
                    let choice = agent.choose(
                        &v,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(v.legal_actions.iter().any(|a| Some(a.action_id) == choice));
                    assert!(!agent.last_report().used_fallback);
                    if stage == 4 {
                        let r = v.players[0]
                            .board
                            .iter()
                            .find(|m| m.card_id.0 == "NEW1_018")
                            .unwrap();
                        assert_eq!(r.attack, 5);
                        assert!(!r.granted_charge);
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    }
                }
                let desired = ["EX1_084", "CS2_231", "CS2_106", "NEW1_018"].get(stage);
                let play = if actor == PlayerId::One {
                    desired.and_then(|id|v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,position,..}if position.is_none_or(|p|usize::from(p)==v.players[0].board.len())&&v.hand.iter().any(|c|c.handle==card&&c.card_id.0==*id))))
                } else {
                    None
                };
                let action = play
                    .map(|a| {
                        stage += 1;
                        a.action.clone()
                    })
                    .unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no bounded legal Warsong sequence")
    }
    #[test]
    fn warsong_heuristic_uses_post_battlecry_attack_and_silenced_source_has_no_grant_value() {
        let (catalog, mut g) =
            ready_spell_game(Arc::new(game_content::tgt_warsong().unwrap()), "EX1_084");
        let v = g.observe(PlayerId::One);
        let action=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if v.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_084"))).unwrap().action.clone();
        g.apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action,
            },
        )
        .unwrap();
        let mut v = g.observe(PlayerId::One);
        let raider = catalog.card(&"NEW1_018".into()).unwrap();
        assert!(warsong_summon_value(&v, &catalog, raider) > 0.);
        assert_eq!(
            warsong_summon_value(&v, &catalog, catalog.card(&"CS2_226".into()).unwrap()),
            0.
        );
        v.players[0].weapon = Some(WeaponView {
            card_id: "CS2_106".into(),
            attack: 3,
            durability: 2,
            attack_deficit: 0,
            upgrades: 0,
            play_order: 2,
        });
        assert_eq!(warsong_summon_value(&v, &catalog, raider), 0.);
        v.players[0].weapon = None;
        v.players[0].board[0].silenced = true;
        assert_eq!(warsong_summon_value(&v, &catalog, raider), 0.);
    }
    #[test]
    fn legal_watcher_aged_cannot_attack_then_owl_silence_rebuilds_and_searches() {
        let catalog = Arc::new(game_content::tgt_watcher().unwrap());
        let classes = [Class::Mage; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = ["EX1_045", "EX1_045", "CS2_203", "CS2_203"]
                .into_iter()
                .map(Into::into)
                .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut aged = false;
            let mut seen = [false; 2];
            for _ in 0..80 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage > 0 {
                    let m = view.players[0]
                        .board
                        .iter()
                        .find(|m| m.card_id.0 == "EX1_045")
                        .unwrap();
                    if stage == 1 {
                        assert!(!m.can_attack);
                    } else {
                        assert!(m.silenced);
                        if actor == PlayerId::One {
                            assert!(m.can_attack);
                        }
                    }
                    let h = hypothesis(&view, &catalog, 1).unwrap();
                    assert_eq!(
                        Game::from_hypothesis(catalog.clone(), &view, h)
                            .unwrap()
                            .observe(actor),
                        view
                    );
                    let mut agent = SearchAgent::default();
                    let choice = agent.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!agent.last_report().used_fallback);
                    if stage == 2 {
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            assert!(aged);
                            return;
                        }
                    }
                }
                let desired = if actor == PlayerId::One && stage == 0 {
                    Some(("EX1_045", None))
                } else if actor == PlayerId::One
                    && stage == 1
                    && !view.players[0].board[0].summoned_this_turn
                {
                    aged = true;
                    Some((
                        "CS2_203",
                        Some(Target::Minion(view.players[0].board[0].handle)),
                    ))
                } else {
                    None
                };
                let action=desired.and_then(|(id,t)|view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target,..}if target==t&&view.hand.iter().any(|c|c.handle==card&&c.card_id.0==id)))).map(|a|{stage+=1;a.action.clone()}).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no bounded legal Watcher/silence case");
    }
    #[test]
    fn legal_coldlight_both_draw_counts_and_fair_rebuild_search_for_both_actors() {
        let catalog = Arc::new(game_content::tgt_coldlight().unwrap());
        let classes = [Class::Mage; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = vec!["EX1_050".into(), "EX1_050".into()];
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut played = false;
            let mut seen = [false; 2];
            for _ in 0..60 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if played {
                    let h = hypothesis(&view, &catalog, 1).unwrap();
                    assert_eq!(
                        Game::from_hypothesis(catalog.clone(), &view, h)
                            .unwrap()
                            .observe(actor),
                        view
                    );
                    let mut agent = SearchAgent::default();
                    let chosen = agent.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == chosen));
                    assert!(!agent.last_report().used_fallback);
                    seen[actor.index()] = true;
                    if seen == [true, true] {
                        return;
                    }
                }
                let play = if !played {
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0=="EX1_050"))).map(|a|a.action.clone())
                } else {
                    None
                };
                let action = play.clone().unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
                if play.is_some() {
                    let after = g.observe(actor);
                    for p in PlayerId::ALL {
                        assert_eq!(
                            after.players[p.index()].deck_count,
                            view.players[p.index()].deck_count - 2
                        );
                        assert_eq!(
                            after.players[p.index()].hand_count,
                            (view.players[p.index()].hand_count + 2 - usize::from(p == actor))
                                .min(10)
                        );
                    }
                    played = true;
                }
            }
        }
        panic!("no bounded legal Coldlight checkpoint");
    }
    #[test]
    fn legal_mountain_giant_hand_play_and_draw_reprice_and_rebuild_both_views() {
        let catalog = Arc::new(game_content::tgt_mountain_giant().unwrap());
        let classes = [Class::Mage; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = [
                "EX1_105", "EX1_105", "CS2_231", "CS2_231", "CS2_023", "CS2_023",
            ]
            .into_iter()
            .map(Into::into)
            .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancelled = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut initial_cost = 0;
            let mut seen = [false; 2];
            for _ in 0..70 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage > 0 {
                    if actor == PlayerId::One {
                        let mountain = view.hand.iter().find(|c| c.card_id.0 == "EX1_105").unwrap();
                        assert_eq!(mountain.cost, initial_cost + u8::from(stage == 1));
                        let mut forged = view.clone();
                        forged
                            .hand
                            .iter_mut()
                            .find(|c| c.handle == mountain.handle)
                            .unwrap()
                            .cost = 0;
                        assert!(Game::from_hypothesis(
                            catalog.clone(),
                            &forged,
                            hypothesis(&forged, &catalog, 1).unwrap()
                        )
                        .is_err());
                    }
                    for sample in 0..2 {
                        let h = hypothesis(&view, &catalog, sample).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut agent = SearchAgent::default();
                    let choice = agent.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancelled,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!agent.last_report().used_fallback);
                    if stage == 2 {
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    }
                }
                let desired = if actor == PlayerId::One {
                    if stage == 0
                        && view.players[0].mana >= 3
                        && ["EX1_105", "CS2_231", "CS2_023"]
                            .iter()
                            .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
                    {
                        Some("CS2_231")
                    } else if stage == 1 {
                        Some("CS2_023")
                    } else {
                        None
                    }
                } else {
                    None
                };
                let action=desired.and_then(|id|view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==id)))).map(|a|{if stage==0{initial_cost=view.hand.iter().find(|c|c.card_id.0=="EX1_105").unwrap().cost;}stage+=1;a.action.clone()}).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no bounded legal Mountain Giant play/draw setup");
    }
    #[test]
    fn legal_giants_self_damage_healing_and_board_costs_rebuild_both_views() {
        let catalog = Arc::new(game_content::tgt_giants().unwrap());
        let classes = [Class::Mage; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = [
                "EX1_620", "EX1_620", "EX1_586", "EX1_586", "CS2_029", "CS2_029", "CS2_231",
                "CS2_231", "EX1_011", "EX1_011",
            ]
            .into_iter()
            .map(Into::into)
            .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancel = AtomicBool::new(false);
        for seed in 0..512 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..70 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage > 0 {
                    if actor == PlayerId::One {
                        let molten = view.hand.iter().find(|c| c.card_id.0 == "EX1_620").unwrap();
                        let sea = view.hand.iter().find(|c| c.card_id.0 == "EX1_586").unwrap();
                        assert_eq!(
                            molten.cost,
                            if stage == 1 {
                                20
                            } else if stage == 2 {
                                14
                            } else {
                                16
                            }
                        );
                        assert_eq!(sea.cost, if stage < 3 { 9 } else { 8 });
                        let mut bad = view.clone();
                        bad.hand
                            .iter_mut()
                            .find(|c| c.handle == molten.handle)
                            .unwrap()
                            .cost = 0;
                        assert!(Game::from_hypothesis(
                            catalog.clone(),
                            &bad,
                            hypothesis(&bad, &catalog, 1).unwrap()
                        )
                        .is_err());
                    }
                    for sample in 0..2 {
                        let h = hypothesis(&view, &catalog, sample).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut agent = SearchAgent::default();
                    let chosen = agent.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancel,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == chosen));
                    assert!(!agent.last_report().used_fallback);
                    if stage == 3 {
                        seen[actor.index()] = true;
                        if seen == [true, true] {
                            return;
                        }
                    }
                }
                let desired = if actor == PlayerId::One {
                    if stage == 0
                        && view.players[0].mana >= 5
                        && ["EX1_620", "EX1_586", "CS2_029", "CS2_231", "EX1_011"]
                            .iter()
                            .all(|id| view.hand.iter().any(|c| c.card_id.0 == *id))
                    {
                        Some("CS2_231")
                    } else if stage == 1 {
                        Some("CS2_029")
                    } else if stage == 2 {
                        Some("EX1_011")
                    } else {
                        None
                    }
                } else {
                    None
                };
                let action=desired.and_then(|id|view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==id)&&(id=="CS2_231"||target==Some(Target::Hero(PlayerId::One)))))).map(|a|{stage+=1;a.action.clone()}).unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no bounded legal giant dynamic-cost scenario");
    }
    #[test]
    fn legal_questing_mixed_card_play_bonuses_rebuild_both_views_and_search() {
        let catalog = Arc::new(game_content::tgt_questing().unwrap());
        let classes = [Class::Warrior; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = [
                "EX1_044", "EX1_044", "CS2_106", "CS2_106", "CS2_231", "CS2_231", "EX1_607",
                "EX1_607",
            ]
            .into_iter()
            .map(Into::into)
            .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        let cancel = AtomicBool::new(false);
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            let mut seen = [false; 2];
            for _ in 0..100 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let view = g.observe(actor);
                if stage == 4 {
                    let q = view.players[0]
                        .board
                        .iter()
                        .find(|m| m.card_id.0 == "EX1_044")
                        .unwrap();
                    assert_eq!((q.attack, q.health, q.max_health), (7, 4, 5));
                    for seed in 0..2 {
                        let h = hypothesis(&view, &catalog, seed).unwrap();
                        assert_eq!(
                            Game::from_hypothesis(catalog.clone(), &view, h)
                                .unwrap()
                                .observe(actor),
                            view
                        );
                    }
                    let mut search = SearchAgent::default();
                    let choice = search.choose(
                        &view,
                        &catalog,
                        &SearchBudget {
                            max_candidates: 64,
                            cancelled: &cancel,
                        },
                    );
                    assert!(view
                        .legal_actions
                        .iter()
                        .any(|a| Some(a.action_id) == choice));
                    assert!(!search.last_report().used_fallback);
                    seen[actor.index()] = true;
                    if seen == [true, true] {
                        return;
                    }
                }
                let wanted = match stage {
                    0 => "EX1_044",
                    1 => "CS2_106",
                    2 => "CS2_231",
                    3 => "EX1_607",
                    _ => "",
                };
                let q = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_044")
                    .map(|m| Target::Minion(m.handle));
                let action = if actor == PlayerId::One {
                    view.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target,..}if view.hand.iter().any(|c|c.handle==card&&c.card_id.0==wanted)&&(stage!=3||target==q))).map(|a|{stage+=1;a.action.clone()}).unwrap_or(Action::EndTurn)
                } else {
                    Action::EndTurn
                };
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
            }
        }
        panic!("no mixed-card Questing checkpoint");
    }
    #[test]
    fn actual_user_charge_transfer_new_profile_rebuilds_control_marker_and_searches() {
        let envelope: serde_json::Value = serde_json::from_str(include_str!(
            "../../game-storage/tests/fixtures/desktop-user-0.53-charge-transfer-save.json"
        ))
        .unwrap();
        let replay: game_engine::FullReplay =
            serde_json::from_value(envelope["payload"]["replay"].clone()).unwrap();
        let cancel = AtomicBool::new(false);
        for catalog in [
            game_content::tgt_control_charge_fix().unwrap(),
            game_content::tgt_questing_control_fix().unwrap(),
        ] {
            let catalog = Arc::new(catalog);
            let mut g = Game::new(catalog.clone(), replay.config.clone()).unwrap();
            for step in replay.steps.iter().take(46) {
                g.apply(step.actor, step.request.clone()).unwrap();
            }
            for stage in 0..3 {
                let actor = g.active_player();
                let view = g.observe(actor);
                let grom = view.players[0]
                    .board
                    .iter()
                    .find(|m| m.card_id.0 == "EX1_414")
                    .unwrap();
                if stage == 0 {
                    assert!(grom.can_attack && grom.control_changed_this_turn);
                    assert_eq!(grom.attacks_used, 0);
                }
                if stage == 1 {
                    assert!(!grom.can_attack);
                    assert_eq!(grom.attacks_used, 1);
                }
                if stage == 2 {
                    assert!(!grom.control_changed_this_turn);
                    assert_eq!(grom.attacks_used, 0);
                }
                for seed in 0..3 {
                    let h = hypothesis(&view, &catalog, seed).unwrap();
                    assert_eq!(
                        Game::from_hypothesis(catalog.clone(), &view, h)
                            .unwrap()
                            .observe(actor),
                        view
                    );
                }
                let mut search = SearchAgent::default();
                let choice = search.choose(
                    &view,
                    &catalog,
                    &SearchBudget {
                        max_candidates: 256,
                        cancelled: &cancel,
                    },
                );
                assert!(view
                    .legal_actions
                    .iter()
                    .any(|a| Some(a.action_id) == choice));
                assert!(!search.last_report().used_fallback);
                if stage == 0 {
                    let a=view.legal_actions.iter().find(|a|matches!(a.action,Action::Attack{attacker:Target::Minion(h),..}if h==grom.handle)).unwrap().action.clone();
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action: a,
                        },
                    )
                    .unwrap();
                } else if stage == 1 {
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action: Action::EndTurn,
                        },
                    )
                    .unwrap();
                }
            }
        }
    }
    fn ready_commanding_game() -> (Arc<ContentCatalog>, Game) {
        let catalog = Arc::new(game_content::tgt_commanding_shout().unwrap());
        let classes = [Class::Warrior; 2];
        let decks = classes.map(|class| {
            let mut d: Vec<CardId> = [
                "NEW1_036", "NEW1_036", "CS2_231", "CS2_231", "CS2_196", "CS2_196",
            ]
            .into_iter()
            .map(Into::into)
            .collect();
            for c in game_engine::deck_rules(&catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        });
        for seed in 0..128 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes,
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..50 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let v = g.observe(actor);
                if actor == PlayerId::One
                    && v.players[0].mana >= 7
                    && ["NEW1_036", "CS2_231", "CS2_196"]
                        .iter()
                        .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
                {
                    return (catalog, g);
                }
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::EndTurn,
                    },
                )
                .unwrap();
            }
        }
        panic!("no bounded legal Commanding Shout setup")
    }
    #[test]
    fn legal_commanding_shout_current_and_future_bodies_rebuild_both_viewers_and_expire() {
        let (catalog, mut g) = ready_commanding_game();
        while g.active_player() != PlayerId::One || g.observe(PlayerId::One).players[0].mana < 10 {
            let p = g.active_player();
            g.apply(
                p,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::EndTurn,
                },
            )
            .unwrap();
        }
        let cancelled = AtomicBool::new(false);
        for stage in 0..4 {
            let v = g.observe(g.active_player());
            let action = if stage == 1 {
                v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,..} if v.hand.iter().any(|c| c.handle==card && c.card_id.0=="NEW1_036"))).unwrap().action.clone()
            } else if stage == 3 {
                Action::EndTurn
            } else {
                let id = if stage == 0 { "CS2_231" } else { "CS2_196" };
                v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,position:Some(p),..} if usize::from(p)==v.players[0].board.len() && v.hand.iter().any(|c| c.handle==card && c.card_id.0==id))).unwrap().action.clone()
            };
            g.apply(
                g.active_player(),
                ActionRequest {
                    expected_revision: g.revision(),
                    action,
                },
            )
            .unwrap();
            {
                let viewer = g.active_player();
                let v = g.observe(viewer);
                let h = hypothesis(&v, &catalog, 1).unwrap();
                assert_eq!(
                    Game::from_hypothesis(catalog.clone(), &v, h)
                        .unwrap()
                        .observe(viewer),
                    v
                );
                if (1..3).contains(&stage) {
                    assert!(v.players[0].commanding_shout);
                    assert!(v.players[0].board.iter().all(|m| m.minimum_health_one));
                    let mut bad = v.clone();
                    bad.players[1].commanding_shout = true;
                    assert!(Game::from_hypothesis(
                        catalog.clone(),
                        &bad,
                        hypothesis(&bad, &catalog, 1).unwrap()
                    )
                    .is_err());
                    let mut bad = v.clone();
                    bad.players[0].commanding_shout = false;
                    assert!(Game::from_hypothesis(
                        catalog.clone(),
                        &bad,
                        hypothesis(&bad, &catalog, 1).unwrap()
                    )
                    .is_err());
                }
            }
            let v = g.observe(g.active_player());
            let mut agent = SearchAgent::default();
            let choice = agent.choose(
                &v,
                &catalog,
                &SearchBudget {
                    max_candidates: 64,
                    cancelled: &cancelled,
                },
            );
            assert!(v.legal_actions.iter().any(|a| Some(a.action_id) == choice));
            assert!(!agent.last_report().used_fallback);
        }
        let v = g.observe(g.active_player());
        assert!(!v.players[0].commanding_shout);
        assert!(v.players[0].board.iter().all(|m| !m.minimum_health_one));
    }
    #[test]
    fn commanding_shout_heuristic_distinguishes_zero_damage_survival_draw_and_destruction() {
        let (catalog, mut g) = ready_commanding_game();
        while g.active_player() != PlayerId::One || g.observe(PlayerId::One).players[0].mana < 10 {
            let p = g.active_player();
            g.apply(
                p,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::EndTurn,
                },
            )
            .unwrap();
        }
        let v = g.observe(PlayerId::One);
        let action=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,position:Some(_),..} if v.hand.iter().any(|c| c.handle==card && c.cost<=3))).unwrap().action.clone();
        g.apply(
            PlayerId::One,
            ActionRequest {
                expected_revision: g.revision(),
                action,
            },
        )
        .unwrap();
        let mut v = g.observe(PlayerId::One);
        let handle = v.players[0].board[0].handle;
        v.players[0].board[0].minimum_health_one = true;
        v.players[0].board[0].divine_shield = false;
        v.players[0].board[0].health = 1;
        let target = Some(Target::Minion(handle));
        assert_eq!(direct_damage_score(&v, 10, target), 0.);
        assert_ne!(
            effect_score(&v, &EffectOp::DestroyDamagedEnemyMinion, target),
            0.
        );
        assert!(survival_draw_score(&v, 2, target) > 0.);
        assert_eq!(
            enrage_change(&v, &catalog, Target::Minion(handle), 10, 0),
            0.
        );
    }
    fn antonidas_test_decks(catalog: &ContentCatalog) -> [Vec<CardId>; 2] {
        [Class::Mage, Class::Warrior].map(|class| {
            let ids: Vec<&str> = if class == Class::Mage {
                vec![
                    "EX1_559", "CS2_027", "CS2_027", "EX1_277", "EX1_277", "CS2_031", "CS2_031",
                    "CS2_029", "CS2_029",
                ]
            } else {
                vec!["EX1_016", "NEW1_036", "NEW1_036"]
            };
            let mut d: Vec<CardId> = ids.into_iter().map(Into::into).collect();
            for c in game_engine::deck_rules(catalog, class).unwrap().choices {
                while d.len() < 30
                    && d.iter().filter(|id| **id == c.card_id).count() < usize::from(c.max_copies)
                {
                    d.push(c.card_id.clone());
                }
            }
            d
        })
    }
    fn verify_antonidas_public_search(g: &Game, catalog: &Arc<ContentCatalog>) {
        let v = g.observe(g.active_player());
        let cancelled = AtomicBool::new(false);
        for sample in 0..3 {
            let h = hypothesis(&v, catalog, sample).unwrap();
            assert_eq!(
                Game::from_hypothesis(catalog.clone(), &v, h)
                    .unwrap()
                    .observe(v.viewer),
                v
            );
        }
        let mut agent = SearchAgent::default();
        let choice = agent.choose(
            &v,
            catalog,
            &SearchBudget {
                max_candidates: 96,
                cancelled: &cancelled,
            },
        );
        assert!(v.legal_actions.iter().any(|a| Some(a.action_id) == choice));
        assert!(!agent.last_report().used_fallback);
    }
    #[test]
    fn legal_antonidas_three_generated_fireballs_keep_finite_decks_and_search_both_turns() {
        let catalog = Arc::new(game_content::tgt_antonidas().unwrap());
        let decks = antonidas_test_decks(&catalog);
        for seed in 0..256 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes: [Class::Mage, Class::Warrior],
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            for _ in 0..50 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let v = g.observe(actor);
                if actor == PlayerId::One
                    && v.players[0].mana == 10
                    && ["EX1_559", "CS2_027", "EX1_277", "CS2_031"]
                        .iter()
                        .all(|id| v.hand.iter().any(|c| c.card_id.0 == *id))
                {
                    for id in ["EX1_559", "CS2_027", "EX1_277", "CS2_031"] {
                        let v = g.observe(actor);
                        let action=v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,position,target, ..}if position.is_none_or(|p|usize::from(p)==v.players[0].board.len()) && target.is_none_or(|t|t==Target::Hero(PlayerId::Two)) && v.hand.iter().any(|c|c.handle==card && c.card_id.0==id))).unwrap().action.clone();
                        g.apply(
                            actor,
                            ActionRequest {
                                expected_revision: g.revision(),
                                action,
                            },
                        )
                        .unwrap();
                        verify_antonidas_public_search(&g, &catalog);
                    }
                    let v = g.observe(actor);
                    assert!(v.hand.iter().filter(|c| c.card_id.0 == "CS2_029").count() >= 3);
                    for sample in 0..12 {
                        let h = hypothesis(&v, &catalog, sample).unwrap();
                        assert!(h.decks[0].iter().filter(|c| c.0 == "CS2_029").count() <= 2);
                        let mut counts = std::collections::BTreeMap::new();
                        for id in &h.decks[0] {
                            *counts.entry(id.clone()).or_insert(0usize) += 1;
                        }
                        for c in game_engine::deck_rules(&catalog, Class::Mage)
                            .unwrap()
                            .choices
                        {
                            assert!(
                                counts.get(&c.card_id).copied().unwrap_or(0)
                                    <= usize::from(c.max_copies)
                            );
                        }
                    }
                    g.apply(
                        actor,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action: Action::EndTurn,
                        },
                    )
                    .unwrap();
                    verify_antonidas_public_search(&g, &catalog);
                    return;
                }
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::EndTurn,
                    },
                )
                .unwrap();
            }
        }
        panic!("no bounded legal three-generated-Fireball case")
    }
    #[test]
    fn legal_stolen_antonidas_gives_warrior_fireball_but_never_puts_it_in_warrior_deck() {
        let catalog = Arc::new(game_content::tgt_antonidas().unwrap());
        let decks = antonidas_test_decks(&catalog);
        for seed in 0..256 {
            let mut g = Game::new(
                catalog.clone(),
                GameConfig {
                    seed,
                    classes: [Class::Mage, Class::Warrior],
                    decks: decks.clone(),
                },
            )
            .unwrap();
            for actor in PlayerId::ALL {
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action: Action::Mulligan { cards: vec![] },
                    },
                )
                .unwrap();
            }
            let mut stage = 0;
            for _ in 0..80 {
                if g.outcome().is_some() {
                    break;
                }
                let actor = g.active_player();
                let v = g.observe(actor);
                let id = match (stage, actor) {
                    (0, PlayerId::One) if v.hand.iter().any(|c| c.card_id.0 == "CS2_029") => {
                        Some("EX1_559")
                    }
                    (1, PlayerId::Two) => Some("EX1_016"),
                    (2, PlayerId::One) => Some("CS2_029"),
                    (3, PlayerId::Two) => Some("NEW1_036"),
                    _ => None,
                };
                let play=id.and_then(|id|v.legal_actions.iter().find(|a|matches!(a.action,Action::PlayCard{card,target,position, ..}if position.is_none_or(|p|usize::from(p)==v.players[actor.index()].board.len()) && (stage!=2 || target.is_some_and(|t|matches!(t,Target::Minion(h)if v.players[1].board.iter().any(|m|m.handle==h && m.card_id.0=="EX1_016")))) && v.hand.iter().any(|c|c.handle==card && c.card_id.0==id))));
                let action = play
                    .map(|a| {
                        stage += 1;
                        a.action.clone()
                    })
                    .unwrap_or(Action::EndTurn);
                g.apply(
                    actor,
                    ActionRequest {
                        expected_revision: g.revision(),
                        action,
                    },
                )
                .unwrap();
                if stage == 4 {
                    let v = g.observe(PlayerId::Two);
                    assert!(v.hand.iter().any(|c| c.card_id.0 == "CS2_029"));
                    assert!(v.players[1].board.iter().any(|m| m.card_id.0 == "EX1_559"));
                    verify_antonidas_public_search(&g, &catalog);
                    for sample in 0..12 {
                        let h = hypothesis(&v, &catalog, sample).unwrap();
                        assert!(h.decks[1].iter().all(|c| c.0 != "CS2_029"));
                        let mut bad = hypothesis(&v, &catalog, sample).unwrap();
                        bad.decks[1][0] = "CS2_029".into();
                        assert!(Game::from_hypothesis(catalog.clone(), &v, bad).is_err());
                    }
                    g.apply(
                        PlayerId::Two,
                        ActionRequest {
                            expected_revision: g.revision(),
                            action: Action::EndTurn,
                        },
                    )
                    .unwrap();
                    verify_antonidas_public_search(&g, &catalog);
                    let v = g.observe(PlayerId::One);
                    assert!((0..12).any(|sample| hypothesis(&v, &catalog, sample)
                        .unwrap()
                        .opponent_hand
                        .iter()
                        .any(|c| c.0 == "CS2_029")));
                    return;
                }
            }
        }
        panic!("no bounded legal cross-class generated spell case")
    }
    #[test]
    fn antonidas_hidden_generation_is_hand_only_bounded_and_independent_of_living_sources() {
        let catalog = Arc::new(game_content::tgt_antonidas().unwrap());
        let old = Arc::new(game_content::tgt_commanding_shout().unwrap());
        let mut g = Game::new(
            catalog.clone(),
            GameConfig {
                seed: 1,
                classes: [Class::Mage, Class::Warrior],
                decks: antonidas_test_decks(&catalog),
            },
        )
        .unwrap();
        for actor in PlayerId::ALL {
            g.apply(
                actor,
                ActionRequest {
                    expected_revision: g.revision(),
                    action: Action::Mulligan { cards: vec![] },
                },
            )
            .unwrap();
        }
        let mut v = g.observe(g.active_player());
        let card = catalog.card(&"CS2_029".into()).unwrap();
        v.hand = (0..3)
            .map(|i| CardView {
                cost_reduction: 0,
                cost_increase: 0,
                handle: EntityHandle(100 + i),
                card_id: card.id.clone(),
                name: card.name.clone(),
                cost: 4,
            })
            .collect();
        v.players[v.viewer.index()].hand_count = 3;
        assert!(hypothesis(&v, &catalog, 0).is_some());
        let mut legacy = v.clone();
        legacy.release = old.identity().clone();
        assert!(
            hypothesis(&legacy, &old, 0).is_none_or(|h| Game::from_hypothesis(
                old.clone(),
                &legacy,
                h
            )
            .is_err())
        );
        v.players[v.viewer.other().index()].hand_count = 11;
        assert!(hypothesis(&v, &catalog, 0).is_none());
    }
}

#[cfg(test)]
mod tactical_tests;
