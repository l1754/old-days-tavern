//! A simulation built exclusively from public observations and explicitly guessed zones.
//! Never use this constructor to restore or mutate an authoritative match.
#[cfg(test)]
#[path = "public_deathrattle_weapon_tests.rs"]
mod public_deathrattle_weapon_tests;
#[cfg(test)]
#[path = "hypothesis_reachability_tests.rs"]
mod reachability_tests;
#[cfg(test)]
#[path = "warlock_hypothesis_tests.rs"]
mod warlock_tests;
use super::*;
#[cfg(test)]
#[path = "ancestral_source_query_tests.rs"]
mod ancestral_source_query_tests;

pub struct HiddenHypothesis {
    pub decks: [Vec<CardId>; 2],
    pub opponent_hand: Vec<CardId>,
    pub opponent_secrets: Vec<CardId>,
    pub simulation_seed: u64,
}

// New-profile enchantments/hero replacement must have a public production path.
// Merely loading another class's definitions is not such a path. This is not an
// allowance for unknown hand/deck inventory; those checks remain below.
fn warlock_public_source_is_reachable(
    content: &ContentCatalog,
    view: &PlayerObservation,
    actor: PlayerId,
    id: &str,
) -> Result<bool, RuleError> {
    let def = match content.card(&CardId::from(id)) {
        Some(def) => def,
        None => return Ok(false),
    };
    let own = deck_rules(content, view.players[actor.index()].class)?;
    let other = deck_rules(content, view.players[actor.other().index()].class)?;
    let contains = |rules: &DeckRules| rules.choices.iter().any(|c| c.card_id == def.id);
    if contains(&own) {
        return Ok(true);
    }
    let own_sources: Vec<_> = own
        .choices
        .iter()
        .filter_map(|c| content.card(&c.card_id))
        .collect();
    if contains(&other) {
        let copied_hand_or_deck = own_sources.iter().any(|c| {
            c.effects.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::CopyRandomEnemyHandCard | EffectOp::CopyEnemyDeckCards { .. }
                )
            })
        });
        let copied_spell = def.kind == CardKind::Spell
            && own.choices.iter().chain(&other.choices).any(|c| {
                content
                    .card(&c.card_id)
                    .is_some_and(|c| c.spell_cast_copy_to_opponent > 0)
            });
        let returned_copy = def.kind == CardKind::Minion
            && returned_visible_foreign_minion(
                content,
                view.players[actor.index()].class,
                view.players[actor.other().index()].class,
                &def.id,
            );
        if copied_hand_or_deck || copied_spell || returned_copy {
            return Ok(true);
        }
    }
    // A legendary generator can summon Jaraxxus as an ordinary minion. Only
    // an actual return operation then makes that body playable as ReplaceHero.
    let can_return = own_sources.iter().any(|c| {
        c.effects.iter().chain(&c.deathrattle).any(|e| {
            matches!(
                e,
                EffectOp::ReturnOtherFriendlyMinionToHand | EffectOp::ReturnChosenMinionToOwnerHand
            )
        })
    });
    Ok(def.collectible && def.kind == CardKind::Minion && can_return
        && own_sources.iter().any(|c| c.effects.iter().chain(&c.deathrattle).any(|e| {
            matches!(e, EffectOp::SummonRandomMinion { cost, rarity }
                if cost.is_none_or(|v| v == def.cost) && rarity.is_none_or(|v| Some(v) == def.rarity))
        })))
}

