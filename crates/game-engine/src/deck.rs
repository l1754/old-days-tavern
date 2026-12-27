//! Public deck inspection and match construction use the same limits.
use crate::RuleError;
use game_model::*;
use std::collections::BTreeMap;

const DECK_SIZE: u8 = 30;
const MAX_COPIES: u8 = 2;

/// Supported fixed cards that an existing hand slot can conservatively contain
/// without consuming constructed inventory. Deck slots never use this allowance.
/// Reachability comes from immutable content, never a surviving source counter.
pub fn generated_hand_choices(
    content: &ContentCatalog,
    class: Class,
) -> Result<Vec<CardId>, RuleError> {
    let rules = deck_rules(content, class)?;
    if !crate::rules_profile(&content.identity().ruleset_id).is_some_and(|(level, _)| level >= 74) {
        return Ok(vec![]);
    }
    let sources: Vec<_> = rules
        .choices
        .iter()
        .map(|c| content.card(&c.card_id).unwrap())
        .collect();
    let control = sources
        .iter()
        .any(|c| c.deathrattle.contains(&EffectOp::TakeControl));
    let mut result = std::collections::BTreeSet::new();
    if crate::rules_profile(&content.identity().ruleset_id).is_some_and(|(level, _)| level >= 85) {
        // The receiving hero need not share the source class: these are cards
        // explicitly given to the opponent, never starting-deck candidates.
        for source in content.cards().values() {
            for effect in &source.effects {
                if let EffectOp::GiveOpponentCards { card, .. } = effect {
                    result.insert(card.clone());
                }
            }
        }
    }
    result.extend(returned_token_choices(content));
    if content.card(&"CS2_013t".into()).is_some()
        && sources
            .iter()
            .any(|c| c.effects.contains(&EffectOp::GainManaCrystal))
    {
        result.insert(CardId::from("CS2_013t"));
    }
    if game_model::is_gvg_rules(&content.identity().ruleset_id) {
        result.extend(
            content
                .cards()
                .keys()
                .filter(|id| {
                    id.0.starts_with("PART_")
                        || matches!(
                            id.0.as_str(),
                            "GVG_028t" | "GVG_045t" | "GVG_080t" | "GVG_092t" | "GVG_111t"
                        )
                })
                .cloned(),
        );
    }
    if matches!(
        content.identity().ruleset_id.as_str(),
        "naxx-6284-rules-v2" | "naxx-6284-rules-v3"
    ) {
        // A public death can return a minion from either class or create a Beast.
        // This only permits extra hand slots, never an illegal starting deck.
        result.extend(
            content
                .cards()
                .values()
                .filter(|c| {
                    c.kind == CardKind::Minion
                        && c.collectible
                        && (c.race == Some(Race::Beast) || class == Class::Mage)
                })
                .map(|c| c.id.clone()),
        );
        result.extend(["FP1_019t", "FP1_014t"].map(CardId::from));
    }
    if crate::rules_profile(&content.identity().ruleset_id).is_some_and(|(level, _)| level >= 92) {
        for source in &sources {
            for effect in &source.end_of_turn {
                if let EffectOp::CreateRandomDreamCard { cards } = effect {
                    result.extend(cards.iter().cloned());
                }
            }
            for effect in &source.effects {
                if let EffectOp::DrawDemonsOrCreateImps { fallback, .. } = effect {
                    result.insert(fallback.clone());
                }
                if let EffectOp::GiveBothPlayersRandomPowerChord { cards } = effect {
                    result.extend(cards.iter().cloned());
                }
            }
        }
    }
    for body in content
        .cards()
        .values()
        .filter(|c| c.spell_cast_add_card.is_some())
    {
        let reachable=available(body,class) || control || sources.iter().any(|c|c.deathrattle.iter().any(|e|matches!(e,EffectOp::SummonRandomMinion{cost,rarity} if body.collectible && cost.is_none_or(|v|v==body.cost) && rarity.is_none_or(|v|Some(v)==body.rarity))));
        if reachable {
            result.insert(body.spell_cast_add_card.clone().unwrap());
        }
    }
    if crate::rules_profile(&content.identity().ruleset_id).is_some_and(|(level, _)| level >= 116)
        && content.cards().values().any(|c| {
            c.effects.iter().any(|e| {
                matches!(
                    e,
                    EffectOp::CopyRandomEnemyHandCard | EffectOp::CopyEnemyDeckCards { .. }
                )
            })
        })
    {
        // Public finite production graph; never inspect the true hidden pool.
        result.extend(
            content
                .cards()
                .values()
                .filter(|c| c.collectible && c.kind != CardKind::HeroPower)
                .map(|c| c.id.clone()),
        );
        for c in content.cards().values() {
            for e in c.effects.iter().chain(&c.end_of_turn).chain(&c.deathrattle) {
                match e {
                    EffectOp::DrawDemonsOrCreateImps { fallback, .. } => {
                        result.insert(fallback.clone());
                    }
                    EffectOp::GiveOpponentCards { card, .. } => {
                        result.insert(card.clone());
                    }
                    EffectOp::CreateRandomDreamCard { cards } => {
                        result.extend(cards.iter().cloned())
                    }
                    EffectOp::GiveBothPlayersRandomPowerChord { cards } => {
                        result.extend(cards.iter().cloned())
                    }
                    _ => {}
                }
            }
            if let Some(card) = &c.spell_cast_add_card {
                result.insert(card.clone());
            }
        }
    }
    Ok(result.into_iter().collect())
}

/// Generated hand candidates whose level-117 sources fit the public view.
/// The view-free API remains the immutable upper bound, including for old rules.
pub fn generated_hand_choices_for_view(
    content: &ContentCatalog,
    class: Class,
    view: &PlayerObservation,
) -> Result<Vec<CardId>, RuleError> {
    let candidates = generated_hand_choices(content, class)?;
    if !crate::rules_profile(&content.identity().ruleset_id).is_some_and(|(level, _)| level >= 117)
    {
        return Ok(candidates);
    }
    let mut choices = Vec::with_capacity(candidates.len());
    for id in candidates {
        if crate::hypothesis::generated_source_is_reachable(content, view, &id)? {
            choices.push(id);
        }
    }
    Ok(choices)
}

// A generated body may later become a hand card through a real return effect.
// Enumerate only actual catalog production references, never all token ids.
fn returned_token_choices(content: &ContentCatalog) -> Vec<CardId> {
    fn effects(card: &CardDef) -> Vec<&EffectOp> {
        card.effects
            .iter()
            .chain(&card.deathrattle)
            .chain(&card.end_of_turn)
            .chain(card.choices.iter().flat_map(|choice| &choice.effects))
            .collect()
    }
    let can_return = content.cards().values().any(|card| {
        matches!(
            card.secret,
            Some(game_model::SecretEffect::ReturnAttackingMinion)
        ) || effects(card).iter().any(|effect| {
            matches!(
                effect,
                EffectOp::ReturnOtherFriendlyMinionToHand | EffectOp::ReturnChosenMinionToOwnerHand
            )
        })
    });
    if !can_return {
        return vec![];
    }
    let mut result = std::collections::BTreeSet::new();
    let mut add = |id: &CardId| {
        if content
            .card(id)
            .is_some_and(|card| card.kind == CardKind::Minion && !card.collectible)
        {
            result.insert(id.clone());
        }
    };
    // These forms are selected directly by the authoritative PlayCard handler.
    let claw_forms = content.identity().ruleset_id == "classic-slice-rules-v92"
        || game_model::classic_rules_level(&content.identity().ruleset_id) >= 95;
    for card in content.cards().values() {
        if claw_forms && card.id.0 == "EX1_165" {
            for choice in &card.choices {
                match choice.id.0.as_str() {
                    "EX1_165a" => add(&CardId::from("EX1_165t1")),
                    "EX1_165b" => add(&CardId::from("EX1_165t2")),
                    _ => {}
                }
            }
        }
        for id in [&card.spell_cast_summon_card, &card.card_play_summon]
            .into_iter()
            .flatten()
        {
            add(id);
        }
        // Exact fixed output of the authoritative snake-secret operation.
        if matches!(
            card.secret,
            Some(game_model::SecretEffect::SummonSnakesOnMinionAttacked)
        ) {
            add(&CardId::from("EX1_554t"));
        }
        if let Some(
            game_model::SecretEffect::SummonDefenderAndRedirect { token }
            | game_model::SecretEffect::RedirectSpellToToken { token },
        ) = &card.secret
        {
            add(token);
        }
        for effect in effects(card) {
            match effect {
                EffectOp::SummonCopyEnemyDeckMinion { fallback } => add(fallback),
                EffectOp::Transform { into } => add(into),
                EffectOp::ReplaceBoards { card } => add(card),
                EffectOp::SummonToken { card, .. }
                | EffectOp::ComboSummon { card }
                | EffectOp::SummonTokenIfDied { card, .. }
                | EffectOp::SummonExpiringToken { card, .. }
                | EffectOp::SummonTokenForOpponent { card, .. }
                | EffectOp::FillBoardWithToken { card }
                | EffectOp::SummonHoundsForEnemyMinions { card }
                | EffectOp::SummonRandomMurlocs { card, .. }
                | EffectOp::GrantFriendlyDeathrattle { card } => add(card),
                EffectOp::TransformRandomOtherMinion {
                    devilsaur,
                    squirrel,
                } => {
                    add(devilsaur);
                    add(squirrel);
                }
                EffectOp::SummonRandomCompanion { cards } => {
                    for id in cards {
                        add(id);
                    }
                }
                EffectOp::SummonRandomInvention { cards } => {
                    for id in cards {
                        add(id);
                    }
                }
                EffectOp::SummonRandomHordeChampion { cards } => {
                    for id in cards {
                        add(id);
                    }
                }
                EffectOp::SummonRandomTotem => {
                    // Exact output pool of the authoritative hero-power operation.
                    for id in ["CS2_050", "CS2_051", "CS2_052", "NEW1_009"] {
                        add(&CardId::from(id));
                    }
                }
                _ => {}
            }
        }
    }
    result.into_iter().collect()
}