// A public deathrattle can equip a foreign-class weapon without making that
// weapon valid hidden hand/deck inventory. The caller gates this exception to
// new profiles; legacy weapon validation and all numeric checks stay intact.
fn public_deathrattle_weapon_is_reachable(
    content: &ContentCatalog,
    view: &PlayerObservation,
    owner: PlayerId,
    weapon: &CardId,
) -> Result<bool, RuleError> {
    if !content
        .card(weapon)
        .is_some_and(|def| def.kind == CardKind::Weapon)
    {
        return Ok(false);
    }
    for death in &view.death_log {
        if death.owner != owner || death.turn == 0 || death.turn > view.turn {
            continue;
        }
        let Some(source) = content.card(&death.card) else {
            continue;
        };
        if source.kind == CardKind::Minion
            && source
                .deathrattle
                .iter()
                .any(|effect| matches!(effect, EffectOp::EquipWeapon { card } if card == weapon))
            && warlock_public_source_is_reachable(content, view, owner, &source.id.0)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn warlock_either_source_is_reachable(
    content: &ContentCatalog,
    view: &PlayerObservation,
    id: &str,
) -> Result<bool, RuleError> {
    for actor in PlayerId::ALL {
        if warlock_public_source_is_reachable(content, view, actor, id)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Read-only public production-path query for Classic Ancestral Spirit.
/// This is not permission to add cards to a hidden hand/deck, nor validation
/// of an exact action history or the entire observation DTO. Source errors
/// propagate from the same authority used by the reconstruction marker guard.
pub fn ancestral_spirit_source_is_reachable(
    content: &ContentCatalog,
    view: &PlayerObservation,
) -> Result<bool, RuleError> {
    if !rules_profile(&content.identity().ruleset_id).is_some_and(|(level, _)| level >= 118)
        || !content
            .card(&CardId::from("CS2_038"))
            .is_some_and(|card| card.effects.contains(&EffectOp::AncestralSpirit))
    {
        return Ok(false);
    }
    warlock_either_source_is_reachable(content, view, "CS2_038")
}

// Shared only by the level-117 query and reconstruction guard. This is not
// permission to weaken physical-card or constructed-deck validation.
pub(crate) fn generated_source_is_reachable(
    content: &ContentCatalog,
    view: &PlayerObservation,
    id: &CardId,
) -> Result<bool, RuleError> {
    match id.0.as_str() {
        "EX1_131t" => warlock_either_source_is_reachable(content, view, "EX1_131"),
        "hexfrog" => warlock_either_source_is_reachable(content, view, "EX1_246"),
        "EX1_tk11" => warlock_either_source_is_reachable(content, view, "EX1_248"),
        "EX1_317t" => warlock_either_source_is_reachable(content, view, "EX1_317"),
        "EX1_tk34" => Ok(view.players.iter().any(|player| {
            player
                .hero_card_id
                .as_ref()
                .is_some_and(|hero| hero.0 == "EX1_323h")
        })),
        _ => Ok(true),
    }
}

fn hero_attack_copy_bound(content: &ContentCatalog, class: Class) -> Result<u32, RuleError> {
    Ok(deck_rules(content, class)
        .map_err(|_| RuleError::InvalidAction)?
        .choices
        .iter()
        .filter(|choice| {
            content
                .card(&choice.card_id)
                .unwrap()
                .effects
                .iter()
                .any(|e| matches!(e, EffectOp::GainHeroAttackThisTurn { .. }))
        })
        .map(|choice| u32::from(choice.max_copies))
        .sum())
}

// Reconstruct only catalog-reachable temporary hero attack. This does not
// change authoritative effects or starting-deck limits.
fn hero_attack_amount(card: &CardDef) -> u32 {
    card.effects
        .iter()
        .map(|effect| match effect {
            EffectOp::GainHeroAttackThisTurn { amount } => u32::from(*amount),
            EffectOp::BuffCharactersThisTurn { attack } => u32::from(*attack),
            EffectOp::BuffFriendlyCharacterThisTurn { attack } => u32::from(*attack),
            _ => 0,
        })
        .sum()
}
fn public_hero_attack_is_reachable(
    content: &ContentCatalog,
    view: &PlayerObservation,
    owner: PlayerId,
    level: u8,
    revision: u64,
) -> Result<bool, RuleError> {
    let public = &view.players[owner.index()];
    if level >= 117 {
        let rank = match public.hero_power_card_id.as_ref().map(|id| id.0.as_str()) {
            Some("EX1_625t") => 1,
            Some("EX1_625t2") => 2,
            _ => 0,
        };
        let replaced = public.hero_card_id.is_some();
        // ReplaceHero clears prior Shapeshift. Shadowform alone does not.
        let contributions: &[u32] = if !replaced && rank > 0 && public.class == Class::Druid {
            &[0, 1]
        } else if !replaced && rank == 0 && public.power_used {
            let power = public
                .hero_power_card_id
                .as_ref()
                .and_then(|id| content.card(id));
            return public_hero_attack_with_power(
                content,
                view,
                owner,
                level,
                revision.saturating_sub(1),
                Some(power.map_or(0, hero_attack_amount)),
            );
        } else {
            &[0]
        };
        for contribution in contributions {
            let history_actions = u64::from(replaced)
                + rank
                + u64::from(*contribution > 0)
                + u64::from(public.power_used);
            if let Some(actions) = revision.checked_sub(history_actions) {
                if public_hero_attack_with_power(
                    content,
                    view,
                    owner,
                    level,
                    actions,
                    Some(*contribution),
                )? {
                    return Ok(true);
                }
            }
        }
        return Ok(false);
    }
    if level >= 116
        && public.class == Class::Druid
        && owner == view.active_player
        && (1..=100_000).contains(&public.hero_attack_bonus)
    {
        let rank = match public.hero_power_card_id.as_ref().map(|id| id.0.as_str()) {
            Some("EX1_625t") => 1,
            Some("EX1_625t2") => 2,
            _ => 0,
        };
        if rank > 0 && view.players.iter().any(|p| p.class == Class::Priest) {
            let druid = deck_rules(content, Class::Druid).map_err(|_| RuleError::InvalidAction)?;
            let priest =
                deck_rules(content, Class::Priest).map_err(|_| RuleError::InvalidAction)?;
            let basic = power_card_id(Class::Druid)
                .and_then(|id| content.card(&CardId::from(id)))
                .filter(|c| {
                    c.kind == CardKind::HeroPower
                        && c.class == Class::Druid
                        && hero_attack_amount(c) == 1
                });
            let shadow = priest.choices.iter().any(|choice| {
                content.card(&choice.card_id).is_some_and(|c| {
                    c.id.0 == "EX1_625"
                        && c.kind == CardKind::Spell
                        && c.class == Class::Priest
                        && c.effects
                            .iter()
                            .any(|e| matches!(e, EffectOp::UpgradeShadowform))
                })
            });
            let copied = druid.choices.iter().chain(&priest.choices).any(|choice| {
                content
                    .card(&choice.card_id)
                    .is_some_and(|c| c.spell_cast_copy_to_opponent > 0)
            });
            let current = public
                .hero_power_card_id
                .as_ref()
                .and_then(|id| content.card(id))
                .is_some_and(|c| {
                    c.kind == CardKind::HeroPower
                        && c.class == Class::Priest
                        && hero_attack_amount(c) == 0
                });
            if let Some(basic) = basic.filter(|_| shadow && copied && current) {
                // Replacement resets the current cooldown, not an earlier Shapeshift.
                // Both histories remain public possibilities; the old skill occurs at most once.
                for contribution in [0, hero_attack_amount(basic)] {
                    let history_actions =
                        rank + u64::from(contribution > 0) + u64::from(public.power_used);
                    if let Some(spell_actions) = revision.checked_sub(history_actions) {
                        if public_hero_attack_with_power(
                            content,
                            view,
                            owner,
                            level,
                            spell_actions,
                            Some(contribution),
                        )? {
                            return Ok(true);
                        }
                    }
                }
                return Ok(false);
            }
        }
    }
    public_hero_attack_with_power(content, view, owner, level, revision, None)
}

fn public_hero_attack_with_power(
    content: &ContentCatalog,
    view: &PlayerObservation,
    owner: PlayerId,
    level: u8,
    revision: u64,
    history_power: Option<u32>,
) -> Result<bool, RuleError> {
    let public = &view.players[owner.index()];
    let bonus = public.hero_attack_bonus;
    if bonus == 0 {
        return Ok(true);
    }
    // Simulation resource guard, not a new authoritative combat restriction.
    if owner != view.active_player || bonus > 100_000 {
        return Ok(false);
    }
    let power = if let Some(power) = history_power {
        power
    } else if public.power_used {
        content
            .cards()
            .values()
            .filter(|card| card.kind == CardKind::HeroPower && card.class == public.class)
            .map(hero_attack_amount)
            .sum()
    } else {
        0
    };
    let Some(target) = bonus.checked_sub(power) else {
        return Ok(false);
    };
    if target == 0 {
        return Ok(true);
    };
    let copied = level >= 90
        && content
            .cards()
            .values()
            .any(|card| card.spell_cast_copy_to_opponent > 0);
    let mut classes = vec![public.class];
    if copied {
        for player in &view.players {
            if !classes.contains(&player.class) {
                classes.push(player.class);
            }
        }
    }
    let mut sources = BTreeMap::<CardId, (u32, u8)>::new();
    let mut repeated = copied;
    for class in classes {
        for choice in deck_rules(content, class)
            .map_err(|_| RuleError::InvalidAction)?
            .choices
        {
            let def = content
                .card(&choice.card_id)
                .ok_or(RuleError::InvalidAction)?;
            let amount = hero_attack_amount(def);
            if def.kind == CardKind::Spell && amount > 0 {
                sources.insert(choice.card_id, (amount, choice.max_copies));
            }
        }
        for id in generated_hand_choices(content, class)? {
            let def = content.card(&id).ok_or(RuleError::InvalidAction)?;
            let amount = hero_attack_amount(def);
            if def.kind == CardKind::Spell && amount > 0 {
                sources.entry(id).or_insert((amount, 0));
                repeated = true;
            }
        }
    }
    if sources.is_empty() {
        return Ok(false);
    }
    let target = target as usize;
    if repeated {
        let max_amount = sources
            .values()
            .map(|(amount, _)| *amount)
            .max()
            .unwrap_or(0);
        if target as u64 > revision.saturating_mul(u64::from(max_amount)) {
            return Ok(false);
        }
        // Cho can copy a spell again after it left play. Original deck counts
        // cannot bound these casts, but each cast still consumes an Action.
        let mut casts = vec![usize::MAX; target + 1];
        casts[0] = 0;
        for sum in 1..=target {
            for (amount, _) in sources.values() {
                let amount = *amount as usize;
                if amount <= sum && casts[sum - amount] != usize::MAX {
                    casts[sum] = casts[sum].min(casts[sum - amount] + 1);
                }
            }
        }
        Ok(casts[target] != usize::MAX && casts[target] as u64 <= revision)
    } else {
        let bound: u32 = sources
            .values()
            .map(|(amount, copies)| amount * u32::from(*copies))
            .sum();
        if target as u32 > bound {
            return Ok(false);
        }
        let mut possible = vec![false; target + 1];
        possible[0] = true;
        for (amount, copies) in sources.values() {
            let amount = *amount as usize;
            for _ in 0..*copies {
                for sum in (amount..=target).rev() {
                    possible[sum] |= possible[sum - amount];
                }
            }
        }
        Ok(possible[target])
    }
}

// Only an already-visible hand card, never a free hidden-hand/deck option.
fn returned_visible_foreign_minion(
    content: &ContentCatalog,
    class: Class,
    other_class: Class,
    id: &CardId,
) -> bool {
    if !content.card(id).is_some_and(|card| {
        card.kind == CardKind::Minion
            && card.collectible
            && card.class != Class::Neutral
            && card.class != class
            && card.class == other_class
    }) {
        return false;
    }
    let copy_source = content.cards().values().any(|source| {
        source.collectible
            && (source.class == Class::Neutral || source.class == class)
            && ((source.kind == CardKind::Minion
                && source
                    .effects
                    .iter()
                    .any(|e| matches!(e, EffectOp::CopyChosenMinion)))
                || (source.kind == CardKind::Spell
                    && matches!(source.secret, Some(SecretEffect::SummonCopyOfPlayedMinion))))
    });
    copy_source
        && content.cards().values().any(|source| {
            matches!(source.secret, Some(SecretEffect::ReturnAttackingMinion))
                || source
                    .effects
                    .iter()
                    .chain(&source.deathrattle)
                    .chain(&source.end_of_turn)
                    .chain(source.choices.iter().flat_map(|choice| &choice.effects))
                    .any(|effect| {
                        matches!(
                            effect,
                            EffectOp::ReturnOtherFriendlyMinionToHand
                                | EffectOp::ReturnChosenMinionToOwnerHand
                        )
                    })
        })
}
fn reachable_discount(
    content: &ContentCatalog,
    view: &PlayerObservation,
    actor: PlayerId,
    level: u8,
    discount: u8,
    id: &CardId,
    on_board: bool,
) -> Result<bool, RuleError> {
    if level >= 122
        && content.card(id).is_some_and(|c| {
            c.kind == CardKind::Minion
                && (discount == 3 || discount == 4 && c.race == Some(Race::Beast))
        })
    {
        return Ok(true);
    }
    let farsight = if on_board {
        warlock_either_source_is_reachable(content, view, "CS2_053")?
    } else {
        warlock_public_source_is_reachable(content, view, actor, "CS2_053")?
    };
    if farsight && discount.is_multiple_of(3) {
        return Ok(true);
    }
    Ok(level >= 119
        && discount >= 2
        && (discount.is_multiple_of(2) || farsight && discount >= 5)
        && content.card(id).is_some_and(|c| c.kind == CardKind::Minion)
        && warlock_either_source_is_reachable(content, view, "EX1_144")?)
}
fn upgrade_copy_bound(content: &ContentCatalog, class: Class) -> Result<u32, RuleError> {
    Ok(deck_rules(content, class)
        .map_err(|_| RuleError::InvalidAction)?
        .choices
        .iter()
        .filter(|choice| {
            content
                .card(&choice.card_id)
                .unwrap()
                .effects
                .iter()
                .any(|e| matches!(e, EffectOp::UpgradeWeapon { .. }))
        })
        .map(|choice| u32::from(choice.max_copies))
        .sum())
}

// Simulation input guard, not a limit on authoritative matches. Random summon
// chains cannot be bounded by the number of original generator deck copies.
const MAX_HYPOTHESIS_DEATHS: u32 = 100_000;

/// Pre-random-summon profiles only create fixed tokens with no further
/// generation. Their finite body estimate is retained for those profiles.
fn summon_token_bound(content: &ContentCatalog, players: &[PlayerView; 2]) -> u32 {
    players
        .iter()
        .map(|player| {
            crate::deck_rules(content, player.class).map_or(0, |rules| {
                rules
                    .choices
                    .iter()
                    .map(|choice| {
                        content.card(&choice.card_id).map_or(0, |def| {
                            u32::from(choice.max_copies)
                                * def
                                    .deathrattle
                                    .iter()
                                    .map(|effect| match effect {
                                        EffectOp::SummonToken { count, .. } => u32::from(*count),
                                        EffectOp::SummonTokenIfDied { count, .. } => {
                                            u32::from(*count)
                                        }
                                        EffectOp::SummonRandomMinion { .. } => 1,
                                        _ => 0,
                                    })
                                    .sum::<u32>()
                        })
                    })
                    .sum()
            })
        })
        .max()
        .unwrap_or(0)
}

impl Game {
    /// Supported only for this slice's Playing observations; not a general state import API.
    pub fn from_hypothesis(
        content: Arc<ContentCatalog>,
        view: &PlayerObservation,
        hidden: HiddenHypothesis,
    ) -> Result<Self, RuleError> {
        if view.phase != Phase::Playing
            || view.viewer != view.active_player
            || &view.release != content.identity()
            || semantics_for(&content).is_none()
            || view.turn == 0
            || view.turn > 10_000
            || view.outcome.is_some()
        {
            return Err(RuleError::InvalidAction);
        }
        let (level, _) =
            rules_profile(&content.identity().ruleset_id).ok_or(RuleError::UnsupportedRules)?;
        if hidden.opponent_secrets.len() != view.players[view.viewer.other().index()].secrets.len()
            || (level < 75 && view.players.iter().any(|p| !p.secrets.is_empty()))
        {
            return Err(RuleError::InvalidAction);
        }
        if level >= 75 {
            let mut orders = BTreeSet::new();
            for player in &view.players {
                for order in player
                    .board
                    .iter()
                    .map(|m| m.play_order)
                    .chain(player.weapon.iter().map(|w| w.play_order))
                    .chain(player.secrets.iter().map(|s| s.play_order))
                {
                    if order == 0 || order >= 100_000 || !orders.insert(order) {
                        return Err(RuleError::InvalidAction);
                    }
                }
            }
        }
        let charge_without_attack = level >= 72
            && content
                .cards()
                .values()
                .any(|c| c.friendly_summon_charge_max_attack > 0);
        // Transform retains attacks already spent. A current ordinary body
        // may have used two attacks before a Windfury body was transformed.
        // This is a bounded public-history possibility, not refreshed attacks.
        let transform_can_keep_two_attacks = content.cards().values().any(|c| {
            c.effects
                .iter()
                .any(|e| matches!(e, EffectOp::Transform { .. }))
        }) && content.cards().values().any(|c| {
            c.kind == CardKind::Minion
                && (c.keywords.contains(&Keyword::Windfury) || c.damaged_windfury)
        });
        // A repeating "this turn" source (Mana Addict) stacks past the single
        // +2 enchantment other public effects can produce.
        let stacking_temporary_attack = content
            .cards()
            .values()
            .any(|c| c.spell_cast_temporary_attack > 0);
        // Loading the Shaman catalog does not give both players Shaman spells.
        // Only an actual public production path may extend the legacy temp bound.
        let shaman_temporary_attack_source = level >= 118
            && (warlock_either_source_is_reachable(&content, view, "CS2_045")?
                || warlock_either_source_is_reachable(&content, view, "CS2_046")?);
        // Fixed-token profiles have a finite production estimate. From level
        // 22 random generators can generate more generators (including self),
        // so use a simulation guard rather than treating that estimate as law.
        let death_cap = if level >= 22 {
            MAX_HYPOTHESIS_DEATHS
        } else if level >= 18 {
            60 + 2 * summon_token_bound(&content, &view.players)
        } else {
            60
        };
        // Revival makes original-deck production bounds invalid. At level 27
        // the complete public log below supplies the exact current-turn count.
        if (level < 27 && view.minions_died_this_turn > death_cap)
            || (level < 11 && view.minions_died_this_turn != 0)
        {
            return Err(RuleError::InvalidAction);
        }
        if (level < 4
            && view
                .players
                .iter()
                .any(|p| p.frozen || p.board.iter().any(|m| m.frozen)))
            || (level < 5
                && view
                    .players
                    .iter()
                    .flat_map(|p| &p.board)
                    .any(|m| m.silenced))
        {
            return Err(RuleError::InvalidAction);
        }
        let revision = view
            .revision
            .parse::<u64>()
            .map_err(|_| RuleError::InvalidAction)?;
        if revision > 100_000
            || view.hand.len() > 10
            || hidden.opponent_hand.len() != view.players[view.viewer.other().index()].hand_count
        {
            return Err(RuleError::InvalidAction);
        }
        let mut next_entity = 1;
        // The death event cache is public, so the guess carries it verbatim; it
        // must still be a sorted, unique, in-catalog set of minion cards.
        let mut death_event_cache = BTreeSet::new();
        if view.died_this_game.len() > 200
            || (level < 26 && !view.died_this_game.is_empty())
            || view.died_this_game.windows(2).any(|ids| ids[0] >= ids[1])
        {
            return Err(RuleError::InvalidAction);
        }
        for id in &view.died_this_game {
            let def = content.card(id).ok_or(RuleError::InvalidAction)?;
            if def.kind != CardKind::Minion || !death_event_cache.insert(id.clone()) {
                return Err(RuleError::InvalidAction);
            }
        }
        // This is a simulation resource limit, not a historical rule or a bound
        // on how many deaths an authoritative match may contain.
        if view.death_log.len() > 400
            || (level < 27 && !view.death_log.is_empty())
            || view
                .death_log
                .windows(2)
                .any(|events| events[0].turn > events[1].turn)
        {
            return Err(RuleError::InvalidAction);
        }
        let mut death_log = Vec::with_capacity(view.death_log.len());
        for record in &view.death_log {
            let def = content.card(&record.card).ok_or(RuleError::InvalidAction)?;
            if def.kind != CardKind::Minion || record.turn == 0 || record.turn > view.turn {
                return Err(RuleError::InvalidAction);
            }
            death_log.push(DeathRecord {
                turn: record.turn,
                owner: record.owner,
                card: record.card.clone(),
            });
        }
        if level >= 27 {
            let logged_cards: BTreeSet<_> =
                death_log.iter().map(|event| event.card.clone()).collect();
            let current_deaths = death_log
                .iter()
                .filter(|event| event.turn == view.turn)
                .count();
            if logged_cards != death_event_cache
                || current_deaths != view.minions_died_this_turn as usize
            {
                return Err(RuleError::InvalidAction);
            }
        }
        let mut shrink = BTreeMap::new();
        let mut bolvar = BTreeMap::new();
        let mut make_card =
            |id: &CardId, deck_class: Option<Class>| -> Result<CardInstance, RuleError> {
                let c = content.card(id).ok_or(RuleError::InvalidDeck)?;
                if level >= 117 && !generated_source_is_reachable(&content, view, id)? {
                    return Err(RuleError::InvalidDeck);
                }
                if matches!(c.kind, CardKind::HeroPower | CardKind::Hero)
                    || deck_class.is_some_and(|class| {
                        !c.collectible || (c.class != Class::Neutral && c.class != class)
                    })
                {
                    return Err(RuleError::InvalidDeck);
                }
                let instance = CardInstance {
                    cost_reduction: 0,
                    cost_increase: 0,
                    id: EntityId(next_entity),
                    card: id.clone(),
                };
                next_entity += 1;
                Ok(instance)
            };
        let mut handles: [BTreeMap<EntityId, EntityHandle>; 2] =
            std::array::from_fn(|_| BTreeMap::new());
        let mut used_handles = std::collections::BTreeSet::new();
        let mut bind = |id: EntityId, handle: EntityHandle| -> Result<(), RuleError> {
            if handle.0 == 0 || handle.0 >= 1_000_000 || !used_handles.insert(handle) {
                return Err(RuleError::InvalidAction);
            }
            handles[view.viewer.index()].insert(id, handle);
            Ok(())
        };
        let mut control_sequences = std::collections::BTreeSet::new();
        for player in &view.players {
            if level < 118
                && (player.overload_pending > 0
                    || player.overload_locked > 0
                    || player.board.iter().any(|m| {
                        m.granted_windfury || m.ancestral_spirits > 0 || m.cost_reduction > 0
                    })
                    || view.hand.iter().any(|c| c.cost_reduction > 0))
            {
                return Err(RuleError::InvalidAction);
            }
            if level < 117
                && (player.hero_card_id.is_some()
                    || player.hero_max_health.is_some()
                    || player.hero_race.is_some()
                    || player
                        .board
                        .iter()
                        .any(|m| !m.corruption_casters.is_empty()))
            {
                return Err(RuleError::InvalidAction);
            }
            if level < 116
                && (player.hero_power_card_id.is_some()
                    || player.board.iter().any(|m| !m.temporary_control.is_empty()))
            {
                return Err(RuleError::InvalidAction);
            }
            for m in &player.board {
                for r in &m.temporary_control {
                    if r.sequence == 0
                        || r.expires_turn != view.turn
                        || !control_sequences.insert(r.sequence)
                    {
                        return Err(RuleError::InvalidAction);
                    }
                }
            }
        }
        let mut players = [
            Player::new(Class::Mage, vec![]),
            Player::new(Class::Warrior, vec![]),
        ];
        for p in PlayerId::ALL {
            let i = p.index();
            let public = &view.players[i];
            let hero_max = if level >= 117 {
                match public.hero_card_id.as_ref() {
                    None if public.hero_max_health == Some(30) && public.hero_race.is_none() => 30,
                    Some(id)
                        if id.0 == "EX1_323h"
                            && revision > 0
                            && content.card(id).is_some_and(|d| {
                                d.kind == CardKind::Hero
                                    && d.health == 15
                                    && d.race == Some(Race::Demon)
                                    && public.hero_max_health == Some(d.health)
                                    && public.hero_race == d.race
                            })
                            && warlock_public_source_is_reachable(
                                &content, view, p, "EX1_323",
                            )? =>
                    {
                        15
                    }
                    _ => return Err(RuleError::InvalidAction),
                }
            } else {
                30
            };
            if public.class == Class::Neutral
                || public.deck_count > 30
                || public.hand_count > 10
                || public.board.len() > 7
                || hidden.decks[i].len() != public.deck_count
                || public.mana > 10
                || public.max_mana > 10
                || public.health <= 0
                || public.health > hero_max
                || public.armor > 100_000
                || public.fatigue > 1000
            {
                return Err(RuleError::InvalidAction);
            }
            if level >= 116 {
                let rules =
                    deck_rules(&content, public.class).map_err(|_| RuleError::InvalidDeck)?;
                let mut counts = BTreeMap::<&CardId, usize>::new();
                let mut shuffled = 0u64;
                for id in &hidden.decks[i] {
                    let count = counts.entry(id).or_default();
                    *count += 1;
                    let max = rules
                        .choices
                        .iter()
                        .find(|c| &c.card_id == id)
                        .map_or(0, |c| c.max_copies);
                    if *count > usize::from(max)
                        && level >= 122
                        && (id.0 == "GVG_056t"
                            || content.card(id).is_some_and(|c| c.kind == CardKind::Minion))
                    {
                        shuffled += 1;
                        if shuffled <= revision {
                            continue;
                        }
                    }
                    if *count > usize::from(max) {
                        return Err(RuleError::InvalidDeck);
                    }
                }
            }
            let generated_hand = generated_hand_choices(&content, public.class)?;
            // Lorewalker Cho may copy a spell across class boundaries into a
            // hand, but it never makes that spell legal in a starting deck.
            let cho_spell_in_hand = |id: &CardId| {
                level >= 90
                    && content
                        .cards()
                        .values()
                        .any(|def| def.spell_cast_copy_to_opponent > 0)
                    && content.card(id).is_some_and(|def| {
                        def.kind == CardKind::Spell
                            && (def.collectible || generated_hand.contains(id)
                                // A copied Wild Growth can produce Excess Mana for
                                // another class. Cho can also copy the token itself.
                                || (id.0 == "CS2_013t" && content.card(&"CS2_013".into()).is_some()))
                    })
            };
            let mut player = Player::new(
                public.class,
                hidden.decks[i]
                    .iter()
                    .map(|id| {
                        make_card(
                            id,
                            (!(level >= 122
                                && revision > 0
                                && (id.0 == "GVG_056t"
                                    || content
                                        .card(id)
                                        .is_some_and(|c| c.kind == CardKind::Minion))))
                            .then_some(public.class),
                        )
                    })
                    .collect::<Result<_, _>>()?,
            );
            if level >= 116 {
                let id = public
                    .hero_power_card_id
                    .as_ref()
                    .ok_or(RuleError::InvalidAction)?;
                player.shadowform_rank = match id.0.as_str() {
                    "EX1_625t" => 1,
                    "EX1_625t2" => 2,
                    "EX1_tk33"
                        if level >= 117
                            && public
                                .hero_card_id
                                .as_ref()
                                .is_some_and(|id| id.0 == "EX1_323h") =>
                    {
                        0
                    }
                    id if Some(id) == power_card_id(public.class) => 0,
                    _ => return Err(RuleError::InvalidAction),
                };
                if content.card(id).is_none() {
                    return Err(RuleError::InvalidAction);
                }
            }
            if level >= 117 {
                if player.shadowform_rank > 0
                    && (revision
                        < u64::from(player.shadowform_rank)
                            + u64::from(public.hero_card_id.is_some())
                        || !warlock_public_source_is_reachable(&content, view, p, "EX1_625")?)
                {
                    return Err(RuleError::InvalidAction);
                }
                player.hero_card_id = public.hero_card_id.clone();
                if player.hero_card_id.is_some() || player.shadowform_rank > 0 {
                    player.hero_power_override = public.hero_power_card_id.clone();
                }
                if player.hero_card_id.is_some()
                    && player.hero_power_override.as_ref().is_none_or(|id| {
                        !matches!(id.0.as_str(), "EX1_tk33" | "EX1_625t" | "EX1_625t2")
                    })
                {
                    return Err(RuleError::InvalidAction);
                }
            }
            player.health = public.health;
            player.armor = public.armor;
            player.mana = public.mana;
            player.max_mana = public.max_mana;
            if public.overload_locked > public.max_mana {
                return Err(RuleError::InvalidAction);
            }
            if public.overload_pending > 0 || public.overload_locked > 0 {
                let mut source = false;
                for c in content.cards().values().filter(|c| c.overload > 0) {
                    source |= warlock_public_source_is_reachable(&content, view, p, &c.id.0)?;
                }
                if level < 118
                    || revision == 0
                    || !source
                    || u64::from(public.overload_pending) > revision.saturating_mul(3)
                {
                    return Err(RuleError::InvalidAction);
                }
            }
            player.overload_pending = public.overload_pending;
            player.overload_locked = public.overload_locked;
            if public.minions_played_this_turn > 30
                || (public.minions_played_this_turn > 0 && level < 89)
            {
                return Err(RuleError::InvalidAction);
            }
            player.minions_played_this_turn = public.minions_played_this_turn;
            if level < 119
                && (public.cards_played_this_turn != 0
                    || public.next_spell_discount != 0
                    || public.pending_head_cracks != 0)
                || u64::from(public.cards_played_this_turn) > revision
                || level >= 119
                    && public.cards_played_this_turn < u32::from(public.minions_played_this_turn)
                || public.cards_played_this_turn > 0 && p != view.active_player
                || public.next_spell_discount != 0
                    && (public.next_spell_discount != 3
                        || public.cards_played_this_turn == 0
                        || !warlock_public_source_is_reachable(&content, view, p, "EX1_145")?)
                || public.pending_head_cracks > 0
                    && (u64::from(public.pending_head_cracks) >= revision
                        || !warlock_public_source_is_reachable(&content, view, p, "EX1_137")?)
            {
                return Err(RuleError::InvalidAction);
            }
            player.cards_played_this_turn = public.cards_played_this_turn;
            player.next_spell_discount = public.next_spell_discount;
            if public.spell_tax > 0
                && (level < 121
                    || !public.spell_tax.is_multiple_of(5)
                    || u64::from(public.spell_tax / 5) > revision)
            {
                return Err(RuleError::InvalidAction);
            }
            player.spell_tax = public.spell_tax;
            player.pending_head_cracks = public.pending_head_cracks;
            player.power_used = public.power_used;
            player.next_secret_free = public.next_secret_free;
            if (public.spells_free_this_turn || public.spells_free_next_turn) && level < 90 {
                return Err(RuleError::InvalidAction);
            }
            player.spells_free_this_turn = public.spells_free_this_turn;
            player.spells_free_next_turn = public.spells_free_next_turn;
            player.immune = public.immune
                && !(level >= 122
                    && public
                        .board
                        .iter()
                        .any(|m| !m.silenced && m.card_id.0 == "GVG_021"));
            player.frozen = public.frozen;
            player.hero_attacks = public.hero_attacks_used;
            if !public_hero_attack_is_reachable(&content, view, p, level, revision)? {
                return Err(RuleError::InvalidAction);
            }
            player.hero_attack_bonus = public.hero_attack_bonus;
            if public.commanding_shout
                && (level < 73
                    || p != view.active_player
                    || !deck_rules(&content, public.class)
                        .map_err(|_| RuleError::InvalidAction)?
                        .choices
                        .iter()
                        .any(|c| {
                            content
                                .card(&c.card_id)
                                .unwrap()
                                .effects
                                .contains(&EffectOp::CommandingShout)
                        }))
            {
                return Err(RuleError::InvalidAction);
            }
            player.commanding_shout = public.commanding_shout;
            let blingtron = level >= 122
                && revision >= 1
                && content
                    .card(&"GVG_119".into())
                    .is_some_and(|c| workshop::has(c, Workshop::Blingtron));
            let can_have_spent_two = level >= 118
                && revision >= 2
                && (warlock_public_source_is_reachable(&content, view, p, "EX1_567")?
                    // A generated weapon can already have broken on the second attack.
                    || blingtron);
            if player.hero_attacks > if can_have_spent_two { 2 } else { 1 } {
                return Err(RuleError::InvalidAction);
            }
            player.mulligan_done = true;
            player.fatigue = public.fatigue;
            if p == view.viewer {
                if view.hand.len() != public.hand_count {
                    return Err(RuleError::InvalidAction);
                }
                for card in &view.hand {
                    let mut instance = make_card(
                        &card.card_id,
                        // The opening Coin is created by Game itself, not a
                        // content effect. It is hand inventory, never a deck card.
                        (card.card_id.0 != "GAME_005"
                            && !generated_hand.contains(&card.card_id)
                            && !cho_spell_in_hand(&card.card_id)
                            && !returned_visible_foreign_minion(
                                &content,
                                public.class,
                                view.players[view.viewer.other().index()].class,
                                &card.card_id,
                            ))
                        .then_some(public.class),
                    )?;
                    // Cost may depend on the board. Validate through the complete
                    // reconstructed observation below, after both boards exist.
                    if card.cost_increase > 0 && level < 112 {
                        return Err(RuleError::InvalidAction);
                    }
                    if card.cost_reduction > 0
                        && (level < 118
                            || u64::from(card.cost_reduction)
                                > revision.saturating_mul(if level >= 122 { 4 } else { 3 })
                            || !reachable_discount(
                                &content,
                                view,
                                p,
                                level,
                                card.cost_reduction,
                                &card.card_id,
                                false,
                            )?)
                    {
                        return Err(RuleError::InvalidAction);
                    }
                    if let Some(&(_, bonus)) = view
                        .hand_attack_bonuses
                        .iter()
                        .find(|(h, _)| *h == card.handle)
                    {
                        if level < 122
                            || card.card_id.0 != "GVG_063"
                            || bonus == 0
                            || bonus as usize > view.death_log.len()
                        {
                            return Err(RuleError::InvalidAction);
                        }
                        bolvar.insert(instance.id, bonus);
                    }
                    instance.cost_reduction = card.cost_reduction;
                    instance.cost_increase = card.cost_increase;
                    bind(instance.id, card.handle)?;
                    player.hand.push(instance);
                }
            } else {
                player.hand = hidden
                    .opponent_hand
                    .iter()
                    .map(|id| {
                        make_card(
                            id,
                            (id.0 != "GAME_005"
                                && !generated_hand.contains(id)
                                && !cho_spell_in_hand(id))
                            .then_some(public.class),
                        )
                    })
                    .collect::<Result<_, _>>()?;
            }
            if public.secrets.len() > 5 {
                return Err(RuleError::InvalidAction);
            }
            let mut active_ids = BTreeSet::new();
            for (index, secret) in public.secrets.iter().enumerate() {
                let id = if p == view.viewer {
                    secret.card_id.as_ref().ok_or(RuleError::InvalidAction)?
                } else {
                    if secret.card_id.is_some() {
                        return Err(RuleError::InvalidAction);
                    }
                    &hidden.opponent_secrets[index]
                };
                let def = content.card(id).ok_or(RuleError::InvalidAction)?;
                let copied_secret = def.class != public.class && cho_spell_in_hand(id);
                if (public.class != Class::Mage
                    && !(level >= 111 && public.class == Class::Hunter)
                    && !(level >= 115 && public.class == Class::Paladin)
                    && !copied_secret)
                    || def.secret.is_none()
                    || !def.collectible
                    || !active_ids.insert(id.clone())
                {
                    return Err(RuleError::InvalidAction);
                }
                player.secrets.push(Secret {
                    card: make_card(id, (!copied_secret).then_some(public.class))?,
                    play_order: secret.play_order,
                });
            }
            // Only secret identities are checked here; generated hand Fireballs
            // and generated battlefield bodies retain their existing policy.
            for id in &active_ids {
                if cho_spell_in_hand(id) {
                    // Cho can generate extra copies even in a Mage's own hand;
                    // a played copy is not bounded by starting-deck limits.
                    continue;
                }
                let copies = player
                    .deck
                    .iter()
                    .chain(&player.hand)
                    .filter(|c| &c.card == id)
                    .count()
                    + 1;
                let limit = deck_rules(&content, public.class)
                    .map_err(|_| RuleError::InvalidAction)?
                    .choices
                    .into_iter()
                    .find(|c| &c.card_id == id)
                    .ok_or(RuleError::InvalidAction)?
                    .max_copies;
                if copies > usize::from(limit) {
                    return Err(RuleError::InvalidAction);
                }
            }
            for m in &public.board {
                if m.minimum_health_one
                    && (level < 73 || !view.players.iter().any(|p| p.commanding_shout))
                {
                    return Err(RuleError::InvalidAction);
                }
                let def = content.card(&m.card_id).ok_or(RuleError::InvalidDeck)?;
                if m.granted_windfury
                    && (level < 118
                        || revision == 0
                        || !(warlock_either_source_is_reachable(&content, view, "CS2_039")?
                            || warlock_either_source_is_reachable(&content, view, "EX1_587")?))
                {
                    return Err(RuleError::InvalidAction);
                }
                if m.copy_at_end && (level < 121 || m.silenced || view.turn == 0) {
                    return Err(RuleError::InvalidAction);
                }
                if m.ancestral_spirits > 0
                    && (level < 118
                        || u64::from(m.ancestral_spirits) > revision
                        || !warlock_either_source_is_reachable(&content, view, "CS2_038")?)
                {
                    return Err(RuleError::InvalidAction);
                }
                if !m.corruption_casters.is_empty() {
                    if level < 117
                        || m.corruption_casters.len() > 2
                        || revision < m.corruption_casters.len() as u64
                        || m.corruption_casters
                            .windows(2)
                            .any(|a| a[0].index() >= a[1].index())
                        || !content
                            .card(&"CS2_063".into())
                            .is_some_and(|c| c.effects == [EffectOp::CorruptEnemyMinion])
                    {
                        return Err(RuleError::InvalidAction);
                    }
                    for caster in &m.corruption_casters {
                        if !warlock_public_source_is_reachable(&content, view, *caster, "CS2_063")?
                        {
                            return Err(RuleError::InvalidAction);
                        }
                    }
                }
                // A silenced body can acquire a fresh Corruption/PO afterwards.
                let power_overwhelming_possible = level >= 117
                    && revision > 0
                    && content.card(&"EX1_316".into()).is_some_and(|c| {
                        c.effects
                            == [EffectOp::PowerOverwhelming {
                                attack: 4,
                                health: 4,
                            }]
                    })
                    && warlock_either_source_is_reachable(&content, view, "EX1_316")?;
                // Damage-conditioned stats are intrinsic public state, not a
                // permanent enchantment to reconstruct a second time.
                let damaged_attack = if !m.silenced && i64::from(m.health) < i64::from(m.max_health)
                {
                    u32::from(def.damaged_attack)
                } else {
                    0
                };
                let intrinsic_attack = u32::from(def.attack) + damaged_attack;
                let beast_charge_aura = level >= 108
                    && !m.silenced
                    && def.race == Some(Race::Beast)
                    && public.board.iter().any(|source| {
                        !source.silenced
                            && source.health > 0
                            && content
                                .card(&source.card_id)
                                .is_some_and(|c| c.friendly_beast_charge_aura)
                    });
                // Alchemist swaps can make both displayed stats lower than
                // their printed values; the public numbers remain authoritative.
                let possible_stat_swap = level >= 115
                    || level >= 87
                        && !m.silenced
                        && content
                            .cards()
                            .values()
                            .any(|c| c.effects.contains(&EffectOp::SwapMinionAttackHealth));
                let nightmare_possible = level >= 92
                    && content.cards().values().any(|c| {
                        c.effects.iter().any(|e| {
                            matches!(
                                e,
                                EffectOp::NightmareChosenMinion {
                                    attack: 5,
                                    health: 5
                                }
                            )
                        })
                    });
                if level >= 116
                    && (m.max_health > PRIEST_MAX_HEALTH
                        || m.marked_health_bonus.is_none()
                        || m.marked_health_reduction.is_none())
                {
                    return Err(RuleError::InvalidAction);
                }
                if ((m.granted_divine_shield || !m.wisdom_casters.is_empty() || m.marked_attack_bonus.is_some() || m.marked_attack_reduction.is_some()) && level < 115)
                    || m.wisdom_casters.len() > 1000
                    || m.marked_attack_bonus.is_some() != m.marked_attack_reduction.is_some()
                    || (level<116 && m.marked_attack_bonus.is_some_and(|x|x>100_000))
                    || (level<116 && m.marked_attack_reduction.is_some_and(|x|x>100_000))
                    || (m.original_owner.is_some() && level < 92)
                    || (m.forest_deathrattles > 30)
                    || (m.forest_deathrattles > 0 && (level < 102 || !content.cards().values().any(|c| c.effects.contains(&EffectOp::GrantFriendlyDeathrattle { card: "EX1_158t".into() }))))
                    || (m.expires_this_turn && !(power_overwhelming_possible
                        || (!m.silenced && level >= 102 && m.card_id.0 == "EX1_tk9"
                            && content.cards().values().any(|c| c.effects.contains(
                                &EffectOp::SummonExpiringToken { card: "EX1_tk9".into(), count: 3 }
                            )))))
                    || (m.nightmare_casters.len() > 30)
                    || (!m.nightmare_casters.is_empty() && (!nightmare_possible || (m.silenced && level < 116)))
                    || (nightmare_possible && !possible_stat_swap && !m.nightmare_casters.is_empty()
                        && (m.max_health < u32::from(def.health) + 5*m.nightmare_casters.len() as u32
                            || m.attack < intrinsic_attack + 5*m.nightmare_casters.len() as u32))
                    || (m.granted_taunt && (level < 67 || !content.cards().values().any(|c| c.effects.iter().any(|e|matches!(e,EffectOp::GrantAdjacentTaunt{..})))))
                    || (m.control_changed_this_turn && level < 64)
                    || (m.granted_charge && (level < 45 || !(charge_without_attack || content.cards().values().any(|c| c.effects.iter().any(|e|matches!(e,EffectOp::GainAttackAndCharge{..}))))))
                    || (m.granted_charge && !charge_without_attack && m.attack < intrinsic_attack + 2)
                    || def.kind != CardKind::Minion
                    || m.temporary_attack_bonus > {
                        let legacy_limit = if stacking_temporary_attack { 30 } else { 2 };
                        if shaman_temporary_attack_source {
                            // Loose source/resource bound, not proof of an exact public history.
                            // Each recorded action can add at most one +3 Shaman
                            // effect plus this body's own spell-play bonus.
                            let per_action = 3 + u64::from(def.spell_cast_temporary_attack);
                            legacy_limit.max(revision.saturating_mul(per_action).min(100_000) as u32)
                        } else {
                            legacy_limit
                        }
                    }
                    || (m.temporary_attack_bonus > 0
                        && (level < 75
                            || !content
                                .cards()
                                .values()
                                .any(|c| c.effects.iter().any(|e| matches!(e, EffectOp::BuffAttackThisTurn { .. })))))
                    // Thirteen other board slots may all contribute tribal
                    // sources, in addition to older friendly/adjacent auras.
                    || m.aura_attack_bonus > if level >= 89 { 48 } else if level >= 88 { 35 } else { 2 }
                    || m.aura_health_bonus > if level >= 88 { 21 } else { 2 }
                    || ((m.aura_attack_bonus > 0 || m.aura_health_bonus > 0)
                        && (level < 75
                            || !content.cards().values().any(|c| {
                                c.friendly_other_attack_aura > 0
                                    || c.friendly_other_health_aura > 0
                                    || c.adjacent_attack_aura > 0
                                    || (level >= 88 && (c.race_other_attack_aura > 0
                                        || c.race_other_health_aura > 0))
                            })))
                    || (!possible_stat_swap && m.attack
                        < intrinsic_attack + m.temporary_attack_bonus + m.aura_attack_bonus)
                    || ((level < 30 || (level < 38 && m.silenced)) && m.attack != u32::from(def.attack))
                    // Simulation input resource guard, not an authoritative game cap.
                    || (level<116 && m.attack > 100_000)
                    || (!possible_stat_swap && m.max_health < u32::from(def.health))
                    || (level<116 && m.max_health > 100_000)
                    || (!possible_stat_swap && m.max_health != u32::from(def.health)
                        && (m.nightmare_casters.is_empty() || !nightmare_possible)
                        && m.aura_health_bonus == 0
                        && (level<46 || !content.cards().values().any(|c|c.effects.iter().any(|e|matches!(e,EffectOp::BuffDamagedMinion{..}|EffectOp::BuffFriendlyMinion{..}|EffectOp::GrantAdjacentTaunt{stats:1}))) || ((m.max_health-u32::from(def.health))%3!=0 && !content.cards().values().any(|c|c.effects.iter().any(|e|matches!(e,EffectOp::BuffFriendlyMinion{..}|EffectOp::GrantAdjacentTaunt{stats:1}))))))
                    || (!possible_stat_swap && m.attack.saturating_sub(intrinsic_attack + m.temporary_attack_bonus + m.aura_attack_bonus)<m.max_health.saturating_sub(u32::from(def.health) + m.aura_health_bonus))
                    || m.health <= 0
                    || i64::from(m.health) > i64::from(m.max_health)
                    || m.taunt != (m.granted_taunt || (!m.silenced && def.keywords.contains(&Keyword::Taunt)))
                    || m.windfury != (m.granted_windfury || (!m.silenced && (def.keywords.contains(&Keyword::Windfury) || (def.damaged_windfury && i64::from(m.health) < i64::from(m.max_health)))))
                    || m.elusive != (!m.silenced && def.keywords.contains(&Keyword::Elusive))
                    || m.poisonous != (!m.silenced && def.keywords.contains(&Keyword::Poisonous))
                    || (m.concealed_until.is_some() && (!m.stealth || level<119 || level<122 && !warlock_either_source_is_reachable(&content,view,"EX1_128")?))
                    || (m.stealth && m.concealed_until.is_none() && (m.silenced || !def.keywords.contains(&Keyword::Stealth)) && (level<119 || (level<122 || m.card_id.0!="GVG_025") && !warlock_either_source_is_reachable(&content,view,"NEW1_014")?))
                    || (m.silenced && m.spell_damage != 0)
                    || m.spell_damage > def.spell_damage.saturating_add(30)
                    || (!m.silenced && m.spell_damage < def.spell_damage)
                    || (m.divine_shield
                        && !(level >= 115 && m.granted_divine_shield)
                        && (m.silenced || !def.keywords.contains(&Keyword::DivineShield)))
                    || m.attacks_used
                        > if level>=122 && m.card_id.0=="GVG_111t"{4}else if m.granted_windfury || def.keywords.contains(&Keyword::Windfury) || def.damaged_windfury || transform_can_keep_two_attacks {
                            2
                        } else {
                            1
                        }
                    || m.summoning_sick
                        != ((m.summoned_this_turn || m.control_changed_this_turn)
                            && !m.granted_charge && !beast_charge_aura && m.temporary_control.is_empty()
                            && (m.silenced || !(def.keywords.contains(&Keyword::Charge) || (def.keywords.contains(&Keyword::ChargeWhileWeapon) && public.weapon.is_some()))))
                {
                    return Err(RuleError::InvalidAction);
                }
                // Control transfer and generation can put another class's
                // minion on this board. Class restrictions apply to deck/hand
                // hypotheses, not to this already public battlefield fact.
                let mut instance = make_card(&m.card_id, None)?;
                if m.cost_increase > 0 && level < 112 {
                    return Err(RuleError::InvalidAction);
                }
                if m.cost_reduction > 0
                    && (level < 118
                        || u64::from(m.cost_reduction)
                            > revision.saturating_mul(if level >= 122 { 4 } else { 3 })
                        || !reachable_discount(
                            &content,
                            view,
                            p,
                            level,
                            m.cost_reduction,
                            &m.card_id,
                            true,
                        )?)
                {
                    return Err(RuleError::InvalidAction);
                }
                if let Some(&(_, n)) = view
                    .temporary_reductions
                    .iter()
                    .find(|(h, _)| *h == m.handle)
                {
                    if level < 122
                        || n == 0
                        || !n.is_multiple_of(2)
                        || u64::from(n) > revision.saturating_mul(2)
                    {
                        return Err(RuleError::InvalidAction);
                    }
                    shrink.insert(instance.id, n);
                }
                instance.cost_reduction = m.cost_reduction;
                instance.cost_increase = m.cost_increase;
                bind(instance.id, m.handle)?;
                // Activity and summoning age are public facts, independent of Freeze.
                player.board.push(Minion {
                    temporary_control: m.temporary_control.clone(),
                    granted_divine_shield: m.granted_divine_shield,
                    wisdom_casters: m.wisdom_casters.clone(),
                    original_owner: m.original_owner,
                    corruption_casters: m.corruption_casters.clone(),
                    nightmare_casters: m.nightmare_casters.clone(),
                    granted_windfury: m.granted_windfury,
                    copy_at_end: m.copy_at_end,
                    ancestral_spirits: m.ancestral_spirits,
                    forest_deathrattles: m.forest_deathrattles,
                    expires_this_turn: m.expires_this_turn,
                    minimum_health_one: m.minimum_health_one,
                    card: instance,
                    attack_bonus: m.marked_attack_bonus.unwrap_or_else(|| {
                        m.attack.saturating_sub(
                            intrinsic_attack + m.temporary_attack_bonus + m.aura_attack_bonus,
                        )
                    }),
                    attack_reduction: m.marked_attack_reduction.unwrap_or_else(|| {
                        (intrinsic_attack + m.temporary_attack_bonus + m.aura_attack_bonus)
                            .saturating_sub(m.attack)
                    }),
                    temporary_attack_bonus: m.temporary_attack_bonus,
                    immune_this_turn: m.immune_this_turn,
                    set_max_health: m.set_max_health,
                    aura_attack_bonus: m.aura_attack_bonus,
                    spell_damage_bonus: u32::from(m.spell_damage)
                        .saturating_sub(u32::from(def.spell_damage)),
                    aura_health_bonus: m.aura_health_bonus,
                    granted_charge: m.granted_charge,
                    granted_taunt: m.granted_taunt,
                    control_changed_this_turn: m.control_changed_this_turn,
                    damage: m.max_health - m.health as u32,
                    health_bonus: if let Some(bonus) = m.marked_health_bonus {
                        bonus
                    } else {
                        m.max_health
                            .saturating_sub(u32::from(def.health) + m.aura_health_bonus)
                    },
                    health_reduction: if let Some(reduction) = m.marked_health_reduction {
                        reduction
                    } else {
                        (u32::from(def.health) + m.aura_health_bonus).saturating_sub(m.max_health)
                    },
                    attacks: m.attacks_used,
                    summoned_turn: if m.summoned_this_turn { view.turn } else { 0 },
                    play_order: m.play_order,
                    divine_shield: m.divine_shield,
                    frozen: m.frozen,
                    silenced: m.silenced,
                    stealth: m.stealth,
                    concealed_until: m.concealed_until,
                });
            }
            if let Some(w) = &public.weapon {
                let def = content.card(&w.card_id).ok_or(RuleError::InvalidDeck)?;
                if level >= 117
                    && w.card_id.0 == "EX1_323w"
                    && public
                        .hero_card_id
                        .as_ref()
                        .is_none_or(|id| id.0 != "EX1_323h")
                {
                    return Err(RuleError::InvalidAction);
                }
                if w.upgrades > 0 {
                    let mut bound = upgrade_copy_bound(&content, public.class)?;
                    // Greenskin can be replayed. Oil grants three attack in one action.
                    if level >= 122 {
                        let amount =
                            if warlock_public_source_is_reachable(&content, view, p, "GVG_022")? {
                                3
                            } else {
                                1
                            };
                        bound = u32::try_from(revision)
                            .unwrap_or(u32::MAX)
                            .saturating_mul(amount);
                    } else if level >= 119
                        && warlock_public_source_is_reachable(&content, view, p, "CS2_074")?
                    {
                        bound = bound.saturating_add(
                            u32::try_from(revision)
                                .unwrap_or(u32::MAX)
                                .saturating_mul(2),
                        );
                    }
                    // Earlier full pools also allow Greenskin to return to
                    // hand. Each replay requires another public action.
                    if (119..122).contains(&level)
                        && warlock_public_source_is_reachable(&content, view, p, "NEW1_024")?
                    {
                        bound = bound.max(u32::try_from(revision).unwrap_or(u32::MAX));
                    }
                    // A weapon created exclusively by the fallback has already
                    // consumed one Upgrade card before any improvement can occur.
                    if !def.collectible
                        && content.cards().values().any(|c| {
                            c.effects.iter().any(
                                |e| matches!(e,EffectOp::UpgradeWeapon{card} if card==&w.card_id),
                            )
                        })
                        && !content.cards().values().any(|c| {
                            c.effects.iter().any(
                                |e| matches!(e,EffectOp::EquipWeapon{card} if card==&w.card_id),
                            )
                        })
                    {
                        bound = bound.saturating_sub(1);
                    }
                    if level < 71 || w.upgrades > bound || w.upgrades > 100_000 {
                        return Err(RuleError::InvalidAction);
                    }
                }
                let base_attack = u32::from(def.attack) + w.upgrades;
                // Spiteful Smith's Enrage is a live public modifier: a damaged,
                // unsilenced body on this board raises the weapon's attack.
                let enrage: u32 = player
                    .board
                    .iter()
                    .filter(|m| !m.silenced && m.damage > 0)
                    .map(|m| {
                        u32::from(
                            content
                                .card(&m.card.card)
                                .map_or(0, |body| body.damaged_weapon_attack),
                        )
                    })
                    .sum();
                let wrench = level >= 122
                    && workshop::has(def, Workshop::Wrench)
                    && player.board.iter().any(|m| {
                        content
                            .card(&m.card.card)
                            .is_some_and(|c| c.race == Some(Race::Mech))
                    });
                let expected_attack = base_attack + enrage + if wrench { 2 } else { 0 };
                // attack_deficit counts loss beyond base+upgrades, so a damaged
                // Smith can still leave a positive displayed attack while the
                // weapon's enchantment debt exceeds its printed attack.
                let displayed_with_deficit = enrage.saturating_sub(w.attack_deficit);
                if def.kind != CardKind::Weapon
                    || u32::from(w.attack) > expected_attack
                    || ((!def.minion_attack_reduces_attack || level < 43)
                        && expected_attack != u32::from(w.attack))
                    || w.durability == 0
                    || (!(level >= 113 && w.card_id.0 == "EX1_536")
                        && u32::from(w.durability) > u32::from(def.durability) + w.upgrades)
                    || (w.attack_deficit > 0
                        && (level < 70
                            || !def.minion_attack_reduces_attack
                            || u32::from(w.attack) != displayed_with_deficit
                            || w.attack_deficit > hero_attack_copy_bound(&content, public.class)?))
                {
                    return Err(RuleError::InvalidAction);
                }
                let attack_loss = if w.attack_deficit > 0 {
                    base_attack + w.attack_deficit
                } else {
                    expected_attack - u32::from(w.attack)
                };
                player.weapon = Some(Weapon {
                    upgrades: w.upgrades,
                    // Battlefield weapons may be noncollectible (hero-power
                    // daggers, Upgrade tokens, Ashbringer). Preserve the class
                    // check without treating them as constructed inventory.
                    card: {
                        if def.class != Class::Neutral
                            && def.class != public.class
                            && !(blingtron && def.collectible && def.kind == CardKind::Weapon)
                            // A copied Upgrade! equips Heavy Axe even though the
                            // token itself cannot be copied from a constructed deck.
                            && !(level >= 117 && revision >= 2 && w.card_id.0 == "EX1_409t"
                                 && warlock_public_source_is_reachable(&content, view, p, "EX1_409")?)
                            // A Portal minion can equip its own token weapon.
                            && !(level >= 122 && revision >= 2 && !def.collectible
                                 && def.kind == CardKind::Weapon
                                 && warlock_public_source_is_reachable(&content, view, p, "GVG_003")?
                                 && content.cards().values().any(|c| c.kind==CardKind::Minion && c.collectible
                                 && c.effects.iter().any(|e| matches!(e,EffectOp::EquipWeapon {card} if card==&w.card_id))))
                            && !(level >= 116 && generated_hand.contains(&w.card_id))
                            && !(level >= 117
                                && public
                                    .hero_card_id
                                    .as_ref()
                                    .is_some_and(|id| id.0 == "EX1_323h")
                                && w.card_id.0 == "EX1_323w")
                            && !(level >= 117
                                && public_deathrattle_weapon_is_reachable(
                                    &content, view, p, &w.card_id,
                                )?)
                        {
                            return Err(RuleError::InvalidDeck);
                        }
                        make_card(&w.card_id, None)?
                    },
                    durability: w.durability,
                    attack_loss,
                    play_order: w.play_order,
                });
            }
            players[i] = player;
        }
        let next_handle = used_handles.iter().map(|h| h.0).max().unwrap_or(0) + 1;
        let next_play_order = players
            .iter()
            .flat_map(|p| {
                p.board
                    .iter()
                    .map(|m| m.play_order)
                    .chain(p.weapon.iter().map(|w| w.play_order))
                    .chain(p.secrets.iter().map(|s| s.play_order))
            })
            .max()
            .map_or(0, |order| order + 1);
        let mut game = Self {
            content,
            state: State {
                shrink,
                bolvar,
                pending_shout_summons: Vec::new(),
                pending_play_summons: Vec::new(),
                pending_tracking: None,
                longbow_attack_window: None,
                minions_died_this_turn: view.minions_died_this_turn,
                death_event_cache,
                death_log,
                revision,
                phase: Phase::Playing,
                active: view.active_player,
                first: if view.turn % 2 == 1 {
                    view.active_player
                } else {
                    view.active_player.other()
                },
                turn: view.turn,
                players,
                rng: Rng::new(hidden.simulation_seed),
                next_entity,
                outcome: None,
                handles,
                next_handle: if view.viewer == PlayerId::One {
                    [next_handle, 1]
                } else {
                    [1, next_handle]
                },
                next_play_order,
                pending_rattles: Vec::new(),
            },
        };
        game.refresh_handles();
        // If future effects need additional public fields, decline rather than simulate incorrectly.
        let projected = game.observe(view.viewer);
        if projected != *view {
            return Err(RuleError::InvalidAction);
        }
        Ok(game)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shadowform_real_play(
        g: &mut Game,
        replay: &mut FullReplay,
        actor: PlayerId,
        id: &str,
    ) -> Vec<PlayerEvent> {
        let view = g.observe(actor);
        let handle = view.hand.iter().find(|c| c.card_id.0 == id).unwrap().handle;
        let action = view
            .legal_actions
            .iter()
            .find_map(|legal| {
                matches!(&legal.action,Action::PlayCard{card,..} if *card==handle)
                    .then(|| legal.action.clone())
            })
            .unwrap();
        replay.apply_and_record(g, actor, action).unwrap().events
    }
    fn shadowform_known(g: &Game) -> HiddenHypothesis {
        HiddenHypothesis {
            decks: std::array::from_fn(|i| {
                g.state.players[i]
                    .deck
                    .iter()
                    .map(|c| c.card.clone())
                    .collect()
            }),
            opponent_hand: g
                .p(PlayerId::Two)
                .hand
                .iter()
                .map(|c| c.card.clone())
                .collect(),
            opponent_secrets: vec![],
            simulation_seed: 29,
        }
    }
    fn shadowform_snapshot(
        label: &str,
        g: &Game,
        replay: &FullReplay,
        out: Option<&std::path::Path>,
        forged: bool,
    ) -> serde_json::Value {
        let verified = replay.replay(g.content.clone()).unwrap();
        for viewer in PlayerId::ALL {
            assert_eq!(g.observe(viewer), verified.observe(viewer));
        }
        let mut view = g.observe(PlayerId::One);
        assert_eq!(view.viewer, view.active_player);
        if forged {
            view.players[0].hero_attack_bonus = 1;
        }
        let hidden = shadowform_known(g);
        let raw_hidden = serde_json::json!({"decks":hidden.decks,"opponent_hand":hidden.opponent_hand,"opponent_secrets":hidden.opponent_secrets,"simulation_seed":hidden.simulation_seed.to_string()});
        let (level, _) = rules_profile(&g.content.identity().ruleset_id).unwrap();
        let helper = public_hero_attack_is_reachable(
            &g.content,
            &view,
            PlayerId::One,
            level,
            view.revision.parse().unwrap(),
        )
        .unwrap();
        let result = Game::from_hypothesis(g.content.clone(), &view, hidden);
        let error = result.as_ref().err().map(|e| format!("{e:?}"));
        let roundtrip = result
            .as_ref()
            .is_ok_and(|rebuilt| rebuilt.observe(view.viewer) == view);
        if !helper {
            assert_eq!(error.as_deref(), Some("InvalidAction"));
        }
        let p = &view.players[0];
        let row = serde_json::json!({"label":label,"seed":replay.config.seed.to_string(),"revision":view.revision,"class":p.class,"power_id":p.hero_power_card_id,"power_used":p.power_used,"hero_attack_bonus":p.hero_attack_bonus,"mana":p.mana,"max_mana":p.max_mana,"helper_reachable":helper,"from_hypothesis_error":error,"first_branch_instrumented":false,"full_roundtrip":roundtrip,"expected_roundtrip":!forged,"legal_replay_steps":replay.steps.len(),"both_views_replay_verified":true});
        eprintln!("SHADOWFORM_ACTUAL {row}");
        if let Some(out) = out {
            std::fs::write(out.join(format!("{label}.json")),serde_json::to_vec_pretty(&serde_json::json!({"summary":row,"public_view":view,"actual_hypothesis":raw_hidden,"legal_initial_replay":replay})).unwrap()).unwrap();
        }
        row
    }
    fn shadowform_real_initial_prefix() -> (Game, FullReplay) {
        let content = Arc::new(game_content::classic_classes_v45().unwrap());
        let mut decks = [
            vec![CardId::from("CS2_011"), CardId::from("CS2_011")],
            vec![
                CardId::from("EX1_100"),
                CardId::from("EX1_625"),
                CardId::from("EX1_625"),
            ],
        ];
        for (i, deck) in decks.iter_mut().enumerate() {
            let class = if i == 0 { Class::Druid } else { Class::Priest };
            for choice in deck_rules(&content, class).unwrap().choices {
                if content.card(&choice.card_id).unwrap().class != Class::Neutral
                    || choice.card_id.0 == "EX1_100"
                {
                    continue;
                }
                for _ in 0..choice.max_copies {
                    if deck.len() < 30 {
                        deck.push(choice.card_id.clone());
                    }
                }
            }
            assert_eq!(deck.len(), 30);
            assert!(inspect_deck(&content, class, deck).is_empty());
        }
        let config = GameConfig {
            seed: 49,
            classes: [Class::Druid, Class::Priest],
            decks,
        };
        let mut base = Game::new(content.clone(), config.clone()).unwrap();
        assert!(base
            .p(PlayerId::One)
            .hand
            .iter()
            .any(|c| c.card.0 == "CS2_011"));
        assert!(["EX1_100", "EX1_625"].iter().all(|id| base
            .p(PlayerId::Two)
            .hand
            .iter()
            .any(|c| c.card.0 == *id)));
        eprintln!("SHADOWFORM_FIXED_SEED_CANDIDATE {}", config.seed);
        let mut prefix = FullReplay::new(&base, config).unwrap();
        for actor in PlayerId::ALL {
            prefix
                .apply_and_record(&mut base, actor, Action::Mulligan { cards: vec![] })
                .unwrap();
        }
        while base.active_player() != PlayerId::Two || base.p(PlayerId::Two).mana < 5 {
            let actor = base.active_player();
            prefix
                .apply_and_record(&mut base, actor, Action::EndTurn)
                .unwrap();
        }
        shadowform_real_play(&mut base, &mut prefix, PlayerId::Two, "EX1_100");
        let count_before = base.p(PlayerId::One).hand.len();
        let events = shadowform_real_play(&mut base, &mut prefix, PlayerId::Two, "EX1_625");
        assert!(events.iter().any(|e| matches!(
            e,
            PlayerEvent::CopiedSpell {
                player: PlayerId::One,
                card,
            } if card.0 == "EX1_625"
        )));
        assert_eq!(base.p(PlayerId::One).hand.len(), count_before + 1);
        assert!(base
            .p(PlayerId::One)
            .hand
            .iter()
            .any(|c| c.card.0 == "EX1_625"));
        while base.active_player() != PlayerId::One || base.p(PlayerId::One).max_mana < 10 {
            let actor = base.active_player();
            prefix
                .apply_and_record(&mut base, actor, Action::EndTurn)
                .unwrap();
        }
        assert_eq!(base.p(PlayerId::One).mana, 10);
        (base, prefix)
    }

    #[test]
    fn shadowform_copied_druid_history_real_initial_prefix_roundtrips() {
        let (base, prefix) = shadowform_real_initial_prefix();
        let out = std::env::var_os("SHADOWFORM_DIAGNOSTIC_OUT").map(|p| {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let configured = std::path::PathBuf::from(p);
            assert!(
                configured.is_absolute(),
                "diagnostic output must be absolute"
            );
            let root = configured.join(format!("probe-{nonce}"));
            std::fs::create_dir_all(&root).unwrap();
            root
        });
        if let Some(out) = &out {
            eprintln!("SHADOWFORM_EVIDENCE {}", out.display());
        }
        let mut rows = vec![shadowform_snapshot(
            "native-forged-unused-bonus1",
            &base,
            &prefix,
            out.as_deref(),
            true,
        )];
        for case in ["A", "B", "C"] {
            let mut g = base.clone();
            let mut replay = prefix.clone();
            if case != "A" {
                replay
                    .apply_and_record(&mut g, PlayerId::One, Action::UseHeroPower { target: None })
                    .unwrap();
            }
            shadowform_real_play(&mut g, &mut replay, PlayerId::One, "EX1_625");
            if case == "B" {
                rows.push(shadowform_snapshot(
                    "B-after-shadow",
                    &g,
                    &replay,
                    out.as_deref(),
                    false,
                ));
            }
            if case != "B" {
                replay
                    .apply_and_record(
                        &mut g,
                        PlayerId::One,
                        Action::UseHeroPower {
                            target: Some(Target::Hero(PlayerId::Two)),
                        },
                    )
                    .unwrap();
            }
            shadowform_real_play(&mut g, &mut replay, PlayerId::One, "CS2_011");
            assert_eq!(g.p(PlayerId::One).mana, if case == "C" { 0 } else { 2 });
            rows.push(shadowform_snapshot(
                case,
                &g,
                &replay,
                out.as_deref(),
                false,
            ));
        }
        if let Some(out) = &out {
            std::fs::write(
                out.join("summary.json"),
                serde_json::to_vec_pretty(&rows).unwrap(),
            )
            .unwrap();
        }
        assert_eq!(rows[0]["helper_reachable"], false);
        assert_eq!(rows[0]["from_hypothesis_error"], "InvalidAction");
        let failed: Vec<_> = rows
            .iter()
            .filter(|r| r["expected_roundtrip"] == true && r["full_roundtrip"] != true)
            .map(|r| r["label"].as_str().unwrap())
            .collect();
        assert!(
            failed.is_empty(),
            "legal copied Shadowform views rejected: {failed:?}"
        );
    }

    #[test]
    fn shadowform_history_keeps_source_native_profile_and_resource_boundaries() {
        let (mut g, mut replay) = shadowform_real_initial_prefix();
        replay
            .apply_and_record(&mut g, PlayerId::One, Action::UseHeroPower { target: None })
            .unwrap();
        shadowform_real_play(&mut g, &mut replay, PlayerId::One, "EX1_625");
        let valid = g.observe(PlayerId::One);
        assert!(
            public_hero_attack_is_reachable(&g.content, &valid, PlayerId::One, 116, 24).unwrap()
        );
        for revision in [0, 1] {
            assert!(!public_hero_attack_is_reachable(
                &g.content,
                &valid,
                PlayerId::One,
                116,
                revision
            )
            .unwrap());
        }
        for level in [0, 89, 90, 114, 115] {
            assert!(
                !public_hero_attack_is_reachable(&g.content, &valid, PlayerId::One, level, 24)
                    .unwrap()
            );
        }
        for change in 0..5 {
            let mut invalid = valid.clone();
            match change {
                0 => invalid.players[0].hero_power_card_id = Some(CardId::from("CS2_017")),
                1 => invalid.players[0].class = Class::Mage,
                2 => invalid.players[1].class = Class::Mage,
                3 => invalid.players[0].hero_attack_bonus = 100_001,
                4 => invalid.active_player = PlayerId::Two,
                _ => unreachable!(),
            }
            assert!(
                !public_hero_attack_is_reachable(&g.content, &invalid, PlayerId::One, 116, 24)
                    .unwrap()
            );
        }
        let mut cards = g.content.cards().clone();
        cards.remove(&CardId::from("EX1_100"));
        let mut manifest = g.content.manifest().clone();
        manifest.card_ids.retain(|id| id.0 != "EX1_100");
        let absent =
            ContentCatalog::checked_parts(manifest, cards, "shadowform-without-cho".into())
                .unwrap();
        assert!(!public_hero_attack_is_reachable(&absent, &valid, PlayerId::One, 116, 24).unwrap());
        let legacy = game_content::classic_classes_v44().unwrap();
        for used in [false, true] {
            for bonus in 1..=8 {
                let mut view = valid.clone();
                view.players[0].power_used = used;
                view.players[0].hero_attack_bonus = bonus;
                let expected = (bonus % 2 == 1) == used;
                assert_eq!(
                    public_hero_attack_is_reachable(&legacy, &view, PlayerId::One, 115, 24)
                        .unwrap(),
                    expected
                );
            }
        }
    }

    #[test]
    fn matrix_nightmare_after_silence_public_candidate_roundtrips() {
        let content = Arc::new(game_content::classic_classes_v45().unwrap());
        for seed in [0, 3] {
            let (view_wire, candidate_wire, prefix_wire) = if seed == 0 {
                (
                    include_str!("fixtures/priest-nightmare-after-silence/seed-0-public-view.json"),
                    include_str!(
                        "fixtures/priest-nightmare-after-silence/seed-0-actual-candidate.json"
                    ),
                    include_str!(
                        "fixtures/priest-nightmare-after-silence/seed-0-legal-prefix.json"
                    ),
                )
            } else {
                (
                    include_str!("fixtures/priest-nightmare-after-silence/seed-3-public-view.json"),
                    include_str!(
                        "fixtures/priest-nightmare-after-silence/seed-3-actual-candidate.json"
                    ),
                    include_str!(
                        "fixtures/priest-nightmare-after-silence/seed-3-legal-prefix.json"
                    ),
                )
            };
            let view: PlayerObservation = serde_json::from_str(view_wire).unwrap();
            let raw: serde_json::Value = serde_json::from_str(candidate_wire).unwrap();
            let seed_text = raw["simulation_seed"].as_str().unwrap();
            let simulation_seed: u64 = seed_text.parse().unwrap();
            assert_eq!(simulation_seed.to_string(), seed_text);
            let hidden = HiddenHypothesis {
                decks: serde_json::from_value(raw["decks"].clone()).unwrap(),
                opponent_hand: serde_json::from_value(raw["opponent_hand"].clone()).unwrap(),
                opponent_secrets: serde_json::from_value(raw["opponent_secrets"].clone()).unwrap(),
                simulation_seed,
            };
            let prefix: serde_json::Value = serde_json::from_str(prefix_wire).unwrap();
            let config: GameConfig = serde_json::from_value(prefix["config"].clone()).unwrap();
            let mut actual = Game::new(content.clone(), config).unwrap();
            for row in prefix["accepted_actions"].as_array().unwrap() {
                let actor: PlayerId = serde_json::from_value(row["actor"].clone()).unwrap();
                actual
                    .apply(
                        actor,
                        ActionRequest {
                            expected_revision: row["revision"].as_str().unwrap().to_owned(),
                            action: serde_json::from_value(row["action"].clone()).unwrap(),
                        },
                    )
                    .unwrap();
            }
            assert_eq!(view.viewer, view.active_player);
            assert_eq!(actual.observe(view.viewer), view, "real prefix seed {seed}");
            let saved = serde_json::to_vec(&actual.state).unwrap();
            let restored = Game {
                content: content.clone(),
                state: serde_json::from_slice(&saved).unwrap(),
            };
            for viewer in PlayerId::ALL {
                assert_eq!(actual.observe(viewer), restored.observe(viewer));
            }
            let rebuilt = Game::from_hypothesis(content.clone(), &view, hidden)
                .unwrap_or_else(|err| panic!("real candidate seed {seed} rejected: {err:?}"));
            assert_eq!(rebuilt.observe(view.viewer), view);
            assert_eq!(
                rebuilt.observe(view.viewer).legal_actions,
                view.legal_actions
            );
        }
    }

    #[test]
    fn revival_history_is_consistent_and_not_limited_by_original_deck_production() {
        let content = Arc::new(game_content::tgt_resurrect().unwrap());
        let classes = [Class::Warrior; 2];
        let mut actual = Game::new(
            content.clone(),
            GameConfig {
                seed: 5,
                classes,
                decks: classes.map(|class| {
                    game_content::fixed_deck_for(&content.identity().release_id, class).unwrap()
                }),
            },
        )
        .unwrap();
        super::super::tests::begin(&mut actual);
        super::super::tests::set_active(&mut actual, PlayerId::One);
        // Repeated generated bodies can exceed the former 96-body estimate.
        // Construct a boundary checkpoint to test the public-log contract.
        actual.state.death_event_cache.insert("CS2_120".into());
        actual.state.death_log = (0..100)
            .map(|_| DeathRecord {
                turn: actual.state.turn,
                owner: PlayerId::One,
                card: "CS2_120".into(),
            })
            .collect();
        actual.state.minions_died_this_turn = 100;
        let view = actual.observe(PlayerId::One);
        let guess = || HiddenHypothesis {
            opponent_secrets: Vec::new(),
            decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
            opponent_hand: vec!["CS2_231".into(); view.players[1].hand_count],
            simulation_seed: 99,
        };
        let simulated = Game::from_hypothesis(content.clone(), &view, guess()).unwrap();
        assert_eq!(simulated.observe(PlayerId::One), view);
        let mut variants = Vec::new();
        let mut bad = view.clone();
        bad.death_log[0].turn = 0;
        variants.push(bad);
        let mut bad = view.clone();
        bad.death_log[1].turn -= 1;
        variants.push(bad);
        let mut bad = view.clone();
        bad.died_this_game.clear();
        variants.push(bad);
        let mut bad = view.clone();
        bad.minions_died_this_turn -= 1;
        variants.push(bad);
        let mut bad = view.clone();
        bad.died_this_game.push("CS2_120".into());
        variants.push(bad);
        let mut bad = view.clone();
        bad.death_log.resize(401, bad.death_log[0].clone());
        bad.minions_died_this_turn = 401;
        variants.push(bad);
        for bad in variants {
            assert!(matches!(
                Game::from_hypothesis(content.clone(), &bad, guess()),
                Err(RuleError::InvalidAction)
            ));
        }
    }

    #[test]
    fn stolen_class_minion_is_public_board_state_not_a_deck_restriction() {
        let base = game_content::tgt_control().unwrap();
        // This pre-class-minion fixture contains neutral minions only. Add an
        // explicitly synthetic class body to test the supported transfer op;
        // this is not a historical card or a change to a release manifest.
        let mut cards = base.cards().clone();
        let mut body = cards[&CardId::from("CS2_120")].clone();
        body.id = "TEST_MAGE_MINION".into();
        body.class = Class::Mage;
        body.revision = "test-only".into();
        let mut manifest = base.manifest().clone();
        manifest.card_ids.push(body.id.clone());
        cards.insert(body.id.clone(), body);
        let content =
            Arc::new(ContentCatalog::checked_parts(manifest, cards, "test-only".into()).unwrap());
        let classes = [Class::Mage, Class::Warrior];
        let mut decks = classes.map(|class| {
            game_content::fixed_deck_for(&content.identity().release_id, class).unwrap()
        });
        decks[0][0] = "TEST_MAGE_MINION".into();
        let mut actual = Game::new(
            content.clone(),
            GameConfig {
                seed: 7,
                classes,
                decks,
            },
        )
        .unwrap();
        super::super::tests::begin(&mut actual);
        // Exercise the actual control-transfer operation with a class minion,
        // rather than the neutral body used by the earlier sampling regression.
        let id = super::super::tests::minion(&mut actual, PlayerId::One, "TEST_MAGE_MINION");
        let mut events = Vec::new();
        actual.take_control(PlayerId::Two, &mut events);
        actual.refresh_handles();
        assert_eq!(actual.locate(id).unwrap().0, PlayerId::Two);
        super::super::tests::set_active(&mut actual, PlayerId::Two);
        let view = actual.observe(PlayerId::Two);
        let digest = actual.full_information_digest();
        let guess = || HiddenHypothesis {
            opponent_secrets: Vec::new(),
            decks: std::array::from_fn(|i| vec!["CS2_231".into(); view.players[i].deck_count]),
            opponent_hand: vec!["CS2_231".into(); view.players[0].hand_count],
            simulation_seed: 99,
        };
        let simulated = Game::from_hypothesis(content.clone(), &view, guess())
            .expect("a warrior can control a mage minion");
        assert_eq!(simulated.observe(PlayerId::Two), view);
        assert_eq!(actual.full_information_digest(), digest);

        // Public control does not permit a mage card in a guessed warrior deck.
        let mut illegal = guess();
        illegal.decks[1][0] = "TEST_MAGE_MINION".into();
        assert!(matches!(
            Game::from_hypothesis(content, &view, illegal),
            Err(RuleError::InvalidDeck)
        ));
    }

    #[test]
    fn guessed_hidden_zones_preserve_current_observation_and_legal_actions() {
        for catalog in game_content::available_catalogs().unwrap() {
            let content = Arc::new(catalog);
            // Pure catalog/class inventory; cache once, clone before public deductions.
            let finite_starting_pools: Option<[Vec<CardId>; 2]> =
                rules_profile(&content.identity().ruleset_id)
                    .is_some_and(|(level, _)| level >= 116)
                    .then(|| {
                        [Class::Mage, Class::Warrior].map(|class| {
                            let rules = deck_rules(&content, class).unwrap();
                            let mut pool = Vec::new();
                            for choice in rules.choices {
                                for _ in 0..choice.max_copies {
                                    pool.push(choice.card_id.clone());
                                }
                            }
                            pool
                        })
                    });
            for seed in 0..12 {
                let progress = |stage: &str| {
                    if std::env::var_os("PRIEST_FIXTURE_PROGRESS").is_some() {
                        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
                            "../../.tools/priest-next/core/test-only-hypothesis-progress3.txt",
                        );
                        let mut file = std::fs::OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open(path)
                            .unwrap();
                        std::io::Write::write_all(
                            &mut file,
                            format!("{} seed={seed} {stage}\n", content.identity().release_id)
                                .as_bytes(),
                        )
                        .unwrap();
                        file.sync_data().unwrap();
                    }
                };
                progress("begin");
                let mut actual = Game::new(
                    content.clone(),
                    GameConfig {
                        seed,
                        classes: [Class::Mage, Class::Warrior],
                        decks: [
                            game_content::fixed_deck_for(
                                &content.identity().release_id,
                                Class::Mage,
                            )
                            .unwrap(),
                            game_content::fixed_deck_for(
                                &content.identity().release_id,
                                Class::Warrior,
                            )
                            .unwrap(),
                        ],
                    },
                )
                .unwrap();
                for p in PlayerId::ALL {
                    let revision = actual.revision();
                    actual
                        .apply(
                            p,
                            ActionRequest {
                                expected_revision: revision,
                                action: Action::Mulligan { cards: vec![] },
                            },
                        )
                        .unwrap();
                }
                for _ in 0..500 {
                    if actual.phase() == Phase::Finished {
                        break;
                    }
                    let actor = actual.active_player();
                    let view = actual.observe(actor);
                    let before = actual.full_information_digest();
                    let secret_count = view.players[actor.other().index()].secrets.len();
                    let opponent_secrets: Vec<CardId> = content
                        .cards()
                        .values()
                        .filter(|c| c.class == Class::Mage && c.collectible && c.secret.is_some())
                        .map(|c| c.id.clone())
                        .take(secret_count)
                        .collect();
                    assert_eq!(opponent_secrets.len(), secret_count);
                    let guessed = if actual.priest_rules() {
                        let mut pools = finite_starting_pools.as_ref().unwrap().clone();
                        let remove = |pool: &mut Vec<CardId>, id: &CardId| {
                            if let Some(i) = pool.iter().position(|c| c == id) {
                                pool.remove(i);
                            }
                        };
                        for card in &view.hand {
                            remove(&mut pools[actor.index()], &card.card_id);
                        }
                        for secret in &view.players[actor.index()].secrets {
                            if let Some(id) = &secret.card_id {
                                remove(&mut pools[actor.index()], id);
                            }
                        }
                        for id in &opponent_secrets {
                            remove(&mut pools[actor.other().index()], id);
                        }
                        let hand_count = view.players[actor.other().index()].hand_count;
                        assert!(
                            pools[actor.other().index()].len()
                                >= hand_count + view.players[actor.other().index()].deck_count
                        );
                        let opponent_hand =
                            pools[actor.other().index()].drain(..hand_count).collect();
                        let decks = std::array::from_fn(|i| {
                            let count = view.players[i].deck_count;
                            assert!(pools[i].len() >= count);
                            pools[i].iter().take(count).cloned().collect()
                        });
                        HiddenHypothesis {
                            decks,
                            opponent_hand,
                            opponent_secrets,
                            simulation_seed: 99,
                        }
                    } else {
                        HiddenHypothesis {
                            opponent_secrets,
                            decks: std::array::from_fn(|i| {
                                vec!["CS2_231".into(); view.players[i].deck_count]
                            }),
                            opponent_hand: vec![
                                "CS2_231".into();
                                view.players[actor.other().index()].hand_count
                            ],

                            simulation_seed: 99,
                        }
                    };
                    let simulated = Game::from_hypothesis(content.clone(), &view, guessed)
                        .unwrap_or_else(|err| panic!("hypothesis release={} seed={seed} turn={} actor={actor:?} error={err:?}", content.identity().release_id, view.turn));
                    assert_eq!(simulated.observe(actor), view);
                    assert_eq!(actual.full_information_digest(), before);
                    let action = view
                        .legal_actions
                        .iter()
                        .find(|a| !matches!(a.action, Action::Concede))
                        .unwrap()
                        .action
                        .clone();
                    actual
                        .apply(
                            actor,
                            ActionRequest {
                                expected_revision: view.revision,
                                action,
                            },
                        )
                        .unwrap();
                }
                assert_eq!(actual.phase(), Phase::Finished);
                progress("end");
            }
        }
    }
}