fn copy_limit(card: &CardDef) -> u8 {
    if card.rarity == Some(Rarity::Legendary) {
        1
    } else {
        MAX_COPIES
    }
}

fn available(card: &CardDef, class: Class) -> bool {
    card.collectible
        && !matches!(card.kind, CardKind::HeroPower | CardKind::Hero)
        && (card.class == Class::Neutral || card.class == class)
}
pub fn deck_rules(content: &ContentCatalog, class: Class) -> Result<DeckRules, RuleError> {
    if !class.is_playable() {
        return Err(RuleError::InvalidDeck);
    }
    Ok(DeckRules {
        class,
        required_size: DECK_SIZE,
        choices: content
            .cards()
            .values()
            .filter(|c| available(c, class))
            .map(|c| DeckCardOption {
                card_id: c.id.clone(),
                max_copies: copy_limit(c),
            })
            .collect(),
    })
}
pub fn inspect_deck(content: &ContentCatalog, class: Class, cards: &[CardId]) -> Vec<DeckIssue> {
    let mut issues = Vec::new();
    if !class.is_playable() {
        issues.push(DeckIssue::InvalidClass);
    }
    if cards.len() != usize::from(DECK_SIZE) {
        issues.push(DeckIssue::Size {
            expected: DECK_SIZE,
            actual: cards.len(),
        });
    }
    let mut counts = BTreeMap::<&CardId, usize>::new();
    for id in cards {
        *counts.entry(id).or_default() += 1;
    }
    for (id, count) in counts {
        match content.card(id) {
            None => issues.push(DeckIssue::UnknownCard { card: id.clone() }),
            Some(card) if !available(card, class) => {
                issues.push(DeckIssue::UnavailableCard { card: id.clone() })
            }
            Some(_) => {}
        }
        let limit = content.card(id).map_or(MAX_COPIES, copy_limit);
        if count > usize::from(limit) {
            issues.push(DeckIssue::TooManyCopies {
                card: id.clone(),
                limit,
                count,
            });
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FullReplay, Game, GameConfig};
    use std::sync::Arc;

    #[test]
    fn deck_inspection_and_construction_agree_and_custom_replay_restores() {
        for content in game_content::available_catalogs().unwrap() {
            let content = Arc::new(content);
            for class in [Class::Mage, Class::Warrior] {
                let rules = deck_rules(&content, class).unwrap();
                assert_eq!(rules.required_size, 30);
                for choice in &rules.choices {
                    let legendary =
                        content.card(&choice.card_id).unwrap().rarity == Some(Rarity::Legendary);
                    assert_eq!(choice.max_copies, if legendary { 1 } else { 2 });
                }
                let preset =
                    game_content::fixed_deck_for(&content.identity().release_id, class).unwrap();
                let other = if class == Class::Mage {
                    Class::Warrior
                } else {
                    Class::Mage
                };
                let mut custom = preset.clone();
                if let Some(extra) = rules.choices.iter().find(|c| !custom.contains(&c.card_id)) {
                    custom[0] = extra.card_id.clone();
                }
                let mut too_many = preset.clone();
                too_many[0] = "CS2_182".into();
                too_many[1] = "CS2_182".into();
                too_many[2] = "CS2_182".into();
                let mut foreign = preset.clone();
                foreign[0] = if class == Class::Mage {
                    "CS2_106"
                } else {
                    "CS2_029"
                }
                .into();
                let mut unknown = preset.clone();
                unknown[0] = "missing".into();
                let mut coin = preset.clone();
                coin[0] = "GAME_005".into();
                let mut power = preset.clone();
                power[0] = "CS2_034".into();
                for (deck, valid) in [
                    (preset.clone(), true),
                    (custom.clone(), true),
                    (preset[..29].to_vec(), false),
                    (too_many, false),
                    (foreign, false),
                    (unknown, false),
                    (coin, false),
                    (power, false),
                ] {
                    let config = GameConfig {
                        seed: 4944,
                        classes: [class, other],
                        decks: [
                            deck.clone(),
                            game_content::fixed_deck_for(&content.identity().release_id, other)
                                .unwrap(),
                        ],
                    };
                    assert_eq!(inspect_deck(&content, class, &deck).is_empty(), valid);
                    assert_eq!(Game::new(content.clone(), config).is_ok(), valid);
                }
                let config = GameConfig {
                    seed: 24,
                    classes: [class, other],
                    decks: [
                        custom,
                        game_content::fixed_deck_for(&content.identity().release_id, other)
                            .unwrap(),
                    ],
                };
                let game = Game::new(content.clone(), config.clone()).unwrap();
                let replay = FullReplay::new(&game, config).unwrap();
                assert_eq!(
                    replay
                        .replay(content.clone())
                        .unwrap()
                        .full_information_digest(),
                    game.full_information_digest()
                );
            }
            assert!(deck_rules(&content, Class::Neutral).is_err());
            assert!(inspect_deck(&content, Class::Neutral, &[]).contains(&DeckIssue::InvalidClass));
        }
    }
}
